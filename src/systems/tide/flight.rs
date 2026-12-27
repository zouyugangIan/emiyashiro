//! All distances are world pixels. Advancing a shot never depends on render frames.
use super::*;
use crate::{
    events::{DamageEvent, DamageSource},
    systems::{
        boss::{BossPart, Duel},
        collision::CollisionBox,
        combat::{EnemyProjectile, HitStopState, action::Action},
        input::{
            GameInput,
            controls::{BufferedAction, CombatInput, Intent},
        },
    },
};
use bevy::ecs::system::SystemParam;

const THROW_BUFFER: u8 = 6;
const CHASE_STEP: f32 = 24.;
const CHASE_SPACING: f32 = 36.;
const CHASE_RADIUS: f32 = 50.;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Draw,
    Out,
    Eye,
    Recall,
    Chase,
}

#[derive(Default)]
pub(super) struct Shot {
    pub tool: Tool,
    pub phase: Phase,
    pub age: u16,
    pub at: Vec2,
    pub dir: f32,
    pub origin: Vec2,
    pub end: Vec2,
    windup: u16,
    buffer: Option<(u8, i8, bool)>,
    hit: Vec<Entity>,
    last: Option<Vec2>,
    blocks: u8,
    finish: Option<crate::systems::input::controls::Press>,
}
impl Shot {
    fn fly(&self) -> Vec2 {
        let t = self.age as f32 / 16.;
        self.origin
            + match self.tool {
                Tool::Dart => Vec2::new(self.dir * 320. * t, 0.),
                Tool::Wheel => Vec2::new(self.dir * 288. * t, 0.),
                Tool::Bell => Vec2::new(self.dir * 192. * t, 192. * t),
                Tool::Anchor => Vec2::new(self.dir * 96. * t, -256. * t * t),
            }
    }
    fn eye(&mut self, p: Vec2) {
        self.phase = Phase::Eye;
        self.at = p;
        self.age = 0;
        self.hit.clear();
    }
    fn damage(&self, back: bool) -> f32 {
        [[3., 7.], [2., 5.], [2., 4.], [5., 8.]][self.tool as usize][back as usize]
    }
}

#[derive(Resource, Default)]
pub struct Tide {
    pub(super) shot: Option<Shot>,
    pub(super) ember: Option<(Vec2, u8)>,
    pub(super) wall: Option<(f32, f32, f32)>,
    pub(super) lock: u8,
    pub(super) echo: Option<(Vec2, Vec2, u8, f32)>,
    pub(super) trail: Option<(Vec2, Vec2, u8)>,
    pub(super) lesson: Option<(Skill, u16)>,
    pub(super) notice: Option<(&'static str, u16)>,
    pub(super) clock: u32,
    explained_chase: bool,
    explained_deflect: bool,
    recoil: Option<Vec2>,
    boost: Option<(f32, u8)>,
    landed: u8,
    spent_chase: bool,
    spent_jump: bool,
    used_echo: bool,
    wall_time: u8,
    wall_wait: u8,
    contact: u8,
    kicked: u8,
    dropped: u8,
    high: u8,
    glide: u8,
    wind: bool,
    deflected: bool,
    braked: u8,
    pub(crate) struck: bool,
    last_hit: Option<u32>,
    pub(super) cursor: usize,
    pub(super) destination: i32,
    pub(super) finish: Option<u32>,
}
impl Tide {
    pub fn for_stage(stage: Stage) -> Self {
        Self {
            cursor: stage.number() - 1,
            ..default()
        }
    }
    pub(crate) fn clear_followups(&mut self) {
        if let Some(shot) = &mut self.shot {
            shot.buffer = None;
            shot.finish = None;
        }
    }
    pub(crate) fn say(&mut self, s: &'static str) {
        self.notice = Some((s, 128))
    }
    pub(crate) fn on_dodge(&mut self) {
        if self.lock > 0 {
            self.lock = 0;
            self.say("Dodged   /   Throw ready");
        } else if self.notice.is_none() {
            self.say("Dodged");
        }
    }
    pub(super) fn can_chase(
        &self,
        p: Vec2,
        target: Vec2,
        level: &SkyLevelRuntime,
        arenas: &SkyEncounterState,
    ) -> bool {
        !self.spent_chase
            && p.distance(target) <= 352.
            && level.voyage.knows(Skill::Chase)
            && (level.boss_practice.is_some()
                || level.voyage.furthest >= 2
                || arenas.completed_arenas.contains(&1))
    }
    pub fn kill(&mut self, at: Vec2, feet: Vec2) {
        if self.spent_jump {
            return;
        }
        if let Some((other, 42)) = self.ember
            && (other.distance_squared(feet), other.x) <= (at.distance_squared(feet), at.x)
        {
            return;
        }
        self.ember = Some((at, 42));
    }
    fn seal(&mut self, level: &mut SkyLevelRuntime, r: Relic) {
        if level.boss_practice.is_some() {
            return;
        }
        let v = &mut level.voyage;
        if v.found.contains(&r) && v.seals.insert(r) {
            self.say("Trial complete   /   Gold seal");
        }
    }
    /// A mark can sit behind a moving target. During the last two steps only
    /// defer passive contact inside the actual finishing circle. Other bodies
    /// along the path, attacks and projectiles still interrupt the approach.
    pub(crate) fn closing_on(&self, player: Vec2, enemy: Vec2) -> bool {
        let Some(shot) = &self.shot else { return false };
        if shot.phase != Phase::Chase || shot.age <= 3 {
            return false;
        }
        let delta = shot.at - player;
        let remaining = (delta.length() - CHASE_SPACING).max(0.);
        remaining <= 2. * CHASE_STEP + 0.01
            && (player + delta.normalize_or_zero() * remaining).distance(enemy) <= CHASE_RADIUS
    }

    fn chase(&self) -> bool {
        self.shot.as_ref().is_some_and(|b| b.phase == Phase::Chase)
    }
}

// First time of contact along a segment against an expanded body. A stationary
// axis is inside for the entire interval or rejects the entire segment.
fn contact(a: Vec2, b: Vec2, bounds: Rect, pad: f32) -> Option<f32> {
    let mut enter = 0_f32;
    let mut exit = 1_f32;
    for i in 0..2 {
        let d = b[i] - a[i];
        let lo = bounds.min[i] - pad - a[i];
        let hi = bounds.max[i] + pad - a[i];
        if d.abs() < 0.0001 {
            if lo > 0. || hi < 0. {
                return None;
            }
        } else {
            let t = lo / d;
            let u = hi / d;
            enter = enter.max(t.min(u));
            exit = exit.min(t.max(u));
        }
    }
    (enter <= exit).then_some(enter)
}

type Victims<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static CollisionBox,
        &'static mut EnemyState,
        Option<&'static Duel>,
        Option<&'static BossPart>,
    ),
    (With<Enemy>, Without<Player>),
>;
type Hero<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static mut PlayerState,
        &'static mut Velocity,
        &'static mut FacingDirection,
        &'static mut AttackAnimationState,
        Option<&'static Action>,
        &'static ShroudState,
        &'static mut LedgeTraversal,
        &'static mut SkyMotion,
        Has<crate::systems::image_sequence_animation::ImageSequenceAnimation>,
    ),
    With<Player>,
>;
#[derive(SystemParam)]
pub struct Room<'w, 's> {
    enemies: Victims<'w, 's>,
    missiles: Query<'w, 's, (Entity, &'static Transform), With<EnemyProjectile>>,
    points: Query<'w, 's, (&'static TidePoint, &'static GridCoords)>,
    winds: Query<'w, 's, &'static GridCoords, With<SkyWindCell>>,
    arenas: Res<'w, SkyEncounterState>,
    damage: MessageWriter<'w, DamageEvent>,
    stop: ResMut<'w, HitStopState>,
    commands: Commands<'w, 's>,
}

impl Room<'_, '_> {
    fn strike(&mut self, target: Entity, amount: f32) {
        self.damage.write(DamageEvent {
            target,
            amount,
            source: DamageSource::Projectile,
        });
    }
    fn contacts(
        &self,
        a: Vec2,
        b: Vec2,
        pad: f32,
        skip: &[Entity],
    ) -> Vec<(f32, Entity, Vec2, bool, bool)> {
        let mut hits = Vec::new();
        for (id, t, body, state, duel, part) in &self.enemies {
            if !state.is_alive || skip.contains(&id) {
                continue;
            }
            let bounds = body.world_bounds(t.translation);
            if let Some(f) = contact(a, b, bounds, pad) {
                hits.push((
                    f,
                    id,
                    bounds.center(),
                    duel.is_some_and(|d| !d.vulnerable()),
                    part.is_some(),
                ));
            }
        }
        hits.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        hits
    }
    fn gate(&self, a: Vec2, b: Vec2) -> bool {
        let Some(id) = self.arenas.active_arena else {
            return false;
        };
        self.arenas
            .route
            .iter()
            .filter(|s| s.id == id)
            .any(|s| a.x.min(b.x) <= s.left + 12. || a.x.max(b.x) >= s.right - 12.)
    }
    fn socket(&self, a: Vec2, b: Vec2) -> Option<(f32, Vec2)> {
        self.points
            .iter()
            .filter(|(p, _)| **p == TidePoint::Socket)
            .filter_map(|(_, c)| {
                let p = point(*c);
                contact(a, b, Rect::from_center_size(p, Vec2::splat(36.)), 4.).map(|t| (t, p))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

fn animate(
    commands: &mut Commands,
    id: Entity,
    anim: &mut AttackAnimationState,
    style: AttackAnimationStyle,
    ticks: u16,
    contact: u16,
    dir: f32,
) {
    anim.trigger_with_style(ticks as f32 / 60., style);
    commands.entity(id).insert(Action {
        style,
        facing: dir,
        serial: anim.trigger_serial,
        windup: contact as f32 / 60.,
        connected: false,
        combo_remaining: 0.,
    });
}

/// An accepted throw can wait through recovery or the four ticks after a
/// light hit. Re-evaluate the actual hit each tick so a whiff never cancels.
fn next_throw(
    combat: &mut CombatInput,
    press: Option<(i8, bool)>,
    facing: f32,
    lock: u8,
    anim: &AttackAnimationState,
    action: Option<&Action>,
) -> Option<(f32, bool)> {
    let (direction, reserve, ticks) = match combat.queued {
        Some(BufferedAction::Attack(_) | BufferedAction::OnHit { .. }) => return None,
        Some(BufferedAction::Throw {
            direction,
            reserve,
            ticks,
        }) => (direction, reserve, ticks),
        None => {
            let (horizontal, reserve) = press?;
            (
                if horizontal == 0 {
                    facing as i8
                } else {
                    horizontal
                },
                reserve,
                THROW_BUFFER,
            )
        }
    };
    let light = action.filter(|a| {
        a.connected
            && a.serial == anim.trigger_serial
            && matches!(a.style, AttackAnimationStyle::GroundLightRow(1 | 2))
    });
    let elapsed = anim.duration - anim.remaining;
    let wait = light.map_or(anim.remaining, |a| {
        anim.remaining.min(a.windup + 4. / 60. - elapsed)
    });
    combat.queued = None;
    if lock == 0 && wait <= 1e-6 {
        combat.pressed = None;
        return Some((direction as f32, reserve));
    }
    let window = ticks as f32 / 60. + 1e-6;
    if ticks > 0 && lock <= ticks && wait <= window {
        combat.queued = Some(BufferedAction::Throw {
            direction,
            reserve,
            ticks: ticks - 1,
        });
    }
    None
}

pub fn step(
    mut room: Room,
    mut player: Hero,
    mut input: ResMut<GameInput>,
    mut level: ResMut<SkyLevelRuntime>,
    mut tide: ResMut<Tide>,
) {
    if !enabled(&level) {
        return;
    }
    let Ok((
        id,
        pose,
        mut state,
        mut v,
        mut facing,
        mut anim,
        action,
        shroud,
        mut ledge,
        mut motion,
        sakura,
    )) = player.single_mut()
    else {
        return;
    };
    let p = pose.translation.truncate();
    let feet = p - Vec2::Y * 30.;
    let dir = input.get_horizontal_input();
    let s = &mut *tide;
    let stage = level.stage;
    if s.struck && matches!(input.combat.queued, Some(BufferedAction::Throw { .. })) {
        input.combat.queued = None;
    }
    advance_clock(s, &mut level, shroud.is_released);
    if !level.voyage.knows(Skill::Rebound) {
        s.ember = None;
    }
    delayed_hits(&mut room, s, &mut level, p);
    if state.is_grounded && !s.chase() && s.wall.is_none() {
        s.landed = s.landed.saturating_add(1);
        if s.landed >= 3 {
            if s.deflected && s.dropped == 0 {
                s.seal(&mut level, Relic::Turbine);
                s.deflected = false;
            }
            s.spent_chase = false;
            s.spent_jump = false;
            s.wind = false;
            s.wall_time = 0;
            s.glide = 0;
        }
    } else {
        s.landed = 0;
    }
    if input.jump && dir == 0. && room.winds.iter().any(|c| point(*c).distance(feet) < 25.) {
        s.wind = true;
    }
    if let Some(a) = action.filter(|a| a.connected && s.last_hit != Some(a.serial)) {
        s.last_hit = Some(a.serial);
        s.lock = s.lock.saturating_sub(12);
        if s.braked > 0 && matches!(a.style, AttackAnimationStyle::HeavyRefRow(_)) {
            s.seal(&mut level, Relic::Ticket);
        }
    }

    let jump = input.jump_pressed_this_frame || input.jump_buffer_seconds > 0.;
    let mut press = input.tide.take();
    visit_points(
        &mut room,
        s,
        &mut level,
        p,
        dir,
        state.is_grounded,
        ledge.is_active(),
    );
    if let Some((_, _, side)) = s.wall {
        s.wall_time += 1;
        *facing = face(side);
        if let Some(a) = input.combat.pressed.as_mut() {
            a.horizontal = side as i8;
        }
        let cut = input
            .combat
            .pressed
            .is_some_and(|a| matches!(a.intent, Intent::Heavy | Intent::Light));
        if jump || cut || s.wall_time >= 72 || (dir * side > 0. && press.is_none()) {
            s.wall = None;
            s.wall_wait = 18;
            s.contact = 0;
            if jump || cut {
                s.kicked = 24;
                s.high = 18;
                if let Some(a) = input.combat.pressed.as_mut()
                    && a.intent == Intent::Heavy
                {
                    a.down = true;
                }
                s.boost = Some((side, 12));

                v.y = if jump { 460. } else { 130. };
                motion.cutting_jump = jump;
                input.jump_pressed_this_frame = false;
                input.jump_buffer_seconds = 0.;
                cue(
                    &mut room.commands,
                    8,
                    p,
                    if side < 0. { std::f32::consts::PI } else { 0. },
                );
            }
        } else {
            ledge.regrab_cooldown_secs = 0.15;
        }
    }
    if s.kicked > 0
        && level.voyage.worn.contains(&Relic::Eclipse)
        && dir == 0.
        && let Some(a) = input.combat.pressed.as_mut()
        && a.intent == Intent::Light
        && let Some(dx) = room
            .enemies
            .iter()
            .filter(|(_, t, _, e, _, _)| e.is_alive && t.translation.truncate().distance(p) < 150.)
            .map(|(_, t, _, _, _, _)| t.translation.x - p.x)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    {
        a.horizontal = dx.signum() as i8;
    }
    if jump && state.is_grounded {
        if stage.number() < 3 {
            s.high = 18;
        }
        if motion.can_drop && input.crouch {
            s.dropped = 30;
        }
    }
    if let Some((at, n)) = s.ember {
        if jump
            && !s.spent_jump
            && (at.x - feet.x).abs() <= 64.
            && (at.y - feet.y).abs() <= 56.
            && !ledge.is_active()
        {
            s.ember = None;
            s.spent_jump = true;
            s.wall = None;
            s.boost = Some((if dir == 0. { facing.sign() } else { dir }, 18));
            if s.kicked > 0 {
                s.seal(&mut level, Relic::Eclipse);
            }
            if level.voyage.worn.contains(&Relic::Feather) {
                s.glide = 24;
            }
            state.is_grounded = false;
            v.y = 460.;
            motion.cutting_jump = true;
            motion.grace = 0.;
            input.jump_buffer_seconds = 0.;
            input.jump_pressed_this_frame = false;
            if action.is_some_and(|a| a.connected) {
                anim.remaining = 0.;
            }
            cue(&mut room.commands, 7, at, 0.);
        } else {
            s.ember = (n > 1).then_some((at, n.saturating_sub(1)));
        }
    }
    if s.wind && s.spent_chase && s.spent_jump {
        s.seal(&mut level, Relic::Feather);
    }
    if !input.jump {
        s.glide = 0
    }
    if s.glide > 0 && v.y < 0. {
        v.y = v.y.max(-64.);
        s.glide -= 1;
    }
    if ledge.is_active() || s.glide > 0 {
        press = None;
        if matches!(input.combat.queued, Some(BufferedAction::Throw { .. })) {
            input.combat.queued = None;
        }
    } else if s.shot.is_none()
        && let Some((direction, down)) = next_throw(
            &mut input.combat,
            press.take(),
            facing.sign(),
            s.lock,
            &anim,
            action,
        )
    {
        let tool = if down {
            level.voyage.spare.unwrap_or(level.voyage.main)
        } else {
            level.voyage.main
        };
        let side = s.wall.map_or(direction, |w| w.2);
        let mut delay = [6, 9, 8, 11][tool as usize];
        if level.voyage.boon == Some(Blessing::High) && s.high > 0 {
            delay -= 3;
            s.high = 0;
        }
        s.shot = Some(Shot {
            tool,
            windup: delay,
            dir: side,
            at: p,
            ..default()
        });
        animate(
            &mut room.commands,
            id,
            &mut anim,
            if sakura {
                AttackAnimationStyle::NinjutsuRefRow(1)
            } else {
                AttackAnimationStyle::WeaponProjRefRow(1)
            },
            delay + 5,
            delay,
            side,
        );
    }
    let Some(mut b) = s.shot.take() else { return };
    b.age += 1;
    if let Some((d, down)) = press
        && b.buffer.is_none()
    {
        b.buffer = Some((THROW_BUFFER, d, down));
    } else if let Some((n, d, down)) = b.buffer {
        b.buffer = (n > 1).then_some((n.saturating_sub(1), d, down));
    }
    let mut end = false;
    match b.phase {
        Phase::Draw => {
            if b.age >= b.windup {
                b.phase = Phase::Out;
                b.age = 0;
                b.origin = p;
                b.at = p;
                cue(&mut room.commands, b.tool as usize, p, 0.);
            }
        }
        Phase::Out => {
            if !outbound(&mut b, &mut room, level.bounds.max.x) {
                s.lock = 18;
                return;
            }
        }
        Phase::Eye => {
            let duration = if level.voyage.worn.contains(&Relic::Lens) {
                132
            } else {
                96
            };
            if b.age >= duration || room.gate(p, b.at) {
                end = true;
            } else if let Some((_, horizontal, down)) = b.buffer.take() {
                let dx = b.at.x - p.x;
                let follow = !down
                    && horizontal != 0
                    && (dx.abs() < 24. || dx * horizontal as f32 > 0.)
                    && s.can_chase(p, b.at, &level, &room.arenas);
                b.age = 0;
                b.origin = b.at;
                b.end = p;
                if follow {
                    s.wall = None;
                    s.wall_wait = 18;
                    s.spent_chase = true;
                    b.phase = Phase::Chase;
                    s.boost = None;
                    ledge.reset();
                    room.commands.entity(id).remove::<AttackMomentum>();
                    animate(
                        &mut room.commands,
                        id,
                        &mut anim,
                        AttackAnimationStyle::MobilityRefRow(4),
                        18,
                        10,
                        dx.signum(),
                    );
                    cue(&mut room.commands, 6, p, (b.at - p).to_angle());
                } else {
                    b.phase = Phase::Recall;
                    b.blocks = u8::from(b.tool == Tool::Wheel)
                        + u8::from(s.dropped > 0 && level.voyage.worn.contains(&Relic::Turbine));
                    if level.voyage.boon == Some(Blessing::Low) {
                        b.blocks = (b.blocks + 1).min(2);
                    }
                    cue(&mut room.commands, 5, b.at, 0.);
                }
            }
        }
        Phase::Chase => {
            end = pursuit(
                &b,
                &mut room,
                s,
                level.voyage.worn.contains(&Relic::Ticket),
                (p, dir),
                &mut v,
                &mut anim,
            );
        }
        Phase::Recall => {
            if b.age >= 6
                && let Some(mut follow) = input.combat.pressed
                && ((sakura && follow.intent == Intent::Light)
                    || (!sakura && follow.intent == Intent::Heavy))
            {
                follow.horizontal = 0;
                follow.down = false;
                b.finish = Some(follow);
                input.combat.pressed = None;
            }
            if !return_sweep(&mut b, &mut room, s) {
                s.lock = 30;
                return;
            }
            if b.age >= 11 {
                if b.hit.len() >= 2 || (!b.hit.is_empty() && room.socket(b.origin, b.end).is_some())
                {
                    s.seal(&mut level, Relic::Lens);
                }
                if shroud.is_released
                    && stage == Stage::InvertedHarbor
                    && level.voyage.knows(Skill::Echo)
                    && !s.used_echo
                {
                    s.used_echo = true;
                    let wait = if level.voyage.worn.contains(&Relic::Glass) {
                        24
                    } else {
                        42
                    };
                    s.echo = Some((b.end, b.origin, wait, (b.damage(true) * 0.5).floor()));
                }
                if let Some(follow) = b.finish {
                    input.combat.pressed = Some(follow);
                    anim.remaining = 0.;
                    input.combat.queued = None;
                }
                if sakura && (b.finish.is_some() || input.action1) {
                    s.trail = Some((b.origin, b.end, 18));
                }
                if b.finish.is_none() && !anim.is_active() {
                    animate(
                        &mut room.commands,
                        id,
                        &mut anim,
                        AttackAnimationStyle::GroundLightRow(1),
                        if level.voyage.worn.contains(&Relic::Lens) {
                            14
                        } else {
                            10
                        },
                        3,
                        facing.sign(),
                    );
                }
                end = true;
            }
        }
    }
    if end {
        s.lock = 30;
    } else {
        s.shot = Some(b);
    }
}

fn advance_clock(s: &mut Tide, level: &mut SkyLevelRuntime, released: bool) {
    s.clock = s.clock.wrapping_add(1);
    if let Some((skill, ticks)) = s.lesson {
        s.lesson = (ticks > 1).then(|| (skill, ticks - 1));
    }
    if let Some((_, ticks)) = &mut s.notice {
        *ticks = ticks.saturating_sub(1);
        if *ticks == 0 {
            s.notice = None;
        }
    }
    let stage = level.stage;
    let index = stage.number() - 1;
    if level.mirror_run && level.checkpoint_id >= 1 && s.finish.is_none() {
        s.finish = Some(level.elapsed_ticks);
        level.voyage.best_ticks = Some(
            level
                .voyage
                .best_ticks
                .unwrap_or(u32::MAX)
                .min(level.elapsed_ticks),
        );
        s.say("Mirror run complete   /   Pause to return");
    }
    if level.boss_practice.is_none() {
        level.voyage.lamps[index] = Some(
            level
                .checkpoint_id
                .max(level.voyage.lamps[index].unwrap_or(0)),
        );
    }
    let hurt = std::mem::take(&mut s.struck);
    if hurt {
        s.wall = None;
        s.wall_wait = 18;
        s.deflected = false;
        s.braked = 0;
        if s.shot.as_ref().is_some_and(|b| b.phase != Phase::Eye) {
            s.shot = None;
            s.lock = 18;
        }
    }
    if !released {
        s.used_echo = false;
    }
    s.lock = s.lock.saturating_sub(1);
    s.kicked = s.kicked.saturating_sub(1);
    s.braked = s.braked.saturating_sub(1);
    s.dropped = s.dropped.saturating_sub(1);
    s.high = s.high.saturating_sub(1);
    s.wall_wait = s.wall_wait.saturating_sub(1);
}

fn delayed_hits(room: &mut Room, s: &mut Tide, level: &mut SkyLevelRuntime, p: Vec2) {
    if let Some((a, b, frames)) = s.trail {
        if frames > 0 {
            for (_, t, c, mut e, _, part) in &mut room.enemies {
                if part.is_none()
                    && e.is_alive
                    && contact(a, b, c.world_bounds(t.translation), 9.).is_some()
                {
                    e.apply_hit_stun(0.20);
                    s.trail = None;
                    break;
                }
            }
        }
        if s.trail.is_some() {
            s.trail = (frames > 1).then_some((a, b, frames.saturating_sub(1)));
        }
    }
    if let Some((a, b, left, damage)) = s.echo {
        if left > 1 {
            s.echo = Some((a, b, left - 1, damage))
        } else {
            s.echo = None;
            if !room.gate(a, b) {
                cue(&mut room.commands, 5, b, 0.);
                for (_, target, at, block, _) in room.contacts(a, b, 9., &[]) {
                    if block {
                        break;
                    }
                    room.strike(target, damage);
                    cue(&mut room.commands, 11, at, 0.);
                    if contact(a, b, Rect::from_center_size(p, Vec2::splat(50.)), 0.).is_none() {
                        s.seal(level, Relic::Glass);
                    }
                }
            }
        }
    }
}

fn visit_points(
    room: &mut Room,
    s: &mut Tide,
    level: &mut SkyLevelRuntime,
    p: Vec2,
    dir: f32,
    grounded: bool,
    climbing: bool,
) {
    let stage = level.stage;
    let index = stage.number() - 1;
    let mut rail = None;
    if level.boss_practice.is_none() && s.clock == 24 && level.voyage.next_skill(stage).is_none() {
        s.say(match stage {
            Stage::DuskCoast => "Throw at the gold ring. Move, then recall.",
            Stage::TidalStation => "Wheel pierces two foes   /   Hold Down for the reserve",
            Stage::RedCanyon => "Jump into a copper rail. Push inward to climb.",
            Stage::SkyCityOfWinds => "Cast Bell diagonally. Chase to spring higher.",
            Stage::MoonCity => "Cast Anchor from above. Drop behind the line.",
            Stage::InvertedHarbor => "Overedge   /   Your first recall echoes after 0.7s",
        });
    }
    if stage == Stage::DuskCoast
        && level.voyage.knows(Skill::Dart)
        && s.clock < 1200
        && p.x > 260.
        && p.x < 355.
        && s.notice.is_none()
    {
        s.say("Throw at the ring, jump and recall");
    }
    if level.voyage.learned.is_none()
        && stage == Stage::DuskCoast
        && room.arenas.completed_arenas.contains(&1)
        && !s.explained_chase
    {
        s.explained_chase = true;
        s.say("Chase learned   /   Throw again toward a mark to rush in");
    }
    if !s.explained_deflect
        && s.notice.is_none()
        && room
            .missiles
            .iter()
            .any(|(_, t)| t.translation.truncate().distance(p) < 520.)
    {
        s.explained_deflect = true;
        s.say("Face a bolt   /   Open with Light to send it back");
    }
    for (kind, c) in &room.points {
        let at = point(*c);
        let delta = p - at;
        match kind {
            TidePoint::Relic if level.boss_practice.is_none() && delta.length() < 54. => {
                let r = Relic::ALL[index];
                if level.voyage.found.insert(r) {
                    if level.voyage.worn.len() < level.voyage.slots() {
                        level.voyage.wear(r)
                    }
                    cue(&mut room.commands, 9, at, 0.);
                    s.say(r.name());
                }
            }
            TidePoint::High | TidePoint::Low if choice_open(level, &room.arenas) => {
                // A full jump can crest 48 px above a three-cell balcony mark.
                // The two pickup radii never overlap, even on that shortest fork.
                let (boon, radius) = if *kind == TidePoint::High {
                    (Blessing::High, 52.)
                } else {
                    (Blessing::Low, 44.)
                };
                if delta.length() < radius {
                    level.voyage.boon = Some(boon);
                    cue(&mut room.commands, 9, at, 0.);
                    s.say(blessing_hint(boon, stage));
                }
            }
            TidePoint::Rail(n)
                if level.voyage.furthest >= 3
                    && level.voyage.knows(Skill::Climb)
                    && !grounded
                    && s.wall_wait == 0
                    && s.wall_time < 72 =>
            {
                let side = n.signum() as f32;
                let x = at.x + side * 34.;
                let top = at.y - 16. + n.abs() as f32 * 32.;
                if (p.x - x).abs() < 14.
                    && p.y >= at.y - 12.
                    && p.y <= top + 16.
                    && (dir * side < 0. || s.wall.is_some())
                {
                    rail = Some((x, top, side));
                }
            }
            _ => (),
        }
    }
    if s.wall.is_some() && rail.is_none() {
        s.wall = None;
        s.wall_wait = 18;
    }
    if s.wall.is_none() {
        s.contact = if rail.is_some() {
            s.contact.saturating_add(1)
        } else {
            0
        };
        if s.contact >= 3 && !s.chase() && !climbing {
            s.wall = rail;
        }
    }
}

fn outbound(b: &mut Shot, room: &mut Room, x_limit: f32) -> bool {
    let to = b.fly();
    if room.gate(b.at, to) || to.x < 0. || to.x > x_limit || to.y < 0. {
        return false;
    }
    let socket = room.socket(b.at, to);
    let limit = socket.map_or(1., |v| v.0);
    let mut stop = false;
    for (f, target, at, block, _) in room.contacts(b.at, to, 7., &b.hit) {
        if f > limit {
            break;
        }
        if block {
            room.commands.spawn(AudioTrigger::new(SoundType::Guard));

            return false;
        }
        room.strike(target, b.damage(false));
        b.hit.push(target);
        b.last = Some(at);
        if b.tool != Tool::Wheel || b.hit.len() >= 2 {
            stop = true;
            break;
        }
    }
    b.at = to;
    if !stop && let Some((_, at)) = socket {
        b.last = Some(at);
        stop = true;
    }
    if stop || b.age >= 16 {
        if let Some(at) = b.last {
            b.eye(at);
            cue(&mut room.commands, 10, at, 0.);
        } else {
            return false;
        }
    }
    true
}

fn pursuit(
    b: &Shot,
    room: &mut Room,
    s: &mut Tide,
    can_brake: bool,
    position: (Vec2, f32),
    v: &mut Velocity,
    anim: &mut AttackAnimationState,
) -> bool {
    let (p, dir) = position;
    if room.gate(p, b.at) {
        return true;
    }
    let diff = b.at - p;
    if dir * diff.x < 0. && can_brake {
        s.braked = 60;

        anim.remaining = 0.;
        return true;
    }
    if b.age > 3 {
        let target =
            p + diff.normalize_or_zero() * (diff.length() - CHASE_SPACING).clamp(0., CHASE_STEP);
        s.recoil = Some(target);
        *v = default();
        if diff.length() <= CHASE_SPACING + CHASE_STEP || b.age >= 18 {
            let mut hit = false;
            for (enemy, t, _, mut e, duel, part) in &mut room.enemies {
                if e.is_alive
                    && t.translation.truncate().distance(target) <= CHASE_RADIUS
                    && duel.is_none_or(Duel::vulnerable)
                {
                    // Resolve the stagger before this step's contact pass, as
                    // for a melee hit. Never cancel an active strike or a boss.
                    if part.is_none() && e.phase() == EnemyPhase::Patrol {
                        e.apply_hit_stun(0.13);
                    }
                    room.damage.write(DamageEvent {
                        target: enemy,
                        amount: 6.,
                        source: DamageSource::Knife,
                    });
                    hit = true;
                }
            }
            if hit {
                room.stop.trigger(3. / 60., 0.1);
                room.commands.spawn(AudioTrigger::new(SoundType::Smash));
            }
            if b.tool == Tool::Bell {
                v.y = 288.;
            }
            anim.remaining = if hit { 4. / 60. } else { 14. / 60. };
            cue(&mut room.commands, 5, target, 0.);
            return true;
        }
    }
    false
}

fn return_sweep(b: &mut Shot, room: &mut Room, s: &mut Tide) -> bool {
    if room.gate(b.origin, b.end) {
        return false;
    }
    if b.age > 3 {
        let to = b.origin.lerp(b.end, (b.age - 3) as f32 / 8.);
        for (_, enemy, at, block, boss) in room.contacts(b.at, to, 9., &b.hit) {
            if block {
                room.commands.spawn(AudioTrigger::new(SoundType::Guard));

                return false;
            }
            if b.hit.is_empty() {
                room.stop.trigger(2. / 60., 0.15);
            }
            if !boss && let Ok((_, _, _, mut victim, _, _)) = room.enemies.get_mut(enemy) {
                victim.apply_hit_stun(0.13);
            }
            room.strike(enemy, b.damage(true));
            b.hit.push(enemy);
            cue(&mut room.commands, 11, at, 0.);
        }
        if b.blocks > 0 {
            for (entity, t) in &room.missiles {
                if contact(
                    b.at,
                    to,
                    Rect::from_center_size(t.translation.truncate(), Vec2::splat(16.)),
                    9.,
                )
                .is_some()
                {
                    room.commands.entity(entity).despawn();
                    b.blocks -= 1;
                    if s.dropped > 0 {
                        s.deflected = true;
                    }
                    if b.blocks == 0 {
                        break;
                    }
                }
            }
        }
        b.at = to;
    }

    true
}

type MovingBody<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Velocity,
        &'static mut PlayerState,
        &'static mut SkyMotion,
        &'static mut LedgeTraversal,
    ),
    With<Player>,
>;
/// Own the final displacement before the existing gate and swept-floor solver.
pub fn move_body(
    mut player: MovingBody,
    mut tide: ResMut<Tide>,
    input: Res<GameInput>,
    level: Res<SkyLevelRuntime>,
) {
    if !enabled(&level) {
        return;
    }
    let Ok((mut t, mut v, mut player, mut floor, mut ledge)) = player.single_mut() else {
        return;
    };
    if let Some(to) = tide.recoil.take() {
        t.translation = to.extend(t.translation.z);
        player.is_grounded = false;
        ledge.regrab_cooldown_secs = 0.15;
        return;
    }
    let d = input.get_horizontal_input();
    if let Some((x, top, side)) = tide.wall {
        t.translation.x = x;
        let dy = if input.crouch {
            -3.5
        } else if d * side < 0. {
            2.5
        } else {
            0.
        };
        t.translation.y = (t.translation.y + dy).min(top);
        if t.translation.y >= top && dy > 0. {
            tide.wall = None;
            tide.wall_wait = 18;
            v.y = 300.;
        } else {
            *v = default();
        }
        player.is_grounded = false;
        floor.grace = 0.;
    }
    if let Some((side, n)) = tide.boost {
        if d * side < 0. && tide.kicked < 21 {
            tide.boost = None;
            return;
        }
        v.x = 375. * side;
        tide.boost = (n > 1).then_some((side, n.saturating_sub(1)));
    }
}

//! The final gate owns one attack timeline, even in encounters with two targets.
//! Durations are fixed 60 Hz ticks. Rendering reads the very same locked shapes
//! that deal damage; it never re-targets from the player's render-frame pose.

use super::collision::CollisionBox;
use crate::components::*;
use crate::events::{DamageEvent, DamageSource};
use bevy::prelude::*;

mod artwork;
pub mod practice;
pub use artwork::costume;
pub mod coast;
mod visuals;
pub use visuals::{attach_signals, draw_battle, update_signals};

const TELL: u16 = 36;
const ECHO_DELAY: u16 = 42;
const RECOVERY: u16 = 100;

/// Placement has already produced a live or defeated enemy in this attempt.
#[derive(Component)]
pub struct Deployed;

#[derive(Component, PartialEq, Eq, Clone, Copy)]
pub enum BossPart {
    Core,
    Ward,
}

/// Boss actors own their timeline. Only ordinary enemies patrol and deal contact damage.
pub type OrdinaryEnemy = (With<Enemy>, Without<BossPart>);

#[derive(Clone, Copy, Debug)]
pub struct Arena {
    pub left: f32,
    pub right: f32,
    pub floor: f32,
}

impl Arena {
    fn middle(self) -> f32 {
        (self.left + self.right) * 0.5
    }

    fn lane(self, upper: bool, height: f32) -> Rect {
        let y = self.floor + if upper { 96. } else { 0. };
        Rect::new(self.left, y, self.right, y + height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Attack {
    Rush { from: f32, to: f32 },
    Dive { from: f32, to: f32 },
    Breaker { from: f32 },
    HighTide,
    Tide,
    Swarm,
    Ring(u8),
    Quake,
    Toll,
    Sweep,
    Pursuit,
    Shadow,
    Echo,
    Undertow,
}

#[derive(Debug, Clone, Copy)]
struct Strike {
    attack: Attack,
    area: Rect,
    warning: u16,
    active: u16,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Strike(Strike),
    Recover,
}

#[derive(Component, Debug)]
pub struct Duel {
    stage: Stage,
    arena: Arena,
    phase: Phase,
    tick: u16,
    round: u32,
    linked: bool,
    enraged: bool,
    facing_left: bool,
    coast_origin: f32,
    // A single hit per strike, independently of player invulnerability duration.
    hit: bool,
}

impl Duel {
    pub fn new(stage: Stage, arena: Arena, origin: Vec2, player: Vec2) -> Self {
        Self::at_start(stage, arena, origin, player, PracticeStart::Full)
    }

    pub fn at_start(
        stage: Stage,
        arena: Arena,
        origin: Vec2,
        player: Vec2,
        start: PracticeStart,
    ) -> Self {
        let second = start == PracticeStart::PhaseTwo;
        let mut duel = Self {
            stage,
            arena,
            phase: Phase::Recover,
            tick: 0,
            round: 0,
            linked: !second && stage.spec().support.is_some(),
            enraged: false,
            facing_left: true,
            coast_origin: origin.x,
            hit: false,
        };
        duel.begin_round(origin, player, second);
        duel
    }

    fn start(&mut self, attack: Attack, area: Rect, warning: u16, active: u16) {
        self.phase = Phase::Strike(Strike {
            attack,
            area,
            warning,
            active,
        });
        self.tick = 0;
        self.hit = false;
    }

    fn begin_round(&mut self, origin: Vec2, player: Vec2, enraged: bool) {
        let arena = self.arena;
        self.enraged = enraged;
        self.facing_left = player.x < origin.x;
        match self.stage {
            Stage::DuskCoast => self.coast_round(origin.x, player.x, enraged),
            Stage::TidalStation => self.start(Attack::Tide, arena.lane(true, 72.), 60, 14),
            Stage::RedCanyon => self.ring(0, arena.middle() + if enraged { 176. } else { -176. }),
            Stage::SkyCityOfWinds => {
                // Even from the middle there is time to reach an open shaft and rise.
                self.start(Attack::Quake, arena.lane(false, 144.), 150, 12);
            }
            Stage::MoonCity if enraged => {
                self.start(Attack::Pursuit, arena.lane(true, 76.), 42, 12)
            }
            Stage::MoonCity => self.start(Attack::Sweep, arena.lane(false, 32.), TELL, 12),
            Stage::InvertedHarbor => {
                let y = if player.y > arena.floor + 82. {
                    96.
                } else {
                    0.
                };
                let area = Rect::from_center_size(
                    Vec2::new(player.x, arena.floor + y + 32.),
                    Vec2::new(if enraged { 254. } else { 192. }, 64.),
                );
                self.start(Attack::Shadow, area, TELL, 8);
            }
        }
    }

    fn ring(&mut self, index: u8, x: f32) {
        let y = self.arena.floor;
        self.start(
            Attack::Ring(index),
            Rect::new(x - 64., y, x + 64., y + 300.),
            TELL,
            10,
        );
    }

    fn recover(&mut self) {
        self.phase = Phase::Recover;
        self.tick = 0;
        self.round = self.round.wrapping_add(1);
    }

    fn after_strike(&mut self, strike: Strike, player: Vec2) {
        let arena = self.arena;
        match strike.attack {
            Attack::Dive { to, .. } => self.breakers(to),
            Attack::Rush { to, .. } if self.enraged => self.breakers(to),
            Attack::HighTide if self.enraged => self.dive(self.coast_origin, player.x),
            Attack::Tide if self.linked || self.enraged => {
                self.start(Attack::Swarm, arena.lane(false, 42.), 54, 14)
            }
            Attack::Ring(0) => {
                self.ring(1, arena.middle() + if self.enraged { -176. } else { 176. })
            }
            Attack::Ring(1) => self.ring(2, player.x),
            Attack::Ring(2) if self.enraged => self.ring(3, player.x),
            Attack::Quake if self.enraged => {
                let y = arena.floor;
                self.start(
                    Attack::Toll,
                    Rect::new(arena.left, y + 105., arena.right, y + 410.),
                    72,
                    12,
                );
            }
            Attack::Pursuit if self.enraged => {
                self.start(Attack::Sweep, arena.lane(false, 32.), 45, 12)
            }
            Attack::Sweep if !self.enraged && self.round.is_multiple_of(2) => {
                self.start(Attack::Pursuit, arena.lane(true, 76.), TELL, 12);
            }
            Attack::Shadow if !self.linked => {
                self.start(
                    Attack::Echo,
                    strike.area,
                    ECHO_DELAY - strike.active,
                    strike.active,
                );
            }
            Attack::Echo if self.enraged => {
                self.start(Attack::Undertow, arena.lane(false, 44.), 45, 10)
            }
            _ => self.recover(),
        }
    }

    /// The ward never attacks independently. Destroying it cancels the current
    /// cast and opens an immediate punish window, including in solo play.
    fn advance(&mut self, origin: Vec2, player: Vec2, ward_alive: bool, enraged: bool) {
        if self.linked && !ward_alive {
            self.linked = false;
            self.recover();
            return;
        }
        self.tick += 1;
        match self.phase {
            Phase::Strike(strike) if self.tick >= strike.warning + strike.active => {
                self.after_strike(strike, player);
            }
            Phase::Recover if self.tick >= self.recovery_time() => {
                self.begin_round(origin, player, enraged)
            }
            _ => {}
        }
    }

    pub fn second_phase(&self) -> bool {
        self.enraged
    }

    pub fn vulnerable(&self) -> bool {
        !self.linked && matches!(self.phase, Phase::Recover)
    }

    fn active_area(&self) -> Option<Rect> {
        let Phase::Strike(strike) = self.phase else {
            return None;
        };
        if self.tick < strike.warning {
            return None;
        }
        if let Attack::Rush { from, to } = strike.attack {
            // Keep the end of a corner rush on the playable bridge.
            let x = (self.rush_x(strike) + (to - from).signum() * 40.)
                .clamp(self.arena.left + 56., self.arena.right - 56.);
            return Some(Rect::new(
                x - 64.,
                strike.area.min.y,
                x + 64.,
                strike.area.max.y,
            ));
        }
        if let Attack::Breaker { from } = strike.attack {
            return Some(self.wave(strike, from, 1.));
        }
        Some(strike.area)
    }

    fn rush_x(&self, strike: Strike) -> f32 {
        let Attack::Rush { from, to } = strike.attack else {
            unreachable!()
        };
        let progress = self.tick.saturating_sub(strike.warning) as f32 / (strike.active - 1) as f32;
        from + (to - from) * progress
    }

    fn pose(&self, anchor: Vec2) -> Vec2 {
        match (self.stage, self.phase) {
            (Stage::DuskCoast, Phase::Strike(s)) => self.coast_pose(s),
            (Stage::RedCanyon, Phase::Recover) => {
                let t = (self.tick as f32 / 14.).min(1.);
                Vec2::new(anchor.x, anchor.y + (self.arena.floor + 36. - anchor.y) * t)
            }
            (Stage::RedCanyon, Phase::Strike(s))
                if s.attack == Attack::Ring(0) && self.round > 0 =>
            {
                let t = (self.tick as f32 / 18.).min(1.);
                Vec2::new(
                    anchor.x,
                    (self.arena.floor + 36.).lerp(anchor.y, t * (2. - t)),
                )
            }
            (Stage::InvertedHarbor, Phase::Recover) => {
                let t = (self.tick as f32 / 16.).min(1.);
                Vec2::new(anchor.x, anchor.y.lerp(self.arena.floor + 55., t))
            }
            (Stage::InvertedHarbor, Phase::Strike(s))
                if s.attack == Attack::Shadow && self.round > 0 =>
            {
                let t = (self.tick as f32 / 16.).min(1.);
                Vec2::new(anchor.x, (self.arena.floor + 55.).lerp(anchor.y, t))
            }
            _ => anchor,
        }
    }

    /// Keep both exits and the ground visible, even from the wind balconies.
    pub fn camera_focus(&self, player_y: f32) -> Vec2 {
        Vec2::new(
            self.arena.middle(),
            (self.arena.floor + 120.).max(player_y - 116.),
        )
    }

    pub fn wind_sealed(&self, x: f32) -> bool {
        self.linked
            && self.stage == Stage::SkyCityOfWinds
            && (self.arena.left..=self.arena.right).contains(&x)
            && (x > self.arena.middle()) == self.round.is_multiple_of(2)
    }

    pub fn hint(&self) -> &'static str {
        match self.phase {
            Phase::Recover if self.linked => "Break the linked target",
            Phase::Recover => "Guard down   /   Strike now",
            Phase::Strike(s) => match s.attack {
                Attack::Rush { .. } if s.warning > TELL => "Delayed rush   /   Wait for the flash",
                Attack::Rush { .. } => "Jump over the rush",
                Attack::Dive { .. } => "Reef fall   /   Run clear of the landing",
                Attack::Breaker { .. } => "Twin breakers   /   Jump the waves",
                Attack::HighTide => "High tide   /   Crouch beneath the crest",
                Attack::Tide if self.linked => "Drop through the catwalk and break the hive",
                Attack::Tide => "Drop below the tide",
                Attack::Swarm => "Swarm below   /   Jump up",
                Attack::Quake if self.linked => "Ride the open draft and break the seal",
                Attack::Quake => "Rise above the wave",
                Attack::Toll => "Bell toll   /   Leave the draft and drop",
                Attack::Undertow => "Undertow   /   Jump the current",
                Attack::Ring(2) if self.enraged => "Two sun marks   /   Keep moving",
                Attack::Ring(_) => "Leave the marked column",
                Attack::Sweep => "Jump the sweep",
                Attack::Pursuit => "High pursuit   /   Drop now",
                Attack::Shadow if self.linked => "Follow the thread and break the tether",
                Attack::Shadow => "Change levels   /   A shadow will follow",
                Attack::Echo => "Echo   /   Stay clear of the last mark",
            },
        }
    }
}

type BossQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Duel,
        &'static mut Transform,
        &'static EnemyState,
        &'static SkyEncounterEnemy,
    ),
    Without<Player>,
>;

pub fn tick_duel(
    mut commands: Commands,
    mut bosses: BossQuery,
    wards: Query<(&BossPart, &EnemyState)>,
    players: Query<(Entity, &Transform, &CollisionBox), With<Player>>,
    mut damage: MessageWriter<DamageEvent>,
    mut impulses: MessageWriter<crate::CameraImpulseEvent>,
) {
    let Ok((mut duel, mut transform, enemy, member)) = bosses.single_mut() else {
        return;
    };
    let Ok((player, pose, body)) = players.single() else {
        return;
    };
    if !enemy.is_alive {
        return;
    }
    let ward_alive = wards
        .iter()
        .any(|(part, state)| *part == BossPart::Ward && state.is_alive);
    duel.advance(
        transform.translation.truncate(),
        pose.translation.truncate(),
        ward_alive,
        enemy.health * 2 <= enemy.max_health,
    );
    let anchor = Vec2::new(enemy.spawn_origin_x, member.anchor_y);
    if duel.stage != Stage::DuskCoast || matches!(duel.phase, Phase::Strike(_)) {
        transform.translation = duel.pose(anchor).extend(transform.translation.z);
    }
    if let Phase::Strike(s) = duel.phase
        && (duel.tick == 1 || duel.tick == s.warning)
    {
        if duel.tick == s.warning {
            let heavy = matches!(s.attack, Attack::Dive { .. } | Attack::Quake | Attack::Echo);
            impulses.write(crate::CameraImpulseEvent {
                intensity: if heavy { 8. } else { 3.5 },
                duration: if heavy { 0.18 } else { 0.08 },
            });
        }
        commands.spawn(AudioTrigger::new(if duel.tick == 1 {
            SoundType::Footstep
        } else {
            SoundType::Land
        }));
    }
    if !duel.hit
        && [duel.active_area(), duel.return_wave()]
            .into_iter()
            .flatten()
            .any(|area| {
                !area
                    .intersect(body.world_bounds(pose.translation))
                    .is_empty()
            })
    {
        damage.write(DamageEvent {
            target: player,
            amount: if duel.enraged { 23. } else { 18. },
            source: DamageSource::EnemyContact,
        });
        duel.hit = true;
    }
}

/// Rewind enemy deployments by spawn origin, never by patrol position.
/// Checkpoints are outside arenas, so each arena lies entirely on one side.
pub fn reset_duel(
    mut commands: Commands,
    level: Res<SkyLevelRuntime>,
    mut encounters: ResMut<SkyEncounterState>,
    actors: Query<(Entity, &EnemyState), With<SkyEncounterEnemy>>,
    placements: Query<
        (Entity, &SkyEnemySpawn, &bevy_ecs_ldtk::prelude::GridCoords),
        With<Deployed>,
    >,
) {
    let restart = level.checkpoint_position.x;
    encounters.active_arena = None;
    encounters.remaining = default();
    for (entity, state) in &actors {
        if state.spawn_origin_x >= restart {
            commands.entity(entity).despawn();
        }
    }
    for (entity, spawn, cell) in &placements {
        if super::sky_level::grid_translation(*cell, 0.).x >= restart {
            if level.boss_practice.is_some() && spawn.arena == BOSS_ARENA {
                encounters.completed_arenas.remove(&spawn.arena);
            } else if encounters.completed_arenas.contains(&spawn.arena) {
                continue;
            }
            commands.entity(entity).remove::<Deployed>();
        }
    }
}

#[cfg(test)]
mod tests;

//! The final gate owns one attack timeline, even in encounters with two targets.
//! Durations are fixed 60 Hz ticks. Rendering reads the very same locked shapes
//! that deal damage; it never re-targets from the player's render-frame pose.

use super::collision::CollisionBox;
use crate::components::*;
use crate::events::{DamageEvent, DamageSource};
use bevy::prelude::*;

mod visuals;
pub use visuals::{attach_signals, draw_battle, update_signals};

const TELL: u16 = 36;
const ECHO_DELAY: u16 = 42;
const RECOVERY: u16 = 100;

/// Keep LDtk boss placements for retries, including a previously destroyed ward.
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
    Tide,
    Swarm,
    Ring(u8),
    Quake,
    Sweep,
    Pursuit,
    Shadow,
    Echo,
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
    // A single hit per strike, independently of player invulnerability duration.
    hit: bool,
}

impl Duel {
    pub fn new(stage: Stage, arena: Arena, origin: Vec2, player: Vec2) -> Self {
        let mut duel = Self {
            stage,
            arena,
            phase: Phase::Recover,
            tick: 0,
            round: 0,
            linked: stage.spec().support.is_some(),
            hit: false,
        };
        duel.begin_round(origin, player, false);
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
        match self.stage {
            Stage::DuskCoast => {
                let from = origin.x;
                let to = (player.x + (player.x - from).signum() * 112.)
                    .clamp(arena.left + 56., arena.right - 56.);
                let area = Rect::new(
                    from.min(to) - 24.,
                    arena.floor,
                    from.max(to) + 24.,
                    arena.floor + 44.,
                );
                let warning = if enraged { TELL + 18 } else { TELL };
                self.start(Attack::Rush { from, to }, area, warning, 24);
            }
            Stage::TidalStation => self.start(Attack::Tide, arena.lane(true, 72.), 60, 14),
            Stage::RedCanyon => self.ring(0, arena.middle() - 176.),
            Stage::SkyCityOfWinds => {
                // Even from the middle there is time to reach an open shaft and rise.
                self.start(Attack::Quake, arena.lane(false, 144.), 150, 12);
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
                    Vec2::new(192., 64.),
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
            Attack::Tide if self.linked => {
                self.start(Attack::Swarm, arena.lane(false, 42.), 54, 14)
            }
            Attack::Ring(0) => self.ring(1, arena.middle() + 176.),
            Attack::Ring(1) => self.ring(2, player.x),
            Attack::Sweep if self.round.is_multiple_of(2) => {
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
            Phase::Recover if self.tick >= RECOVERY => self.begin_round(origin, player, enraged),
            _ => {}
        }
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
        if let Attack::Rush { .. } = strike.attack {
            let x = self.rush_x(strike);
            return Some(Rect::new(
                x - 24.,
                strike.area.min.y,
                x + 24.,
                strike.area.max.y,
            ));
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
            (Stage::DuskCoast, Phase::Strike(s)) => Vec2::new(self.rush_x(s), anchor.y),
            (Stage::RedCanyon, Phase::Recover) => {
                let t = (self.tick as f32 / 14.).min(1.);
                Vec2::new(anchor.x, anchor.y + (self.arena.floor + 36. - anchor.y) * t)
            }
            (Stage::RedCanyon, _) => anchor,
            (Stage::InvertedHarbor, Phase::Recover) => Vec2::new(anchor.x, self.arena.floor + 55.),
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
                Attack::Tide if self.linked => "Drop through the catwalk and break the hive",
                Attack::Tide => "Drop below the tide",
                Attack::Swarm => "Swarm below   /   Jump up",
                Attack::Ring(_) => "Leave the marked column",
                Attack::Quake if self.linked => "Ride the open draft and break the seal",
                Attack::Quake => "Rise above the wave",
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
    // A completed dash stays at its destination until the next attack.
    if duel.stage != Stage::DuskCoast || matches!(duel.phase, Phase::Strike(_)) {
        transform.translation = duel.pose(anchor).extend(transform.translation.z);
    }
    if let Phase::Strike(s) = duel.phase
        && (duel.tick == 1 || duel.tick == s.warning)
    {
        commands.spawn(AudioTrigger::new(if duel.tick == 1 {
            SoundType::Footstep
        } else {
            SoundType::Land
        }));
    }
    if !duel.hit
        && let Some(area) = duel.active_area()
        && !area
            .intersect(body.world_bounds(pose.translation))
            .is_empty()
    {
        damage.write(DamageEvent {
            target: player,
            amount: 18.,
            source: DamageSource::EnemyContact,
        });
        duel.hit = true;
    }
}

pub fn reset_duel(
    mut commands: Commands,
    mut encounters: ResMut<SkyEncounterState>,
    actors: Query<Entity, With<BossPart>>,
    placements: Query<Entity, With<Deployed>>,
) {
    encounters.active_arena = None;
    for entity in &actors {
        commands.entity(entity).despawn();
    }
    for entity in &placements {
        commands.entity(entity).remove::<Deployed>();
    }
}

#[cfg(test)]
mod tests;

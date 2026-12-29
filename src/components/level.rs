//! LDtk-authored campaign components and runtime state.

use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::*;

use super::{CampaignProgress, Stage};

pub const SKY_LEVEL_GRID: i32 = 32;
pub const SKY_LEVEL_WIDTH: f32 = 1_152.0 * SKY_LEVEL_GRID as f32;
pub const SKY_LEVEL_HEIGHT: f32 = 1_536.0;
pub const SKY_LEVEL_START: Vec3 = Vec3::new(144.0, 320.0, 1.0);
pub const SKY_LEVEL_KILL_Y: f32 = -160.0;

/// Only practice runs select an opening. Campaign saves always use the full duel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PracticeStart {
    #[default]
    Full,
    PhaseTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gift {
    Cloudstep,
    Backdraft,
    Upwelling,
    Frost,
    Overheat,
    Shelter,
}

/// Local to one ascent. Never written to a campaign slot.
#[derive(Debug, Clone, Default)]
pub struct Ascent {
    pub ticks: u32,
    pub leg_ticks: u32,
    pub retries: u32,
    pub height: i32,
    pub gifts: [Option<Gift>; 3],
    pub embers: u16,
    pub spent_jump: bool,
    pub spent_rescue: bool,
    pub freeze_ticks: u32,
    pub boost_ticks: u32,
}

/// Runtime facts shared by physics, camera, death and checkpoint systems.
#[derive(Resource, Debug, Clone)]
pub struct SkyLevelRuntime {
    pub stage: Stage,
    pub voyage: super::Voyage,
    pub visiting: Option<CampaignProgress>,
    /// Decided on entry. A later pickup or a shortcut cannot start a timed run.
    pub mirror_run: bool,
    /// Exists only for this world. Never serialized as campaign progress.
    pub boss_practice: Option<PracticeStart>,
    pub ascent: Option<Ascent>,
    pub active: bool,
    pub resume_checkpoint: Option<i32>,
    pub elapsed_ticks: u32,
    pub lantern_lit_at: Option<u32>,
    pub level_ready: bool,
    pub loading: LoadPhase,
    pub player_initialized: bool,
    pub bounds: Rect,
    pub start_position: Vec3,
    pub checkpoint_position: Vec3,
    pub checkpoint_id: i32,
    pub checkpoint_needs_reconciliation: bool,
}

impl Default for SkyLevelRuntime {
    fn default() -> Self {
        Self {
            stage: Stage::default(),
            voyage: default(),
            visiting: None,
            mirror_run: false,
            ascent: None,
            active: true,
            boss_practice: None,
            resume_checkpoint: None,
            elapsed_ticks: 0,
            lantern_lit_at: None,
            level_ready: false,
            loading: LoadPhase::Ready,
            player_initialized: false,
            bounds: Rect::new(0.0, 0.0, SKY_LEVEL_WIDTH, SKY_LEVEL_HEIGHT),
            start_position: SKY_LEVEL_START,
            checkpoint_position: SKY_LEVEL_START,
            checkpoint_id: 0,
            checkpoint_needs_reconciliation: false,
        }
    }
}

/// Gate IDs stay stable for saves. Their physical order determines the HUD ordinal.
#[derive(Debug)]
pub struct ArenaSpan {
    pub id: i32,
    pub left: f32,
    pub right: f32,
}

impl ArenaSpan {
    pub(crate) fn contains_x(&self, x: f32) -> bool {
        x > self.left + SkyCombatGate::WIDTH * 0.5 && x < self.right - SkyCombatGate::WIDTH * 0.5
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct ArenaTargets {
    pub left: usize,
    pub right: usize,
    pub nearby: usize,
    // Vertical counts overlap the horizontal breakdown.
    pub above: usize,
    pub below: usize,
}

impl ArenaTargets {
    pub fn total(self) -> usize {
        self.left + self.right + self.nearby
    }
}

#[derive(Resource, Debug, Default)]
pub struct SkyEncounterState {
    pub route: Vec<ArenaSpan>,
    pub remaining: ArenaTargets,
    pub active_arena: Option<i32>,
    pub completed_arenas: std::collections::BTreeSet<i32>,
}

impl SkyEncounterState {
    pub(crate) fn closed_arena(&self) -> Option<&ArenaSpan> {
        let id = self.active_arena?;
        self.route.iter().find(|span| span.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadPhase {
    Waiting,
    Ready,
    Failed,
}

impl SkyLevelRuntime {
    pub fn ready(&self) -> bool {
        !self.active
            || (self.level_ready && self.player_initialized && self.loading == LoadPhase::Ready)
    }
    pub fn can_save(&self) -> bool {
        self.ready() && self.boss_practice.is_none() && self.ascent.is_none()
    }

    pub fn progress(&self, encounters: &SkyEncounterState) -> CampaignProgress {
        if let Some(home) = &self.visiting {
            return home.clone();
        }
        CampaignProgress {
            stage: self.stage,
            checkpoint_id: self.checkpoint_id,
            completed_arenas: encounters.completed_arenas.clone(),
        }
    }
}

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyWallCell;

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyHazardCell;

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyWindCell;

/// One-way surface shared by the artwork and the landing test.
#[derive(Component, Debug)]
pub struct SkyMergedCollider {
    pub can_drop: bool,
}

/// Fixed-step state, local to a single player and reset on respawn.
#[derive(Component, Debug, Default)]
pub struct SkyMotion {
    pub previous_feet: Option<f32>,
    pub grace: f32,
    pub can_drop: bool,
    pub cutting_jump: bool,
}

#[derive(Default, Bundle, LdtkIntCell)]
pub struct SkyWallCellBundle {
    pub wall: SkyWallCell,
}

#[derive(Default, Bundle, LdtkIntCell)]
pub struct SkyHazardCellBundle {
    pub hazard: SkyHazardCell,
}

#[derive(Default, Bundle, LdtkIntCell)]
pub struct SkyWindCellBundle {
    pub wind: SkyWindCell,
}

#[derive(Component, Debug, Default)]
pub struct SkyPlayerStart;

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyPlayerStartBundle {
    pub marker: SkyPlayerStart,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

/// Explicit catch point beside a recovery platform.
/// `direction` points from the hanging position toward solid ground.
#[derive(Component, Debug, Clone, Copy)]
pub struct SkyClimbAnchor {
    pub direction: f32,
}

impl Default for SkyClimbAnchor {
    fn default() -> Self {
        Self { direction: 1.0 }
    }
}

impl SkyClimbAnchor {
    fn from_entity(entity: &EntityInstance) -> Self {
        let direction = entity.get_int_field("direction").copied().unwrap_or(1);
        Self {
            direction: if direction < 0 { -1.0 } else { 1.0 },
        }
    }
}

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyClimbAnchorBundle {
    #[with(SkyClimbAnchor::from_entity)]
    pub anchor: SkyClimbAnchor,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyCheckpoint {
    pub id: i32,
}

impl SkyCheckpoint {
    fn from_entity(entity: &EntityInstance) -> Self {
        Self {
            id: entity.get_int_field("id").copied().unwrap_or_default(),
        }
    }
}

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyCheckpointBundle {
    #[with(SkyCheckpoint::from_entity)]
    pub checkpoint: SkyCheckpoint,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkyEnemyKind {
    #[default]
    Slime,
    Familiar,
    HeroicSpirit,
}

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyEnemySpawn {
    pub kind: SkyEnemyKind,
    pub arena: i32,
    pub health_multiplier: f32,
    pub patrol_range: f32,
}

impl SkyEnemySpawn {
    pub(crate) fn from_entity(entity: &EntityInstance) -> Self {
        let kind = match entity
            .get_enum_field("kind")
            .map(String::as_str)
            .unwrap_or("Slime")
        {
            "Familiar" => SkyEnemyKind::Familiar,
            "HeroicSpirit" => SkyEnemyKind::HeroicSpirit,
            _ => SkyEnemyKind::Slime,
        };

        Self {
            kind,
            arena: entity.get_int_field("arena").copied().unwrap_or_default(),
            health_multiplier: entity
                .get_float_field("healthMultiplier")
                .copied()
                .unwrap_or(1.0)
                .max(0.25),
            patrol_range: entity
                .get_float_field("patrolRange")
                .copied()
                .unwrap_or(96.0)
                .max(0.0),
        }
    }
}

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyEnemySpawnBundle {
    #[with(SkyEnemySpawn::from_entity)]
    pub spawn: SkyEnemySpawn,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

#[derive(Component, Debug, Default, Clone, Copy)]
pub struct SkyEncounterEnemy {
    pub stage: Stage,
    pub arena: i32,
    pub anchor_y: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct SkyCombatGate {
    pub arena: i32,
    pub height: f32,
}

impl Default for SkyCombatGate {
    fn default() -> Self {
        Self {
            arena: 0,
            height: SKY_LEVEL_GRID as f32,
        }
    }
}

impl SkyCombatGate {
    pub(crate) const WIDTH: f32 = 24.;

    pub(crate) fn from_entity(entity: &EntityInstance) -> Self {
        Self {
            arena: entity.get_int_field("arena").copied().unwrap_or_default(),
            height: (entity.height as f32).max(SKY_LEVEL_GRID as f32),
        }
    }
}

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyCombatGateBundle {
    #[with(SkyCombatGate::from_entity)]
    pub gate: SkyCombatGate,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

#[derive(Component, Debug, Default)]
pub struct SkyGateVisual;

#[derive(Component, Debug, Default)]
pub struct SkyGoal;

#[derive(Default, Bundle, LdtkEntity)]
pub struct SkyGoalBundle {
    pub goal: SkyGoal,
    #[grid_coords]
    pub grid_coords: GridCoords,
}

#[derive(Component, Debug, Default)]
pub struct SkyLevelWorld;

/// Top-level entities owned by the sky-level session and removed together.
#[derive(Component, Debug, Default)]
pub struct SkyLevelOwned;

#[derive(Component, Debug, Default)]
pub struct SkyVictoryUi;

#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TidePoint {
    #[default]
    Socket,
    Rail(i32),
    Relic,
    High,
    Low,
}
impl TidePoint {
    pub fn from_entity(entity: &EntityInstance) -> Self {
        match entity
            .get_string_field("role")
            .map(String::as_str)
            .unwrap_or_default()
        {
            "Rail" => Self::Rail(*entity.get_int_field("heightCells").unwrap_or(&0)),
            "Relic" => Self::Relic,
            "High" => Self::High,
            "Low" => Self::Low,
            _ => Self::Socket,
        }
    }
}
#[derive(Bundle, Default, LdtkEntity)]
pub struct TidePointBundle {
    #[with(TidePoint::from_entity)]
    pub point: TidePoint,
    #[grid_coords]
    pub cell: GridCoords,
}

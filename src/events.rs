use crate::resources::{CompleteGameState, SaveId};
use bevy::prelude::*;

/// Event to request saving the game state to a file with the given name.
#[derive(Message, Clone)]
pub struct StartSaveGame {
    pub save_name: String,
    pub overwrite: Option<SaveId>,
    pub state: CompleteGameState,
}

/// Event to request loading the game state from the given file path.
#[derive(Message, Clone)]
pub struct StartLoadGame {
    pub slot: SaveId,
}

/// Gameplay damage event routed through a single hit pipeline.
#[derive(Message, Debug, Clone)]
pub struct DamageEvent {
    pub target: Entity,
    pub amount: f32,
    pub source: DamageSource,
}

/// Camera impulse event used for hit feedback.
#[derive(Message, Debug, Clone, Copy)]
pub struct CameraImpulseEvent {
    pub intensity: f32,
    pub duration: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageSource {
    Projectile,
    Knife,
    EnemyContact,
    EnemyProjectile,
    Fall,
    ShroudDrain,
}

use crate::{resources::*, states::*};
use bevy::prelude::*;

mod hud;
pub use hud::*;
mod pause_menu;
pub(crate) mod performance;
pub(crate) mod route;
pub(crate) mod theme;
pub use pause_menu::*;

pub(crate) mod saves;

#[derive(Component)]
pub struct LoadButton;

// Loaded save handoff state.
#[derive(Resource, Default)]
pub struct LoadedGameState {
    pub state: Option<CompleteGameState>,
    pub should_restore: bool,
    pub visit: Option<crate::CampaignProgress>,
    pub previous_state: Option<GameState>,
}

/// Save/Load UI runtime state
#[derive(Resource, Default)]
pub struct SaveLoadUiState {
    pub is_busy: bool,
    pub status_message: String,
    pub error_message: String,
}

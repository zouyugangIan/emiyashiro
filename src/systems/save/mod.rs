//! Local save subsystem.
//!
//! This is the only public entry point for save serialization, file
//! management, and background save/load tasks.

mod codec;
mod io;
mod tasks;

pub(crate) use codec::calculate_checksum;
pub use io::{delete_save_file, rename_save_file, scan_save_files};
pub(crate) use tasks::{handle_load_requests, handle_save_requests, poll_save_tasks};

use bevy::prelude::*;
use std::path::PathBuf;

use crate::{
    components::{SkyEncounterState, SkyLevelRuntime},
    resources::{CompleteGameState, GameStats, SaveFileData, SaveFileMetadata, SaveManager},
    states::CharacterSelection,
    systems::error_handling::SaveSystemError,
};

const AUTOSAVE_NAME: &str = "autosave";

/// Writes the lightweight automatic save used at startup.
pub fn save_game(
    game_stats: Res<GameStats>,
    character_selection: Res<CharacterSelection>,
    mut save_manager: ResMut<SaveManager>,
    level: Option<Res<SkyLevelRuntime>>,
    encounters: Option<Res<SkyEncounterState>>,
) {
    let save_timestamp = chrono::Utc::now();
    let campaign = level
        .zip(encounters)
        .map(|(level, arenas)| level.progress(&arenas));
    let save_path = PathBuf::from(&save_manager.save_file_path);
    let mut state = CompleteGameState {
        selected_character: character_selection.selected_character.clone(),
        campaign,
        distance_traveled: game_stats.distance_traveled,
        jump_count: game_stats.jump_count,
        play_time: game_stats.play_time,
        save_timestamp,
        ..Default::default()
    };
    state.score = (state.distance_traveled * 10.0) as u32 + state.jump_count * 50;

    let metadata = SaveFileMetadata {
        name: AUTOSAVE_NAME.into(),
        score: state.score,
        distance: state.distance_traveled,
        play_time: state.play_time,
        save_timestamp,
        file_path: save_path.to_string_lossy().into_owned(),
        selected_character: state.selected_character.clone(),
    };
    let save_data = SaveFileData::new(metadata, state);
    match io::write_save_file(&save_path, &save_data) {
        Ok(()) => {
            save_manager.current_save = Some(save_data);
            crate::debug_log!("Automatic save completed");
        }
        Err(error) => crate::debug_log!("Automatic save failed: {error}"),
    }
}

/// Loads the automatic v2 save used at startup.
pub fn load_game(
    mut save_manager: ResMut<SaveManager>,
    mut character_selection: ResMut<CharacterSelection>,
) {
    let save_path = PathBuf::from(&save_manager.save_file_path);
    match io::read_save_file(&save_path) {
        Ok(save_data) => {
            character_selection.selected_character =
                save_data.game_state.selected_character.clone();
            save_manager.current_save = Some(save_data);
            crate::debug_log!("Loaded automatic save: {}", save_path.display());
        }
        Err(SaveSystemError::FileNotFound(_)) => {
            crate::debug_log!("No automatic save found; a new one will be created");
        }
        Err(error) => {
            crate::debug_log!(
                "Failed to load automatic save {}: {}",
                save_path.display(),
                error
            );
        }
    }
}

/// Save on new lanterns and arena clears, plus a periodic refresh of run statistics.
pub fn autosave_due(
    mut timer: Local<f32>,
    time: Res<Time>,
    level: Res<SkyLevelRuntime>,
    encounters: Res<SkyEncounterState>,
    saves: Res<SaveManager>,
) -> bool {
    if level.boss_practice || !level.level_ready || !level.player_initialized {
        return false;
    }
    *timer += time.delta_secs();
    let previous = saves
        .current_save
        .as_ref()
        .and_then(|s| s.game_state.campaign.as_ref());
    let changed = previous.is_none_or(|p| {
        p.stage != level.stage
            || p.checkpoint_id != level.checkpoint_id
            || p.completed_arenas != encounters.completed_arenas
    });
    let advanced = previous.is_some_and(|p| {
        p.stage.next() == Some(level.stage) && p.completed_arenas.contains(&crate::BOSS_ARENA)
    });
    if *timer >= 30.
        || (changed
            && (advanced || level.checkpoint_id > 0 || !encounters.completed_arenas.is_empty()))
    {
        *timer = 0.;
        return true;
    }
    false
}

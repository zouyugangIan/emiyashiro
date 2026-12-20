//! Local save subsystem.
//!
//! This is the only public entry point for save serialization, file
//! management, and background save/load tasks.

mod autosave;
#[cfg(not(target_arch = "wasm32"))]
mod codec;
#[cfg(not(target_arch = "wasm32"))]
pub mod desktop;
mod io;
mod tasks;
#[cfg(target_arch = "wasm32")]
pub(crate) mod web_storage;

pub use autosave::{Autosaves, autosave_due, save_game};
pub(crate) use autosave::{SaveStatus, flush_on_exit, poll_autosaves, resume_snapshot};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use codec::{atomic_write_file, calculate_checksum};
pub use io::scan_save_files;
pub(crate) use tasks::{handle_load_requests, handle_save_requests, poll_save_tasks};
#[cfg(target_arch = "wasm32")]
pub(crate) use web_storage::{atomic_write_file, calculate_checksum};

use bevy::prelude::*;
use std::path::PathBuf;

use crate::{
    resources::SaveManager, states::CharacterSelection, systems::error_handling::SaveSystemError,
};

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

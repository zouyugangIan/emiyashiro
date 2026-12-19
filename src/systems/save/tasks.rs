use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, futures::check_ready};
use std::path::{Path, PathBuf};

use crate::{
    events::{StartLoadGame, StartSaveGame},
    resources::{CompleteGameState, PauseManager, SaveFileManager, SaveFileMetadata, SaveId},
    states::GameState,
    systems::{
        error_handling::SaveSystemError,
        ui::{LoadedGameState, SaveLoadUiState},
    },
};

use super::io;

#[derive(Component)]
pub(crate) struct SaveTask(Task<Result<(), SaveSystemError>>);

#[derive(Component)]
pub(crate) struct LoadTask(Task<Result<(CompleteGameState, SaveFileMetadata), SaveSystemError>>);

#[derive(SystemParam)]
pub(crate) struct PollSaveTasks<'w> {
    next_state: ResMut<'w, NextState<GameState>>,
    loaded_game_state: ResMut<'w, LoadedGameState>,
    pause_manager: ResMut<'w, PauseManager>,
    files: ResMut<'w, SaveFileManager>,
    save_load_ui_state: ResMut<'w, SaveLoadUiState>,
}

fn resolve_save_target(
    manager: &SaveFileManager,
    name: &str,
    confirmed: Option<&SaveId>,
) -> Result<PathBuf, SaveSystemError> {
    let dir = Path::new(&manager.save_directory);
    let name = crate::systems::text_input::InputValidator::new()
        .validate_save_name(name)
        .map_err(|_| SaveSystemError::InvalidFileName(name.into()))?;
    let existing = manager
        .existing(&name)
        .map_err(|_| SaveSystemError::NameAlreadyExists(name.clone()))?;
    match (existing, confirmed) {
        (Some(slot), Some(id)) if &slot.id == id && id.path.parent() == Some(dir) => {
            Ok(id.path.clone())
        }
        (None, None) => {
            let path = dir.join(format!("{name}.json"));
            #[cfg(target_arch = "wasm32")]
            let exists = super::web_storage::exists(&path)
                .map_err(|e| SaveSystemError::FileWriteFailed(e.to_string()))?;
            #[cfg(not(target_arch = "wasm32"))]
            let exists = path.exists();
            if exists {
                return Err(SaveSystemError::NameAlreadyExists(name));
            }
            Ok(path)
        }
        _ => Err(SaveSystemError::SaveChanged),
    }
}

/// Starts one background save task for each accepted request.
pub(crate) fn handle_save_requests(
    mut commands: Commands,
    mut requests: MessageReader<StartSaveGame>,
    level: Option<Res<crate::SkyLevelRuntime>>,
    online: Option<Res<crate::systems::network::OnlineRun>>,
    save_file_manager: Res<SaveFileManager>,
    active_tasks: Query<(), With<SaveTask>>,
    mut ui_state: ResMut<SaveLoadUiState>,
) {
    let mut task_spawned = false;

    for request in requests.read() {
        if online.is_some() || level.as_deref().is_some_and(|l| !l.can_save()) {
            ui_state.is_busy = false;
            ui_state.error_message = "Campaign not ready to save".into();
            continue;
        }
        if !active_tasks.is_empty() || task_spawned {
            ui_state.is_busy = true;
            ui_state.error_message.clear();
            ui_state.status_message = "A save operation is already running...".to_string();
            continue;
        }

        let state = request.state.clone();
        let overwrite = request.overwrite.clone();
        let resolved_name = request.save_name.clone();
        let file_path =
            match resolve_save_target(&save_file_manager, &resolved_name, overwrite.as_ref()) {
                Ok(path) => path,
                Err(error) => {
                    ui_state.is_busy = false;
                    ui_state.status_message.clear();
                    ui_state.error_message = error.to_user_message().into();
                    continue;
                }
            };
        let metadata = SaveFileMetadata {
            name: resolved_name.clone(),
            score: state.score,
            distance: state.distance_traveled,
            play_time: state.play_time,
            save_timestamp: state.save_timestamp,
            file_path: file_path.to_string_lossy().to_string(),
            selected_character: state.selected_character.clone(),
        };

        let task = IoTaskPool::get()
            .spawn(async move { io::save_game_state(file_path, state, metadata, overwrite) });
        commands.spawn(SaveTask(task));
        task_spawned = true;

        ui_state.is_busy = true;
        ui_state.error_message.clear();
        ui_state.status_message = if request.overwrite.is_some() {
            format!("Saving '{resolved_name}' (overwriting existing save)...")
        } else {
            format!("Saving '{resolved_name}'...")
        };
    }
}

/// Starts one background load task for each accepted request.
pub(crate) fn handle_load_requests(
    mut commands: Commands,
    mut requests: MessageReader<StartLoadGame>,
    active_tasks: Query<(), With<LoadTask>>,
    mut ui_state: ResMut<SaveLoadUiState>,
) {
    let mut task_spawned = false;

    for request in requests.read() {
        if !active_tasks.is_empty() || task_spawned {
            ui_state.is_busy = true;
            ui_state.error_message.clear();
            ui_state.status_message = "A load operation is already running...".to_string();
            continue;
        }

        let slot = request.slot.clone();
        let task = IoTaskPool::get().spawn(async move { io::load_game_state(slot) });
        commands.spawn(LoadTask(task));
        task_spawned = true;

        ui_state.is_busy = true;
        ui_state.error_message.clear();
        ui_state.status_message = "Loading save data...".to_string();
    }
}

/// Applies completed background save/load operations to ECS resources.
pub(crate) fn poll_save_tasks(
    mut commands: Commands,
    mut save_tasks: Query<(Entity, &mut SaveTask)>,
    mut load_tasks: Query<(Entity, &mut LoadTask)>,
    mut state: PollSaveTasks,
) {
    for (entity, mut task) in &mut save_tasks {
        if let Some(result) = check_ready(&mut task.0) {
            state.save_load_ui_state.is_busy = false;
            match result {
                Ok(()) => {
                    state.next_state.set(GameState::Paused);
                    state.save_load_ui_state.error_message.clear();
                    state.save_load_ui_state.status_message =
                        "Save completed successfully".to_string();
                }
                Err(error) => {
                    state.files.refresh();
                    state.save_load_ui_state.status_message.clear();
                    state.save_load_ui_state.error_message = error.to_user_message().to_string();
                    crate::debug_log!("Background save failed: {error}");
                }
            }
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut task) in &mut load_tasks {
        if let Some(result) = check_ready(&mut task.0) {
            state.save_load_ui_state.is_busy = false;
            match result {
                Ok((game_state, metadata)) => {
                    crate::debug_log!("Loaded save '{}'", metadata.name);
                    state.pause_manager.clear_pause_state();
                    state.loaded_game_state.state = Some(game_state);
                    state.loaded_game_state.should_restore = true;
                    state.loaded_game_state.previous_state = None;
                    state.save_load_ui_state.error_message.clear();
                    state.save_load_ui_state.status_message.clear();
                    NextState::set_if_neq(&mut state.next_state, GameState::Playing);
                }
                Err(error) => {
                    state.files.refresh();
                    state.save_load_ui_state.status_message.clear();
                    state.save_load_ui_state.error_message = error.to_user_message().to_string();
                    crate::debug_log!("Background load failed: {error}");
                }
            }
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> SaveFileManager {
        let directory =
            std::env::temp_dir().join(format!("emiyashiro-save-target-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        SaveFileManager {
            save_directory: directory.to_string_lossy().into_owned(),
            ..default()
        }
    }

    #[test]
    fn available_name_is_reused() {
        let manager = fixture();
        let path = resolve_save_target(&manager, "slot", None).unwrap();
        assert!(path.ends_with("slot.json"));
        fs::remove_dir_all(manager.save_directory).unwrap();
    }

    #[test]
    fn existing_named_save_requires_confirmation_of_the_exact_file() {
        let mut manager = fixture();
        let path = Path::new(&manager.save_directory).join("slot.json");
        let id = SaveId {
            path: path.clone(),
            digest: blake3::hash(b"original"),
        };
        manager.save_files.push(crate::SaveSlot {
            id: id.clone(),
            name: "slot".into(),
            preview: Some(crate::SavePreview::from(&CompleteGameState::default())),
            recoverable: false,
        });
        assert!(resolve_save_target(&manager, "slot", None).is_err());
        assert_eq!(
            resolve_save_target(&manager, "slot", Some(&id)).unwrap(),
            path
        );
        fs::write(&path, b"changed").unwrap();
        assert!(matches!(
            io::load_game_state(id),
            Err(SaveSystemError::SaveChanged)
        ));
        fs::remove_dir_all(manager.save_directory).unwrap();
    }

    #[test]
    fn unlisted_file_conflict_is_not_overwritten() {
        let manager = fixture();
        fs::write(Path::new(&manager.save_directory).join("slot.json"), b"{}").unwrap();
        assert!(resolve_save_target(&manager, "slot", None).is_err());
        fs::remove_dir_all(manager.save_directory).unwrap();
    }

    #[test]
    fn invalid_name_cannot_escape_save_directory() {
        let manager = fixture();
        assert!(resolve_save_target(&manager, "../other", None).is_err());
        fs::remove_dir_all(manager.save_directory).unwrap();
    }
}

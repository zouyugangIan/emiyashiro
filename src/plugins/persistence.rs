use bevy::prelude::*;

use crate::{
    states::GameState,
    systems::{self, interfaces::GameSystemSet},
};

/// Persistence systems: local save/load tasks and pause snapshots.
pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<systems::save::Autosaves>()
            .add_systems(
                Update,
                (
                    systems::save::save_game
                        .run_if(not(resource_exists::<systems::network::OnlineRun>))
                        .run_if(in_state(GameState::Playing).and_then(systems::save::autosave_due)),
                    systems::save::poll_autosaves,
                    systems::ui::update_autosave_notice,
                )
                    .chain()
                    .in_set(GameSystemSet::Persistence),
            )
            .add_systems(
                Last,
                systems::save::flush_on_exit.after(bevy::window::ExitSystems),
            )
            .add_systems(
                Update,
                (
                    systems::save::handle_save_requests,
                    systems::save::handle_load_requests,
                    systems::save::poll_save_tasks,
                )
                    .chain()
                    .in_set(GameSystemSet::Persistence),
            )
            .add_systems(
                Update,
                systems::pause::handle_pause_input
                    .in_set(GameSystemSet::Persistence)
                    .run_if(in_state(GameState::Playing).or_else(in_state(GameState::Paused))),
            )
            .add_systems(
                OnTransition {
                    exited: GameState::Paused,
                    entered: GameState::Playing,
                },
                systems::pause::restore_paused_state,
            );
    }
}

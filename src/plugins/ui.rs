use crate::systems::{
    menu,
    ui::{performance, theme},
};
use bevy::prelude::*;

use crate::{
    states::GameState,
    systems::{self, interfaces::GameSystemSet},
};

/// UI stateflow systems: menu, HUD, pause menu and save/load dialogs.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<systems::input::PadPrompts>()
            .add_systems(
                PreUpdate,
                systems::input::choose_prompts.after(bevy::input::InputSystems),
            )
            .add_systems(Update, (theme::viewport, theme::turn_dial))
            .add_systems(
                Update,
                theme::navigate
                    .in_set(GameSystemSet::Input)
                    .run_if(in_state(GameState::Menu).or_else(in_state(GameState::Paused)))
                    .run_if(not(resource_exists::<menu::GalleryOpen>)),
            )
            .add_systems(Update, theme::highlight.in_set(GameSystemSet::UI))
            .add_systems(
                Update,
                (
                    menu::gallery,
                    menu::panorama,
                    menu::sparks,
                    menu::cover_fade_animation.run_if(resource_exists::<menu::GalleryOpen>),
                )
                    .in_set(GameSystemSet::UI)
                    .run_if(in_state(GameState::Menu)),
            )
            .add_systems(
                OnEnter(GameState::Menu),
                (
                    systems::save::load_game.run_if(run_once),
                    systems::game::cleanup_game,
                    systems::ui::cleanup_game_hud,
                    systems::scene_decoration::cleanup_scene_decorations,
                    systems::sky_level::cleanup_sky_level,
                    systems::audio::stop_game_music,
                    systems::settings_ui::cleanup_settings_overlay,
                    systems::menu::setup_menu,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    (
                        systems::menu::select_stage,
                        systems::menu::continue_run,
                        systems::menu::handle_character_select,
                        systems::menu::handle_start_button,
                    )
                        .chain(),
                    systems::menu::handle_load_button,
                    systems::menu::handle_menu_settings_button,
                )
                    .in_set(GameSystemSet::UI)
                    .run_if(in_state(GameState::Menu))
                    .run_if(not(resource_exists::<menu::GalleryOpen>)),
            )
            .add_systems(
                OnExit(GameState::Menu),
                (
                    systems::menu::cleanup_menu,
                    systems::settings_ui::cleanup_settings_overlay,
                    systems::audio::stop_menu_music,
                ),
            )
            .add_systems(
                OnEnter(GameState::Playing),
                (systems::ui::setup_game_hud, performance::spawn),
            )
            .add_systems(
                Update,
                (
                    systems::ui::update_game_hud,
                    performance::update,
                    systems::ui::update_boss_hud,
                    (
                        systems::ui::route::setup_route
                            .run_if(not(any_with_component::<systems::ui::route::RouteStrip>)),
                        systems::ui::route::update_route,
                    )
                        .chain(),
                )
                    .in_set(GameSystemSet::UI)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                (
                    systems::settings_ui::close_settings_overlay_on_escape,
                    systems::settings_ui::keyboard::edit,
                    systems::settings_ui::combat_options,
                    systems::settings_ui::keyboard::persist,
                    systems::settings_ui::handle_volume_control_interactions,
                    systems::settings_ui::update_volume_control_display,
                    systems::settings_ui::mixer::persist,
                    systems::settings_ui::handle_settings_back_button,
                )
                    .chain()
                    .in_set(GameSystemSet::UI)
                    .run_if(any_with_component::<crate::systems::settings_ui::SettingsOverlayRoot>)
                    .run_if(in_state(GameState::Menu).or_else(in_state(GameState::Paused))),
            )
            .add_systems(OnEnter(GameState::Paused), systems::ui::setup_pause_menu)
            .add_systems(
                Update,
                (
                    systems::ui::handle_pause_menu_interactions,
                    systems::audio::maintain_audio_during_pause,
                )
                    .in_set(GameSystemSet::UI)
                    .run_if(in_state(GameState::Paused)),
            )
            .add_systems(
                OnExit(GameState::Paused),
                (
                    systems::ui::cleanup_pause_menu,
                    systems::settings_ui::cleanup_settings_overlay,
                ),
            );
        systems::ui::saves::register(app);
    }
}

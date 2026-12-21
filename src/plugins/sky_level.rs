use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::*;

use crate::{
    components::*,
    states::GameState,
    systems::{self, interfaces::GameSystemSet, sky_level::*},
};

/// Owns campaign transitions and the LDtk-to-gameplay boundary.
pub struct SkyLevelPlugin;

impl Plugin for SkyLevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(LdtkPlugin)
            .insert_resource(LevelSelection::index(0))
            .insert_resource(LdtkSettings {
                level_spawn_behavior: LevelSpawnBehavior::UseZeroTranslation,
                level_background: LevelBackground::Nonexistent,
                int_grid_rendering: IntGridRendering::Invisible,
                exclusions: SpawnExclusions {
                    layer_identifiers: vec!["TerrainTiles".into(), "Decor".into()],
                },
                ..default()
            })
            .init_resource::<systems::tide::Tide>()
            .init_resource::<StageSelection>()
            .init_resource::<systems::boss::practice::Attempt>()
            .init_resource::<systems::boss::practice::Records>()
            .init_resource::<SkyLevelRuntime>()
            .init_resource::<SkyEncounterState>()
            .register_ldtk_int_cell::<SkyWallCellBundle>(1)
            .register_ldtk_int_cell::<SkyWallCellBundle>(2)
            .register_ldtk_int_cell::<SkyHazardCellBundle>(3)
            .register_ldtk_int_cell::<SkyWindCellBundle>(4)
            .register_ldtk_entity::<SkyPlayerStartBundle>("PlayerStart")
            .register_ldtk_entity::<SkyClimbAnchorBundle>("ClimbAnchor")
            .register_ldtk_entity::<SkyCheckpointBundle>("Checkpoint")
            .register_ldtk_entity::<SkyEnemySpawnBundle>("EnemySpawn")
            .register_ldtk_entity::<SkyCombatGateBundle>("CombatGate")
            .register_ldtk_entity::<TidePointBundle>("TidePoint")
            .register_ldtk_entity::<SkyGoalBundle>("Goal")
            .add_systems(
                OnTransition {
                    exited: GameState::Menu,
                    entered: GameState::Playing,
                },
                begin_campaign,
            )
            .add_systems(
                OnTransition {
                    exited: GameState::Victory,
                    entered: GameState::Playing,
                },
                (
                    systems::game::cleanup_game,
                    cleanup_sky_level,
                    advance_stage,
                )
                    .chain(),
            )
            .add_systems(
                OnEnter(GameState::Playing),
                (
                    cleanup_sky_level.run_if(restoring_save),
                    spawn_sky_level_world,
                )
                    .chain()
                    .before(systems::game::setup_game),
            )
            .add_systems(
                OnEnter(GameState::Reviving),
                (clear_combat_effects, systems::boss::reset_duel),
            )
            .add_systems(
                Update,
                (
                    build_merged_sky_colliders,
                    decorate_sky_entities,
                    initialize_player_from_ldtk,
                    systems::tide::check_loading,
                    (
                        activate_map_enemies,
                        update_combat_gates,
                        activate_checkpoints,
                        detect_sky_goal,
                    )
                        .chain()
                        .run_if(simulation_ready),
                )
                    .chain()
                    .after(systems::game::restore_loaded_game_entities)
                    .in_set(GameSystemSet::GameLogic)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                (
                    (
                        systems::boss::draw_battle,
                        systems::boss::attach_signals,
                        systems::boss::update_signals,
                    )
                        .chain(),
                    systems::boss::coast::animate,
                    systems::hazards::draw_vents,
                    ascent::draw,
                    ascent::gifts::show,
                    animate_lanterns,
                )
                    .in_set(GameSystemSet::Animation)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                follow_sky_vista
                    .after(systems::interfaces::GameSystemSet::Camera)
                    .run_if(any_with_component::<SkyVista>),
            )
            .add_systems(
                Update,
                (
                    systems::tide::landmarks,
                    systems::tide::lessons::animate,
                    systems::tide::missile_art,
                    systems::tide::visuals,
                    systems::tide::hud,
                )
                    .chain()
                    .in_set(GameSystemSet::Animation)
                    .run_if(in_state(GameState::Playing))
                    .run_if(not(resource_exists::<systems::network::OnlineRun>)),
            )
            .add_systems(
                Update,
                systems::tide::journal
                    .before(systems::settings_ui::close_settings_overlay_on_escape)
                    .in_set(GameSystemSet::UI)
                    .run_if(in_state(GameState::Paused))
                    .run_if(not(resource_exists::<systems::network::OnlineRun>)),
            )
            .add_systems(
                OnEnter(GameState::Victory),
                (systems::boss::practice::complete, setup_victory_ui).chain(),
            )
            .add_systems(
                Update,
                handle_victory_input.run_if(in_state(GameState::Victory)),
            )
            .add_systems(OnExit(GameState::Victory), cleanup_victory_ui);
    }
}

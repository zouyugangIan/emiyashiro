//! Exercise serialized placements, the actual gate, hit, retry and goal systems
//! together. No window, network, real user save or wall-clock waits are involved.
use crate::{
    CompleteGameState, GameConfig,
    components::*,
    events::*,
    states::GameState,
    systems::{
        boss::{self, BossPart, Duel},
        collision::CollisionBox,
        combat, sky_level,
        ui::LoadedGameState,
    },
};
use bevy::{asset::AssetPlugin, prelude::*};
use bevy_ecs_ldtk::{
    ldtk::LdtkJson,
    prelude::{GridCoords, LdtkProject},
};
use std::{fs, path::Path};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<LdtkProject>()
        .init_resource::<SkyLevelRuntime>()
        .init_resource::<SkyEncounterState>()
        .init_resource::<LoadedGameState>()
        .init_resource::<NextState<GameState>>()
        .add_message::<DamageEvent>()
        .add_message::<CameraImpulseEvent>();
    app
}

fn load_arena(app: &mut App, stage: Stage) -> (Entity, f32) {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let spec = stage.spec();
    let map: LdtkJson = serde_json::from_slice(&fs::read(assets.join(spec.map)).unwrap()).unwrap();
    assert!(assets.join(spec.vista).is_file());
    let layers = map.levels[0].layer_instances.as_ref().unwrap();
    let grid = layers.iter().find(|l| l.identifier == "Collision").unwrap();
    let cells = grid
        .int_grid_csv
        .iter()
        .enumerate()
        .filter(|(_, tile)| matches!(tile, 1 | 2))
        .map(|(i, _)| {
            GridCoords::new(
                i as i32 % grid.c_wid,
                grid.c_hei - 1 - i as i32 / grid.c_wid,
            )
        })
        .collect();
    let world = app.world_mut();
    world.resource_mut::<SkyLevelRuntime>().stage = stage;
    for surface in sky_level::sky_surfaces(&cells) {
        world.spawn((
            SkyMergedCollider {
                can_drop: surface.can_drop,
            },
            Transform::from_xyz(surface.left + surface.width * 0.5, surface.top - 4., 0.),
            CollisionBox::new(Vec2::new(surface.width, 8.)),
        ));
    }
    let gameplay = layers.iter().find(|l| l.identifier == "Gameplay").unwrap();
    let mut gates = vec![];
    let mut lanterns = vec![];
    for e in &gameplay.entity_instances {
        let coords = GridCoords::new(e.grid.x, grid.c_hei - 1 - e.grid.y);
        match e.identifier.as_str() {
            "EnemySpawn" => {
                let spawn = SkyEnemySpawn::from_entity(e);
                if spawn.arena == BOSS_ARENA {
                    world.spawn((spawn, coords));
                }
            }
            "CombatGate" => {
                let gate = SkyCombatGate::from_entity(e);
                if gate.arena == BOSS_ARENA {
                    gates.push(coords.x);
                    world.spawn((gate, coords, SkyGateVisual, Sprite::default()));
                }
            }
            "Checkpoint" => {
                use bevy_ecs_ldtk::prelude::LdtkFields;
                lanterns.push(coords.x);
                world.spawn((
                    SkyCheckpoint {
                        id: *e.get_int_field("id").unwrap(),
                    },
                    coords,
                ));
            }
            "PlayerStart" => {
                world.spawn((SkyPlayerStart, coords));
            }
            "Goal" => {
                world.spawn((SkyGoal, coords));
            }
            _ => {}
        }
    }
    gates.sort();
    assert_eq!(gates.len(), 2);
    assert_eq!(lanterns.len(), 8);
    let last = *lanterns.iter().max().unwrap();
    assert!((4..=8).contains(&(gates[0] - last)));
    assert!(gates[1] < grid.c_wid - 5);
    let player = world
        .spawn((
            Player,
            Transform::from_xyz((last as f32 + 0.5) * 32., 350., 1.),
            CollisionBox::new(GameConfig::PLAYER_SIZE),
        ))
        .id();
    (player, (gates[0] + gates[1] + 1) as f32 * 16.)
}

fn hit(app: &mut App, target: Entity) {
    app.world_mut().write_message(DamageEvent {
        target,
        amount: 999.,
        source: DamageSource::Knife,
    });
    app.update();
}

#[test]
fn every_final_gate_requires_a_vulnerable_boss_and_opens_after_the_kill() {
    for stage in Stage::ALL {
        let mut app = test_app();
        let (player, inside) = load_arena(&mut app, stage);
        app.add_systems(
            Update,
            (
                sky_level::activate_map_enemies,
                boss::tick_duel,
                combat::apply_damage_events,
                sky_level::update_combat_gates,
                sky_level::detect_sky_goal,
            )
                .chain(),
        );
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&BossPart>()
                .iter(app.world())
                .count(),
            0
        );
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation
            .x = inside;
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<SkyEncounterState>().active_arena,
            Some(BOSS_ARENA)
        );
        let core = app
            .world_mut()
            .query_filtered::<Entity, With<Duel>>()
            .single(app.world())
            .unwrap();
        let ward = app
            .world_mut()
            .query::<(Entity, &BossPart)>()
            .iter(app.world())
            .find(|(_, part)| **part == BossPart::Ward)
            .map(|(id, _)| id);
        assert_eq!(ward.is_some(), stage.spec().support.is_some(), "{stage:?}");
        hit(&mut app, core);
        let health = app.world().get::<EnemyState>(core).unwrap();
        assert_eq!(health.health, health.max_health);
        if let Some(ward) = ward {
            hit(&mut app, ward);
        }
        for _ in 0..240 {
            if app.world().get::<Duel>(core).unwrap().vulnerable() {
                break;
            }
            app.update();
        }
        hit(&mut app, core);
        assert!(
            app.world()
                .resource::<SkyEncounterState>()
                .completed_arenas
                .contains(&BOSS_ARENA),
            "{stage:?}"
        );
        assert_eq!(
            app.world_mut().query::<&Ground>().iter(app.world()).count(),
            0
        );
        let cell = app
            .world_mut()
            .query_filtered::<&GridCoords, With<SkyGoal>>()
            .single(app.world())
            .unwrap();
        let goal = Vec3::new(cell.x as f32 * 32. + 16., cell.y as f32 * 32. + 30., 1.);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = goal;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::PendingIfNeq(GameState::Victory)
        ));
    }
}

#[test]
fn load_a_different_map_replaces_world_and_restores_only_its_own_arenas() {
    let mut app = test_app();
    let world = app.world_mut();
    let stale = world.spawn((SkyLevelOwned, SkyLevelWorld)).id();
    let projectile = world.spawn(Projectile).id();
    world
        .resource_mut::<SkyEncounterState>()
        .completed_arenas
        .insert(3);
    world.resource_mut::<SkyLevelRuntime>().stage = Stage::DuskCoast;
    world.resource_mut::<LoadedGameState>().state = Some(CompleteGameState {
        campaign: Some(CampaignProgress {
            stage: Stage::MoonCity,
            checkpoint_id: 3,
            completed_arenas: [1, 2].into(),
        }),
        ..default()
    });
    world.resource_mut::<LoadedGameState>().should_restore = true;
    app.add_systems(
        Update,
        (
            sky_level::cleanup_sky_level,
            sky_level::spawn_sky_level_world,
        )
            .chain(),
    );
    app.update();
    let world = app.world_mut();
    assert!(world.get_entity(stale).is_err() && world.get_entity(projectile).is_err());
    assert_eq!(world.query::<&SkyLevelWorld>().iter(world).count(), 1);
    let level = world.resource::<SkyLevelRuntime>();
    assert_eq!(level.stage, Stage::MoonCity);
    assert_eq!(level.resume_checkpoint, Some(3));
    assert!(!level.level_ready);
    assert_eq!(
        world.resource::<SkyEncounterState>().completed_arenas,
        [1, 2].into()
    );
}

#[test]
fn legacy_v2_saves_restore_windheart_and_preserve_their_checksum_shape() {
    let mut app = test_app();
    let state: CompleteGameState =
        serde_json::from_value(serde_json::to_value(CompleteGameState::default()).unwrap())
            .unwrap();
    assert!(
        serde_json::to_value(&state)
            .unwrap()
            .get("campaign")
            .is_none()
    );
    let mut loaded = app.world_mut().resource_mut::<LoadedGameState>();
    loaded.state = Some(CompleteGameState {
        player_position: Vec3::new(3400., 400., 1.),
        ..state
    });
    loaded.should_restore = true;
    app.add_systems(Update, sky_level::spawn_sky_level_world);
    app.update();
    let level = app.world().resource::<SkyLevelRuntime>();
    assert_eq!(level.stage, Stage::SkyCityOfWinds);
    assert!(level.player_initialized && level.checkpoint_needs_reconciliation);
}

#[test]
fn retry_rearms_the_ward_and_removes_attacks_without_erasing_prior_gates() {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = test_app();
    let (player, inside) = load_arena(&mut app, Stage::InvertedHarbor);
    let world = app.world_mut();
    world.resource_mut::<SkyEncounterState>().completed_arenas = [1, 2].into();
    let start = world.get::<Transform>(player).unwrap().translation;
    world.get_mut::<Transform>(player).unwrap().translation.x = inside;
    world
        .run_system_once(sky_level::update_combat_gates)
        .unwrap();
    world
        .run_system_once(sky_level::activate_map_enemies)
        .unwrap();
    let mut actors = world.query::<(Entity, &BossPart)>();
    let ward = actors
        .iter(world)
        .find(|(_, p)| **p == BossPart::Ward)
        .unwrap()
        .0;
    world.despawn(ward);
    let projectile = world.spawn(Projectile).id();
    world.run_system_once(boss::reset_duel).unwrap();
    world
        .run_system_once(sky_level::clear_combat_effects)
        .unwrap();
    world.get_mut::<Transform>(player).unwrap().translation = start;
    world
        .run_system_once(sky_level::update_combat_gates)
        .unwrap();
    assert!(world.get_entity(projectile).is_err());
    assert_eq!(actors.iter(world).count(), 0);
    assert_eq!(world.query::<&Ground>().iter(world).count(), 0);
    assert_eq!(
        world.resource::<SkyEncounterState>().completed_arenas,
        [1, 2].into()
    );
    world.get_mut::<Transform>(player).unwrap().translation.x = inside;
    world
        .run_system_once(sky_level::update_combat_gates)
        .unwrap();
    world
        .run_system_once(sky_level::activate_map_enemies)
        .unwrap();
    assert_eq!(actors.iter(world).count(), 2);
    assert_eq!(world.query::<&Duel>().iter(world).count(), 1);
}

#[test]
fn stage_clear_advances_once_and_the_final_enter_returns_to_menu() {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = test_app();
    let world = app.world_mut();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Enter);
    world.insert_resource(keys);
    for stage in Stage::ALL {
        assert_eq!(world.resource::<SkyLevelRuntime>().stage, stage);
        world.resource_mut::<SkyEncounterState>().completed_arenas = [1, 2, 3].into();
        world
            .run_system_once(sky_level::handle_victory_input)
            .unwrap();
        let next = world.resource::<NextState<GameState>>();
        if stage == Stage::InvertedHarbor {
            assert!(matches!(next, NextState::PendingIfNeq(GameState::Menu)));
        } else {
            assert!(matches!(next, NextState::PendingIfNeq(GameState::Playing)));
            world.run_system_once(sky_level::cleanup_sky_level).unwrap();
            world.run_system_once(sky_level::advance_stage).unwrap();
            assert!(
                world
                    .resource::<SkyEncounterState>()
                    .completed_arenas
                    .is_empty()
            );
            assert!(!world.resource::<SkyLevelRuntime>().level_ready);
        }
    }
}

#[test]
fn saved_lantern_is_resolved_from_the_map_and_backtracking_cannot_undo_it() {
    let mut app = test_app();
    app.add_systems(
        Update,
        (
            sky_level::initialize_player_from_ldtk,
            sky_level::activate_checkpoints,
        )
            .chain(),
    );
    let world = app.world_mut();
    world.spawn((SkyPlayerStart, GridCoords::new(4, 9)));
    world.spawn((SkyCheckpoint { id: 1 }, GridCoords::new(66, 10)));
    world.spawn((SkyCheckpoint { id: 4 }, GridCoords::new(344, 19)));
    let player = world
        .spawn((
            Player,
            Transform::default(),
            PlayerState::default(),
            Velocity::new(1., 1.),
        ))
        .id();
    world.resource_mut::<SkyLevelRuntime>().resume_checkpoint = Some(4);
    app.update();
    assert!(!app.world().resource::<SkyLevelRuntime>().player_initialized);
    app.world_mut()
        .resource_mut::<SkyLevelRuntime>()
        .level_ready = true;
    app.update();
    let expected = Vec3::new(344.5 * 32., 19. * 32. + 30., 1.);
    assert_eq!(
        app.world().get::<Transform>(player).unwrap().translation,
        expected
    );
    app.world_mut()
        .get_mut::<Transform>(player)
        .unwrap()
        .translation
        .x = 100.;
    app.update();
    let level = app.world().resource::<SkyLevelRuntime>();
    assert_eq!(level.checkpoint_id, 4);
    assert_eq!(level.checkpoint_position, expected);
}

#[test]
fn pause_preserves_the_campaign_snapshot_for_manual_save_until_resume() {
    use crate::{AudioStateManager, CharacterSelection, GameStats, PauseManager, systems::pause};
    let mut app = test_app();
    app.add_plugins(bevy::state::app::StatesPlugin)
        .init_state::<GameState>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<GameStats>()
        .init_resource::<CharacterSelection>()
        .init_resource::<AudioStateManager>()
        .init_resource::<PauseManager>()
        .add_systems(Update, pause::handle_pause_input)
        .add_systems(
            OnTransition {
                exited: GameState::Paused,
                entered: GameState::Playing,
            },
            pause::restore_paused_state,
        );
    let world = app.world_mut();
    world.resource_mut::<SkyLevelRuntime>().level_ready = true;
    world.resource_mut::<SkyLevelRuntime>().player_initialized = true;
    world.resource_mut::<SkyLevelRuntime>().stage = Stage::RedCanyon;
    world.resource_mut::<SkyLevelRuntime>().checkpoint_id = 2;
    world
        .resource_mut::<SkyEncounterState>()
        .completed_arenas
        .insert(1);
    world
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Playing);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    app.update();
    let snapshot = app
        .world()
        .resource::<PauseManager>()
        .preserved_state
        .as_ref()
        .unwrap();
    let stored: CompleteGameState =
        serde_json::from_slice(&serde_json::to_vec(snapshot).unwrap()).unwrap();
    assert_eq!(
        stored.campaign.unwrap(),
        CampaignProgress {
            stage: Stage::RedCanyon,
            checkpoint_id: 2,
            completed_arenas: [1].into()
        }
    );
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Playing);
    app.update();
    assert!(!app.world().resource::<PauseManager>().is_paused);
}

#[test]
fn boss_practice_uses_each_final_lantern_and_rematches_without_saves() {
    use crate::{
        GameStats, PauseManager, SaveManager,
        systems::{menu, save, ui},
    };
    use bevy::ecs::system::RunSystemOnce;

    for stage in Stage::ALL {
        let mut app = test_app();
        app.init_asset::<Font>();
        let (player, inside) = load_arena(&mut app, stage);
        let world = app.world_mut();
        world.init_resource::<GameStats>();
        world.init_resource::<PauseManager>();
        world.init_resource::<SaveManager>();
        world.init_resource::<save::Autosaves>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyB);
        world.run_system_once(menu::handle_start_button).unwrap();
        assert!(matches!(
            world.resource::<NextState<GameState>>(),
            NextState::PendingIfNeq(GameState::Playing)
        ));
        world.insert_resource(NextState::<GameState>::Unchanged);
        world.insert_resource(sky_level::StageSelection(stage));
        world.run_system_once(sky_level::begin_campaign).unwrap();
        world
            .run_system_once(sky_level::spawn_sky_level_world)
            .unwrap();
        let mut level = world.resource_mut::<SkyLevelRuntime>();
        level.loading = LoadPhase::Ready;
        level.level_ready = true;
        assert_eq!(level.voyage.furthest, stage.number());
        assert_eq!(level.voyage.found.len(), stage.number());
        assert_eq!(level.voyage.spare.is_some(), stage.number() > 1);
        let expected_x = world.get::<Transform>(player).unwrap().translation.x;
        world.entity_mut(player).insert((
            Transform::default(),
            Velocity::new(0., 0.),
            PlayerState::default(),
        ));
        world
            .run_system_once(sky_level::initialize_player_from_ldtk)
            .unwrap();
        let level = world.resource::<SkyLevelRuntime>();
        assert!(level.boss_practice.is_some() && level.player_initialized);
        assert_eq!(level.checkpoint_position.x, expected_x);
        assert_eq!(level.checkpoint_id, 7);
        assert!(!world.run_system_once(save::autosave_due).unwrap());
        world.run_system_once(ui::setup_pause_menu).unwrap();
        let actions = world
            .query::<&ui::PauseAction>()
            .iter(world)
            .copied()
            .collect::<Vec<_>>();
        assert!(actions.contains(&ui::PauseAction::Restart));
        assert!(
            !actions.contains(&ui::PauseAction::Save) && !actions.contains(&ui::PauseAction::Load)
        );

        world.resource_mut::<PauseManager>().pause_game(default());
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyE);
        keys.press(KeyCode::Digit1);
        keys.press(KeyCode::KeyT);
        keys.press(KeyCode::KeyR);
        world
            .run_system_once(crate::systems::tide::journal)
            .unwrap();
        let kit = &world.resource::<SkyLevelRuntime>().voyage;
        assert_eq!(kit.main, Tool::Dart);
        assert_eq!(kit.worn, [Relic::ALL[stage.number() - 1]]);
        assert_eq!(kit.boon, Some(Blessing::High));
        assert!(!world.resource::<LoadedGameState>().should_restore);
        assert!(!world.run_system_once(save::autosave_due).unwrap());
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.get_mut::<Transform>(player).unwrap().translation.x = inside;
        world
            .run_system_once(sky_level::update_combat_gates)
            .unwrap();
        world
            .run_system_once(sky_level::activate_map_enemies)
            .unwrap();
        assert_eq!(world.query::<&Duel>().iter(world).count(), 1);
        world
            .resource_mut::<SkyEncounterState>()
            .completed_arenas
            .insert(BOSS_ARENA);
        world.run_system_once(sky_level::detect_sky_goal).unwrap();
        assert!(matches!(
            world.resource::<NextState<GameState>>(),
            NextState::PendingIfNeq(GameState::Victory)
        ));
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        world
            .run_system_once(sky_level::handle_victory_input)
            .unwrap();
        assert!(matches!(
            world.resource::<NextState<GameState>>(),
            NextState::PendingIfNeq(GameState::Reviving)
        ));
        world.run_system_once(boss::reset_duel).unwrap();
        assert!(
            world
                .resource::<SkyEncounterState>()
                .completed_arenas
                .is_empty()
        );
        world.run_system_once(sky_level::cleanup_sky_level).unwrap();
        assert!(world.resource::<SkyLevelRuntime>().boss_practice.is_none());
        assert_eq!(
            world.resource::<SkyLevelRuntime>().voyage,
            Voyage::default()
        );
    }
}

#[test]
fn six_campaigns_keep_cleared_encounters_through_death_write_restart_and_continue() {
    use crate::{
        CharacterSelection, GameStats, SaveManager,
        systems::{death, save},
    };
    use bevy::ecs::system::RunSystemOnce;
    for stage in Stage::ALL {
        let path = std::env::temp_dir().join(format!("voyage-{}.json", uuid::Uuid::new_v4()));
        let mut app = test_app();
        let (player, _) = load_arena(&mut app, stage);
        let w = app.world_mut();
        w.init_resource::<GameStats>();
        w.init_resource::<CharacterSelection>();
        w.init_resource::<save::Autosaves>();
        w.insert_resource(SaveManager {
            save_file_path: path.display().to_string(),
            ..default()
        });
        w.entity_mut(player).insert((
            Velocity::default(),
            PlayerState::default(),
            Health::default(),
            ShroudState::default(),
        ));
        let mut l = w.resource_mut::<SkyLevelRuntime>();
        l.level_ready = true;
        l.resume_checkpoint = Some(2);
        l.voyage.arrive(stage);
        l.voyage.found.insert(Relic::Lens);
        w.run_system_once(sky_level::initialize_player_from_ldtk)
            .unwrap();
        let expected = w.resource::<SkyLevelRuntime>().checkpoint_position;
        w.resource_mut::<SkyEncounterState>().completed_arenas = [1, 2].into();
        let placement = w
            .spawn((
                SkyEnemySpawn {
                    arena: 4,
                    ..default()
                },
                GridCoords::new(422, 10),
                boss::Deployed,
            ))
            .id();
        let retry = w
            .spawn((
                SkyEnemySpawn {
                    arena: 5,
                    ..default()
                },
                GridCoords::new(638, 10),
                boss::Deployed,
            ))
            .id();
        let monster = w
            .spawn((
                Enemy,
                EnemyState::new(6, 32.).with_spawn_origin(422. * 32.),
                SkyEncounterEnemy {
                    stage,
                    arena: 4,
                    anchor_y: 320.,
                },
                Transform::from_xyz(422. * 32., 320., 0.),
            ))
            .id();
        for x in [416, 436] {
            w.spawn((
                SkyCombatGate {
                    arena: 4,
                    ..default()
                },
                GridCoords::new(x, 10),
                SkyGateVisual,
                Sprite::default(),
            ));
        }
        w.get_mut::<Transform>(player).unwrap().translation.x = 422. * 32.;
        w.run_system_once(sky_level::update_combat_gates).unwrap();
        assert_eq!(w.resource::<SkyEncounterState>().active_arena, Some(4));
        w.write_message(DamageEvent {
            target: monster,
            amount: 8.,
            source: DamageSource::Knife,
        });
        w.run_system_once(combat::apply_damage_events).unwrap();
        w.run_system_once(sky_level::update_combat_gates).unwrap();
        assert!(
            w.resource::<SkyEncounterState>()
                .completed_arenas
                .contains(&4)
        );
        w.write_message(DamageEvent {
            target: player,
            amount: 999.,
            source: DamageSource::Fall,
        });
        w.run_system_once(combat::apply_damage_events).unwrap();
        assert!(w.get::<Health>(player).unwrap().is_dead());
        w.run_system_once(death::revive_player).unwrap();
        w.run_system_once(boss::reset_duel).unwrap();
        assert_eq!(w.get::<Transform>(player).unwrap().translation, expected);
        assert!(w.get::<boss::Deployed>(placement).is_some());
        assert!(w.get::<boss::Deployed>(retry).is_none());
        w.run_system_once(save::save_game).unwrap();
        w.write_message(AppExit::Success);
        w.run_system_once(save::flush_on_exit).unwrap();
        drop(app);

        let mut restarted = test_app();
        let (p, _) = load_arena(&mut restarted, stage);
        let w = restarted.world_mut();
        w.entity_mut(p)
            .insert((Velocity::default(), PlayerState::default()));
        w.init_resource::<CharacterSelection>();
        w.insert_resource(SaveManager {
            save_file_path: path.display().to_string(),
            ..default()
        });
        w.run_system_once(save::load_game).unwrap();
        let state = w
            .resource::<SaveManager>()
            .current_save
            .as_ref()
            .unwrap()
            .game_state
            .clone();
        w.insert_resource(LoadedGameState {
            state: Some(state),
            should_restore: true,
            ..default()
        });
        w.run_system_once(sky_level::spawn_sky_level_world).unwrap();
        w.resource_mut::<SkyLevelRuntime>().level_ready = true;
        w.run_system_once(sky_level::initialize_player_from_ldtk)
            .unwrap();
        assert_eq!(
            w.get::<Transform>(p).unwrap().translation,
            expected,
            "{stage:?}"
        );
        assert_eq!(
            w.resource::<SkyEncounterState>().completed_arenas,
            [1, 2, 4].into()
        );
        assert!(
            w.resource::<SkyLevelRuntime>()
                .voyage
                .found
                .contains(&Relic::Lens)
        );
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn pause_during_load_never_exposes_a_checkpoint_zero_snapshot() {
    use crate::{
        AudioStateManager, CharacterSelection, GameStats, PauseManager,
        systems::{pause, save, ui},
    };
    use bevy::ecs::system::RunSystemOnce;
    let mut app = test_app();
    let w = app.world_mut();
    w.init_resource::<GameStats>();
    w.init_resource::<CharacterSelection>();
    w.init_resource::<PauseManager>();
    w.init_resource::<AudioStateManager>();
    w.init_resource::<save::Autosaves>();
    w.init_resource::<crate::SaveManager>();
    w.insert_resource(State::new(GameState::Playing));
    w.init_resource::<ButtonInput<KeyCode>>();
    let mut l = w.resource_mut::<SkyLevelRuntime>();
    l.resume_checkpoint = Some(2);
    l.loading = LoadPhase::Waiting;
    w.resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    w.run_system_once(pause::handle_pause_input).unwrap();
    w.run_system_once(ui::setup_pause_menu).unwrap();
    assert!(
        !w.query::<&ui::PauseAction>()
            .iter(w)
            .any(|a| *a == ui::PauseAction::Save)
    );
    assert!(w.resource::<PauseManager>().preserved_state.is_none());
    assert_eq!(w.resource::<SkyLevelRuntime>().resume_checkpoint, Some(2));
    for phase in [LoadPhase::Waiting, LoadPhase::Failed] {
        let mut l = w.resource_mut::<SkyLevelRuntime>();
        l.level_ready = true;
        l.player_initialized = true;
        l.loading = phase;
        assert!(!w.run_system_once(save::autosave_due).unwrap());
        w.run_system_once(save::save_game).unwrap();
        assert!(save::resume_snapshot(w.resource(), Some(w.resource())).is_none());
    }
}

#[test]
fn practice_switches_between_full_duels_and_unlinked_phase_two_on_all_maps() {
    use crate::{PauseManager, systems::ui};
    use PracticeStart::{Full, PhaseTwo};
    use bevy::ecs::system::RunSystemOnce;
    for stage in Stage::ALL {
        let mut app = test_app();
        let (player, inside) = load_arena(&mut app, stage);
        let world = app.world_mut();
        world.init_resource::<PauseManager>();
        world.init_resource::<ui::SaveLoadUiState>();
        world.init_resource::<ButtonInput<KeyCode>>();
        let lantern = world.get::<Transform>(player).unwrap().translation;
        let mut level = world.resource_mut::<SkyLevelRuntime>();
        level.level_ready = true;
        level.player_initialized = true;
        level.checkpoint_position = lantern;
        level.voyage = Voyage::practice(stage);
        // Neither the key nor a stale button may start a drill from a campaign.
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyP);
        world
            .run_system_once(ui::handle_pause_menu_interactions)
            .unwrap();
        assert!(matches!(
            world.resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        world.resource_mut::<SkyLevelRuntime>().boss_practice = Some(Full);
        for (mode, switch) in [(PhaseTwo, true), (PhaseTwo, false), (Full, true)] {
            if switch {
                world.resource_mut::<PauseManager>().pause_game(default());
                world.run_system_once(ui::setup_pause_menu).unwrap();
                let button = world
                    .query::<(Entity, &ui::PauseAction)>()
                    .iter(world)
                    .find(|(_, action)| **action == ui::PauseAction::SwitchPracticePhase)
                    .unwrap()
                    .0;
                if mode == Full {
                    world.entity_mut(button).insert(Interaction::Pressed);
                } else {
                    world
                        .resource_mut::<ButtonInput<KeyCode>>()
                        .press(KeyCode::KeyP);
                }
                world
                    .run_system_once(ui::handle_pause_menu_interactions)
                    .unwrap();
                assert!(matches!(
                    world.resource::<NextState<GameState>>(),
                    NextState::PendingIfNeq(GameState::Reviving)
                ));
                assert!(!world.resource::<PauseManager>().is_paused);
                world.insert_resource(NextState::<GameState>::Unchanged);
                world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
                world.run_system_once(ui::cleanup_pause_menu).unwrap();
            }
            world.run_system_once(boss::reset_duel).unwrap();
            let level = world.resource::<SkyLevelRuntime>();
            assert_eq!(level.boss_practice, Some(mode));
            assert!(!level.can_save());
            world.get_mut::<Transform>(player).unwrap().translation.x = inside;
            world
                .run_system_once(sky_level::update_combat_gates)
                .unwrap();
            world
                .run_system_once(sky_level::activate_map_enemies)
                .unwrap();
            world
                .run_system_once(sky_level::update_combat_gates)
                .unwrap();
            let (duel, hp) = world.query::<(&Duel, &EnemyState)>().single(world).unwrap();
            assert_eq!(duel.second_phase(), mode == PhaseTwo);
            assert_eq!(
                hp.health,
                if mode == Full {
                    hp.max_health
                } else {
                    hp.max_health / 2
                }
            );
            let count = 1 + usize::from(stage.spec().support.is_some() && mode == Full);
            assert_eq!(world.query::<&BossPart>().iter(world).count(), count);
            assert_eq!(
                world.resource::<SkyEncounterState>().remaining.total(),
                count
            );
            if mode == PhaseTwo {
                for _ in 0..340 {
                    world.run_system_once(boss::tick_duel).unwrap();
                    if world.query::<&Duel>().single(world).unwrap().vulnerable() {
                        break;
                    }
                }
                assert!(
                    world.query::<&Duel>().single(world).unwrap().vulnerable(),
                    "{stage:?}"
                );
                let core = world
                    .query_filtered::<Entity, With<Duel>>()
                    .single(world)
                    .unwrap();
                world.get_mut::<EnemyState>(core).unwrap().take_damage(1000);
                world
                    .run_system_once(sky_level::update_combat_gates)
                    .unwrap();
                assert!(
                    world
                        .resource::<SkyEncounterState>()
                        .completed_arenas
                        .contains(&BOSS_ARENA)
                );
            }
        }
    }
}

#[test]
fn journal_travel_uses_discovered_lamps_and_keeps_home_gates_and_mirror_times() {
    use crate::{
        PauseManager,
        systems::{tide, ui},
    };
    use bevy::ecs::system::RunSystemOnce;
    for stage in Stage::ALL {
        for destination in [0, 4] {
            let mut app = test_app();
            app.init_asset::<Font>();
            let (hero, _) = load_arena(&mut app, stage);
            let w = app.world_mut();
            w.init_resource::<PauseManager>();
            w.init_resource::<ButtonInput<KeyCode>>();
            w.run_system_once(sky_level::spawn_sky_level_world).unwrap();
            let mut level = w.resource_mut::<SkyLevelRuntime>();
            level.loading = LoadPhase::Ready;
            level.player_initialized = true;
            level.level_ready = true;
            level.voyage.lamps[stage.number() - 1] = Some(4);
            level.voyage.found.extend(Relic::ALL);
            level.voyage.best_ticks = Some(300);
            let home = CampaignProgress {
                stage,
                checkpoint_id: 7,
                completed_arenas: [1, 2, 4, 5].into(),
            };
            let saved = CompleteGameState {
                campaign: Some(home.clone()),
                voyage: Some(level.voyage.clone()),
                ..default()
            };
            w.resource_mut::<PauseManager>().pause_game(saved);
            w.spawn(ui::PauseMenuRoot);
            let lamp = |w: &mut World, id| {
                let cell = w
                    .query::<(&SkyCheckpoint, &GridCoords)>()
                    .iter(w)
                    .find(|(l, _)| l.id == id)
                    .unwrap()
                    .1;
                Vec3::new(cell.x as f32 * 32. + 16., cell.y as f32 * 32. + 30., 1.)
            };
            let door = lamp(w, 7);
            w.entity_mut(hero).insert((
                Transform::from_translation(door),
                Velocity::default(),
                PlayerState::default(),
            ));
            let mut keys = w.resource_mut::<ButtonInput<KeyCode>>();
            if destination == 4 {
                // Cycling back from the start wraps at the last discovery, not the boss.
                keys.press(KeyCode::ArrowDown);
            }
            keys.press(KeyCode::KeyR);
            w.run_system_once(tide::journal).unwrap();
            assert!(w.resource::<LoadedGameState>().should_restore);
            w.run_system_once(sky_level::cleanup_sky_level).unwrap();
            w.run_system_once(sky_level::spawn_sky_level_world).unwrap();
            let mut level = w.resource_mut::<SkyLevelRuntime>();
            level.loading = LoadPhase::Ready;
            level.level_ready = true;
            w.run_system_once(sky_level::initialize_player_from_ldtk)
                .unwrap();
            let expected = lamp(w, destination);
            let level = w.resource::<SkyLevelRuntime>();
            assert_eq!(level.checkpoint_position, expected);
            assert_eq!(
                level.mirror_run,
                stage == Stage::DuskCoast && destination == 0
            );
            assert_eq!(level.progress(w.resource::<SkyEncounterState>()), home);
            assert!(
                w.resource::<SkyEncounterState>()
                    .completed_arenas
                    .is_empty()
            );
            w.init_resource::<combat::HitStopState>();
            w.init_resource::<crate::systems::input::GameInput>();
            w.entity_mut(hero).insert((
                ShroudState::default(),
                AttackAnimationState::default(),
                LedgeTraversal::default(),
                SkyMotion::default(),
                FacingDirection::Right,
            ));
            w.run_system_once(tide::step).unwrap();
            assert_eq!(w.resource::<SkyLevelRuntime>().voyage.best_ticks, Some(300));
            // Return is always available, even away from a lamp.
            w.get_mut::<Transform>(hero).unwrap().translation = Vec3::ZERO;
            w.insert_resource(NextState::<GameState>::Unchanged);
            w.resource_mut::<PauseManager>().pause_game(default());
            w.run_system_once(tide::journal).unwrap();
            let loaded = w.resource::<LoadedGameState>();
            assert_eq!(loaded.visit, None);
            assert_eq!(
                loaded.state.as_ref().unwrap().campaign.as_ref(),
                Some(&home)
            );
        }
    }
}

#[test]
fn controller_can_choose_a_fight_change_gear_switch_phase_and_rematch() {
    use crate::{
        CharacterSelection, CharacterType, GameStats, PauseManager,
        systems::{menu, settings_ui, tide, ui},
    };
    use GamepadButton::*;
    use bevy::ecs::system::RunSystemOnce;
    let mut app = test_app();
    app.init_asset::<Font>()
        .init_resource::<sky_level::StageSelection>()
        .init_resource::<PauseManager>()
        .init_resource::<CharacterSelection>()
        .init_resource::<GameStats>()
        .init_resource::<ui::SaveLoadUiState>();
    let w = app.world_mut();
    let pad = w.spawn(Gamepad::default()).id();
    let tap = |w: &mut World, button| {
        let mut gamepad = w.get_mut::<Gamepad>(pad).unwrap();
        gamepad.digital_mut().reset_all();
        gamepad.digital_mut().press(button);
    };
    w.run_system_once(menu::setup_menu).unwrap();
    let overlay = w.spawn(settings_ui::SettingsOverlayRoot).id();
    tap(w, DPadRight);
    w.run_system_once(menu::select_stage).unwrap();
    assert_eq!(
        w.resource::<sky_level::StageSelection>().0,
        Stage::DuskCoast
    );
    w.despawn(overlay);
    w.run_system_once(menu::select_stage).unwrap();
    assert_eq!(
        w.resource::<sky_level::StageSelection>().0,
        Stage::TidalStation
    );
    tap(w, North);
    w.run_system_once(menu::handle_character_select).unwrap();
    assert_eq!(
        w.resource::<CharacterSelection>().selected_character,
        CharacterType::Sakura
    );
    // There is no Continue row in this fixture.
    for key in [DPadDown, DPadDown, South] {
        tap(w, key);
        w.run_system_once(ui::theme::navigate).unwrap();
    }
    w.run_system_once(menu::handle_start_button).unwrap();
    assert_eq!(
        w.resource::<SkyLevelRuntime>().boss_practice,
        Some(PracticeStart::Full)
    );
    w.insert_resource(NextState::<GameState>::Unchanged);
    w.run_system_once(sky_level::begin_campaign).unwrap();
    w.run_system_once(sky_level::spawn_sky_level_world).unwrap();
    let mut level = w.resource_mut::<SkyLevelRuntime>();
    level.level_ready = true;
    level.loading = LoadPhase::Ready;
    level.player_initialized = true;
    w.spawn((Player, Transform::from_xyz(144., 318., 1.)));
    w.spawn((SkyCheckpoint { id: 1 }, GridCoords::new(4, 9)));
    w.spawn(ui::PauseMenuRoot);
    w.resource_mut::<PauseManager>().pause_game(default());
    for key in [LeftTrigger, South, East] {
        tap(w, key);
        w.run_system_once(tide::journal).unwrap();
    }
    let voyage = &w.resource::<SkyLevelRuntime>().voyage;
    assert_eq!((voyage.main, voyage.spare), (Tool::Dart, Some(Tool::Wheel)));
    assert_eq!(voyage.boon, Some(Blessing::High));
    assert_eq!(voyage.worn, [Relic::Turbine]);
    tap(w, West);
    w.run_system_once(ui::handle_pause_menu_interactions)
        .unwrap();
    assert_eq!(
        w.resource::<SkyLevelRuntime>().boss_practice,
        Some(PracticeStart::PhaseTwo)
    );
    assert!(matches!(
        w.resource::<NextState<GameState>>(),
        NextState::PendingIfNeq(GameState::Reviving)
    ));
    w.insert_resource(NextState::<GameState>::Unchanged);
    tap(w, South);
    w.run_system_once(sky_level::handle_victory_input).unwrap();
    assert!(matches!(
        w.resource::<NextState<GameState>>(),
        NextState::PendingIfNeq(GameState::Reviving)
    ));
    tap(w, Select);
    w.run_system_once(sky_level::handle_victory_input).unwrap();
    assert!(matches!(
        w.resource::<NextState<GameState>>(),
        NextState::PendingIfNeq(GameState::Menu)
    ));
}

#[test]
fn active_device_controls_prompts_without_hiding_custom_keys_for_an_idle_pad() {
    use crate::systems::input::{PadPrompts, choose_prompts};
    let mut app = App::new();
    app.init_resource::<PadPrompts>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Update, choose_prompts);
    let id = app.world_mut().spawn(Gamepad::default()).id();
    app.update();
    assert!(!app.world().resource::<PadPrompts>().0);
    app.world_mut()
        .get_mut::<Gamepad>(id)
        .unwrap()
        .digital_mut()
        .press(GamepadButton::Start);
    app.update();
    assert!(app.world().resource::<PadPrompts>().0);
    app.world_mut()
        .get_mut::<Gamepad>(id)
        .unwrap()
        .digital_mut()
        .clear();
    app.update();
    assert!(app.world().resource::<PadPrompts>().0);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyJ);
    app.update();
    assert!(!app.world().resource::<PadPrompts>().0);
}

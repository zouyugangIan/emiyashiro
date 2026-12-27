use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::GridCoords;
use serde_json::Value;

use crate::{
    components::{
        AttackAnimationState, Enemy, EnemyState, EnemyType, FacingDirection, Ground,
        LedgeTraversal, LedgeTraversalPhase, Player, PlayerState, SkyCheckpoint, SkyClimbAnchor,
        SkyCombatGate, SkyEncounterEnemy, SkyEncounterState, SkyEnemyKind, SkyEnemySpawn,
        SkyGateVisual, SkyLevelRuntime, SkyPlayerStart, Stage, Velocity,
    },
    systems::{collision::CollisionBox, sky_level},
};

fn asset_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(relative)
}

fn sky_project() -> Value {
    project_for(Stage::SkyCityOfWinds)
}

fn project_for(stage: Stage) -> Value {
    let source = fs::read_to_string(asset_path(stage.spec().map))
        .expect("production LDtk project must be readable");
    serde_json::from_str::<bevy_ecs_ldtk::ldtk::LdtkJson>(&source)
        .expect("bevy_ecs_ldtk must deserialize the production project");
    serde_json::from_str(&source).expect("production LDtk project must contain valid JSON")
}

fn field_value<'a>(entity: &'a Value, name: &str) -> &'a Value {
    entity["fieldInstances"]
        .as_array()
        .expect("fieldInstances array")
        .iter()
        .find(|field| field["__identifier"] == name)
        .unwrap_or_else(|| panic!("missing LDtk field {name}"))
        .get("__value")
        .expect("field value")
}

#[test]
fn sky_city_ldtk_contract_is_complete_and_batched() {
    let project = sky_project();
    assert_eq!(project["jsonVersion"], "1.5.3");

    let level = &project["levels"][0];
    assert_eq!(level["identifier"], "Windheart_Sky_City");
    assert_eq!(level["pxWid"], 36_864);
    assert_eq!(level["pxHei"], 1_536);

    let layers = level["layerInstances"]
        .as_array()
        .expect("layerInstances array");
    let by_name = layers
        .iter()
        .map(|layer| (layer["__identifier"].as_str().expect("layer name"), layer))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        by_name.keys().copied().collect::<Vec<_>>(),
        vec!["Collision", "Decor", "Gameplay", "TerrainTiles"]
    );

    let collision = by_name["Collision"]["intGridCsv"]
        .as_array()
        .expect("IntGrid CSV");
    assert_eq!(collision.len(), 1152 * 48);
    let visible_cell_count = collision
        .iter()
        .filter(|cell| cell.as_i64() != Some(0))
        .count();
    assert!(
        visible_cell_count > 1_800,
        "level should have dense authored terrain"
    );

    let terrain_tiles = by_name["TerrainTiles"]["gridTiles"]
        .as_array()
        .expect("terrain tile instances");
    assert_eq!(terrain_tiles.len(), visible_cell_count);
    assert!(terrain_tiles.iter().all(|tile| {
        tile["t"].as_i64().is_some_and(|id| (0..8).contains(&id)) && tile["a"].as_f64() == Some(1.0)
    }));

    let solid_columns = (0..1152)
        .map(|x| {
            (0..48).any(|top_y| {
                collision[top_y * 1152 + x]
                    .as_i64()
                    .is_some_and(|value| value == 1 || value == 2)
            })
        })
        .collect::<Vec<_>>();
    let max_gap = solid_columns
        .split(|solid| *solid)
        .map(|gap| gap.len())
        .max()
        .unwrap_or_default();
    assert!(
        max_gap <= 3,
        "mandatory horizontal gaps must remain at most 96 px"
    );

    let atlas = &project["defs"]["tilesets"][0];
    assert_eq!(atlas["identifier"], "SkyCityTiles");
    assert_eq!(atlas["tileGridSize"], 32);
    assert_eq!(atlas["pxWid"], 256);
    assert_eq!(atlas["pxHei"], 32);
    assert!(asset_path("images/levels/sky_city_tiles.png").is_file());
}

#[test]
fn every_critical_path_pit_has_a_lower_recovery_route() {
    let project = sky_project();
    let collision = project["levels"][0]["layerInstances"]
        .as_array()
        .expect("layerInstances array")
        .iter()
        .find(|layer| layer["__identifier"] == "Collision")
        .expect("Collision layer")["intGridCsv"]
        .as_array()
        .expect("IntGrid CSV");
    let cell = |x: usize, y: usize| {
        collision[(47 - y) * 1152 + x]
            .as_i64()
            .expect("integer cell")
    };

    // Contiguous columns with a deep solid core are the main road.
    let mut islands = Vec::new();
    let mut x = 0;
    while x < 1152 {
        let Some(top) =
            (1..48).find(|&y| matches!(cell(x, y - 1), 1 | 2) && !matches!(cell(x, y), 1 | 2))
        else {
            x += 1;
            continue;
        };
        let left = x;
        while x < 1152 && matches!(cell(x, top - 1), 1 | 2) && !matches!(cell(x, top), 1 | 2) {
            x += 1;
        }
        if x - left > 3 {
            islands.push((left, x - 1, top));
        }
    }
    assert_eq!(islands.len(), 31);

    for (index, pair) in islands.windows(2).enumerate() {
        let (_, left_right, left_top) = pair[0];
        let (right_left, _, right_top) = pair[1];
        let gap_left = left_right + 1;
        let gap_right = right_left - 1;
        let route_top = left_top.min(right_top);
        let rescue_top = route_top - 5;
        let shelf_top = route_top - 2;

        assert!(
            (gap_left..=gap_right).all(|x| cell(x, route_top - 1) == 0),
            "pit {index} must remain visibly open at critical-path height"
        );
        assert!(
            (gap_left..=gap_right).all(|x| cell(x, rescue_top - 1) == 2),
            "pit {index} needs a full-width cloud rescue floor"
        );
        assert_eq!(
            (gap_left..=gap_right)
                .filter(|&x| cell(x, shelf_top - 1) == 2)
                .count(),
            2,
            "pit {index} needs a two-cell mantle shelf"
        );
    }
}

#[test]
fn sky_city_gameplay_entities_obey_encounter_contract() {
    let project = sky_project();
    let gameplay = project["levels"][0]["layerInstances"]
        .as_array()
        .expect("layerInstances array")
        .iter()
        .find(|layer| layer["__identifier"] == "Gameplay")
        .expect("Gameplay layer");
    let entities = gameplay["entityInstances"]
        .as_array()
        .expect("gameplay entities");

    let count = |identifier: &str| {
        entities
            .iter()
            .filter(|entity| entity["__identifier"] == identifier)
            .count()
    };
    assert_eq!(count("PlayerStart"), 1);
    assert_eq!(count("Checkpoint"), 8);
    assert_eq!(count("EnemySpawn"), 67);
    assert_eq!(count("CombatGate"), 14);
    assert_eq!(count("Goal"), 1);
    assert_eq!(count("ClimbAnchor"), 90);

    for anchor in entities
        .iter()
        .filter(|entity| entity["__identifier"] == "ClimbAnchor")
    {
        assert!(matches!(
            field_value(anchor, "direction").as_i64(),
            Some(-1 | 1)
        ));
    }

    let mut gates_per_arena = BTreeMap::<i64, usize>::new();
    for gate in entities
        .iter()
        .filter(|entity| entity["__identifier"] == "CombatGate")
    {
        *gates_per_arena
            .entry(field_value(gate, "arena").as_i64().expect("arena integer"))
            .or_default() += 1;
        let arena = field_value(gate, "arena").as_i64().unwrap();
        assert_eq!(gate["height"], if arena == 3 { 288 } else { 19 * 32 });
    }
    assert_eq!(gates_per_arena, (1..=7).map(|arena| (arena, 2)).collect());

    let mut enemies_per_arena = BTreeMap::<i64, usize>::new();
    for enemy in entities
        .iter()
        .filter(|entity| entity["__identifier"] == "EnemySpawn")
    {
        let arena = field_value(enemy, "arena").as_i64().expect("arena integer");
        *enemies_per_arena.entry(arena).or_default() += 1;
        assert!(
            field_value(enemy, "healthMultiplier")
                .as_f64()
                .is_some_and(|health| health >= 0.8)
        );
        assert!(
            field_value(enemy, "patrolRange")
                .as_f64()
                .is_some_and(|range| range >= 64.0)
        );
    }
    assert_eq!(enemies_per_arena.get(&1), Some(&4));
    assert_eq!(enemies_per_arena.get(&2), Some(&4));
    assert_eq!(enemies_per_arena.get(&3), Some(&2));

    let mut iids = HashSet::new();
    assert!(iids.insert(project["iid"].as_str().expect("project IID")));
    assert!(iids.insert(project["levels"][0]["iid"].as_str().expect("level IID")));
    for layer in project["levels"][0]["layerInstances"]
        .as_array()
        .expect("layer instances")
    {
        assert!(iids.insert(layer["iid"].as_str().expect("layer IID")));
        for entity in layer["entityInstances"]
            .as_array()
            .expect("entity instances")
        {
            assert!(iids.insert(entity["iid"].as_str().expect("entity IID")));
        }
    }
}

#[test]
fn sky_city_tileset_png_matches_ldtk_definition() {
    let bytes = fs::read(asset_path("images/levels/sky_city_tiles.png"))
        .expect("tileset PNG must be readable");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 256);
    assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), 32);
}

#[test]
fn authored_climb_anchor_catches_fall_and_mantles_to_safety() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .init_resource::<crate::systems::input::GameInput>()
        .add_systems(Update, crate::systems::player::player_ledge_traversal);

    let coords = GridCoords::new(10, 5);
    let anchor_position = bevy_ecs_ldtk::utils::grid_coords_to_translation(
        coords,
        IVec2::splat(crate::components::SKY_LEVEL_GRID),
    );
    app.world_mut()
        .spawn((SkyClimbAnchor { direction: -1.0 }, coords));
    let mut attack = AttackAnimationState::default();
    attack.trigger(0.4);
    let player = app
        .world_mut()
        .spawn((
            Player,
            Transform::from_xyz(anchor_position.x + 8.0, anchor_position.y + 8.0, 1.0),
            Velocity { x: 80.0, y: -140.0 },
            PlayerState::new(false, false),
            LedgeTraversal::default(),
            attack,
            FacingDirection::Right,
        ))
        .id();

    app.world_mut()
        .resource_mut::<Time<Fixed>>()
        .advance_by(Duration::from_secs_f32(1.0 / 60.0));
    app.update();

    let entity = app.world().entity(player);
    assert!(matches!(
        entity.get::<LedgeTraversal>().expect("traversal").phase,
        LedgeTraversalPhase::Hanging { .. }
    ));
    assert_eq!(
        entity.get::<FacingDirection>(),
        Some(&FacingDirection::Left)
    );
    assert!(
        !entity
            .get::<AttackAnimationState>()
            .expect("attack state")
            .is_active()
    );

    app.world_mut()
        .resource_mut::<crate::systems::input::GameInput>()
        .jump = true;
    for _ in 0..22 {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.update();
    }

    let entity = app.world().entity(player);
    assert!(matches!(
        entity.get::<LedgeTraversal>().expect("traversal").phase,
        LedgeTraversalPhase::Inactive
    ));
    assert!(
        entity
            .get::<PlayerState>()
            .expect("player state")
            .is_grounded
    );
    let position = entity.get::<Transform>().expect("transform").translation;
    assert!((position.x - (anchor_position.x - 42.0)).abs() < 0.01);
    assert!((position.y - (anchor_position.y + 46.0)).abs() < 0.01);
}

fn gate_test_app(player_x: f32, active_arena: Option<i32>) -> App {
    let mut app = App::new();
    app.insert_resource(SkyEncounterState {
        active_arena,
        ..default()
    })
    .add_systems(Update, sky_level::update_combat_gates);
    app.world_mut()
        .spawn((Player, Transform::from_xyz(player_x, 100.0, 0.0)));
    app.world_mut().spawn(SkyEnemySpawn {
        kind: SkyEnemyKind::Slime,
        arena: 1,
        health_multiplier: 1.0,
        patrol_range: 96.0,
    });
    for (x, height) in [(10, 224.0), (20, 224.0)] {
        app.world_mut().spawn((
            SkyCombatGate { arena: 1, height },
            GridCoords::new(x, 0),
            Sprite::default(),
            SkyGateVisual,
        ));
    }
    app
}

#[test]
fn arena_gates_close_from_authored_bounds_and_height() {
    let mut app = gate_test_app(500.0, None);
    app.update();

    assert_eq!(
        app.world().resource::<SkyEncounterState>().active_arena,
        Some(1)
    );
    let mut gates = app
        .world_mut()
        .query_filtered::<(&CollisionBox, &SkyCombatGate), With<Ground>>();
    let closed = gates.iter(app.world()).collect::<Vec<_>>();
    assert_eq!(closed.len(), 2);
    assert!(closed.iter().all(|(collision, gate)| {
        collision.size == Vec2::new(24.0, gate.height) && gate.height == 224.0
    }));
}

#[test]
fn arena_gates_reopen_if_revive_moves_player_outside() {
    let mut app = gate_test_app(100.0, Some(1));
    for entity in app
        .world_mut()
        .query_filtered::<Entity, With<SkyGateVisual>>()
        .iter(app.world())
        .collect::<Vec<_>>()
    {
        app.world_mut()
            .entity_mut(entity)
            .insert((Ground, CollisionBox::new(Vec2::new(24.0, 224.0))));
    }
    app.update();

    assert_eq!(
        app.world().resource::<SkyEncounterState>().active_arena,
        None
    );
    let open_gate_count = app
        .world_mut()
        .query_filtered::<Entity, (With<SkyGateVisual>, Without<Ground>)>()
        .iter(app.world())
        .count();
    assert_eq!(open_gate_count, 2);
}

#[test]
fn initialized_ldtk_player_does_not_overwrite_restored_save_position() {
    let saved_position = Vec3::new(3_400.0, 720.0, 1.0);
    let mut app = App::new();
    app.insert_resource(SkyLevelRuntime {
        level_ready: true,
        player_initialized: true,
        checkpoint_position: saved_position,
        ..default()
    })
    .add_systems(Update, sky_level::initialize_player_from_ldtk);
    app.world_mut().spawn((
        Player,
        Transform::from_translation(saved_position),
        Velocity { x: 25.0, y: -10.0 },
        PlayerState::default(),
    ));
    app.world_mut()
        .spawn((SkyPlayerStart, GridCoords::new(4, 10)));
    app.update();

    let transform = app
        .world_mut()
        .query_filtered::<&Transform, With<Player>>()
        .single(app.world())
        .expect("single player");
    assert_eq!(transform.translation, saved_position);
}

#[test]
fn loaded_position_reconciles_to_highest_passed_checkpoint() {
    let saved_position = Vec3::new(500.0, 720.0, 1.0);
    let mut app = App::new();
    app.insert_resource(SkyLevelRuntime {
        checkpoint_position: saved_position,
        checkpoint_needs_reconciliation: true,
        ..default()
    })
    .add_systems(Update, sky_level::activate_checkpoints);
    app.world_mut()
        .spawn((Player, Transform::from_translation(saved_position)));
    for (id, x) in [(0, 4), (1, 10), (2, 20)] {
        app.world_mut()
            .spawn((SkyCheckpoint { id }, GridCoords::new(x, 10)));
    }
    app.update();

    let runtime = app.world().resource::<SkyLevelRuntime>();
    assert_eq!(runtime.checkpoint_id, 1);
    assert!(!runtime.checkpoint_needs_reconciliation);
    assert!(runtime.checkpoint_position.x < saved_position.x);
}

#[test]
fn authored_enemy_keeps_floating_island_anchor_and_fights_bidirectionally() {
    let anchor_y = 640.0;
    let mut app = App::new();
    app.insert_resource(Time::<()>::default())
        .add_systems(Update, crate::systems::enemy::enemy_patrol_ai);
    app.world_mut()
        .resource_mut::<Time<()>>()
        .advance_by(Duration::from_millis(16));
    app.world_mut()
        .spawn((Player, Transform::from_xyz(500.0, anchor_y, 0.0)));
    app.world_mut().spawn((
        Enemy,
        EnemyType::Slime,
        Transform::from_xyz(400.0, anchor_y, 0.0),
        EnemyState::new(3, 96.0)
            .with_spawn_origin(400.0)
            .with_movement(60.0, 12.0, 0.0),
        Velocity { x: 0.0, y: 0.0 },
        SkyEncounterEnemy {
            arena: 1,
            anchor_y,
            ..default()
        },
    ));
    app.update();

    let (transform, velocity) = app
        .world_mut()
        .query_filtered::<(&Transform, &Velocity), With<Enemy>>()
        .single(app.world())
        .expect("single authored enemy");
    assert_eq!(transform.translation.y, anchor_y);
    assert!(
        velocity.x > 0.0,
        "authored enemies may engage from either side"
    );
}

#[test]
fn active_gate_stays_closed_at_contact() {
    // Gate center x=336, half-width 12, player half-width 20.
    let mut app = gate_test_app(368., Some(1));
    app.update();
    assert_eq!(
        app.world().resource::<SkyEncounterState>().active_arena,
        Some(1)
    );
    assert_eq!(
        app.world_mut()
            .query_filtered::<Entity, With<Ground>>()
            .iter(app.world())
            .count(),
        2
    );
}

mod traversal {
    use super::*;
    use crate::{
        components::{SkyMergedCollider, SkyMotion, SkyWindCell},
        resources::{GameConfig, GameStats},
        systems::{collision::collision_detection_system, input::GameInput, player::*},
    };

    fn level() -> (App, Vec<sky_level::SkySurface>) {
        level_for(Stage::SkyCityOfWinds)
    }

    fn level_for(stage: Stage) -> (App, Vec<sky_level::SkySurface>) {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<GameStats>()
            .init_resource::<GameInput>()
            .init_resource::<Time<Fixed>>()
            .insert_resource(SkyLevelRuntime {
                level_ready: true,
                stage,
                ..default()
            })
            .add_systems(
                Update,
                (
                    player_movement,
                    player_jump,
                    sky_level::apply_wind_lifts,
                    player_ledge_traversal,
                    player_crouch,
                    physics_update_system,
                    collision_detection_system,
                )
                    .chain(),
            );
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1. / 60.));
        let map = project_for(stage);
        let layers = map["levels"][0]["layerInstances"].as_array().unwrap();
        let layer = |name: &str| layers.iter().find(|l| l["__identifier"] == name).unwrap();
        let mut cells = HashSet::new();
        for (i, value) in layer("Collision")["intGridCsv"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let coords = GridCoords::new(i as i32 % 1152, 47 - i as i32 / 1152);
            match value.as_i64().unwrap() {
                1 | 2 => {
                    cells.insert(coords);
                }
                4 => {
                    app.world_mut().spawn((SkyWindCell, coords));
                }
                _ => {}
            }
        }
        let mut surfaces = sky_level::sky_surfaces(&cells);
        surfaces.sort_by(|a, b| a.left.total_cmp(&b.left));
        for s in &surfaces {
            app.world_mut().spawn((
                Ground,
                SkyMergedCollider {
                    can_drop: s.can_drop,
                },
                Transform::from_xyz(s.left + s.width * 0.5, s.top - 4., 0.),
                CollisionBox::new(Vec2::new(s.width, 8.)),
            ));
        }
        for entity in layer("Gameplay")["entityInstances"].as_array().unwrap() {
            let grid = &entity["__grid"];
            let coords = GridCoords::new(
                grid[0].as_i64().unwrap() as i32,
                47 - grid[1].as_i64().unwrap() as i32,
            );
            if entity["__identifier"] == "ClimbAnchor" {
                app.world_mut().spawn((
                    SkyClimbAnchor {
                        direction: field_value(entity, "direction").as_i64().unwrap() as f32,
                    },
                    coords,
                ));
            } else if entity["__identifier"] == "Checkpoint" {
                let x = coords.x as f32 * 32. + 16.;
                assert!(surfaces.iter().any(|s| !s.can_drop
                    && s.left < x
                    && x < s.left + s.width
                    && s.top == coords.y as f32 * 32.));
            }
        }
        (app, surfaces)
    }

    fn place(app: &mut App, x: f32, floor: f32) -> Entity {
        *app.world_mut().resource_mut::<GameInput>() = default();
        let id = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(x, floor + 30., 1.),
                Velocity { x: 0., y: 0. },
                PlayerState::new(true, false),
                SkyMotion::default(),
                CollisionBox::new(GameConfig::PLAYER_SIZE),
                FacingDirection::Right,
                AttackAnimationState::default(),
                LedgeTraversal::default(),
            ))
            .id();
        app.update();
        id
    }

    fn feet(app: &App, id: Entity) -> Vec2 {
        app.world()
            .get::<Transform>(id)
            .unwrap()
            .translation
            .truncate()
            - Vec2::Y * 30.
    }

    #[test]
    fn all_campaign_gaps_are_jumpable_in_both_directions() {
        for stage in Stage::ALL {
            let (mut app, surfaces) = level_for(stage);
            let road: Vec<_> = surfaces
                .iter()
                .filter(|s| !s.can_drop && s.width > 96.)
                .collect();
            assert_eq!(road.len(), [29, 27, 32, 31, 28, 30][stage.number() - 1]);
            for pair in road.windows(2) {
                for (from, to, right) in [(pair[0], pair[1], true), (pair[1], pair[0], false)] {
                    let x = if right {
                        from.left + from.width - 30.
                    } else {
                        from.left + 30.
                    };
                    let id = place(&mut app, x, from.top);
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        move_right: right,
                        move_left: !right,
                        jump: true,
                        jump_pressed_this_frame: true,
                        ..default()
                    };
                    for i in 0..110 {
                        if i == 35 {
                            app.world_mut().resource_mut::<GameInput>().jump = false;
                        }
                        if i == 58 {
                            *app.world_mut().resource_mut::<GameInput>() = default();
                        }
                        app.update();
                    }
                    let pos = feet(&app, id);
                    assert!(
                        app.world().get::<PlayerState>(id).unwrap().is_grounded
                            && pos.x > to.left
                            && pos.x < to.left + to.width
                            && pos.y >= to.top,
                        "{stage:?} from {from:?} to {to:?}, stopped at {pos:?}"
                    );
                    app.world_mut().despawn(id);
                }
            }
        }
    }

    #[test]
    fn every_tide_fork_leaves_a_second_jump_or_a_clear_run_under_the_deck() {
        use crate::{
            components::{Blessing, ShroudState, TidePoint},
            events::DamageEvent,
            systems::{combat::HitStopState, tide},
        };
        for stage in Stage::ALL {
            let (mut app, surfaces) = level_for(stage);
            app.add_message::<DamageEvent>()
                .init_resource::<HitStopState>()
                .init_resource::<tide::Tide>()
                .insert_resource(SkyEncounterState {
                    completed_arenas: [1, 2].into(),
                    ..default()
                })
                .add_systems(Update, tide::step.before(player_movement));
            let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
            level.player_initialized = true;
            level.voyage.arrive(stage);
            let map = project_for(stage);
            let gameplay = map["levels"][0]["layerInstances"]
                .as_array()
                .unwrap()
                .iter()
                .find(|layer| layer["__identifier"] == "Gameplay")
                .unwrap();
            let mut fork = None;
            for entity in gameplay["entityInstances"].as_array().unwrap() {
                if entity["__identifier"] != "TidePoint" {
                    continue;
                }
                let kind = match field_value(entity, "role").as_str().unwrap() {
                    "High" => TidePoint::High,
                    "Low" => TidePoint::Low,
                    _ => continue,
                };
                let grid = &entity["__grid"];
                let cell = GridCoords::new(
                    grid[0].as_i64().unwrap() as i32,
                    47 - grid[1].as_i64().unwrap() as i32,
                );
                let x = cell.x as f32 * 32. + 16.;
                assert_eq!(*fork.get_or_insert(x), x);
                app.world_mut().spawn((kind, cell));
            }
            let x = fork.unwrap();
            let bank = surfaces
                .iter()
                .find(|s| !s.can_drop && s.left < x && x < s.left + s.width)
                .unwrap();
            let approach = surfaces
                .iter()
                .rev()
                .find(|s| !s.can_drop && s.width > 96. && s.left < bank.left)
                .unwrap();
            for choice in [Blessing::Low, Blessing::High] {
                app.world_mut()
                    .resource_mut::<SkyLevelRuntime>()
                    .voyage
                    .boon = None;
                let id = place(&mut app, approach.left + approach.width - 30., approach.top);
                app.world_mut()
                    .entity_mut(id)
                    .insert(ShroudState::default());
                app.world_mut().get_mut::<Velocity>(id).unwrap().x = GameConfig::MOVE_SPEED;
                let mut landed = false;
                let mut jumped = false;
                for tick in 0..170 {
                    let pos = feet(&app, id);
                    if !landed
                        && pos.x > bank.left
                        && app.world().get::<PlayerState>(id).unwrap().is_grounded
                    {
                        assert!(x - pos.x > 120., "{stage:?} runway {}", x - pos.x);
                        assert!(
                            app.world()
                                .resource::<SkyLevelRuntime>()
                                .voyage
                                .boon
                                .is_none()
                        );
                        landed = true;
                    }
                    let launch = landed && !jumped && choice == Blessing::High && x - pos.x <= 144.;
                    jumped |= launch;
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        move_right: true,
                        jump: !landed || jumped,
                        jump_pressed_this_frame: tick == 0 || launch,
                        ..default()
                    };
                    app.update();
                    if pos.x > x + 56. {
                        break;
                    }
                }
                assert!(landed);
                assert_eq!(
                    app.world().resource::<SkyLevelRuntime>().voyage.boon,
                    Some(choice),
                    "{stage:?} {choice:?}"
                );
                app.world_mut().despawn(id);
            }
        }
    }

    #[test]
    fn coast_fifth_arena_supports_both_chase_and_recall_after_a_melee_kill() {
        use crate::{
            components::{DamageInvulnerability, Health, ShroudState, TidePoint},
            events::{CameraImpulseEvent, DamageEvent},
            states::GameState,
            systems::{
                combat, enemy,
                input::controls::{Intent, Press},
                sprite_animation, tide,
            },
        };
        use bevy::{asset::AssetPlugin, ecs::system::RunSystemOnce};
        use bevy_ecs_ldtk::ldtk::LdtkJson;
        let stage = Stage::DuskCoast;
        let map: LdtkJson =
            serde_json::from_slice(&fs::read(asset_path(stage.spec().map)).unwrap()).unwrap();
        let gameplay = map.levels[0]
            .layer_instances
            .as_ref()
            .unwrap()
            .iter()
            .find(|l| l.identifier == "Gameplay")
            .unwrap();
        for (chase, throw_at) in [(false, 44), (true, 44), (false, 48), (true, 48)] {
            let (mut app, _) = level_for(stage);
            app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
                .init_asset::<Image>()
                .init_resource::<NextState<GameState>>()
                .init_resource::<Time>()
                .init_resource::<combat::HitStopState>()
                .init_resource::<tide::Tide>()
                .insert_resource(SkyEncounterState {
                    active_arena: Some(5),
                    completed_arenas: [1, 2, 4].into(),
                    ..default()
                })
                .add_message::<DamageEvent>()
                .add_message::<CameraImpulseEvent>();
            let world = app.world_mut();
            let mut level = world.resource_mut::<SkyLevelRuntime>();
            level.player_initialized = true;
            level.voyage.arrive(stage);
            let mut crab = None;
            for e in &gameplay.entity_instances {
                let cell = GridCoords::new(e.grid.x, 47 - e.grid.y);
                match e.identifier.as_str() {
                    "EnemySpawn" => {
                        let spawn = SkyEnemySpawn::from_entity(e);
                        if spawn.arena == 5 {
                            if spawn.kind == SkyEnemyKind::Slime {
                                crab = Some(cell);
                            }
                            world.spawn((spawn, cell));
                        }
                    }
                    "TidePoint" => {
                        world.spawn((TidePoint::from_entity(e), cell));
                    }
                    _ => {}
                }
            }
            let crab = crab.unwrap();
            let road = crab.y as f32 * 32.;
            let id = place(&mut app, crab.x as f32 * 32. + 16. - 54., road);
            app.world_mut().entity_mut(id).insert((
                ShroudState::default(),
                Health::default(),
                DamageInvulnerability::default(),
            ));
            app.world_mut()
                .run_system_once(sky_level::activate_map_enemies)
                .unwrap();
            app.add_systems(
                Update,
                (
                    (
                        sprite_animation::tick_attack_animation_states,
                        tide::step,
                        combat::player_knife_attack,
                    )
                        .chain()
                        .before(player_movement),
                    tide::move_body
                        .after(physics_update_system)
                        .before(collision_detection_system),
                    (
                        enemy::enemy_patrol_ai,
                        enemy::enemy_ranged_attack,
                        combat::update_enemy_projectiles,
                        combat::resolve_pending_knife_attacks,
                        combat::knife_enemy_collision,
                        combat::cleanup_expired_knife_slashes,
                        combat::enemy_projectile_player_collision,
                        combat::player_enemy_collision,
                        combat::apply_damage_events,
                    )
                        .chain()
                        .after(collision_detection_system),
                ),
            );
            // Strike from just inside ember range. With no horizontal input,
            // only a successful rebound carries us into range of the ring.
            // Vary the throw time around the apex, then choose the return.
            for tick in 0..122 {
                let world = app.world_mut();
                world
                    .resource_mut::<Time>()
                    .advance_by(Duration::from_secs_f32(1. / 60.));
                let mut input = world.resource_mut::<GameInput>();
                if tick == 0 {
                    input.combat.pressed = Some(Press {
                        intent: Intent::Light,
                        horizontal: 0,
                        down: false,
                        shift: false,
                        classic: false,
                    });
                }
                input.jump = (10..55).contains(&tick);
                input.jump_pressed_this_frame = tick == 10;
                input.move_right = tick == 66 && chase;
                input.tide = match tick {
                    t if t == throw_at => Some((0, false)),
                    66 => Some((i8::from(chase), false)),
                    _ => None,
                };
                app.update();
            }
            let pos = feet(&app, id);
            let world = app.world_mut();
            let alive: Vec<_> = world
                .query::<(&EnemyType, &EnemyState)>()
                .iter(world)
                .filter_map(|(kind, state)| state.is_alive.then_some(*kind))
                .collect();
            assert_eq!(
                alive,
                [EnemyType::EnemyHeroicSpirit],
                "chase={chase} tick={throw_at}"
            );
            let hp = world.get::<Health>(id).unwrap();
            assert_eq!(hp.current, hp.max);
            assert_eq!(pos.y - road, if chase { 160. } else { 96. });
        }
    }

    #[test]
    fn every_multilevel_room_can_be_climbed_and_exited_with_basic_movement() {
        for stage in Stage::ALL {
            let (mut app, surfaces) = level_for(stage);
            let map = project_for(stage);
            let entities = map["levels"][0]["layerInstances"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["__identifier"] == "Gameplay")
                .unwrap()["entityInstances"]
                .as_array()
                .unwrap();
            for arena in [1, 2, 4, 5, 6, 7] {
                let mut gates: Vec<_> = entities
                    .iter()
                    .filter(|e| {
                        e["__identifier"] == "CombatGate" && field_value(e, "arena") == arena
                    })
                    .map(|e| e["__grid"][0].as_f64().unwrap() as f32 * 32. + 16.)
                    .collect();
                gates.sort_by(f32::total_cmp);
                let (left, right) = (gates[0], gates[1]);
                let floor = surfaces
                    .iter()
                    .find(|s| s.left < left && s.left + s.width > right)
                    .unwrap()
                    .top;
                let mut steps: Vec<_> = surfaces
                    .iter()
                    .filter(|s| s.left > left && s.left + s.width < right)
                    .collect();
                steps.sort_by(|a, b| a.top.total_cmp(&b.top));
                assert!((4..=5).contains(&steps.len()));
                let center = |s: &sky_level::SkySurface| s.left + s.width * 0.5;
                let staircase = if stage == Stage::DuskCoast {
                    arena == 5
                } else {
                    matches!(arena, 1 | 4 | 6)
                };
                let first = center(steps[0]);
                let turn = center(steps[steps.len() - 2]);
                if !staircase {
                    assert!((turn - first).abs() > 10. * 32.);
                }
                let id = place(&mut app, first, floor);
                // Jump at each overlap, crossing the middle gallery in reverse.
                for (index, step) in [
                    steps[0],
                    steps[1],
                    steps[steps.len() - 2],
                    steps[steps.len() - 1],
                ]
                .into_iter()
                .enumerate()
                {
                    let target = if staircase && index > 0 {
                        // Walk to the overlap of each adjacent pair of stairs.
                        let prev = steps[index - 1];
                        let lo = prev.left.max(step.left);
                        let hi = (prev.left + prev.width).min(step.left + step.width);
                        assert!(hi - lo >= 64.);
                        let x = (lo + hi) * 0.5;
                        for _ in 0..120 {
                            let dx = x - feet(&app, id).x;
                            if dx.abs() < 10. {
                                break;
                            }
                            *app.world_mut().resource_mut::<GameInput>() = GameInput {
                                move_right: dx > 0.,
                                move_left: dx < 0.,
                                ..default()
                            };
                            app.update();
                        }
                        x
                    } else if index < 2 {
                        first
                    } else {
                        turn
                    };
                    // Walk across a continuous gallery, or jump its central break.
                    if !staircase && index == 2 {
                        let gap = steps.len() == 5;
                        let midpoint = (left + right) * 0.5;
                        let sign = (turn - first).signum();
                        let mut jumped = false;
                        for _ in 0..240 {
                            let x = feet(&app, id).x;
                            let moving = (turn - x) * sign > 10.;
                            let jump = gap && !jumped && (midpoint - x) * sign < 3.5 * 32.;
                            jumped |= jump;
                            *app.world_mut().resource_mut::<GameInput>() = GameInput {
                                move_right: moving && sign > 0.,
                                move_left: moving && sign < 0.,
                                jump: jumped,
                                jump_pressed_this_frame: jump,
                                ..default()
                            };
                            app.update();
                            if !moving && app.world().get::<PlayerState>(id).unwrap().is_grounded {
                                break;
                            }
                        }
                        // A full running jump can also land on the next bend.
                        if gap && feet(&app, id).y == step.top {
                            continue;
                        }
                        assert_eq!(feet(&app, id).y, steps[1].top, "{stage:?} room {arena}");
                    }
                    assert!((feet(&app, id).x - target).abs() < 24.);
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        jump: true,
                        jump_pressed_this_frame: true,
                        ..default()
                    };
                    for _ in 0..90 {
                        app.update();
                    }
                    assert_eq!(
                        feet(&app, id).y,
                        step.top,
                        "{stage:?} room {arena} step {index}"
                    );
                }
                assert!(feet(&app, id).y - floor >= 12. * 32.);
                for _ in 0..4 {
                    if feet(&app, id).y == floor {
                        break;
                    }
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        crouch: true,
                        jump: true,
                        jump_pressed_this_frame: true,
                        ..default()
                    };
                    for _ in 0..60 {
                        app.update();
                    }
                }
                assert_eq!(feet(&app, id).y, floor);
                app.world_mut().despawn(id);
            }
        }
    }

    #[test]
    fn jump_through_balcony_then_drop_back_to_road() {
        let (mut app, _) = level();
        let id = place(&mut app, 320., 288.);
        *app.world_mut().resource_mut::<GameInput>() = GameInput {
            jump: true,
            jump_pressed_this_frame: true,
            ..default()
        };
        for _ in 0..90 {
            app.update();
        }
        assert_eq!(feet(&app, id).y, 384.);
        *app.world_mut().resource_mut::<GameInput>() = GameInput {
            crouch: true,
            jump: true,
            jump_pressed_this_frame: true,
            ..default()
        };
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(feet(&app, id).y, 288.);
        assert!(!app.world().get::<SkyMotion>(id).unwrap().can_drop);
    }

    #[test]
    fn all_rescue_floors_allow_a_return_to_the_lower_bank() {
        for stage in Stage::ALL {
            let (mut app, surfaces) = level_for(stage);
            let road: Vec<_> = surfaces
                .iter()
                .filter(|s| !s.can_drop && s.width > 96.)
                .collect();
            for banks in road.windows(2) {
                let center = (banks[0].left + banks[0].width + banks[1].left) * 0.5;
                let left = banks[0].top <= banks[1].top;
                let lower = banks[0].top.min(banks[1].top);
                let id = place(&mut app, center, lower - 160.);
                assert!(app.world().get::<PlayerState>(id).unwrap().is_grounded);
                // Take a vertical jump to the intermediate shelf, then jump to the bank.
                for step in 0..2 {
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        move_left: step == 1 && left,
                        move_right: step == 1 && !left,
                        jump: true,
                        jump_pressed_this_frame: true,
                        ..default()
                    };
                    for tick in 0..100 {
                        if tick == 37 {
                            *app.world_mut().resource_mut::<GameInput>() = default();
                        }
                        app.update();
                    }
                    assert!(
                        app.world().get::<PlayerState>(id).unwrap().is_grounded,
                        "gap {center}, step {step}"
                    );
                    assert!(
                        feet(&app, id).y >= lower - if step == 0 { 64. } else { 0. },
                        "gap {center}, step {step}"
                    );
                }
                app.world_mut().despawn(id);
            }
        }
    }

    #[test]
    fn ledge_hold_waits_for_input_and_allows_immediate_or_late_kicks() {
        for direction in [-1., 1.] {
            for delay in [0, 3, 8] {
                let (mut app, _) = level_for(Stage::DuskCoast);
                let id = place(&mut app, 144., 288.);
                let anchor = Vec2::new(144., 800.);
                let world = app.world_mut();
                world.get_mut::<LedgeTraversal>(id).unwrap().phase = LedgeTraversalPhase::Hanging {
                    anchor,
                    direction,
                    elapsed_secs: 0.,
                };
                for _ in 0..90 {
                    app.update();
                }
                assert!(app.world().get::<LedgeTraversal>(id).unwrap().is_hanging());
                assert_eq!(feet(&app, id), anchor - Vec2::Y * 30.);
                let away = GameInput {
                    move_right: direction < 0.,
                    move_left: direction > 0.,
                    ..default()
                };
                *app.world_mut().resource_mut::<GameInput>() = away;
                for _ in 0..delay {
                    app.update();
                }
                let mut input = app.world_mut().resource_mut::<GameInput>();
                input.jump = true;
                input.jump_pressed_this_frame = true;
                input.jump_buffer_seconds = 0.15;
                app.update();
                let velocity = app.world().get::<Velocity>(id).unwrap();
                assert_eq!(velocity.y > 0., delay < 8);
                assert!(velocity.x * direction < 0.);
                assert!(!app.world().get::<LedgeTraversal>(id).unwrap().is_active());
                assert_eq!(
                    app.world().resource::<GameStats>().jump_count,
                    u32::from(delay < 8)
                );
                if delay < 8 {
                    app.world_mut().resource_mut::<GameInput>().jump = false;
                    app.update();
                    assert!(app.world().get::<Velocity>(id).unwrap().y <= 260.);
                }
            }
        }
    }

    #[test]
    fn only_a_late_tap_can_buffer_a_jump_off_the_top_of_a_mantle() {
        for tap in [1, 12] {
            let (mut app, _) = level_for(Stage::DuskCoast);
            let id = place(&mut app, 144., 288.);
            app.world_mut().get_mut::<LedgeTraversal>(id).unwrap().phase =
                LedgeTraversalPhase::Climbing {
                    start: Vec2::new(102., 272.),
                    target: Vec2::new(144., 318.),
                    direction: 1.,
                    elapsed_secs: 0.,
                    duration_secs: 0.24,
                };
            for tick in 0..18 {
                if tick == tap {
                    let mut input = app.world_mut().resource_mut::<GameInput>();
                    input.jump_pressed_this_frame = true;
                    input.jump_buffer_seconds = 0.15;
                }
                app.update();
            }
            assert_eq!(
                app.world().resource::<GameStats>().jump_count,
                u32::from(tap == 12)
            );
        }
    }

    #[test]
    fn late_jump_works_once_after_walking_off_a_ledge() {
        let (mut app, _) = level();
        let id = place(&mut app, 1214., 288.);
        app.world_mut().resource_mut::<GameInput>().move_right = true;
        for _ in 0..12 {
            app.update();
        }
        assert!(!app.world().get::<PlayerState>(id).unwrap().is_grounded);
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<GameInput>()
                .jump_pressed_this_frame = true;
            app.update();
        }
        assert!(app.world().get::<Velocity>(id).unwrap().y > 0.);
        assert_eq!(app.world().resource::<GameStats>().jump_count, 1);
    }

    #[test]
    fn release_jump_in_wind_returns_to_ground() {
        let (mut app, _) = level();
        let id = place(&mut app, 164.5 * 32., 352.);
        *app.world_mut().resource_mut::<GameInput>() = GameInput {
            jump: true,
            jump_pressed_this_frame: true,
            ..default()
        };
        for _ in 0..54 {
            app.update();
        }
        assert!(feet(&app, id).y > 580.);
        *app.world_mut().resource_mut::<GameInput>() = default();
        for _ in 0..110 {
            app.update();
        }
        assert_eq!(feet(&app, id).y, 352.);
    }
}

//! Runtime bridge between the authored LDtk level and the existing action game.

use std::collections::{BTreeMap, HashSet};

use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::*;

use crate::{
    components::*,
    events::{DamageEvent, DamageSource},
    states::GameState,
    systems::collision::CollisionBox,
};

const MAP_ENEMY_ACTIVATION_DISTANCE: f32 = 900.0;

type RuntimeGateQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static SkyCombatGate,
        &'static GridCoords,
        Option<&'static Ground>,
        &'static mut Sprite,
    ),
    With<SkyGateVisual>,
>;

fn grid_translation(coords: GridCoords, z: f32) -> Vec3 {
    bevy_ecs_ldtk::utils::grid_coords_to_translation(coords, IVec2::splat(SKY_LEVEL_GRID)).extend(z)
}

fn player_is_inside_arena(player_x: f32, bounds: (f32, f32)) -> bool {
    const ENTRY_MARGIN: f32 = 48.0;
    player_x > bounds.0 + ENTRY_MARGIN && player_x < bounds.1 - ENTRY_MARGIN
}

/// Spawns the LDtk world and the full-map sky treatment once per play session.
pub fn spawn_sky_level_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    existing_world: Query<Entity, With<SkyLevelWorld>>,
    loaded_game_state: Option<Res<crate::systems::ui::LoadedGameState>>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    if !existing_world.is_empty() {
        return;
    }

    runtime.active = true;
    runtime.level_ready = false;
    let loaded_position = loaded_game_state
        .as_deref()
        .filter(|state| state.should_restore)
        .and_then(|state| state.state.as_ref())
        .map(|state| state.player_position);
    runtime.player_initialized = loaded_position.is_some();
    runtime.bounds = Rect::new(0.0, 0.0, SKY_LEVEL_WIDTH, SKY_LEVEL_HEIGHT);
    runtime.start_position = SKY_LEVEL_START;
    runtime.checkpoint_position = SKY_LEVEL_START;
    runtime.checkpoint_id = 0;
    runtime.checkpoint_needs_reconciliation = loaded_position.is_some();

    commands.spawn((
        Sprite::from_image(asset_server.load("images/levels/windheart.png")),
        Transform::from_xyz(0., 0., -50.),
        SkyVista,
        SkyLevelOwned,
    ));

    commands.spawn((
        LdtkWorldBundle {
            ldtk_handle: asset_server.load(SKY_LEVEL_PATH).into(),
            ..default()
        },
        SkyLevelWorld,
        SkyLevelOwned,
    ));
}

#[derive(Component)]
pub struct SkyVista;

pub fn follow_sky_vista(
    cameras: Query<(&Camera, &Transform), Without<SkyVista>>,
    mut vistas: Query<(&mut Sprite, &mut Transform), With<SkyVista>>,
    runtime: Res<SkyLevelRuntime>,
) {
    let (Ok((camera, pose)), Ok((mut art, mut transform))) =
        (cameras.single(), vistas.single_mut())
    else {
        return;
    };
    let Some(view) = camera.logical_viewport_size() else {
        return;
    };
    let source = Vec2::new(1984., 794.);
    let size = source * (view / source).max_element() * 1.12;
    let center = pose.translation.truncate();
    let progress =
        ((center - runtime.bounds.min) / runtime.bounds.size()).clamp(Vec2::ZERO, Vec2::ONE);
    art.custom_size = Some(size);
    transform.translation = (center + (size - view) * (Vec2::splat(0.5) - progress)).extend(-50.);
}

#[derive(Debug)]
pub(crate) struct SkySurface {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub can_drop: bool,
    viaduct: bool,
}

// Only exposed tops are playable. A painted arch has no invisible sides or ceiling.
pub(crate) fn sky_surfaces(cells: &HashSet<GridCoords>) -> Vec<SkySurface> {
    let occupied = |x, y| cells.contains(&GridCoords { x, y });
    let exposed = |x, y| occupied(x, y) && !occupied(x, y + 1);
    let grid = SKY_LEVEL_GRID as f32;
    let mut surfaces = Vec::new();
    for &GridCoords { x, y } in cells {
        if !exposed(x, y) || exposed(x - 1, y) {
            continue;
        }
        let mut end = x + 1;
        while exposed(end, y) {
            end += 1;
        }
        surfaces.push(SkySurface {
            left: x as f32 * grid,
            top: (y + 1) as f32 * grid,
            width: (end - x) as f32 * grid,
            can_drop: (x..end).all(|col| (0..y).any(|row| exposed(col, row))),
            viaduct: occupied(x, y - 2) && occupied(x, y - 1),
        });
    }
    surfaces
}

pub fn build_merged_sky_colliders(
    mut commands: Commands,
    assets: Res<AssetServer>,
    walls: Query<&GridCoords, (With<SkyWallCell>, Without<SkyHazardCell>)>,
    hazards: Query<&GridCoords, With<SkyHazardCell>>,
    winds: Query<&GridCoords, With<SkyWindCell>>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    if runtime.level_ready || walls.is_empty() {
        return;
    }
    let arch = assets.load("images/levels/viaduct.png");
    let shelf = assets.load("images/levels/balcony.png");
    for surface in sky_surfaces(&walls.iter().copied().collect()) {
        let (image, unit, height) = if surface.viaduct {
            (&arch, 128., 126.)
        } else {
            (&shelf, 96., 28.)
        };
        let count = (surface.width / unit).round().max(1.) as usize;
        let span = surface.width / count as f32;
        commands
            .spawn((
                Ground,
                SkyLevelOwned,
                SkyMergedCollider {
                    can_drop: surface.can_drop,
                },
                CollisionBox::new(Vec2::new(surface.width, 8.)),
                Transform::from_xyz(surface.left + surface.width * 0.5, surface.top - 4., -1.),
                Visibility::default(),
            ))
            .with_children(|parent| {
                for i in 0..count {
                    let x = (i as f32 + 0.5) * span - surface.width * 0.5;
                    parent.spawn((
                        Sprite {
                            image: image.clone(),
                            custom_size: Some(Vec2::new(span, height)),
                            ..default()
                        },
                        Transform::from_xyz(x, 4. - height * 0.5, 0.),
                    ));
                }
            });
    }

    for (coords, path) in hazards
        .iter()
        .map(|c| (c, "images/levels/briar.png"))
        .chain(winds.iter().map(|c| (c, "images/levels/updraft.png")))
    {
        commands.spawn((
            SkyLevelOwned,
            Sprite {
                image: assets.load(path),
                custom_size: Some(Vec2::splat(SKY_LEVEL_GRID as f32)),
                ..default()
            },
            Transform::from_translation(grid_translation(*coords, -0.5)),
        ));
    }
    runtime.level_ready = true;
}

pub fn decorate_sky_entities(
    mut commands: Commands,
    assets: Res<AssetServer>,
    checkpoints: Query<Entity, Added<SkyCheckpoint>>,
    goals: Query<Entity, Added<SkyGoal>>,
    gates: Query<(Entity, &SkyCombatGate, &GridCoords), Added<SkyCombatGate>>,
    anchors: Query<(Entity, &SkyClimbAnchor), Added<SkyClimbAnchor>>,
) {
    for (entity, scale) in checkpoints
        .iter()
        .map(|e| (e, 1.))
        .chain(goals.iter().map(|e| (e, 1.7)))
    {
        commands
            .entity(entity)
            .insert(Visibility::default())
            .with_child((
                Sprite {
                    image: assets.load("images/levels/lantern.png"),
                    custom_size: Some(Vec2::new(80., 108.) * scale),
                    ..default()
                },
                Transform::from_xyz(0., 54. * scale - 16., -3.),
            ));
    }
    for (entity, gate, coords) in &gates {
        let mut position = grid_translation(*coords, 0.);
        position.y += (gate.height - SKY_LEVEL_GRID as f32) * 0.5;
        commands.entity(entity).insert((
            Transform::from_translation(position),
            Sprite {
                image: assets.load("images/levels/seal.png"),
                custom_size: Some(Vec2::new(24., gate.height)),
                ..default()
            },
            SkyGateVisual,
        ));
    }
    for (entity, anchor) in &anchors {
        commands
            .entity(entity)
            .insert(Visibility::default())
            .with_child((
                Sprite::from_color(Color::srgb_u8(121, 248, 243), Vec2::new(19., 4.)),
                Transform::from_xyz(anchor.direction * 18., 14., 0.),
            ));
    }
}

pub fn initialize_player_from_ldtk(
    starts: Query<&GridCoords, With<SkyPlayerStart>>,
    mut players: Query<(&mut Transform, &mut Velocity, &mut PlayerState), With<Player>>,
    mut cameras: Query<&mut Transform, (With<Camera>, Without<Player>)>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    if runtime.player_initialized || !runtime.level_ready {
        return;
    }
    let Some(coords) = starts.iter().next() else {
        return;
    };
    let mut spawn = grid_translation(*coords, 1.0);
    spawn.y += 14.0;

    if let Some((mut transform, mut velocity, mut state)) = players.iter_mut().next() {
        transform.translation = spawn;
        velocity.x = 0.0;
        velocity.y = 0.0;
        state.is_grounded = false;
    }
    for mut camera in cameras.iter_mut() {
        camera.translation = Vec3::new(spawn.x + 190.0, spawn.y + 120.0, camera.translation.z);
    }

    runtime.start_position = spawn;
    runtime.checkpoint_position = spawn;
    runtime.player_initialized = true;
}

pub fn activate_map_enemies(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    tuning: Option<Res<crate::resources::GameplayTuning>>,
    players: Query<&Transform, With<Player>>,
    spawns: Query<(Entity, &SkyEnemySpawn, &GridCoords)>,
    surfaces: Query<(&Transform, &CollisionBox), With<SkyMergedCollider>>,
) {
    let Some(player) = players.iter().next() else {
        return;
    };
    let default_tuning = crate::resources::GameplayTuning::default();
    let tuning = tuning.as_deref().unwrap_or(&default_tuning);

    for (entity, spawn, coords) in spawns.iter() {
        let mut position = grid_translation(*coords, 1.3);
        position.y += match spawn.kind {
            SkyEnemyKind::Slime => 6.0,
            SkyEnemyKind::Familiar => 96.0,
            SkyEnemyKind::HeroicSpirit => 39.0,
        };
        if (position.x - player.translation.x).abs() > MAP_ENEMY_ACTIVATION_DISTANCE {
            continue;
        }

        let mut patrol = spawn.patrol_range;
        if spawn.kind != SkyEnemyKind::Familiar {
            let floor = coords.y as f32 * SKY_LEVEL_GRID as f32;
            let Some(bounds) = surfaces
                .iter()
                .map(|(t, c)| c.world_bounds(t.translation))
                .find(|b| b.max.y == floor && b.min.x <= position.x && position.x <= b.max.x)
            else {
                continue;
            };
            let clearance = (position.x - bounds.min.x).min(bounds.max.x - position.x);
            patrol = patrol.min((clearance - 12.).max(0.) * 2.);
        }
        let enemy = crate::systems::enemy::spawn_authored_enemy(
            &mut commands,
            &asset_server,
            position,
            spawn.kind,
            spawn.health_multiplier,
            patrol,
            tuning,
        );
        commands.entity(enemy).insert((
            SkyLevelOwned,
            SkyEncounterEnemy {
                arena: spawn.arena,
                anchor_y: position.y,
            },
        ));
        commands.entity(entity).despawn();
    }
}

pub fn update_combat_gates(
    mut commands: Commands,
    players: Query<&Transform, With<Player>>,
    spawns: Query<&SkyEnemySpawn>,
    enemies: Query<(&SkyEncounterEnemy, &EnemyState), With<Enemy>>,
    mut gates: RuntimeGateQuery,
    mut encounters: ResMut<SkyEncounterState>,
) {
    let Some(player) = players.iter().next() else {
        return;
    };

    let mut arena_bounds = BTreeMap::<i32, (f32, f32)>::new();
    for (_, gate, coords, _, _) in gates.iter_mut() {
        let gate_x = grid_translation(*coords, 0.0).x;
        arena_bounds
            .entry(gate.arena)
            .and_modify(|bounds| {
                bounds.0 = bounds.0.min(gate_x);
                bounds.1 = bounds.1.max(gate_x);
            })
            .or_insert((gate_x, gate_x));
    }

    if let Some(arena) = encounters.active_arena
        && arena_bounds
            .get(&arena)
            .is_none_or(|&(left, right)| !(left..=right).contains(&player.translation.x))
    {
        // A revive or external reposition must never leave the player locked
        // outside a closed arena. Re-entering resumes the same encounter.
        encounters.active_arena = None;
    }

    if encounters.active_arena.is_none() {
        for (&arena, &bounds) in &arena_bounds {
            if player_is_inside_arena(player.translation.x, bounds)
                && !encounters.completed_arenas.contains(&arena)
            {
                encounters.active_arena = Some(arena);
                break;
            }
        }
    }

    if let Some(arena) = encounters.active_arena {
        let pending = spawns.iter().any(|spawn| spawn.arena == arena);
        let alive = enemies
            .iter()
            .any(|(member, state)| member.arena == arena && state.is_alive);
        if !pending && !alive {
            encounters.completed_arenas.insert(arena);
            encounters.active_arena = None;
        }
    }

    for (entity, gate, _, ground, mut sprite) in &mut gates {
        let should_close = encounters.active_arena == Some(gate.arena);
        if should_close {
            sprite.color = Color::WHITE;
            if ground.is_none() {
                commands
                    .entity(entity)
                    .insert((Ground, CollisionBox::new(Vec2::new(24.0, gate.height))));
            }
        } else {
            sprite.color = Color::NONE;
            if ground.is_some() {
                commands.entity(entity).remove::<(Ground, CollisionBox)>();
            }
        }
    }
}

pub fn activate_checkpoints(
    players: Query<&Transform, With<Player>>,
    checkpoints: Query<(&SkyCheckpoint, &GridCoords)>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    let Some(player) = players.iter().next() else {
        return;
    };

    if runtime.checkpoint_needs_reconciliation && !checkpoints.is_empty() {
        let resolved = checkpoints
            .iter()
            .map(|(checkpoint, coords)| {
                let mut position = grid_translation(*coords, 1.0);
                position.y += 14.0;
                (checkpoint.id, position)
            })
            .filter(|(_, position)| position.x <= player.translation.x + 16.0)
            .max_by_key(|(id, _)| *id);
        (runtime.checkpoint_id, runtime.checkpoint_position) =
            resolved.unwrap_or((0, runtime.start_position));
        runtime.checkpoint_needs_reconciliation = false;
    }

    for (checkpoint, coords) in checkpoints.iter() {
        let mut position = grid_translation(*coords, 1.0);
        position.y += 14.0;
        if checkpoint.id > runtime.checkpoint_id && player.translation.x >= position.x {
            runtime.checkpoint_id = checkpoint.id;
            runtime.checkpoint_position = position;
        }
    }
}

pub fn apply_wind_lifts(
    winds: Query<&GridCoords, With<SkyWindCell>>,
    input: Res<crate::systems::input::GameInput>,
    mut players: Query<(&Transform, &mut Velocity, &PlayerState, &LedgeTraversal), With<Player>>,
) {
    // A normal running jump across a wind shaft must keep its trajectory.
    if !input.jump || input.crouch || input.get_horizontal_input() != 0.0 {
        return;
    }
    let Some((player, mut velocity, state, traversal)) = players.iter_mut().next() else {
        return;
    };
    if state.is_grounded || traversal.is_active() {
        return;
    }
    // Use the cell underfoot. A head brushing the bottom of the wind column
    // during a recovery jump should not launch the player off the shelf.
    let feet =
        player.translation.truncate() - Vec2::Y * crate::resources::GameConfig::PLAYER_SIZE.y * 0.5;
    let cell = (feet / SKY_LEVEL_GRID as f32).floor().as_ivec2();
    if winds.iter().any(|c| c.x == cell.x && c.y == cell.y) {
        velocity.y = velocity.y.max(315.);
    }
}

pub fn damage_sky_hazards(
    hazards: Query<&GridCoords, With<SkyHazardCell>>,
    players: Query<(Entity, &Transform, &CollisionBox), With<Player>>,
    mut damage_writer: MessageWriter<DamageEvent>,
) {
    let Some((player_entity, player, collision)) = players.iter().next() else {
        return;
    };
    let body = collision.world_bounds(player.translation);
    for coords in hazards.iter() {
        let spikes = Rect::from_center_size(
            grid_translation(*coords, 0.).truncate(),
            Vec2::new(24., 26.),
        );
        if !body.intersect(spikes).is_empty() {
            damage_writer.write(DamageEvent {
                target: player_entity,
                amount: 24.0,
                source: DamageSource::EnemyContact,
            });
            break;
        }
    }
}

pub fn detect_sky_goal(
    goals: Query<&GridCoords, With<SkyGoal>>,
    players: Query<&Transform, With<Player>>,
    encounters: Res<SkyEncounterState>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !encounters.completed_arenas.contains(&3) {
        return;
    }
    let Some(player) = players.iter().next() else {
        return;
    };
    for coords in goals.iter() {
        let mut goal = grid_translation(*coords, 0.0);
        goal.y += 48.0;
        if player.translation.truncate().distance(goal.truncate()) < 96.0 {
            NextState::set_if_neq(&mut next_state, GameState::Victory);
            break;
        }
    }
}

pub fn setup_victory_ui(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("fonts/FiraSans-Bold.ttf");
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.10, 0.17, 0.76)),
            SkyVictoryUi,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SKY CITY LIBERATED"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(54.0),
                    ..default()
                },
                TextColor(Color::srgb(0.80, 0.96, 1.0)),
            ));
            parent.spawn((
                Text::new("Windheart Sanctuary · Complete"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.82, 0.42)),
            ));
            parent.spawn((
                Text::new("Press Enter or M to return to the menu"),
                TextFont {
                    font: font.into(),
                    font_size: FontSize::Px(22.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}

pub fn handle_victory_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keyboard.just_pressed(KeyCode::Enter) || keyboard.just_pressed(KeyCode::KeyM) {
        NextState::set_if_neq(&mut next_state, GameState::Menu);
    }
}

pub fn cleanup_victory_ui(mut commands: Commands, query: Query<Entity, With<SkyVictoryUi>>) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
}

pub fn cleanup_sky_level(
    mut commands: Commands,
    query: Query<Entity, With<SkyLevelOwned>>,
    mut runtime: ResMut<SkyLevelRuntime>,
    mut encounters: ResMut<SkyEncounterState>,
) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
    *runtime = SkyLevelRuntime::default();
    *encounters = SkyEncounterState::default();
}

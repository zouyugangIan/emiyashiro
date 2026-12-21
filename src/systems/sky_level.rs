//! Runtime bridge between the authored LDtk level and the existing action game.

pub mod ascent;

use std::collections::{BTreeMap, HashSet};

use super::boss::{Arena, BossPart, Deployed, Duel};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::*;

use crate::{
    components::*,
    states::GameState,
    systems::{
        attack_modules::ReferenceAttackModulePreview,
        collision::CollisionBox,
        combat::{AttackReferenceActionVfx, EnemyProjectile, KnifeSlash, PendingKnifeAttack},
    },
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

pub(super) fn grid_translation(coords: GridCoords, z: f32) -> Vec3 {
    bevy_ecs_ldtk::utils::grid_coords_to_translation(coords, IVec2::splat(SKY_LEVEL_GRID)).extend(z)
}

/// The menu remembers its selection independently of the last save loaded.
#[derive(Resource, Default)]
pub struct StageSelection(pub Stage);

pub fn begin_campaign(
    choice: Res<StageSelection>,
    mut runtime: ResMut<SkyLevelRuntime>,
    online: Option<Res<super::network::OnlineRun>>,
) {
    if runtime.ascent.is_some() {
        runtime.stage = Stage::RedCanyon;
        runtime.voyage = Voyage::default();
        return;
    }
    runtime.stage = choice.0;
    runtime.voyage = if runtime.boss_practice.is_some() {
        Voyage::practice(choice.0)
    } else {
        Voyage {
            id: chrono::Utc::now().timestamp_micros(),
            learned: online.is_none().then(default),
            ..default()
        }
    };
}

pub fn advance_stage(mut runtime: ResMut<SkyLevelRuntime>) {
    if let Some(next) = runtime.stage.next() {
        runtime.stage = next;
        runtime.voyage.boon = None;
    }
}

pub fn restoring_save(loaded: Res<crate::systems::ui::LoadedGameState>) -> bool {
    loaded.should_restore && loaded.state.is_some()
}

pub fn simulation_ready(runtime: Option<Res<SkyLevelRuntime>>) -> bool {
    runtime.is_none_or(|r| r.ready())
}

/// Pause/resume and revival keep the world. A load (even into the same map)
/// explicitly unloads it before this system runs.
pub fn spawn_sky_level_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    existing_world: Query<Entity, With<SkyLevelWorld>>,
    mut loaded: ResMut<crate::systems::ui::LoadedGameState>,
    mut runtime: ResMut<SkyLevelRuntime>,
    mut encounters: ResMut<SkyEncounterState>,
) {
    if !existing_world.is_empty() {
        return;
    }
    runtime.visiting = loaded.visit.take();
    if let Some(state) = loaded.state.as_ref().filter(|_| loaded.should_restore) {
        runtime.voyage = state.voyage.clone().unwrap_or_default();
        if let Some(progress) = &state.campaign {
            runtime.stage = progress.stage;
            runtime.resume_checkpoint = Some(progress.checkpoint_id);
            encounters
                .completed_arenas
                .clone_from(&progress.completed_arenas);
        } else {
            runtime.stage = Stage::SkyCityOfWinds;
            // Legacy manual saves include a live position. The old statistics-only
            // autosave has zero coordinates and must use the authored start.
            if state.player_position != Vec3::ZERO {
                runtime.player_initialized = true;
                runtime.checkpoint_needs_reconciliation = true;
            }
        }
    }
    let stage = runtime.stage;
    runtime.voyage.arrive(stage);
    runtime.mirror_run = runtime.visiting.is_some()
        && runtime.resume_checkpoint == Some(0)
        && stage == Stage::DuskCoast
        && runtime.voyage.found.len() == Relic::ALL.len();
    let spec = stage.spec();
    runtime.loading = LoadPhase::Waiting;
    commands.insert_resource(super::boss::practice::Attempt::default());
    commands.insert_resource(super::tide::Tide::for_stage(stage));
    commands.insert_resource(super::tide::Art::load(
        &asset_server,
        stage,
        runtime.ascent.is_none(),
    ));
    // Start the actual landing surfaces alongside the map, before large combat
    // atlases and music. Keep them alive until LDtk has emitted its wall cells.
    commands.insert_resource(PlatformArt {
        arch: asset_server.load("images/levels/viaduct.png"),
        shelf: asset_server.load("images/levels/folk/ledges.png"),
    });
    commands.spawn((
        Sprite::from_image(asset_server.load(spec.vista)),
        Transform::from_xyz(0., 0., -50.),
        SkyVista,
        SkyLevelOwned,
    ));
    if runtime.ascent.is_some() {
        ascent::build(&mut commands, &mut runtime);
        ascent::gifts::build(&mut commands, &asset_server);
        return;
    }
    super::tide::lessons::place(&mut commands, &runtime, &asset_server);
    commands.spawn((
        LdtkWorldBundle {
            ldtk_handle: asset_server.load(spec.map).into(),
            ..default()
        },
        SkyLevelWorld,
        SkyLevelOwned,
    ));
}

#[derive(Component)]
pub struct SkyVista;

pub fn follow_sky_vista(
    cameras: Query<(&Projection, &Transform), Without<SkyVista>>,
    mut vistas: Query<(&mut Sprite, &mut Transform), With<SkyVista>>,
    runtime: Res<SkyLevelRuntime>,
    images: Res<Assets<Image>>,
) {
    let (Ok((Projection::Orthographic(camera), pose)), Ok((mut art, mut transform))) =
        (cameras.single(), vistas.single_mut())
    else {
        return;
    };
    let view = camera.area.size();
    let Some(image) = images.get(&art.image) else {
        return;
    };
    let source = image.size_f32();
    let size = source * (view / source).max_element() * 1.035;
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

#[derive(Resource)]
pub struct PlatformArt {
    arch: Handle<Image>,
    shelf: Handle<Image>,
}

pub fn build_merged_sky_colliders(
    mut commands: Commands,
    art: Res<PlatformArt>,
    (assets, decor): (Res<AssetServer>, Option<Res<super::tide::Art>>),
    walls: Query<&GridCoords, (With<SkyWallCell>, Without<SkyHazardCell>)>,
    hazards: Query<&GridCoords, With<SkyHazardCell>>,
    winds: Query<&GridCoords, With<SkyWindCell>>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    if runtime.level_ready || walls.is_empty() {
        return;
    }
    let accent = runtime.stage.spec().accent;
    for mut surface in sky_surfaces(&walls.iter().copied().collect()) {
        if runtime.ascent.is_some() && surface.width == runtime.bounds.width() {
            surface.viaduct = true;
            surface.can_drop = false;
        }
        let (image, unit, height) = if surface.viaduct {
            (&art.arch, 128., 126.)
        } else {
            (&art.shelf, 196., 40.)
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
                // The stripe follows the same merged span as the landing test.
                let thickness = if surface.can_drop { 4. } else { 2. };
                parent.spawn((
                    Sprite::from_color(accent, Vec2::new(surface.width, thickness)),
                    Transform::from_xyz(0., 4. - thickness * 0.5, 0.4),
                ));
                for i in 0..count {
                    let x = (i as f32 + 0.5) * span - surface.width * 0.5;
                    if surface.viaduct
                        && i % 3 == 1
                        && let Some(art) = decor.as_ref()
                    {
                        let n = runtime.stage.number() - 1;
                        let origin =
                            Vec2::new((n % 3) as f32 * 512., if n < 3 { 43. } else { 509. });
                        parent.spawn((
                            Sprite {
                                image: art.brackets.clone(),
                                rect: Some(Rect::from_corners(
                                    origin,
                                    origin + Vec2::new(512., 468.),
                                )),
                                custom_size: Some(Vec2::new(101., 92.)),
                                ..default()
                            },
                            Transform::from_xyz(x, 4. - 60., 0.2),
                        ));
                    }
                    let crop = if surface.viaduct {
                        None
                    } else {
                        let [l, t, r, b] = [
                            [32., 145., 738., 294.],
                            [796., 145., 1507., 282.],
                            [28., 444., 741., 612.],
                            [796., 445., 1509., 624.],
                            [28., 748., 741., 911.],
                            [795., 746., 1510., 930.],
                        ][runtime.stage.number() - 1];
                        Some(Rect::new(l, t, r, b))
                    };
                    parent.spawn((
                        Sprite {
                            image: image.clone(),
                            rect: crop,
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
        .filter(|_| runtime.stage != Stage::TidalStation)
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
    checkpoints: Query<(Entity, &SkyCheckpoint), Added<SkyCheckpoint>>,
    goals: Query<Entity, Added<SkyGoal>>,
    gates: Query<(Entity, &SkyCombatGate, &GridCoords), Added<SkyCombatGate>>,
    anchors: Query<(Entity, &SkyClimbAnchor), Added<SkyClimbAnchor>>,
) {
    for (entity, scale, id) in checkpoints
        .iter()
        .map(|(e, lamp)| (e, 1., Some(lamp.id)))
        .chain(goals.iter().map(|e| (e, 1.7, None)))
    {
        commands.entity(entity).insert(Visibility::default());
        let mut light = commands.spawn((
            ChildOf(entity),
            Sprite {
                image: assets.load("images/levels/lantern.png"),
                custom_size: Some(Vec2::new(80., 108.) * scale),
                ..default()
            },
            Transform::from_xyz(0., 54. * scale - 16., -3.),
        ));
        if let Some(id) = id {
            light.insert(Lantern(id));
        }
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

fn standing_position(coords: GridCoords) -> Vec3 {
    let mut position = grid_translation(coords, 1.);
    position.y += (crate::GameConfig::PLAYER_SIZE.y - SKY_LEVEL_GRID as f32) * 0.5;
    position
}

pub fn initialize_player_from_ldtk(
    starts: Query<&GridCoords, With<SkyPlayerStart>>,
    checkpoints: Query<(&SkyCheckpoint, &GridCoords)>,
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
    let Ok((mut transform, mut velocity, mut state)) = players.single_mut() else {
        return;
    };
    let start = standing_position(*coords);
    // Resolve the final lantern from the authored route, including maps
    // where its column and the boss entrance differ from the first stage.
    let lantern = if runtime.boss_practice.is_some() {
        let Some(last) = checkpoints.iter().max_by_key(|(_, cell)| cell.x) else {
            return;
        };
        Some(last)
    } else {
        runtime.resume_checkpoint.take().and_then(|id| {
            checkpoints
                .iter()
                .find(|(checkpoint, _)| checkpoint.id == id)
        })
    };
    let spawn = if let Some((checkpoint, cell)) = lantern {
        runtime.checkpoint_id = checkpoint.id;
        standing_position(*cell)
    } else {
        start
    };
    transform.translation = spawn;
    *velocity = Velocity::new(0., 0.);
    *state = PlayerState::new(false, false);
    for mut camera in cameras.iter_mut() {
        camera.translation = Vec3::new(spawn.x + 190.0, spawn.y + 120.0, camera.translation.z);
    }

    runtime.start_position = start;
    runtime.checkpoint_position = spawn;
    runtime.player_initialized = true;
}

#[derive(SystemParam)]
pub struct SpawnContext<'w, 's> {
    gates: Query<'w, 's, (&'static SkyCombatGate, &'static GridCoords)>,
    runtime: Res<'w, SkyLevelRuntime>,
    encounters: Res<'w, SkyEncounterState>,
    surfaces: Query<'w, 's, (&'static Transform, &'static CollisionBox), With<SkyMergedCollider>>,
}

impl SpawnContext<'_, '_> {
    fn boss_arena(&self) -> Option<Arena> {
        let mut edges = self
            .gates
            .iter()
            .filter(|(gate, _)| gate.arena == BOSS_ARENA)
            .map(|(_, cell)| grid_translation(*cell, 0.));
        let (a, b) = (edges.next()?, edges.next()?);
        Some(Arena {
            left: a.x.min(b.x),
            right: a.x.max(b.x),
            floor: a.y - SKY_LEVEL_GRID as f32 * 0.5,
        })
    }
}

pub fn activate_map_enemies(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    tuning: Option<Res<crate::resources::GameplayTuning>>,
    players: Query<&Transform, With<Player>>,
    spawns: Query<(Entity, &SkyEnemySpawn, &GridCoords), Without<Deployed>>,
    context: SpawnContext,
) {
    let Some(player) = players.iter().next() else {
        return;
    };
    let default_tuning = crate::resources::GameplayTuning::default();
    let tuning = tuning.as_deref().unwrap_or(&default_tuning);

    let encounters = &context.encounters;
    let arena = context
        .boss_arena()
        .filter(|_| encounters.active_arena == Some(BOSS_ARENA));
    for (entity, spawn, coords) in spawns.iter() {
        if encounters.completed_arenas.contains(&spawn.arena) {
            commands.entity(entity).insert(Deployed);
            continue;
        }
        let boss = spawn.arena == BOSS_ARENA;
        if (boss && arena.is_none()) || (!boss && context.runtime.boss_practice.is_some()) {
            continue;
        }
        let mut position = grid_translation(*coords, 1.3);
        let kind = EnemyType::from(spawn.kind);
        let half = kind.footprint() * 0.5;
        let floor = coords.y as f32 * SKY_LEVEL_GRID as f32;
        if !boss {
            position.y = floor + half.y + if kind == EnemyType::Familiar { 96. } else { 0. };
        }
        if (position.x - player.translation.x).abs() > MAP_ENEMY_ACTIVATION_DISTANCE {
            continue;
        }

        let mut patrol = spawn.patrol_range;
        if kind != EnemyType::Familiar {
            let Some(bounds) = context
                .surfaces
                .iter()
                .map(|(t, c)| c.world_bounds(t.translation))
                .find(|b| b.max.y == floor && b.min.x <= position.x && position.x <= b.max.x)
            else {
                continue;
            };
            let clearance = (position.x - bounds.min.x).min(bounds.max.x - position.x);
            patrol = patrol.min((clearance - half.x).max(0.) * 2.);
        }
        let part = if spawn.kind == SkyEnemyKind::Slime {
            BossPart::Ward
        } else {
            BossPart::Core
        };
        let start = context.runtime.boss_practice.unwrap_or_default();
        if boss && start == PracticeStart::PhaseTwo && part == BossPart::Ward {
            // A real second phase has already lost the ward. Retire its placement
            // too, so the encounter never waits for a phantom second target.
            commands.entity(entity).insert(Deployed);
            continue;
        }
        let stage = context.runtime.stage;
        let outfit = arena
            .filter(|_| boss)
            .map(|bounds| super::boss::costume(&asset_server, stage, part, bounds, &mut position));
        let enemy = crate::systems::enemy::spawn_authored_enemy(
            &mut commands,
            &asset_server,
            position,
            kind,
            spawn.health_multiplier,
            patrol,
            tuning,
        );
        commands.entity(enemy).insert((
            SkyLevelOwned,
            SkyEncounterEnemy {
                stage,
                arena: spawn.arena,
                anchor_y: position.y,
            },
        ));
        // Retain every authored placement so reviving cannot lose a defeated
        // enemy, or create a second copy of one that was still alive.
        commands.entity(entity).insert(Deployed);
        if let Some((sprite, body)) = outfit {
            commands.entity(enemy).insert((part, sprite, body));
            if let Some(bounds) = arena
                && part == BossPart::Core
            {
                commands.entity(enemy).insert(Duel::at_start(
                    stage,
                    bounds,
                    position.truncate(),
                    player.translation.truncate(),
                    start,
                ));
                if start == PracticeStart::PhaseTwo {
                    commands
                        .entity(enemy)
                        .entry::<EnemyState>()
                        .and_modify(|mut state| {
                            state.health = (state.max_health / 2).max(1);
                        });
                }
            }
        }
    }
}

pub fn update_combat_gates(
    mut commands: Commands,
    players: Query<&Transform, With<Player>>,
    spawns: Query<(&SkyEnemySpawn, Option<&GridCoords>), Without<Deployed>>,
    enemies: Query<(&SkyEncounterEnemy, &EnemyState, Option<&Transform>), With<Enemy>>,
    mut gates: RuntimeGateQuery,
    mut encounters: ResMut<SkyEncounterState>,
) {
    let Some(player) = players.iter().next() else {
        return;
    };

    // LDtk instantiates one static level at a time. The route is discarded
    // with the encounter state on a load, stage change or return to menu.
    if encounters.route.is_empty() {
        let mut spans = BTreeMap::new();
        for (_, gate, coords, _, _) in &gates {
            let x = grid_translation(*coords, 0.).x;
            let span = spans.entry(gate.arena).or_insert(ArenaSpan {
                id: gate.arena,
                left: x,
                right: x,
            });
            span.left = span.left.min(x);
            span.right = span.right.max(x);
        }
        let mut route: Vec<_> = spans.into_values().collect();
        route.sort_by(|a, b| a.left.total_cmp(&b.left));
        encounters.route = route;
    }

    // Only apply the entry margin when closing a gate. A player backing
    // against a closed gate is still inside, a revived player outside is not.
    let x = player.translation.x;
    let active = encounters
        .route
        .iter()
        .find(|span| {
            if encounters.active_arena == Some(span.id) {
                (span.left..=span.right).contains(&x)
            } else {
                const MARGIN: f32 = 48.;
                x > span.left + MARGIN
                    && x < span.right - MARGIN
                    && !encounters.completed_arenas.contains(&span.id)
            }
        })
        .map(|span| span.id);

    let mut remaining = ArenaTargets::default();
    if let Some(arena) = active {
        let pending = spawns
            .iter()
            .filter(|(spawn, _)| spawn.arena == arena)
            .map(|(_, cell)| cell.map(|c| grid_translation(*c, 0.)));
        let alive = enemies
            .iter()
            .filter(|(member, state, _)| member.arena == arena && state.is_alive)
            .map(|(_, _, pose)| pose.map(|p| p.translation));
        for target in pending.chain(alive) {
            let offset = target.unwrap_or(player.translation) - player.translation;
            if offset.x < -24. {
                remaining.left += 1;
            } else if offset.x > 24. {
                remaining.right += 1;
            } else {
                remaining.nearby += 1;
            }
            if offset.y > 72. {
                remaining.above += 1;
            } else if offset.y < -72. {
                remaining.below += 1;
            }
        }
        if remaining.total() == 0 {
            encounters.completed_arenas.insert(arena);
        }
    }
    let locked = active.filter(|_| remaining.total() > 0);
    if encounters.active_arena != locked || encounters.remaining != remaining {
        encounters.active_arena = locked;
        encounters.remaining = remaining;
    }

    for (entity, gate, _, ground, mut sprite) in &mut gates {
        let should_close = encounters.active_arena == Some(gate.arena);
        if should_close {
            if sprite.color != Color::WHITE {
                sprite.color = Color::WHITE;
            }
            if ground.is_none() {
                commands
                    .entity(entity)
                    .insert((Ground, CollisionBox::new(Vec2::new(24.0, gate.height))));
            }
        } else {
            if sprite.color != Color::NONE {
                sprite.color = Color::NONE;
            }
            if ground.is_some() {
                commands.entity(entity).remove::<(Ground, CollisionBox)>();
            }
        }
    }
}

pub fn activate_checkpoints(
    mut commands: Commands,
    mut players: Query<(&Transform, Option<&mut Health>), With<Player>>,
    checkpoints: Query<(&SkyCheckpoint, &GridCoords)>,
    mut runtime: ResMut<SkyLevelRuntime>,
) {
    if runtime.ascent.is_some() {
        return;
    }
    let Ok((player, health)) = players.single_mut() else {
        return;
    };
    if health.as_ref().is_some_and(|hp| hp.is_dead()) {
        return;
    }

    if runtime.checkpoint_needs_reconciliation && !checkpoints.is_empty() {
        let resolved = checkpoints
            .iter()
            .map(|(checkpoint, coords)| (checkpoint.id, standing_position(*coords)))
            .filter(|(_, position)| position.x <= player.translation.x + 16.0)
            .max_by_key(|(id, _)| *id);
        (runtime.checkpoint_id, runtime.checkpoint_position) =
            resolved.unwrap_or((0, runtime.start_position));
        runtime.checkpoint_needs_reconciliation = false;
    }

    let Some((lamp, coords)) = checkpoints
        .iter()
        .filter(|(_, c)| grid_translation(**c, 0.).x <= player.translation.x)
        .max_by_key(|(lamp, _)| lamp.id)
    else {
        return;
    };
    if lamp.id < runtime.checkpoint_id
        || (lamp.id == runtime.checkpoint_id
            && runtime.checkpoint_position != runtime.start_position)
    {
        return;
    }
    runtime.checkpoint_id = lamp.id;
    runtime.checkpoint_position = standing_position(*coords);
    runtime.lantern_lit_at = Some(runtime.elapsed_ticks);
    if let Some(mut hp) = health {
        hp.heal(25.);
    }
    commands.spawn(AudioTrigger::new(SoundType::Jump));
}

#[derive(Component)]
pub struct Lantern(i32);

pub fn animate_lanterns(
    level: Res<SkyLevelRuntime>,
    mut lamps: Query<(&Lantern, &mut Sprite, &mut Transform)>,
    mut lines: Gizmos,
) {
    let elapsed = level
        .lantern_lit_at
        .map(|tick| level.elapsed_ticks.wrapping_sub(tick));
    let progress = elapsed.unwrap_or(72).min(72) as f32 / 72.;
    let lit = level.ascent.is_some() || level.checkpoint_position != level.start_position;
    for (lamp, mut sprite, mut pose) in &mut lamps {
        let current = lamp.0 == level.checkpoint_id && lit;
        sprite.color = if current || lamp.0 < level.checkpoint_id {
            Color::WHITE
        } else {
            Color::srgba(0.55, 0.72, 0.92, 0.66)
        };
        let pulse = if current {
            (progress * std::f32::consts::PI).sin()
        } else {
            0.
        };
        pose.scale = Vec3::splat(1. + 0.32 * pulse);
        pose.translation.y = 38. + 18. * pulse;
    }
    if progress >= 1. {
        return;
    }
    let center = level.checkpoint_position.truncate() + Vec2::Y * 41.;
    let glow = Color::srgba(1., 0.83, 0.35, 1. - progress);
    let light = Color::srgba(1., 0.99, 0.88, 1. - progress * progress);
    let radius = 16. + 94. * (1. - (1. - progress).powi(3));
    lines.circle_2d(center, radius, glow);
    lines.circle_2d(center, radius * 0.76, light);
    for i in 0..16 {
        let ray = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16. + progress);
        let spark =
            center + ray * radius * (0.8 + (i % 3) as f32 * 0.23) + Vec2::Y * progress * 48.;
        let d = 7. * (1. - progress);
        lines.line_2d(spark - Vec2::Y * d, spark + Vec2::Y * d, light);
        lines.line_2d(spark - Vec2::X * d * 0.6, spark + Vec2::X * d * 0.6, glow);
    }
}

pub fn apply_wind_lifts(
    winds: Query<&GridCoords, With<SkyWindCell>>,
    duels: Query<&Duel>,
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
    if winds.iter().any(|c| c.x == cell.x && c.y == cell.y)
        && !duels.iter().any(|duel| duel.wind_sealed(feet.x))
    {
        velocity.y = velocity.y.max(315.);
    }
}

pub fn detect_sky_goal(
    runtime: Res<SkyLevelRuntime>,
    goals: Query<&GridCoords, With<SkyGoal>>,
    players: Query<&Transform, With<Player>>,
    encounters: Res<SkyEncounterState>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !encounters.completed_arenas.contains(&BOSS_ARENA)
        || !matches!(*next_state, NextState::Unchanged)
    {
        return;
    }
    if runtime.visiting.is_some() {
        return;
    }
    if runtime.boss_practice.is_some() {
        NextState::set_if_neq(&mut next_state, GameState::Victory);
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

pub fn setup_victory_ui(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    runtime: Res<SkyLevelRuntime>,
    stats: Res<crate::GameStats>,
    attempt: Option<Res<super::boss::practice::Attempt>>,
    input: crate::systems::input::MenuInput,
) {
    let stage = runtime.stage;
    let (accept, menu, retry) = if input.pad_prompts() {
        ("South", "Select", "South")
    } else {
        ("Enter", "M", "Enter or R")
    };
    let (heading, prompt) = match (runtime.boss_practice, stage.next()) {
        _ if runtime.ascent.is_some() => (
            "SUMMIT REACHED",
            format!("{retry}   /   Climb again       {menu}   /   Menu"),
        ),
        (Some(start), _) => (
            if start == PracticeStart::PhaseTwo {
                "PHASE II CLEAR"
            } else {
                "PRACTICE CLEAR"
            },
            format!("{retry}   /   Rematch        {menu}   /   Menu"),
        ),
        (None, Some(next)) => (
            "STAGE CLEAR",
            format!(
                "{accept}   /   Next   ·   {}        {menu}   /   Menu",
                next.spec().title
            ),
        ),
        (None, None) => (
            "CAMPAIGN COMPLETE",
            format!("{accept} or {menu}   /   Return to menu"),
        ),
    };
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
                Text::new(heading),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(54.0),
                    ..default()
                },
                TextColor(Color::srgb(0.80, 0.96, 1.0)),
            ));
            let practice = attempt
                .as_deref()
                .filter(|_| runtime.boss_practice.is_some());
            let result = if let Some(run) = &runtime.ascent {
                run.summary()
            } else if let Some(run) = practice {
                format!("{}      ·      {}", stage.spec().boss, run.caption())
            } else {
                format!(
                    "{:02}   /   {}      ·      {:02}m {:02}s      ·      {} jumps",
                    stage.number(),
                    stage.spec().title,
                    stats.play_time as u32 / 60,
                    stats.play_time as u32 % 60,
                    stats.jump_count
                )
            };
            parent.spawn((
                Text::new(result),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.82, 0.42)),
            ));
            if let Some(run) = runtime.ascent.as_ref() {
                parent.spawn((
                    Text::new(run.kit()),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(20.),
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.94, 0.90)),
                ));
            }
            if let Some(summary) = practice.and_then(|run| run.summary.as_deref()) {
                parent.spawn((
                    Text::new(summary),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(20.),
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.94, 0.90)),
                ));
            }
            parent.spawn((
                Text::new(prompt),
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
    mut runtime: ResMut<SkyLevelRuntime>,
    input: crate::systems::input::MenuInput,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let confirm = input.edge(KeyCode::Enter, GamepadButton::South);
    if runtime.ascent.is_some() && (confirm || input.key(KeyCode::KeyR)) {
        runtime.ascent = Some(default());
        runtime.checkpoint_id = 0;
        runtime.checkpoint_position = runtime.start_position;
        runtime.elapsed_ticks = 0;
        runtime.lantern_lit_at = None;
        next_state.set(GameState::Reviving);
    } else if runtime.boss_practice.is_some() && (confirm || input.key(KeyCode::KeyR)) {
        NextState::set_if_neq(&mut next_state, GameState::Reviving);
    } else if confirm && runtime.stage.next().is_some() {
        NextState::set_if_neq(&mut next_state, GameState::Playing);
    } else if confirm || input.edge(KeyCode::KeyM, GamepadButton::Select) {
        NextState::set_if_neq(&mut next_state, GameState::Menu);
    }
}

pub fn cleanup_victory_ui(mut commands: Commands, query: Query<Entity, With<SkyVictoryUi>>) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
}

type CombatEffect = Or<(
    With<Projectile>,
    With<EnemyProjectile>,
    With<KnifeSlash>,
    With<PendingKnifeAttack>,
    With<AttackReferenceActionVfx>,
    With<ReferenceAttackModulePreview>,
    With<AudioTrigger>,
    With<super::bow::ArcFlash>,
    With<super::tide::Cue>,
    With<super::tide::Effect>,
)>;

pub fn clear_combat_effects(
    mut commands: Commands,
    mut runtime: ResMut<SkyLevelRuntime>,
    effects: Query<Entity, CombatEffect>,
    players: Query<Entity, With<Player>>,
) {
    commands.insert_resource(super::boss::practice::Attempt::default());
    commands.insert_resource(super::tide::Tide::for_stage(runtime.stage));
    let leg = runtime.checkpoint_id;
    if let Some(run) = &mut runtime.ascent {
        if run.ticks != 0 {
            run.retries += 1;
        }
        run.reset_chamber();
        // Drop the current chamber’s rewards. Earlier landings are banked.
        run.embers &= (1 << (leg * 3)) - 1;
    }
    for player in &players {
        // A new animation component also resets the buffered combo on the next input tick.
        commands
            .entity(player)
            .remove::<(
                AttackMomentum,
                AttackAnimationState,
                super::combat::action::Action,
            )>()
            .insert(AttackAnimationState::default());
    }
    for entity in &effects {
        commands.entity(entity).despawn();
    }
}

pub fn cleanup_sky_level(
    mut commands: Commands,
    query: Query<Entity, Or<(With<SkyLevelOwned>, CombatEffect)>>,
    mut runtime: ResMut<SkyLevelRuntime>,
    mut encounters: ResMut<SkyEncounterState>,
) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
    *runtime = SkyLevelRuntime {
        stage: runtime.stage,
        voyage: if runtime.boss_practice.is_some() || runtime.ascent.is_some() {
            Voyage::default()
        } else {
            std::mem::take(&mut runtime.voyage)
        },
        ..default()
    };
    *encounters = SkyEncounterState::default();
}

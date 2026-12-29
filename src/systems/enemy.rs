//! 敌人系统

use super::boss::OrdinaryEnemy;
use crate::components::*;
use crate::resources::{EnemyArchetypeTuning, EnemyDirectorTuning, GameConfig, GameplayTuning};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

mod bestiary;
mod folk;
pub use bestiary::update_enemy_telegraph_visuals;
const ENEMY_RETIRE_BEHIND_DISTANCE: f32 = 96.0;

type EnemyPatrolQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static EnemyType,
        &'static mut Transform,
        &'static mut EnemyState,
        &'static mut Velocity,
        Option<&'static crate::components::SkyEncounterEnemy>,
    ),
    OrdinaryEnemy,
>;
type EnemyRangedQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static EnemyType,
        &'static Transform,
        &'static mut EnemyState,
        Option<&'static crate::components::SkyEncounterEnemy>,
    ),
    OrdinaryEnemy,
>;

#[derive(Clone, Copy)]
struct EnemyArchetype {
    enemy_type: EnemyType,
    health: i32,
    patrol_range: f32,
    base_speed: f32,
    contact_damage: f32,
    spawn_y_offset: f32,
}

fn enemy_type_for_roll(roll: f32, tuning: &EnemyDirectorTuning) -> EnemyType {
    let slime = tuning.spawn_weights.slime.max(0.0);
    let familiar = tuning.spawn_weights.familiar.max(0.0);
    let heroic = tuning.spawn_weights.heroic_spirit.max(0.0);
    let sum = (slime + familiar + heroic).max(f32::EPSILON);

    let slime_threshold = slime / sum;
    let familiar_threshold = slime_threshold + familiar / sum;

    if roll < slime_threshold {
        EnemyType::Slime
    } else if roll < familiar_threshold {
        EnemyType::Familiar
    } else {
        EnemyType::EnemyHeroicSpirit
    }
}

fn enemy_archetype(enemy_type: EnemyType, tuning: &EnemyDirectorTuning) -> EnemyArchetype {
    let profile: &EnemyArchetypeTuning = match enemy_type {
        EnemyType::Slime => &tuning.slime,
        EnemyType::Familiar => &tuning.familiar,
        EnemyType::EnemyHeroicSpirit => &tuning.heroic_spirit,
    };

    EnemyArchetype {
        enemy_type,
        health: profile.health.max(1),
        patrol_range: profile.patrol_range.max(40.0),
        base_speed: profile.base_speed.max(10.0),
        contact_damage: profile.contact_damage.max(1.0),
        spawn_y_offset: profile.spawn_y_offset,
    }
}

fn enemy_has_passed_player(enemy_x: f32, player_x: f32) -> bool {
    enemy_x < player_x - ENEMY_RETIRE_BEHIND_DISTANCE
}

fn spawn_enemy(
    commands: &mut Commands,
    assets: &AssetServer,
    kind: EnemyType,
    position: Vec3,
    state: EnemyState,
) -> Entity {
    commands
        .spawn((
            kind.sprite(assets),
            Transform::from_translation(position),
            Enemy,
            kind,
            state,
            Velocity { x: 0., y: 0. },
            crate::systems::collision::CollisionBox::new(kind.footprint()),
        ))
        .id()
}

/// Spawns an enemy from an authored LDtk placement instead of the endless runner director.
pub fn spawn_authored_enemy(
    commands: &mut Commands,
    asset_server: &AssetServer,
    position: Vec3,
    enemy_type: EnemyType,
    health_multiplier: f32,
    patrol_range: f32,
    tuning: &GameplayTuning,
) -> Entity {
    let archetype = enemy_archetype(enemy_type, &tuning.enemies);
    let health = ((archetype.health as f32 * health_multiplier.max(0.25)).round() as i32).max(1);
    let mut enemy_state = EnemyState::new(health, patrol_range)
        .with_spawn_origin(position.x)
        .with_movement(
            archetype.base_speed,
            archetype.contact_damage,
            position.x * 0.013,
        );

    // A narrow authored ledge may have less room than the director minimum.
    enemy_state.patrol_right = patrol_range.max(0.) * 0.5;
    enemy_state.patrol_left = -enemy_state.patrol_right;
    spawn_enemy(commands, asset_server, enemy_type, position, enemy_state)
}

/// 根据导演配置生成敌人。
#[derive(SystemParam)]
pub struct EnemySpawnParams<'w, 's> {
    window_query: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    asset_server: Res<'w, AssetServer>,
    player_query: Query<'w, 's, &'static Transform, With<Player>>,
    enemy_query: Query<'w, 's, Entity, With<Enemy>>,
    tuning: Option<Res<'w, GameplayTuning>>,
    time: Res<'w, Time>,
    spawn_cooldown: Local<'s, f32>,
    rng_state: Local<'s, Option<StdRng>>,
    sky_level: Option<Res<'w, crate::components::SkyLevelRuntime>>,
}

pub fn spawn_enemies(mut commands: Commands, mut params: EnemySpawnParams) {
    if params
        .sky_level
        .as_deref()
        .is_some_and(|level| level.active)
    {
        return;
    }
    let default_tuning = GameplayTuning::default();
    let enemy_tuning = &params.tuning.as_deref().unwrap_or(&default_tuning).enemies;

    if params.rng_state.is_none() {
        *params.rng_state = Some(StdRng::seed_from_u64(0x2026_5EED_A11E));
        *params.spawn_cooldown = enemy_tuning.spawn_interval_min_secs.max(0.2);
    }

    *params.spawn_cooldown -= params.time.delta_secs();
    if *params.spawn_cooldown > 0.0
        || params.enemy_query.iter().count() >= enemy_tuning.max_active_enemies
    {
        return;
    }

    let Some(window) = params.window_query.iter().next() else {
        return;
    };
    let Some(rng) = params.rng_state.as_mut() else {
        return;
    };

    let player_x = params
        .player_query
        .iter()
        .next()
        .map(|transform| transform.translation.x)
        .unwrap_or_default();
    let enemy_type = enemy_type_for_roll(rng.random_range(0.0..1.0), enemy_tuning);
    let archetype = enemy_archetype(enemy_type, enemy_tuning);

    let spawn_x = player_x + window.width() * 0.65 + rng.random_range(90.0..260.0);
    let spawn_y = GameConfig::GROUND_LEVEL + archetype.spawn_y_offset;
    let patrol_range = archetype.patrol_range * rng.random_range(0.85..1.2);
    let hover_phase = rng.random_range(0.0..std::f32::consts::TAU);

    let enemy_state = EnemyState::new(archetype.health, patrol_range)
        .with_spawn_origin(spawn_x)
        .with_movement(archetype.base_speed, archetype.contact_damage, hover_phase);

    spawn_enemy(
        &mut commands,
        &params.asset_server,
        archetype.enemy_type,
        Vec3::new(spawn_x, spawn_y, 1.3),
        enemy_state,
    );

    let min_spawn_interval = enemy_tuning.spawn_interval_min_secs.max(0.15);
    let max_spawn_interval = enemy_tuning
        .spawn_interval_max_secs
        .max(min_spawn_interval + 0.05);
    *params.spawn_cooldown = rng.random_range(min_spawn_interval..max_spawn_interval);
}

/// Fixed-step locomotion, interruption, commitment and recovery are shared by
/// the campaign and director. Only the target selection differs by family.
pub fn enemy_patrol_ai(
    mut enemy_query: EnemyPatrolQuery,
    player_query: Query<&Transform, (With<Player>, Without<Enemy>)>,
    tuning: Option<Res<GameplayTuning>>,
    time: Res<Time>,
) {
    let defaults = GameplayTuning::default();
    let tuning = &tuning.as_deref().unwrap_or(&defaults).enemies;
    let Some(player) = player_query.iter().next() else {
        return;
    };
    let dt = time.delta_secs();
    for (kind, mut pose, mut state, mut velocity, member) in &mut enemy_query {
        if !state.is_alive {
            *velocity = Velocity::default();
            continue;
        }
        let at = pose.translation.truncate();
        let offset = player.translation.truncate() - at;
        let authored = member.is_some();
        let was_charging = state.dash_charge_timer > 0.;
        let was_striking = state.dash_active_timer > 0.;
        state.tick_timers(dt);
        if authored && offset.x.abs() > 1050. {
            *velocity = Velocity::default();
            state.cancel_attack();
            continue;
        }
        let (left, right) = state.patrol_world_bounds();
        let home = member.map(|m| m.anchor_y).unwrap_or_else(|| {
            GameConfig::GROUND_LEVEL + enemy_archetype(*kind, tuning).spawn_y_offset
        });
        if !authored && enemy_has_passed_player(at.x, player.translation.x) {
            state.cancel_attack();
            state.move_direction = -1.;
            *velocity = Velocity::new(-state.base_speed.max(20.), 0.);
        } else if state.launched {
            // A full arc rises about 140 px, close to the player's held jump.
            // Do not spring back toward the anchor while the chase is in flight.
            velocity.y -= 1160. * dt;
            velocity.x *= 0.85;
        } else if state.hit_stun_timer > 0. {
            if authored {
                velocity.y += ((home - at.y) * 115. - 17. * velocity.y) * dt;
            }
            velocity.x *= 0.85;
        } else if *kind == EnemyType::Familiar {
            if state.pending_ranged_shot || state.recovery_timer > 0. {
                *velocity = Velocity::default();
            } else {
                // Keep distance on the current side instead of crossing the player.
                let side = if offset.x < 0. { 1. } else { -1. };
                let x = (player.translation.x + side * 148.).clamp(left, right);
                state.move_direction = -side;
                velocity.x = ((x - at.x) * 3.).clamp(-state.base_speed, state.base_speed);
                let (rate, height) = match member.map(|m| m.stage) {
                    Some(Stage::RedCanyon) => (3.1, 52.),
                    Some(Stage::SkyCityOfWinds) => (1.75, 70.),
                    Some(Stage::InvertedHarbor) => (1.3, 50.),
                    Some(Stage::MoonCity) => (3.6, 22.),
                    _ => (2.7, 30.),
                };
                let y = home + (time.elapsed_secs() * rate + state.hover_phase).sin() * height;
                velocity.y = ((y - at.y) * 4.2).clamp(-140., 140.);
            }
        } else if let Some(dash) = kind.dash(tuning, member) {
            if was_charging && state.dash_charge_timer <= 0. {
                state.dash_active_timer = dash.duration;
                state.attack_cooldown = dash.cooldown;
                state.move_direction = state.dash_direction;
            }
            if was_striking && state.dash_active_timer <= 0. {
                state.recovery_timer = dash.recovery;
            }
            velocity.y = (home - at.y) * 12.;
            velocity.x = match state.phase() {
                EnemyPhase::Windup | EnemyPhase::Recover => 0.,
                EnemyPhase::Strike => state.base_speed * dash.multiplier * state.dash_direction,
                _ => {
                    let beetle = *kind == EnemyType::Slime;
                    let distance = offset.x.abs();
                    let in_range = if beetle {
                        distance < tuning.slime_behavior.engage_distance
                    } else if authored {
                        (44. ..255.).contains(&distance)
                    } else {
                        distance > tuning.heroic_spirit_behavior.dash_trigger_distance
                    };
                    if beetle {
                        if at.x >= right {
                            state.move_direction = -1.;
                        }
                        if at.x <= left {
                            state.move_direction = 1.;
                        }
                    } else if distance > 4. {
                        state.move_direction = offset.x.signum();
                    }
                    let can_advance =
                        !authored || (player.translation.x.clamp(left, right) - at.x).abs() > 5.;
                    if in_range
                        && can_advance
                        && offset.y.abs() < 76.
                        && state.attack_cooldown <= 0.
                    {
                        state.dash_direction = offset.x.signum();
                        state.dash_charge_timer = dash.warning;
                        state.warning_duration = dash.warning;
                        0.
                    } else if !beetle && distance < 5. {
                        0.
                    } else {
                        state.base_speed * state.move_direction
                    }
                }
            };
        }
        pose.translation.x += velocity.x * dt;
        pose.translation.y += velocity.y * dt;
        if authored {
            pose.translation.x = pose.translation.x.clamp(left, right);
            if state.launched && velocity.y <= 0. && pose.translation.y <= home {
                pose.translation.y = home;
                state.launched = false;
                velocity.y = 0.;
            } else if *kind != EnemyType::Familiar {
                pose.translation.y = pose.translation.y.max(home);
            }
        }
    }
}

/// 使魔的远程飞弹攻击。
pub fn enemy_ranged_attack(
    mut commands: Commands,
    player_query: Query<&Transform, (With<Player>, Without<Enemy>)>,
    tuning: Option<Res<GameplayTuning>>,
    mut enemy_query: EnemyRangedQuery,
    encounters: Option<Res<SkyEncounterState>>,
) {
    let default_tuning = GameplayTuning::default();
    let familiar_tuning = &tuning
        .as_deref()
        .unwrap_or(&default_tuning)
        .enemies
        .familiar_behavior;

    let Some(player_transform) = player_query.iter().next() else {
        return;
    };

    let arena = encounters
        .as_deref()
        .and_then(SkyEncounterState::closed_arena);
    for (enemy_type, enemy_transform, mut enemy_state, authored) in enemy_query.iter_mut() {
        if *enemy_type != EnemyType::Familiar || !enemy_state.is_alive {
            continue;
        }

        if authored.is_none()
            && enemy_has_passed_player(
                enemy_transform.translation.x,
                player_transform.translation.x,
            )
        {
            enemy_state.pending_ranged_shot = false;
            enemy_state.ranged_windup_timer = 0.0;
            enemy_state.ranged_shot_direction = Vec2::ZERO;
            continue;
        }

        if enemy_state.phase() == EnemyPhase::Stagger {
            enemy_state.pending_ranged_shot = false;
            enemy_state.ranged_windup_timer = 0.0;
            continue;
        }

        let to_player = player_transform.translation - enemy_transform.translation;
        // A moth on the next switchback must be visible before it locks a shot.
        if (authored.is_some() && to_player.y.abs() > 224.)
            || arena.is_some_and(|span| !span.contains_x(enemy_transform.translation.x))
        {
            enemy_state.cancel_attack();
            continue;
        }
        let distance = to_player.length();
        let direction_to_player = to_player.truncate().normalize_or_zero();

        if enemy_state.pending_ranged_shot {
            if enemy_state.ranged_windup_timer > 0.0 {
                continue;
            }

            let fire_direction = if enemy_state.ranged_shot_direction == Vec2::ZERO {
                direction_to_player
            } else {
                enemy_state.ranged_shot_direction.normalize_or_zero()
            };

            if fire_direction == Vec2::ZERO {
                enemy_state.pending_ranged_shot = false;
                enemy_state.ranged_shot_direction = Vec2::ZERO;
                continue;
            }

            let angles = bestiary::angles(authored);
            let volley = angles.len() > 1;
            for &angle in angles {
                let axis = Vec2::from_angle(angle).rotate(fire_direction);
                crate::systems::combat::spawn_enemy_projectile(
                    &mut commands,
                    enemy_transform.translation + (axis * 24.).extend(0.),
                    axis,
                    familiar_tuning.projectile_speed.max(20.)
                        * match authored.map(|m| m.stage) {
                            Some(Stage::MoonCity) => 1.16,
                            Some(Stage::InvertedHarbor) => 0.78,
                            Some(Stage::TidalStation) => 0.89,
                            _ => 1.,
                        },
                    enemy_state.contact_damage * if angle == 0. { 0.85 } else { 0.65 },
                    familiar_tuning.projectile_lifetime_secs.max(0.2),
                );
            }
            enemy_state.move_direction = fire_direction.x;
            enemy_state.recovery_timer = 0.30;
            enemy_state.pending_ranged_shot = false;
            enemy_state.ranged_shot_direction = Vec2::ZERO;
            enemy_state.ranged_cooldown =
                familiar_tuning.attack_cooldown_secs.max(0.2) + if volley { 0.48 } else { 0. };
            enemy_state.attack_cooldown = enemy_state.attack_cooldown.max(0.24);
            continue;
        }

        if enemy_state.ranged_cooldown > 0.0 || enemy_state.recovery_timer > 0. {
            continue;
        }

        let min_distance = familiar_tuning.attack_min_distance.max(0.0);
        let max_distance = familiar_tuning.attack_max_distance.max(min_distance + 1.0);
        if !(min_distance..=max_distance).contains(&distance) {
            continue;
        }

        let direction = direction_to_player;
        if direction == Vec2::ZERO {
            continue;
        }

        enemy_state.pending_ranged_shot = true;
        enemy_state.ranged_shot_direction = direction;
        enemy_state.ranged_windup_timer = if bestiary::angles(authored).len() > 1 {
            0.45
        } else {
            familiar_tuning.cast_windup_secs.max(0.01)
        };
        enemy_state.warning_duration = enemy_state.ranged_windup_timer;
        enemy_state.attack_cooldown = enemy_state.attack_cooldown.max(0.32);
    }
}

pub fn cleanup_dead_enemies(
    mut commands: Commands,
    mut enemies: Query<(Entity, &mut EnemyState), With<Enemy>>,
    time: Res<Time>,
) {
    for (entity, mut state) in &mut enemies {
        if !state.is_alive {
            state.death_age += time.delta_secs();
            if state.death_age >= 0.40 {
                commands.entity(entity).despawn();
            }
        }
    }
}

type RoamingEnemy = (With<Enemy>, Without<SkyEncounterEnemy>);

/// 清理离屏敌人
pub fn cleanup_offscreen_enemies(
    mut commands: Commands,
    enemy_query: Query<(Entity, &Transform), RoamingEnemy>,
    player_query: Query<&Transform, With<Player>>,
) {
    let player_x = player_query
        .iter()
        .next()
        .map(|transform| transform.translation.x)
        .unwrap_or_default();

    for (entity, transform) in enemy_query.iter() {
        if transform.translation.x < player_x - 900.0 || transform.translation.x > player_x + 2200.0
        {
            commands.entity(entity).despawn();
            crate::debug_log!("🗑️ 清理离屏敌人");
        }
    }
}

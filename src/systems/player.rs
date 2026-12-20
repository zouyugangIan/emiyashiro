//! 玩家控制系统
//!
//! 包含玩家移动、跳跃、蹲下等核心玩法系统。

use crate::{components::*, resources::*};
use bevy::prelude::*;

const PLAYER_STAND_COLLISION_OFFSET_Y: f32 = 0.0;
const PLAYER_CROUCH_COLLISION_OFFSET_Y: f32 = -15.0;
const LEDGE_GRAB_HORIZONTAL_RANGE: f32 = 38.0;
const LEDGE_GRAB_VERTICAL_RANGE: f32 = 46.0;
const LEDGE_HANG_COMMIT_SECS: f32 = 0.08;
const JUMP_GRACE_SECS: f32 = 0.09;
const SKY_JUMP_SPEED: f32 = 460.;
const LEDGE_CLIMB_DURATION_SECS: f32 = 0.24;
const LEDGE_CLIMB_HORIZONTAL_DISTANCE: f32 = 42.0;
const LEDGE_CLIMB_VERTICAL_DISTANCE: f32 = 46.0;

type PlayerMovementItem<'a> = (
    Entity,
    &'a mut Transform,
    &'a mut Velocity,
    &'a PlayerState,
    Option<&'a mut AttackMomentum>,
    Option<&'a LedgeTraversal>,
);

type PlayerJumpItem<'a> = (
    &'a mut Transform,
    &'a mut Velocity,
    &'a mut PlayerState,
    Option<&'a mut crate::systems::collision::CollisionBox>,
    Option<&'a AttackMomentum>,
    Option<&'a LedgeTraversal>,
    Option<&'a mut SkyMotion>,
    Option<&'a super::combat::action::Action>,
    Option<&'a mut AttackAnimationState>,
);

type LandingSurfaces<'w, 's> = Query<
    'w,
    's,
    (&'static Transform, &'static super::collision::CollisionBox),
    (With<SkyMergedCollider>, Without<Player>),
>;

type PlayerLedgeTraversalItem<'a> = (
    &'a mut Transform,
    &'a mut Velocity,
    &'a mut PlayerState,
    &'a mut LedgeTraversal,
    &'a mut AttackAnimationState,
    &'a mut FacingDirection,
    Option<&'a mut SkyMotion>,
);

/// 玩家移动系统
///
/// 处理玩家的水平移动，根据输入更新玩家的速度和位置。
/// 支持左右移动，包含改进的移动物理和加速度系统。
///
/// # 参数
/// * `game_input` - 游戏输入状态
/// * `player_query` - 玩家实体查询
/// * `time` - 时间资源
/// * `game_stats` - 游戏统计资源
pub fn player_movement(
    mut commands: Commands,
    game_input: Res<crate::systems::input::GameInput>,
    mut player_query: Query<PlayerMovementItem, With<Player>>,
    time: Res<Time<Fixed>>,
    mut game_stats: ResMut<GameStats>,
    sky_level: Option<Res<crate::components::SkyLevelRuntime>>,
) {
    if sky_level
        .as_deref()
        .is_some_and(|level| level.active && !level.level_ready)
    {
        return;
    }

    if let Ok((entity, mut transform, mut velocity, player_state, attack_momentum, traversal)) =
        player_query.single_mut()
    {
        let delta_time = time.delta_secs();
        let mut protected_by_attack = false;

        if let Some(mut momentum) = attack_momentum {
            momentum.tick(delta_time);

            if momentum.is_active() {
                let protected_speed = momentum.direction * momentum.min_horizontal_speed;
                if momentum.min_horizontal_speed > 0.0
                    && velocity.x * momentum.direction < momentum.min_horizontal_speed
                {
                    velocity.x = protected_speed;
                }

                if momentum.horizontal_drag > 0.0 {
                    let drag = (1.0 - momentum.horizontal_drag * delta_time).clamp(0.0, 1.0);
                    velocity.x *= drag;
                    if momentum.min_horizontal_speed > 0.0
                        && velocity.x * momentum.direction < momentum.min_horizontal_speed
                    {
                        velocity.x = protected_speed;
                    }
                }

                protected_by_attack = true;
            } else {
                commands.entity(entity).remove::<AttackMomentum>();
            }
        }

        if traversal.is_some_and(LedgeTraversal::is_active) {
            velocity.x = 0.0;
            velocity.y = 0.0;
            return;
        }

        // 获取水平输入方向
        let input_direction = if !player_state.is_crouching {
            game_input.get_horizontal_input()
        } else {
            game_input.get_horizontal_input() * 0.5 // 趴下时移动速度减半
        };

        // 计算目标速度
        let target_speed = input_direction * GameConfig::MOVE_SPEED;

        // 应用加速度和减速度（更平滑的移动）
        let acceleration = if input_direction != 0.0 {
            GameConfig::MOVE_SPEED * 8.0 // 加速度
        } else {
            GameConfig::MOVE_SPEED * 12.0 // 减速度（更快停下）
        };

        if !protected_by_attack {
            // 平滑地改变水平速度
            if (target_speed - velocity.x).abs() > 0.1 {
                let speed_diff = target_speed - velocity.x;
                let max_change = acceleration * delta_time;

                if speed_diff.abs() <= max_change {
                    velocity.x = target_speed;
                } else {
                    velocity.x += speed_diff.signum() * max_change;
                }
            } else {
                velocity.x = target_speed;
            }
        }

        // 记录移动前的位置
        let old_x = transform.translation.x;

        // 应用水平移动
        transform.translation.x += velocity.x * delta_time;

        // 更新移动距离统计
        let distance_moved = (transform.translation.x - old_x).abs();
        if distance_moved > 0.01 {
            game_stats.distance_traveled += distance_moved;
        }

        // 边界检查（防止玩家移动到屏幕外太远）
        if let Some(level) = sky_level.as_deref().filter(|level| level.active) {
            let left = if level.boss_practice.is_some() {
                level.checkpoint_position.x - 48.
            } else {
                level.bounds.min.x + 20.
            };
            transform.translation.x = transform
                .translation
                .x
                .clamp(left, level.bounds.max.x - 20.);
        } else {
            let max_distance = 10000.0;
            if transform.translation.x.abs() > max_distance {
                transform.translation.x = transform.translation.x.signum() * max_distance;
            }
        }
    }
}

/// 更新玩家朝向状态，避免攻击朝向依赖瞬时按键查询。
pub fn update_player_facing_from_input(
    game_input: Res<crate::systems::input::GameInput>,
    mut player_query: Query<&mut FacingDirection, With<Player>>,
) {
    if let Ok(mut facing) = player_query.single_mut() {
        let resolved = FacingDirection::from_horizontal_input(
            game_input.move_left,
            game_input.move_right,
            *facing,
        );
        *facing = resolved;
    }
}

type PlayerFacingItem<'a> = (
    &'a FacingDirection,
    &'a mut Sprite,
    Option<&'a AttackAnimationState>,
    Option<&'a super::combat::action::Action>,
);

/// 同步精灵翻转，出招时保持起手朝向，收招后恢复输入方向。
pub fn sync_player_sprite_facing(mut player_query: Query<PlayerFacingItem, With<Player>>) {
    if let Ok((facing, mut sprite, state, cue)) = player_query.single_mut() {
        sprite.flip_x = match state.zip(cue) {
            Some((s, c)) if s.is_active() && c.serial == s.trigger_serial => c.facing < 0.,
            _ => *facing == FacingDirection::Left,
        };
    }
}

/// 玩家跳跃和重力系统
///
/// 处理玩家的跳跃输入、重力应用和地面碰撞检测。
/// 包含改进的物理计算和更精确的碰撞处理。
pub fn player_jump(
    mut commands: Commands,
    mut game_input: ResMut<crate::systems::input::GameInput>,
    mut player_query: Query<PlayerJumpItem, With<Player>>,
    time: Res<Time<Fixed>>,
    mut game_stats: ResMut<GameStats>,
    mut sky_level: Option<ResMut<crate::components::SkyLevelRuntime>>,
) {
    if sky_level
        .as_deref()
        .is_some_and(|level| level.active && !level.level_ready)
    {
        return;
    }

    if let Ok((
        mut transform,
        mut velocity,
        mut player_state,
        mut collision_box,
        attack_momentum,
        traversal,
        mut motion,
        action,
        mut animation,
    )) = player_query.single_mut()
    {
        if traversal.is_some_and(LedgeTraversal::is_active) {
            velocity.x = 0.0;
            velocity.y = 0.0;
            return;
        }
        let was_grounded = player_state.is_grounded;
        let delta_time = time.delta_secs();
        let sky_level_active = sky_level.as_deref().is_some_and(|level| level.active);
        let near_ground =
            !sky_level_active && transform.translation.y <= GameConfig::GROUND_LEVEL + 2.0;

        let launcher = action.zip(animation.as_deref()).filter(|(a, s)| {
            a.style == AttackAnimationStyle::GroundLightRow(5)
                && a.serial == s.trigger_serial
                && s.is_active()
        });
        let jump_cancel = launcher.is_some_and(|(a, _)| a.connected);
        let fresh_jump = game_input.jump_pressed_this_frame;
        let wants_jump = (fresh_jump || game_input.jump_buffer_seconds > 0.)
            && (launcher.is_none() || jump_cancel);
        game_input.jump_buffer_seconds = (game_input.jump_buffer_seconds - delta_time).max(0.);
        game_input.jump_pressed_this_frame = false;
        let mut can_jump = was_grounded || near_ground;
        if sky_level_active && let Some(motion) = motion.as_deref_mut() {
            motion.grace = if was_grounded {
                JUMP_GRACE_SECS
            } else {
                (motion.grace - delta_time).max(0.0)
            };
            can_jump |= motion.grace > 0.0;
            // 下 + 跳只穿过有下层落点的支路，不能穿过救援底板。
            if wants_jump && !jump_cancel && game_input.crouch && was_grounded && motion.can_drop {
                transform.translation.y -= 3.0;
                velocity.y = -100.0;
                player_state.is_grounded = false;
                motion.grace = 0.0;
                can_jump = false;
                game_input.jump_pressed_this_frame = false;
                game_input.jump_buffer_seconds = 0.0;
            }
            motion.previous_feet = Some(transform.translation.y - GameConfig::PLAYER_SIZE.y * 0.5);
        }

        // 提升容错：若角色处于蹲伏且玩家请求跳跃，先自动起身再进入跳跃判定。
        if wants_jump && player_state.is_grounded && player_state.is_crouching {
            player_state.is_crouching = false;
            if let Some(collision_box) = collision_box.as_deref_mut() {
                apply_crouch_collision_shape(player_state.is_crouching, collision_box);
            }
        }

        if wants_jump
            && !can_jump
            && fresh_jump
            && !game_input.crouch
            && !player_state.is_crouching
            && let Some(run) = sky_level
                .as_deref_mut()
                .and_then(|level| level.ascent.as_mut())
            && run.has(Gift::Cloudstep)
            && !run.spent_jump
        {
            run.spent_jump = true;
            can_jump = true;
            super::tide::cue(
                &mut commands,
                7,
                transform.translation.truncate() - Vec2::Y * 30.,
                0.,
            );
        }
        if wants_jump && can_jump && !player_state.is_crouching {
            if jump_cancel && let Some(ref mut attack) = animation {
                attack.remaining = 0.;
                use super::input::controls::{BufferedAction, Intent};
                if !matches!(game_input.combat.queued, Some(BufferedAction::Attack(p)) if p.intent == Intent::Light)
                {
                    game_input.combat.queued = None;
                }
            }
            // 最高常规台阶为 4 格 (128 px)，满跳需要留出落点余量。
            velocity.y = if sky_level_active {
                SKY_JUMP_SPEED
            } else {
                GameConfig::JUMP_VELOCITY
            };
            if let Some(motion) = motion.as_deref_mut() {
                motion.grace = 0.0;
                motion.cutting_jump = true;
            }
            player_state.is_grounded = false;
            game_stats.jump_count += 1;
            game_input.jump_pressed_this_frame = false;
            game_input.jump_buffer_seconds = 0.0;

            // 触发跳跃音效
            commands.spawn(AudioTrigger {
                sound_type: SoundType::Jump,
                should_play: true,
            });

            crate::debug_log!("🗡️ 玩家跳跃！(第{}次)", game_stats.jump_count);
        }

        // 松开只截短自主起跳一次，避免逐帧削掉上升气流和击退速度。
        if let Some(mut motion) = motion {
            if velocity.y <= 0.0 {
                motion.cutting_jump = false;
            } else if motion.cutting_jump && !game_input.jump {
                velocity.y = velocity.y.min(260.0);
                motion.cutting_jump = false;
            }
        }

        // 应用重力（改进的重力系统）
        apply_gravity(&mut velocity, &player_state, delta_time);
        if let Some(momentum) = attack_momentum
            && momentum.has_vertical_lock()
        {
            velocity.y = velocity.y.max(momentum.min_vertical_speed);
        }

        // 更新垂直位置（使用改进的物理积分）
        let old_y = transform.translation.y;
        transform.translation.y += velocity.y * delta_time;

        // 终端速度限制（防止无限加速下落）
        velocity.y = velocity.y.max(-GameConfig::GRAVITY * 2.0);

        if sky_level_active {
            return;
        }

        // 死亡检测 - 如果掉到地面以下太远
        if transform.translation.y < GameConfig::GROUND_LEVEL - 200.0 {
            handle_player_death(&mut transform, &mut velocity, &mut game_stats);
            return;
        }

        // 地面碰撞检测和处理（改进的碰撞系统）
        let now_grounded = handle_ground_collision(
            &mut commands,
            &mut transform,
            &mut velocity,
            old_y,
            was_grounded,
        );
        player_state.is_grounded = now_grounded;
    }
}

/// Neutral holds the ledge. Keep steering in for a running mantle, or
/// jump away to cross back. Only a fresh press launches a kick.
pub fn player_ledge_traversal(
    time: Res<Time<Fixed>>,
    mut game_input: ResMut<crate::systems::input::GameInput>,
    anchors: Query<(&SkyClimbAnchor, &bevy_ecs_ldtk::prelude::GridCoords)>,
    mut player_query: Query<PlayerLedgeTraversalItem, With<Player>>,
    surfaces: LandingSurfaces,
    mut commands: Commands,
    stats: Option<ResMut<GameStats>>,
) {
    let Ok((
        mut transform,
        mut velocity,
        mut player_state,
        mut traversal,
        mut attack_state,
        mut facing,
        motion,
    )) = player_query.single_mut()
    else {
        return;
    };

    let delta_secs = time.delta_secs();
    traversal.regrab_cooldown_secs = (traversal.regrab_cooldown_secs - delta_secs).max(0.0);

    match traversal.phase {
        LedgeTraversalPhase::Hanging {
            anchor,
            direction,
            mut elapsed_secs,
        } => {
            elapsed_secs += delta_secs;
            transform.translation.x = anchor.x;
            transform.translation.y = anchor.y;
            velocity.x = 0.0;
            velocity.y = 0.0;
            player_state.is_grounded = false;
            player_state.is_crouching = false;
            *facing = if direction < 0.0 {
                FacingDirection::Left
            } else {
                FacingDirection::Right
            };

            let steer = game_input.get_horizontal_input() * direction;
            if game_input.crouch || steer < 0. {
                traversal.phase = LedgeTraversalPhase::Inactive;
                traversal.regrab_cooldown_secs = 0.24;
                let kick = !game_input.crouch && game_input.jump_pressed_this_frame;
                if kick {
                    velocity.x = -direction * GameConfig::MOVE_SPEED;
                    velocity.y = SKY_JUMP_SPEED;
                    *facing = FacingDirection::from_horizontal_input(
                        direction > 0.,
                        direction < 0.,
                        *facing,
                    );
                    if let Some(mut stats) = stats {
                        stats.jump_count += 1;
                    }
                    commands.spawn(AudioTrigger::new(SoundType::Jump));
                } else {
                    transform.translation.y -= 8.;
                    velocity.y = -90.;
                }
                if let Some(mut motion) = motion {
                    motion.cutting_jump = kick;
                    // Steering often reaches the fixed step just before Jump.
                    // Use ordinary coyote time without granting a second kick.
                    motion.grace = if !kick && !game_input.crouch {
                        JUMP_GRACE_SECS
                    } else {
                        0.
                    };
                }
                game_input.jump_pressed_this_frame = false;
                game_input.jump_buffer_seconds = 0.;
                return;
            }

            if elapsed_secs >= LEDGE_HANG_COMMIT_SECS
                && (game_input.jump || game_input.jump_pressed_this_frame || steer > 0.)
            {
                let target = anchor
                    + Vec2::new(
                        direction * LEDGE_CLIMB_HORIZONTAL_DISTANCE,
                        LEDGE_CLIMB_VERTICAL_DISTANCE,
                    );
                traversal.phase = LedgeTraversalPhase::Climbing {
                    start: anchor,
                    target,
                    direction,
                    elapsed_secs: 0.0,
                    duration_secs: LEDGE_CLIMB_DURATION_SECS,
                };
                game_input.jump_pressed_this_frame = false;
                game_input.jump_buffer_seconds = 0.0;
            } else {
                traversal.phase = LedgeTraversalPhase::Hanging {
                    anchor,
                    direction,
                    elapsed_secs,
                };
            }
            return;
        }
        LedgeTraversalPhase::Climbing {
            start,
            target,
            direction,
            mut elapsed_secs,
            duration_secs,
        } => {
            // player_jump yields to traversal. Age the landing buffer here
            // so taps at the start of a mantle cannot fire a quarter second later.
            game_input.jump_pressed_this_frame = false;
            game_input.jump_buffer_seconds = (game_input.jump_buffer_seconds - delta_secs).max(0.);
            elapsed_secs += delta_secs;
            let progress = (elapsed_secs / duration_secs.max(f32::EPSILON)).clamp(0.0, 1.0);
            let eased = progress * progress * (3.0 - 2.0 * progress);
            let mut position = start.lerp(target, eased);
            position.y += (std::f32::consts::PI * progress).sin() * 7.0;
            transform.translation.x = position.x;
            transform.translation.y = position.y;
            velocity.x = 0.0;
            velocity.y = 0.0;
            player_state.is_grounded = false;
            player_state.is_crouching = false;
            *facing = if direction < 0.0 {
                FacingDirection::Left
            } else {
                FacingDirection::Right
            };

            if progress >= 1.0 {
                transform.translation.x = target.x;
                transform.translation.y = target.y;
                traversal.phase = LedgeTraversalPhase::Inactive;
                traversal.regrab_cooldown_secs = 0.18;
                player_state.is_grounded = true;
            } else {
                traversal.phase = LedgeTraversalPhase::Climbing {
                    start,
                    target,
                    direction,
                    elapsed_secs,
                    duration_secs,
                };
            }
            return;
        }
        LedgeTraversalPhase::Inactive => {}
    }

    if traversal.regrab_cooldown_secs > 0.0
        || game_input.crouch
        || player_state.is_grounded
        || velocity.y >= 0.0
    {
        return;
    }

    let player_position = transform.translation.truncate();
    let catch = anchors
        .iter()
        .filter_map(|(anchor, coords)| {
            let position = bevy_ecs_ldtk::utils::grid_coords_to_translation(
                *coords,
                IVec2::splat(SKY_LEVEL_GRID),
            );
            let delta = position - player_position;
            // Only catch from the open side, below the landing plane.
            (delta.x.abs() <= LEDGE_GRAB_HORIZONTAL_RANGE
                && delta.x * anchor.direction >= -14.0
                && game_input.get_horizontal_input() * anchor.direction >= 0.0
                && delta.y > -32.0
                && delta.y <= LEDGE_GRAB_VERTICAL_RANGE)
                .then_some((delta.length_squared(), position, anchor.direction))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0));

    let Some((_, anchor, direction)) = catch else {
        return;
    };

    // A vertical jump out of a pit should settle onto the rescue shelf
    // below it. Do not snap sideways to a bank on the way down.
    if game_input.get_horizontal_input() == 0. && velocity.x.abs() < 1. {
        let feet = player_position.y - GameConfig::PLAYER_SIZE.y * 0.5;
        let previous = motion
            .as_deref()
            .and_then(|m| m.previous_feet)
            .unwrap_or(feet);
        if surfaces.iter().any(|(pose, body)| {
            let platform = body.world_bounds(pose.translation);
            platform.max.y <= previous + 0.5
                && feet - platform.max.y <= 3. * SKY_LEVEL_GRID as f32
                && player_position.x >= platform.min.x
                && player_position.x <= platform.max.x
        }) {
            return;
        }
    }
    transform.translation.x = anchor.x;
    transform.translation.y = anchor.y;
    velocity.x = 0.0;
    velocity.y = 0.0;
    player_state.is_grounded = false;
    player_state.is_crouching = false;
    attack_state.remaining = 0.0;
    attack_state.trigger_serial = attack_state.trigger_serial.wrapping_add(1);
    game_input.combat.queued = None;
    *facing = if direction < 0.0 {
        FacingDirection::Left
    } else {
        FacingDirection::Right
    };
    traversal.phase = LedgeTraversalPhase::Hanging {
        anchor,
        direction,
        elapsed_secs: 0.0,
    };
}

/// 应用重力效果
///
/// 根据玩家状态应用不同的重力效果。
fn apply_gravity(velocity: &mut Velocity, player_state: &PlayerState, delta_time: f32) {
    // 只有在空中或有向上速度时才应用重力
    if !player_state.is_grounded || velocity.y > 0.0 {
        // 根据玩家状态调整重力
        let gravity_multiplier = if player_state.is_crouching && velocity.y < 0.0 {
            1.5 // 趴下时下落更快
        } else if velocity.y > 0.0 {
            0.8 // 上升时重力稍小，让跳跃感觉更好
        } else {
            1.0 // 正常重力
        };

        velocity.y -= GameConfig::GRAVITY * gravity_multiplier * delta_time;
    }
}

fn apply_crouch_collision_shape(
    is_crouching: bool,
    collision_box: &mut crate::systems::collision::CollisionBox,
) {
    if is_crouching {
        collision_box.size = GameConfig::PLAYER_CROUCH_SIZE;
        collision_box.offset = Vec2::new(0.0, PLAYER_CROUCH_COLLISION_OFFSET_Y);
    } else {
        collision_box.size = GameConfig::PLAYER_SIZE;
        collision_box.offset = Vec2::new(0.0, PLAYER_STAND_COLLISION_OFFSET_Y);
    }
}

/// 处理地面碰撞
///
/// 检测和处理玩家与地面的碰撞，包括着陆音效和状态更新。
fn handle_ground_collision(
    commands: &mut Commands,
    transform: &mut Transform,
    velocity: &mut Velocity,
    _old_y: f32,
    was_grounded: bool,
) -> bool {
    if transform.translation.y <= GameConfig::GROUND_LEVEL {
        // 精确的地面位置设置
        transform.translation.y = GameConfig::GROUND_LEVEL;

        // 计算着陆冲击力（用于音效和视觉效果）
        let impact_velocity = velocity.y.abs();

        // 如果刚着地且有足够的冲击力，触发着地音效
        if !was_grounded && impact_velocity > 50.0 {
            commands.spawn(AudioTrigger {
                sound_type: SoundType::Land,
                should_play: true,
            });

            // 根据冲击力输出不同的着陆消息
            if impact_velocity > 300.0 {
                crate::debug_log!("🗡️ 玩家重重着陆！冲击力: {:.1}", impact_velocity);
            } else {
                crate::debug_log!("🗡️ 玩家轻巧着陆！");
            }
        }

        // 重置垂直速度（只有向下的速度才重置）
        if velocity.y < 0.0 {
            velocity.y = 0.0;
        }

        true
    } else {
        false
    }
}

/// 处理玩家死亡
///
/// 当玩家掉入深渊时重置游戏状态。
fn handle_player_death(
    transform: &mut Transform,
    velocity: &mut Velocity,
    game_stats: &mut GameStats,
) {
    crate::debug_log!("💀 士郎掉入深渊！游戏结束！");

    // 保留当前进度，只把坠落复位到安全地面高度。
    transform.translation = Vec3::new(
        transform.translation.x,
        GameConfig::GROUND_LEVEL,
        GameConfig::PLAYER_START_POS.z,
    );
    velocity.y = 0.0;
    velocity.x = 0.0;

    // 保存最佳记录，然后重置当前统计
    let current_distance = game_stats.distance_traveled;
    let current_jumps = game_stats.jump_count;
    let current_time = game_stats.play_time;

    // 重置统计数据
    game_stats.jump_count = 0;
    game_stats.distance_traveled = 0.0;
    game_stats.play_time = 0.0;

    crate::debug_log!("📊 本次游戏统计:");
    crate::debug_log!("   距离: {:.1}m", current_distance);
    crate::debug_log!("   跳跃次数: {}", current_jumps);
    crate::debug_log!("   游戏时间: {:.1}s", current_time);
}

/// 物理系统更新
///
/// 统一处理所有物理相关的计算，确保物理模拟的一致性。
pub fn physics_update_system(
    mut player_query: Query<(&mut Transform, &mut Velocity), With<Player>>,
) {
    if let Ok((mut transform, mut velocity)) = player_query.single_mut() {
        // 应用空气阻力（轻微的水平减速）
        if velocity.x.abs() > 0.1 {
            let air_resistance = 0.98; // 98% 保留速度，2% 空气阻力
            velocity.x *= air_resistance;
        } else {
            velocity.x = 0.0; // 速度很小时直接停止
        }

        // 限制最大速度
        let max_horizontal_speed = GameConfig::MOVE_SPEED * 1.5;
        let max_vertical_speed = GameConfig::GRAVITY * 2.0;

        velocity.x = velocity
            .x
            .clamp(-max_horizontal_speed, max_horizontal_speed);
        velocity.y = velocity
            .y
            .clamp(-max_vertical_speed, GameConfig::JUMP_VELOCITY * 1.2);

        // 物理积分验证（确保数值稳定性）
        if velocity.x.is_nan() || velocity.y.is_nan() {
            crate::debug_log!("⚠️ 检测到无效速度，重置为零");
            velocity.x = 0.0;
            velocity.y = 0.0;
        }

        if transform.translation.x.is_nan() || transform.translation.y.is_nan() {
            crate::debug_log!("⚠️ 检测到无效位置，重置到起始位置");
            transform.translation = GameConfig::PLAYER_START_POS;
        }
    }
}

/// 玩家趴下系统
pub fn player_crouch(
    game_input: Res<crate::systems::input::GameInput>,
    mut player_query: Query<
        (
            &mut PlayerState,
            Option<&mut crate::systems::collision::CollisionBox>,
        ),
        With<Player>,
    >,
) {
    if let Ok((mut player_state, mut collision_box)) = player_query.single_mut() {
        let is_crouch_pressed = game_input.crouch;

        if is_crouch_pressed && !player_state.is_crouching && player_state.is_grounded {
            // 开始趴下
            player_state.is_crouching = true;
            crate::debug_log!("🗡️ 玩家趴下！");
        } else if !is_crouch_pressed && player_state.is_crouching {
            // 停止趴下
            player_state.is_crouching = false;
            crate::debug_log!("🗡️ 玩家站起！");
        }

        if let Some(collision_box) = collision_box.as_deref_mut() {
            apply_crouch_collision_shape(player_state.is_crouching, collision_box);
        }
    }
}

/// 更新游戏统计
pub fn update_game_stats(
    player_query: Query<&Transform, (With<Player>, Changed<Transform>)>,
    mut game_stats: ResMut<GameStats>,
    time: Res<Time>,
) {
    // 更新游戏时间
    game_stats.play_time += time.delta_secs();

    // 更新移动距离
    if let Ok(transform) = player_query.single()
        && transform.translation.x > game_stats.distance_traveled
    {
        game_stats.distance_traveled = transform.translation.x;
    }
}

/// 更新玩家无敌帧计时。
pub fn update_player_damage_invulnerability(
    mut player_query: Query<&mut DamageInvulnerability, With<Player>>,
) {
    for mut invulnerability in player_query.iter_mut() {
        if invulnerability.is_active() {
            invulnerability.tick();
        }
    }
}

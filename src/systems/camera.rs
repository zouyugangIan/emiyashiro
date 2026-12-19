//! 摄像机控制系统
//!
//! 包含摄像机跟随、视角控制和场景渲染相关功能。
//! 提供平滑的摄像机跟随、预测性移动和边界限制。

use crate::{components::*, events::CameraImpulseEvent, resources::*};
use bevy::{camera::ScalingMode, prelude::*};

/// Keep the whole boss arena in view on narrow windows. On widescreens only
/// the horizontal field of view grows. The render target stays at native DPI.
fn world_projection() -> OrthographicProjection {
    OrthographicProjection {
        scaling_mode: ScalingMode::AutoMin {
            min_width: 1152.,
            min_height: 720.,
        },
        ..OrthographicProjection::default_2d()
    }
}

pub fn campaign_camera() -> impl Bundle {
    (Camera2d, Projection::Orthographic(world_projection()))
}

type PlayerMotionQuery<'w, 's> =
    Query<'w, 's, (&'static Transform, &'static Velocity), (With<Player>, Without<Camera>)>;

/// 轻量镜头震动状态。
#[derive(Resource, Debug, Clone)]
pub struct CameraShakeState {
    pub remaining: f32,
    pub duration: f32,
    pub intensity: f32,
    pub phase: f32,
}

impl Default for CameraShakeState {
    fn default() -> Self {
        Self {
            remaining: 0.0,
            duration: 0.0,
            intensity: 0.0,
            phase: 0.0,
        }
    }
}

impl CameraShakeState {
    pub fn trigger(&mut self, intensity: f32, duration: f32, max_intensity: f32, stack_blend: f32) {
        if intensity <= 0.0 || duration <= 0.0 {
            return;
        }

        let stack_blend = stack_blend.clamp(0.0, 1.0);
        let stacked = self.intensity + intensity * stack_blend.max(0.05);
        self.intensity = stacked.clamp(0.0, max_intensity.max(0.5));

        if duration > self.remaining {
            self.remaining = duration;
            self.duration = duration;
        }
        let golden_ratio = (1.0 + 5.0_f32.sqrt()) * 0.5;
        self.phase = (self.phase + golden_ratio) % std::f32::consts::TAU;
    }

    pub fn tick(&mut self, delta_secs: f32) {
        self.remaining = (self.remaining - delta_secs).max(0.0);
        if self.remaining <= 0.0 {
            self.intensity = 0.0;
            self.duration = 0.0;
        }
    }
}

type GameplayCameras<'w, 's> =
    Query<'w, 's, (&'static mut Transform, &'static Projection), (With<Camera>, Without<Player>)>;
/// 优化的摄像机跟随系统
///
/// 实现更平滑的摄像机移动和边界限制，满足需求 3.3 和 3.4。
/// 包含动态跟随速度、预测性移动和完整的边界限制。
pub fn camera_follow(
    mut camera_query: GameplayCameras,
    player_query: PlayerMotionQuery,
    time: Res<Time>,
    sky_level: Option<Res<SkyLevelRuntime>>,
    duels: Query<(&super::boss::Duel, &EnemyState)>,
) {
    let delta_time = time.delta_secs();

    for (mut camera_transform, projection) in &mut camera_query {
        if let Ok((player_transform, player_velocity)) = player_query.single() {
            if let Some(level) = sky_level.as_deref().filter(|level| level.active) {
                let Projection::Orthographic(ortho) = projection else {
                    continue;
                };
                let view = ortho.area.size();
                let half = view.min(level.bounds.size()) * 0.5;
                let min = level.bounds.min + half;
                let max = level.bounds.max - half;
                let look = Vec2::new((player_velocity.x * 0.45).clamp(-130., 130.), 112.);
                let target = duels
                    .iter()
                    .find(|(_, enemy)| enemy.is_alive)
                    .map(|(duel, _)| duel.camera_focus(player_transform.translation.y))
                    .unwrap_or(player_transform.translation.truncate() + look)
                    .clamp(min, max);
                let center = camera_transform.translation.truncate();
                let snap = ((target - center).abs() / view.max(Vec2::ONE)).max_element() > 0.45;
                let weight = if snap {
                    1.
                } else {
                    1. - (-6. * delta_time).exp()
                };
                camera_transform.translation = center
                    .lerp(target, weight)
                    .clamp(min, max)
                    .extend(camera_transform.translation.z);
                continue;
            }
            // 计算基础目标位置 - 满足需求 3.3：在角色前方保持适当的偏移距离
            let base_offset = GameConfig::CAMERA_OFFSET;
            let dynamic_offset = if player_velocity.x > 0.0 {
                // 向右移动时增加前方偏移
                base_offset + (player_velocity.x * 0.3).min(100.0)
            } else if player_velocity.x < 0.0 {
                // 向左移动时减少偏移
                base_offset + (player_velocity.x * 0.3).max(-100.0)
            } else {
                base_offset
            };

            let target_x = player_transform.translation.x + dynamic_offset;

            // 计算距离和动态跟随速度 - 满足需求 3.4：使用平滑插值减缓移动速度
            let distance_x = target_x - camera_transform.translation.x;
            let distance_abs = distance_x.abs();

            // 动态跟随速度：距离越远速度越快，但有上限
            let base_speed = GameConfig::CAMERA_FOLLOW_SPEED;
            let dynamic_speed = if distance_abs > 200.0 {
                // 距离很远时加速跟随
                base_speed * 2.0
            } else if distance_abs > 100.0 {
                // 中等距离时正常速度
                base_speed * 1.5
            } else if distance_abs > 50.0 {
                // 近距离时减速
                base_speed
            } else {
                // 很近时进一步减速，实现平滑效果
                base_speed * 0.5
            };

            // 应用平滑插值移动
            let follow_speed = dynamic_speed * delta_time;
            let movement_x = distance_x * follow_speed;

            // 限制单帧最大移动距离，防止移动过快
            let max_movement_per_frame = 300.0 * delta_time;
            let clamped_movement_x =
                movement_x.clamp(-max_movement_per_frame, max_movement_per_frame);

            camera_transform.translation.x += clamped_movement_x;

            // 垂直跟随 - 更平滑的垂直移动
            let target_y = (player_transform.translation.y * 0.2).clamp(-80.0, 80.0);
            let distance_y = target_y - camera_transform.translation.y;
            let movement_y = distance_y * follow_speed * 0.3;
            camera_transform.translation.y += movement_y;

            // 摄像机边界限制 - 扩展边界范围
            camera_transform.translation.x = camera_transform
                .translation
                .x
                .clamp(-800., player_transform.translation.x.max(2000.));
            camera_transform.translation.y = camera_transform.translation.y.clamp(-300., 200.);
        } else {
            // 没有玩家时的摄像机行为 - 更平滑的空闲移动
            let idle_speed = GameConfig::CAMERA_IDLE_SPEED * delta_time;
            camera_transform.translation.x += idle_speed;

            // 空闲状态下的边界限制
            camera_transform.translation.x = camera_transform.translation.x.max(-500.0);

            // 轻微的垂直摆动效果
            let time_factor = time.elapsed_secs() * 0.5;
            let vertical_sway = (time_factor).sin() * 20.0 * delta_time;
            camera_transform.translation.y += vertical_sway;
            camera_transform.translation.y = camera_transform.translation.y.clamp(-100.0, 100.0);
        }
    }
}

/// 读取镜头冲击事件。
pub fn consume_camera_impulse_events(
    mut events: MessageReader<CameraImpulseEvent>,
    mut shake_state: ResMut<CameraShakeState>,
    tuning: Option<Res<crate::resources::GameplayTuning>>,
) {
    let default_tuning = crate::resources::GameplayTuning::default();
    let feedback = &tuning.as_deref().unwrap_or(&default_tuning).camera_feedback;

    for event in events.read() {
        shake_state.trigger(
            event.intensity,
            event.duration,
            feedback.max_shake_intensity,
            feedback.stack_blend,
        );
    }
}

/// 在跟随逻辑之后叠加镜头震动偏移。
pub fn apply_camera_shake(
    mut camera_query: Query<&mut Transform, (With<Camera>, Without<Player>)>,
    mut shake_state: ResMut<CameraShakeState>,
    tuning: Option<Res<crate::resources::GameplayTuning>>,
    time: Res<Time>,
    mut last_offset: Local<Vec2>,
    settings: Option<Res<super::input::controls::CombatSettings>>,
) {
    if camera_query.is_empty() {
        *last_offset = Vec2::ZERO;
        return;
    }

    shake_state.tick(time.delta_secs());
    let default_tuning = crate::resources::GameplayTuning::default();
    let feedback = &tuning.as_deref().unwrap_or(&default_tuning).camera_feedback;

    use super::input::controls::Shake;
    let scale = match settings.as_deref().map(|s| s.shake).unwrap_or_default() {
        Shake::Full => 1.,
        Shake::Reduced => 0.35,
        Shake::Off => 0.,
    };
    let next_offset = if shake_state.remaining > 0.0 && shake_state.duration > 0.0 {
        let progress = (shake_state.remaining / shake_state.duration).clamp(0.0, 1.0);
        let amplitude =
            scale * shake_state.intensity * progress.powf(feedback.decay_power.clamp(0.2, 1.5));
        let t = time.elapsed_secs() * 58.0 + shake_state.phase;
        Vec2::new(t.sin() * amplitude, (t * 1.31).cos() * amplitude * 0.72)
    } else {
        Vec2::ZERO
    };

    for mut camera_transform in camera_query.iter_mut() {
        camera_transform.translation.x -= last_offset.x;
        camera_transform.translation.y -= last_offset.y;
        camera_transform.translation.x += next_offset.x;
        camera_transform.translation.y += next_offset.y;
    }

    *last_offset = next_offset;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    #[test]
    fn campaign_framing_preserves_scale_and_arena_visibility() {
        let mut projection = world_projection();
        for (width, height) in [
            (1280., 720.),
            (1920., 1080.),
            (3840., 2160.),
            (3440., 1440.),
            (1024., 768.),
        ] {
            projection.update(width, height);
            let view = projection.area.size();
            assert!((view.x / view.y - width / height).abs() < 0.001);
            assert!(view.x >= 1152.);
            if width / height >= 1.6 {
                assert_eq!(view.y, 720.);
            }
        }
    }
}

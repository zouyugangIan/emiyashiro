//! 视觉效果系统
//!
//! 提供简单的视觉反馈效果，如跳跃时的缩放、着陆时的震动等

use crate::components::*;
use bevy::prelude::*;

/// Open brackets keep the feet, head and blade visible. They contract with
/// the real damage window, including hit stop, without blinking the sprite.
pub fn draw_protection(
    players: Query<
        (
            &Transform,
            &super::collision::CollisionBox,
            &DamageInvulnerability,
        ),
        With<Player>,
    >,
    mut lines: Gizmos,
) {
    use std::f32::consts::TAU;
    let ink = Color::srgba(0.03, 0.04, 0.12, 0.94);
    for (pose, body, guard) in &players {
        let Some((kind, remaining)) = guard.visible_window() else {
            continue;
        };
        let bounds = body.world_bounds(pose.translation);
        let center = bounds.center() + Vec2::Y * 10.;
        let radius = Vec2::new(42., bounds.height() * 0.5 + 10.);
        let accent = match kind {
            Protection::Hit => Color::srgb_u8(255, 93, 71),
            Protection::Revival => Color::srgb_u8(255, 213, 116),
            Protection::Step => Color::srgb_u8(95, 244, 236),
        };
        if kind == Protection::Hit && remaining > 0.6 {
            let t = (1. - remaining) / 0.4;
            for i in 0..10 {
                let axis = Vec2::from_angle(TAU * (i as f32 + 0.3) / 10.);
                let start = center + axis * (18. + 46. * t);
                let tip = start + axis * (1. - t) * if i % 2 == 0 { 34. } else { 19. };
                for width in -3..=3 {
                    let offset = axis.perp() * width as f32 * (1. - t);
                    lines.line_2d(
                        start + offset,
                        tip,
                        if width == 0 { Color::WHITE } else { accent },
                    );
                }
            }
        }
        for side in [-1., 1.] {
            let point = |i: i32, width: f32| {
                let angle = i as f32 / 18. * remaining * 1.08;
                center + Vec2::new(side * angle.cos(), angle.sin()) * (radius + Vec2::splat(width))
            };
            for width in [-3, 3, -2, 2, -1, 1, 0] {
                let color = match width {
                    -3 | 3 => ink,
                    0 => Color::WHITE,
                    _ => accent,
                };
                lines.linestrip_2d((-18..=18).map(|i| point(i, width as f32)), color);
            }
        }
    }
}

const BASE_PLAYER_SCALE: f32 = 1.0;

type VelocityChangedPlayerQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static Velocity,
        Option<&'static VisualEffect>,
    ),
    (With<Player>, Changed<Velocity>),
>;

type PlayerStateChangedQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static PlayerState,
        Option<&'static VisualEffect>,
    ),
    (With<Player>, Changed<PlayerState>),
>;

type ButtonHoverTransformQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static mut Transform),
    (Changed<Interaction>, With<Button>),
>;

type RunEffectPlayerQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static Velocity,
        &'static PlayerState,
        Option<&'static VisualEffect>,
    ),
    With<Player>,
>;

/// 视觉效果组件
#[derive(Component)]
pub struct VisualEffect {
    pub effect_type: EffectType,
    pub duration: f32,
    pub elapsed: f32,
    pub intensity: f32,
    pub applied_scale: Vec3,
    pub translation_offset: Vec3,
}

/// 效果类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectType {
    JumpScale,    // 跳跃时的缩放效果
    LandShake,    // 着陆时的震动效果
    RunBob,       // 跑步时的上下摆动
    CrouchSquash, // 蹲下时的压扁效果
}

impl VisualEffect {
    pub fn new(effect_type: EffectType, duration: f32, intensity: f32) -> Self {
        Self {
            effect_type,
            duration,
            elapsed: 0.0,
            intensity,
            applied_scale: Vec3::ONE,
            translation_offset: Vec3::ZERO,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.elapsed >= self.duration
    }

    pub fn progress(&self) -> f32 {
        (self.elapsed / self.duration).clamp(0.0, 1.0)
    }
}

fn should_trigger_effect(active_effect: Option<&VisualEffect>, _next_effect: EffectType) -> bool {
    match active_effect {
        None => true,
        // 2026稳态策略：同一实体同一时刻只允许一个视觉效果，
        // 避免中途覆盖导致的缩放/位移基准漂移。
        Some(effect) => effect.is_finished(),
    }
}

/// 跳跃视觉效果触发器
pub fn trigger_jump_effect(mut commands: Commands, mut player_query: VelocityChangedPlayerQuery) {
    for (entity, _transform, velocity, active_effect) in player_query.iter_mut() {
        // 检测跳跃（向上的速度突然增加）
        if velocity.y > 300.0 && should_trigger_effect(active_effect, EffectType::JumpScale) {
            commands.entity(entity).insert(VisualEffect::new(
                EffectType::JumpScale,
                0.3, // 0.3秒的效果
                1.2, // 120%的缩放
            ));
        }
    }
}

/// 着陆视觉效果触发器
pub fn trigger_land_effect(mut commands: Commands, mut player_query: PlayerStateChangedQuery) {
    for (entity, _transform, player_state, active_effect) in player_query.iter_mut() {
        // 检测着陆（刚刚接触地面）
        if player_state.is_grounded && should_trigger_effect(active_effect, EffectType::LandShake) {
            commands.entity(entity).insert(VisualEffect::new(
                EffectType::LandShake,
                0.2,  // 0.2秒的震动
                0.05, // 轻微的震动强度
            ));
        }
    }
}

/// 跑步视觉效果
pub fn trigger_run_effect(mut commands: Commands, mut player_query: RunEffectPlayerQuery) {
    for (entity, _transform, velocity, player_state, active_effect) in player_query.iter_mut() {
        // 检测跑步（在地面上且有水平速度）
        if player_state.is_grounded
            && velocity.x.abs() > 50.0
            && should_trigger_effect(active_effect, EffectType::RunBob)
        {
            // 检查是否已经有跑步效果
            commands.entity(entity).insert(VisualEffect::new(
                EffectType::RunBob,
                0.5,  // 0.5秒的摆动周期
                0.02, // 轻微的上下摆动
            ));
        }
    }
}

/// 蹲下视觉效果
pub fn trigger_crouch_effect(mut commands: Commands, mut player_query: PlayerStateChangedQuery) {
    for (entity, _transform, player_state, active_effect) in player_query.iter_mut() {
        // 检测蹲下状态变化
        if player_state.is_crouching
            && should_trigger_effect(active_effect, EffectType::CrouchSquash)
        {
            commands.entity(entity).insert(VisualEffect::new(
                EffectType::CrouchSquash,
                0.2, // 0.2秒的压扁效果
                0.8, // 80%的高度
            ));
        }
    }
}

/// 更新视觉效果
pub fn update_visual_effects(
    mut commands: Commands,
    mut effect_query: Query<(Entity, &mut VisualEffect, &mut Transform), With<Player>>,
    time: Res<Time>,
) {
    for (entity, mut effect, mut transform) in effect_query.iter_mut() {
        // Revert scale multiplier from previous frame so gameplay systems keep authority.
        remove_effect_scale(&mut transform, effect.applied_scale);
        effect.applied_scale = Vec3::ONE;

        // 先还原上一帧应用的位移偏移，保证游戏逻辑系统仍然掌控主位移。
        transform.translation -= effect.translation_offset;
        effect.translation_offset = Vec3::ZERO;

        effect.elapsed += time.delta_secs();

        if effect.is_finished() {
            commands.entity(entity).remove::<VisualEffect>();
            continue;
        }

        // 应用效果
        let (translation_offset, scale_multiplier) = apply_visual_effect(&effect);
        transform.scale *= scale_multiplier;
        effect.applied_scale = scale_multiplier;
        effect.translation_offset = translation_offset;
        transform.translation += effect.translation_offset;
    }
}

/// 应用视觉效果到变换
fn apply_visual_effect(effect: &VisualEffect) -> (Vec3, Vec3) {
    let progress = effect.progress();

    match effect.effect_type {
        EffectType::JumpScale => {
            // 跳跃时的缩放效果（快速放大然后恢复）
            let scale_factor = if progress < 0.3 {
                // 前30%时间快速放大
                1.0 + (effect.intensity - 1.0) * (progress / 0.3)
            } else {
                // 后70%时间恢复正常
                effect.intensity - (effect.intensity - 1.0) * ((progress - 0.3) / 0.7)
            };
            (
                Vec3::ZERO,
                Vec3::new(
                    scale_factor * BASE_PLAYER_SCALE,
                    scale_factor * BASE_PLAYER_SCALE,
                    1.0,
                ),
            )
        }

        EffectType::LandShake => {
            // 着陆时的震动效果
            let shake_intensity = effect.intensity * (1.0 - progress); // 逐渐减弱
            let shake_x = (effect.elapsed * 50.0).sin() * shake_intensity;
            let shake_y = (effect.elapsed * 60.0).cos() * shake_intensity;

            (Vec3::new(shake_x, shake_y, 0.0), Vec3::ONE)
        }

        EffectType::RunBob => {
            // 跑步时的上下摆动
            let bob_offset = (effect.elapsed * 8.0).sin() * effect.intensity;
            (Vec3::new(0.0, bob_offset, 0.0), Vec3::ONE)
        }

        EffectType::CrouchSquash => {
            // 蹲下时的压扁效果
            let squash_factor = if progress < 0.5 {
                // 前50%时间压扁
                1.0 - (1.0 - effect.intensity) * (progress / 0.5)
            } else {
                // 后50%时间恢复
                effect.intensity + (1.0 - effect.intensity) * ((progress - 0.5) / 0.5)
            };
            (
                Vec3::ZERO,
                Vec3::new(1.0, squash_factor * BASE_PLAYER_SCALE, 1.0),
            )
        }
    }
}

fn remove_effect_scale(transform: &mut Transform, applied_scale: Vec3) {
    const SCALE_EPSILON: f32 = 1e-5;

    if applied_scale.x.abs() > SCALE_EPSILON {
        transform.scale.x /= applied_scale.x;
    }
    if applied_scale.y.abs() > SCALE_EPSILON {
        transform.scale.y /= applied_scale.y;
    }
    if applied_scale.z.abs() > SCALE_EPSILON {
        transform.scale.z /= applied_scale.z;
    }
}

/// 简单的UI反馈效果
pub fn button_hover_effect(mut button_query: ButtonHoverTransformQuery) {
    for (interaction, mut transform) in button_query.iter_mut() {
        match *interaction {
            Interaction::Hovered => {
                transform.scale = Vec3::splat(1.05); // 轻微放大
            }
            Interaction::Pressed => {
                transform.scale = Vec3::splat(0.95); // 轻微缩小
            }
            Interaction::None => {
                transform.scale = Vec3::splat(1.0); // 恢复正常
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_effect_blocks_same_effect_retrigger() {
        let active = VisualEffect::new(EffectType::JumpScale, 0.3, 1.2);
        assert!(!should_trigger_effect(Some(&active), EffectType::JumpScale));
    }

    #[test]
    fn active_effect_blocks_different_effect_switch() {
        let active = VisualEffect::new(EffectType::JumpScale, 0.3, 1.2);
        assert!(!should_trigger_effect(Some(&active), EffectType::RunBob));
    }

    #[test]
    fn jump_scale_stays_within_configured_bounds() {
        let mut effect = VisualEffect::new(EffectType::JumpScale, 0.3, 1.2);
        let mut transform = Transform::default();
        for elapsed in [0.01, 0.05, 0.09, 0.15, 0.21, 0.27] {
            remove_effect_scale(&mut transform, effect.applied_scale);
            effect.applied_scale = Vec3::ONE;
            effect.elapsed = elapsed;
            let (_, scale_multiplier) = apply_visual_effect(&effect);
            transform.scale *= scale_multiplier;
            effect.applied_scale = scale_multiplier;
            assert!(
                transform.scale.x >= 1.0 - 1e-4 && transform.scale.x <= 1.2 + 1e-4,
                "jump scale out of range: {}",
                transform.scale.x
            );
        }
    }

    #[test]
    fn effect_cleanup_does_not_lock_in_old_scale_baseline() {
        let mut effect = VisualEffect::new(EffectType::CrouchSquash, 0.2, 0.8);
        let mut transform = Transform::default();

        remove_effect_scale(&mut transform, effect.applied_scale);
        let (_, scale_multiplier) = apply_visual_effect(&effect);
        transform.scale *= scale_multiplier;
        effect.applied_scale = scale_multiplier;

        // Simulate gameplay systems restoring canonical standing scale while effect is still active.
        transform.scale = Vec3::ONE;

        remove_effect_scale(&mut transform, effect.applied_scale);
        effect.applied_scale = Vec3::ONE;
        effect.elapsed = 0.25;
        assert!(effect.is_finished());

        assert_eq!(
            transform.scale,
            Vec3::ONE,
            "ending a visual effect must not restore stale pre-effect scale"
        );
    }
}

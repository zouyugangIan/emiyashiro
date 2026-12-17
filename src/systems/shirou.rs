use bevy::prelude::*;

use crate::{
    asset_paths,
    components::{AttackAnimationState, AttackAnimationStyle, Health, Player, shirou::ShroudState},
    events::{DamageEvent, DamageSource},
};

use super::input::{GameInput, controls::Intent};
use crate::components::{AttackMomentum, LedgeTraversal};

type ReleasePlayer<'a> = (
    Entity,
    &'a mut ShroudState,
    &'a Health,
    Option<&'a mut AttackAnimationState>,
    Option<&'a LedgeTraversal>,
);

pub fn handle_shroud_input(
    mut commands: Commands,
    mut input: ResMut<GameInput>,
    mut query: Query<ReleasePlayer, With<Player>>,
    mut damage_writer: MessageWriter<DamageEvent>,
) {
    if input
        .combat
        .pressed
        .is_none_or(|press| press.intent != Intent::Release)
    {
        return;
    }
    input.combat.pressed = None;
    let Ok((entity, mut shroud, health, animation, traversal)) = query.single_mut() else {
        return;
    };
    if traversal.is_some_and(LedgeTraversal::is_active) || shroud.is_released {
        return;
    }
    if health.current <= shroud.activation_health_cost {
        input.combat.notify("Not enough HP to release");
        return;
    }
    shroud.enable_release();
    input.combat.queued = None;
    input.combat.notice = None;
    commands
        .entity(entity)
        .remove::<(AttackMomentum, super::combat::action::Action)>();
    damage_writer.write(DamageEvent {
        target: entity,
        amount: shroud.activation_health_cost,
        source: DamageSource::ShroudDrain,
    });
    if let Some(mut animation) = animation {
        let duration = (asset_paths::HF_SHIROU_OVEREDGE_RELEASE_FRAME_COUNT as f32 + 1.)
            * asset_paths::HF_SHIROU_OVEREDGE_ATTACK_FRAME_DURATION_SECS;
        animation.trigger_with_style(duration, AttackAnimationStyle::OveredgeRelease);
    }
}

/// 圣骸布状态更新：维护临时解放计时，超时自动恢复。
pub fn shroud_health_drain(time: Res<Time>, mut query: Query<&mut ShroudState, With<Player>>) {
    for mut shroud in query.iter_mut() {
        if !shroud.is_released {
            continue;
        }

        if shroud.tick(time.delta()) {
            info!("Shroud timeout reached: reverted to normal projectiles");
        }
    }
}

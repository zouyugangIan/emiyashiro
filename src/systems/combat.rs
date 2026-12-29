//! 战斗系统 - 攻击、投射物、命中与伤害结算

use super::input::{
    GameInput,
    controls::{BufferedAction, Intent},
};
use crate::{
    asset_paths,
    components::*,
    events::{CameraImpulseEvent, DamageEvent, DamageSource},
    resources::{GameConfig, GameplayTuning},
    states::GameState,
};
use bevy::prelude::*;

pub mod action;
mod deflect;
pub use deflect::deflect_bolt;
mod routes;
pub mod spells;
pub mod trails;
const PLAYER_CONTACT_DAMAGE_COOLDOWN: f32 = 1.0;
const REFERENCE_ACTION_VFX_FRAME_SECS: f32 = 0.045;

const ENEMY_PROJECTILE_RENDER_SIZE: Vec2 = Vec2::new(16.0, 16.0);
const ENEMY_PROJECTILE_COLLISION_SIZE: Vec2 = Vec2::new(16.0, 16.0);

#[derive(Clone, Copy)]
struct KnifeAttackPreset {
    damage: f32,
    cooldown: f32,
    windup_secs: f32,
    lifetime: f32,
    hitbox_size: Vec2,
    x_offset: f32,
    y_offset: f32,
    crouch_y_offset: f32,
    slash_color: Color,
    knockback_x: f32,
    knockback_y: f32,
    hit_stop_secs: f32,
}

#[derive(Component, Debug)]
pub struct KnifeSlash {
    pub damage: f32,
    pub lifetime: Timer,
    pub combo_step: u8,
    pub knockback_x: f32,
    pub knockback_y: f32,
    pub hit_stop_secs: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct KnifeSlashFeedback {
    pub camera_intensity: f32,
    pub camera_duration: f32,
    pub hit_stop_freeze_speed: f32,
    pub base_alpha: f32,
    pub visual_expand: f32,
    pub visual_spin: f32,
}

#[derive(Component, Debug)]
pub struct AttackReferenceActionVfx {
    owner: Entity,
    timer: Timer,
    frame_start: usize,
    frame_count: usize,
    base_alpha: f32,
    drift: Vec2,
}

#[derive(Component, Debug)]
pub struct PendingKnifeAttack {
    owner: Entity,
    serial: u32,
    pub(super) combo_step: u8,
    pub(super) facing: f32,
    is_crouching: bool,
    pub(super) overedge_enabled: bool,
    pub(super) attack_style: AttackAnimationStyle,
}

type PlayerKnifeAttackItem<'a> = (
    Entity,
    Option<&'a Transform>,
    Option<&'a Sprite>,
    Option<&'a SpriteAnimationSheets>,
    &'a mut Velocity,
    &'a PlayerState,
    Option<&'a FacingDirection>,
    &'a mut ShroudState,
    &'a mut AttackAnimationState,
    Option<&'a mut action::Action>,
    Option<&'a LedgeTraversal>,
    Option<&'a mut DamageInvulnerability>,
);

type PlayerProjectileItem<'a> = (
    &'a Transform,
    Option<&'a FacingDirection>,
    Option<&'a AttackAnimationState>,
);

type KnifeSlashCleanupItem<'a> = (
    Entity,
    &'a mut KnifeSlash,
    Option<&'a KnifeSlashFeedback>,
    Option<&'a mut Sprite>,
    Option<&'a mut Transform>,
);

#[derive(Component, Debug, Clone)]
pub struct EnemyProjectile {
    pub damage: f32,
    pub lifetime: f32,
    pub elapsed: f32,
}

impl EnemyProjectile {
    pub fn new(damage: f32, lifetime: f32) -> Self {
        Self {
            damage,
            lifetime,
            elapsed: 0.0,
        }
    }

    pub fn is_expired(&self) -> bool {
        self.elapsed >= self.lifetime
    }
}

/// 近战命中时的短暂停顿（HitStop）。
#[derive(Resource, Debug, Clone)]
pub struct HitStopState {
    pub remaining: f32,
    pub freeze_speed: f32,
}

impl Default for HitStopState {
    fn default() -> Self {
        Self {
            remaining: 0.0,
            freeze_speed: 1.0,
        }
    }
}

impl HitStopState {
    pub fn trigger(&mut self, duration: f32, freeze_speed: f32) {
        if duration <= 0.0 {
            return;
        }

        if duration > self.remaining {
            self.remaining = duration;
        }

        let clamped_speed = freeze_speed.clamp(0.05, 1.0);
        if self.freeze_speed >= 1.0 || clamped_speed < self.freeze_speed {
            self.freeze_speed = clamped_speed;
        }
    }
}

fn knife_attack_preset(step: u8, overedge: bool) -> KnifeAttackPreset {
    let base = match step {
        1 => KnifeAttackPreset {
            damage: 6.0,
            cooldown: 0.28,
            windup_secs: 0.11,
            lifetime: 0.09,
            hitbox_size: Vec2::new(72.0, 34.0),
            x_offset: 58.0,
            y_offset: 12.0,
            crouch_y_offset: -8.0,
            slash_color: Color::srgba(0.96, 0.96, 1.0, 0.20),
            knockback_x: 90.0,
            knockback_y: 10.0,
            hit_stop_secs: 0.018,
        },
        2 => KnifeAttackPreset {
            damage: 8.0,
            cooldown: 0.26,
            windup_secs: 0.10,
            lifetime: 0.10,
            hitbox_size: Vec2::new(82.0, 38.0),
            x_offset: 66.0,
            y_offset: 14.0,
            crouch_y_offset: -6.0,
            slash_color: Color::srgba(0.98, 0.88, 0.84, 0.23),
            knockback_x: 130.0,
            knockback_y: 20.0,
            hit_stop_secs: 0.024,
        },
        _ => KnifeAttackPreset {
            damage: 12.0,
            cooldown: 0.30,
            windup_secs: 0.08,
            lifetime: 0.12,
            hitbox_size: Vec2::new(96.0, 44.0),
            x_offset: 74.0,
            y_offset: 16.0,
            crouch_y_offset: -4.0,
            slash_color: Color::srgba(1.0, 0.78, 0.65, 0.27),
            knockback_x: 220.0,
            knockback_y: 35.0,
            hit_stop_secs: 0.035,
        },
    };

    if overedge {
        KnifeAttackPreset {
            damage: base.damage * 1.25,
            cooldown: (base.cooldown - 0.03).max(0.14),
            windup_secs: (base.windup_secs - 0.01).max(0.04),
            lifetime: base.lifetime,
            hitbox_size: base.hitbox_size * Vec2::new(1.12, 1.06),
            x_offset: base.x_offset + 6.0,
            y_offset: base.y_offset + 2.0,
            crouch_y_offset: base.crouch_y_offset,
            slash_color: Color::srgba(1.0, 0.58, 0.48, 0.32),
            knockback_x: base.knockback_x * 1.25,
            knockback_y: base.knockback_y * 1.2,
            hit_stop_secs: base.hit_stop_secs + 0.008,
        }
    } else {
        base
    }
}

fn knife_attack_preset_for_style(
    step: u8,
    overedge: bool,
    style: AttackAnimationStyle,
) -> KnifeAttackPreset {
    let base = knife_attack_preset(step, overedge);

    let family_preset = match style {
        AttackAnimationStyle::AirCombo | AttackAnimationStyle::AirComboRow(_) => {
            KnifeAttackPreset {
                cooldown: base.cooldown.max(0.24),
                windup_secs: 0.07,
                lifetime: 0.11,
                hitbox_size: base.hitbox_size * Vec2::new(1.08, 1.18),
                y_offset: 28.0,
                crouch_y_offset: 12.0,
                knockback_y: base.knockback_y + 26.0,
                slash_color: Color::srgba(0.84, 0.96, 1.0, 0.26),
                ..base
            }
        }
        AttackAnimationStyle::HeavyRef | AttackAnimationStyle::HeavyRefRow(_) => {
            KnifeAttackPreset {
                damage: base.damage * 1.45,
                cooldown: base.cooldown.max(0.42),
                windup_secs: 0.16,
                lifetime: 0.14,
                hitbox_size: base.hitbox_size * Vec2::new(1.35, 1.25),
                x_offset: base.x_offset + 18.0,
                slash_color: Color::srgba(1.0, 0.30, 0.24, 0.34),
                knockback_x: base.knockback_x * 1.45,
                knockback_y: base.knockback_y + 18.0,
                hit_stop_secs: base.hit_stop_secs + 0.025,
                ..base
            }
        }
        AttackAnimationStyle::UltimateRef | AttackAnimationStyle::UltimateRefRow(_) => {
            KnifeAttackPreset {
                damage: base.damage * 2.6,
                cooldown: base.cooldown.max(1.05),
                windup_secs: 0.22,
                lifetime: 0.18,
                hitbox_size: Vec2::new(190.0, 116.0),
                x_offset: 96.0,
                y_offset: 24.0,
                crouch_y_offset: 10.0,
                slash_color: Color::srgba(1.0, 0.18, 0.14, 0.40),
                knockback_x: base.knockback_x * 2.2,
                knockback_y: 90.0,
                hit_stop_secs: base.hit_stop_secs + 0.06,
            }
        }
        AttackAnimationStyle::MobilityRef | AttackAnimationStyle::MobilityRefRow(_) => {
            KnifeAttackPreset {
                damage: base.damage * 0.95,
                cooldown: base.cooldown.min(0.24),
                windup_secs: 0.045,
                lifetime: 0.10,
                hitbox_size: base.hitbox_size * Vec2::new(1.18, 0.95),
                x_offset: base.x_offset + 24.0,
                y_offset: 4.0,
                crouch_y_offset: -6.0,
                slash_color: Color::srgba(1.0, 0.22, 0.16, 0.28),
                knockback_x: base.knockback_x * 1.25,
                knockback_y: base.knockback_y * 0.7,
                hit_stop_secs: base.hit_stop_secs + 0.006,
            }
        }
        AttackAnimationStyle::NinjutsuRef | AttackAnimationStyle::NinjutsuRefRow(_) => {
            KnifeAttackPreset {
                damage: base.damage,
                cooldown: base.cooldown.max(0.54),
                windup_secs: 0.18,
                lifetime: 0.0,
                hitbox_size: Vec2::ZERO,
                slash_color: Color::srgba(0.0, 0.0, 0.0, 0.0),
                hit_stop_secs: 0.0,
                ..base
            }
        }
        AttackAnimationStyle::WeaponProjRef | AttackAnimationStyle::WeaponProjRefRow(_) => {
            KnifeAttackPreset {
                damage: base.damage * 1.25,
                cooldown: base.cooldown.max(0.46),
                windup_secs: 0.13,
                lifetime: 0.13,
                hitbox_size: base.hitbox_size * Vec2::new(1.25, 1.08),
                x_offset: base.x_offset + 12.0,
                slash_color: Color::srgba(1.0, 0.24, 0.20, 0.32),
                knockback_x: base.knockback_x * 1.28,
                knockback_y: base.knockback_y + 8.0,
                hit_stop_secs: base.hit_stop_secs + 0.014,
                ..base
            }
        }
        _ => base,
    };

    tune_reference_row_attack_preset(family_preset, style)
}

fn tune_reference_row_attack_preset(
    preset: KnifeAttackPreset,
    style: AttackAnimationStyle,
) -> KnifeAttackPreset {
    match style {
        AttackAnimationStyle::GroundLightRow(1) => KnifeAttackPreset {
            damage: preset.damage * 0.92,
            cooldown: preset.cooldown.min(0.22),
            windup_secs: 0.055,
            lifetime: 0.075,
            hitbox_size: Vec2::new(66.0, 32.0),
            x_offset: 54.0,
            y_offset: 12.0,
            knockback_x: 82.0,
            hit_stop_secs: preset.hit_stop_secs.min(0.018),
            ..preset
        },
        AttackAnimationStyle::GroundLightRow(2) => KnifeAttackPreset {
            damage: preset.damage * 1.04,
            hitbox_size: Vec2::new(78.0, 56.0),
            y_offset: 24.0,
            knockback_x: preset.knockback_x * 1.05,
            knockback_y: 46.0,
            hit_stop_secs: preset.hit_stop_secs + 0.006,
            ..preset
        },
        AttackAnimationStyle::GroundLightRow(3) => KnifeAttackPreset {
            damage: preset.damage * 1.18,
            cooldown: preset.cooldown.max(0.30),
            windup_secs: 0.075,
            lifetime: 0.11,
            hitbox_size: Vec2::new(124.0, 34.0),
            x_offset: 82.0,
            knockback_x: preset.knockback_x * 1.42,
            knockback_y: preset.knockback_y + 8.0,
            hit_stop_secs: preset.hit_stop_secs + 0.012,
            ..preset
        },
        AttackAnimationStyle::GroundLightRow(4) => KnifeAttackPreset {
            damage: preset.damage * 1.08,
            cooldown: preset.cooldown.max(0.31),
            lifetime: 0.13,
            hitbox_size: Vec2::new(138.0, 30.0),
            x_offset: 42.0,
            y_offset: 5.0,
            crouch_y_offset: -5.0,
            knockback_x: preset.knockback_x * 1.18,
            knockback_y: 8.0,
            hit_stop_secs: preset.hit_stop_secs + 0.01,
            ..preset
        },
        AttackAnimationStyle::GroundLightRow(5) => KnifeAttackPreset {
            damage: preset.damage * 1.30,
            cooldown: preset.cooldown.max(0.36),
            windup_secs: 0.09,
            lifetime: 0.13,
            hitbox_size: Vec2::new(98.0, 86.0),
            x_offset: 68.0,
            y_offset: 38.0,
            knockback_x: preset.knockback_x * 1.20,
            knockback_y: 580.0,
            hit_stop_secs: preset.hit_stop_secs + 0.02,
            ..preset
        },
        AttackAnimationStyle::HeavyRefRow(1) => KnifeAttackPreset {
            damage: preset.damage * 0.95,
            hitbox_size: Vec2::new(116.0, 58.0),
            x_offset: 78.0,
            ..preset
        },
        AttackAnimationStyle::HeavyRefRow(2) => KnifeAttackPreset {
            damage: preset.damage * 1.05,
            hitbox_size: Vec2::new(104.0, 128.0),
            x_offset: 68.0,
            y_offset: 38.0,
            knockback_y: 92.0,
            hit_stop_secs: preset.hit_stop_secs + 0.012,
            ..preset
        },
        AttackAnimationStyle::HeavyRefRow(3) => KnifeAttackPreset {
            damage: preset.damage * 1.18,
            cooldown: preset.cooldown.max(0.48),
            hitbox_size: Vec2::new(174.0, 44.0),
            x_offset: 112.0,
            y_offset: 18.0,
            knockback_x: preset.knockback_x * 1.34,
            knockback_y: preset.knockback_y + 8.0,
            hit_stop_secs: preset.hit_stop_secs + 0.018,
            ..preset
        },
        AttackAnimationStyle::HeavyRefRow(4) => KnifeAttackPreset {
            damage: preset.damage * 1.12,
            cooldown: preset.cooldown.max(0.50),
            lifetime: 0.16,
            hitbox_size: Vec2::new(172.0, 48.0),
            x_offset: 42.0,
            y_offset: 8.0,
            knockback_x: preset.knockback_x * 1.18,
            knockback_y: 18.0,
            hit_stop_secs: preset.hit_stop_secs + 0.016,
            ..preset
        },
        AttackAnimationStyle::HeavyRefRow(5) => KnifeAttackPreset {
            damage: preset.damage * 1.42,
            cooldown: preset.cooldown.max(0.64),
            windup_secs: 0.19,
            lifetime: 0.18,
            hitbox_size: Vec2::new(206.0, 126.0),
            x_offset: 86.0,
            y_offset: 34.0,
            knockback_x: preset.knockback_x * 1.50,
            knockback_y: 76.0,
            hit_stop_secs: preset.hit_stop_secs + 0.04,
            ..preset
        },
        AttackAnimationStyle::AirComboRow(1) => KnifeAttackPreset {
            hitbox_size: Vec2::new(82.0, 58.0),
            y_offset: 32.0,
            knockback_y: 58.0,
            ..preset
        },
        AttackAnimationStyle::AirComboRow(2) => KnifeAttackPreset {
            damage: preset.damage * 1.08,
            hitbox_size: Vec2::new(126.0, 36.0),
            x_offset: 86.0,
            y_offset: 24.0,
            knockback_x: preset.knockback_x * 1.28,
            ..preset
        },
        AttackAnimationStyle::AirComboRow(3) => KnifeAttackPreset {
            damage: preset.damage * 1.16,
            cooldown: preset.cooldown.max(0.30),
            hitbox_size: Vec2::new(78.0, 118.0),
            x_offset: 48.0,
            y_offset: -18.0,
            knockback_y: -16.0,
            hit_stop_secs: preset.hit_stop_secs + 0.014,
            ..preset
        },
        AttackAnimationStyle::AirComboRow(4) => KnifeAttackPreset {
            damage: preset.damage * 1.20,
            cooldown: preset.cooldown.max(0.34),
            lifetime: 0.14,
            hitbox_size: Vec2::new(154.0, 74.0),
            x_offset: 34.0,
            y_offset: 8.0,
            knockback_x: preset.knockback_x * 1.15,
            knockback_y: 44.0,
            ..preset
        },
        AttackAnimationStyle::AirComboRow(5) => KnifeAttackPreset {
            damage: preset.damage * 1.36,
            cooldown: preset.cooldown.max(0.40),
            windup_secs: 0.10,
            lifetime: 0.16,
            hitbox_size: Vec2::new(118.0, 136.0),
            x_offset: 58.0,
            y_offset: -26.0,
            knockback_x: preset.knockback_x * 1.22,
            knockback_y: -34.0,
            hit_stop_secs: preset.hit_stop_secs + 0.026,
            ..preset
        },
        AttackAnimationStyle::MobilityRefRow(2) => KnifeAttackPreset {
            damage: preset.damage * 0.96,
            hitbox_size: Vec2::new(128.0, 28.0),
            x_offset: 88.0,
            y_offset: 0.0,
            crouch_y_offset: -5.0,
            knockback_y: 6.0,
            ..preset
        },
        AttackAnimationStyle::MobilityRefRow(3) => KnifeAttackPreset {
            damage: preset.damage * 0.82,
            cooldown: preset.cooldown.max(0.30),
            hitbox_size: Vec2::new(88.0, 46.0),
            x_offset: 34.0,
            y_offset: 14.0,
            knockback_x: -preset.knockback_x.abs() * 0.60,
            knockback_y: 30.0,
            ..preset
        },
        AttackAnimationStyle::MobilityRefRow(4) => KnifeAttackPreset {
            damage: preset.damage * 1.08,
            cooldown: preset.cooldown.max(0.34),
            hitbox_size: Vec2::new(96.0, 88.0),
            x_offset: 52.0,
            y_offset: 42.0,
            knockback_x: preset.knockback_x * 0.92,
            knockback_y: 112.0,
            hit_stop_secs: preset.hit_stop_secs + 0.012,
            ..preset
        },
        AttackAnimationStyle::UltimateRefRow(1) => KnifeAttackPreset {
            damage: preset.damage * 0.95,
            hitbox_size: Vec2::new(202.0, 136.0),
            x_offset: 52.0,
            y_offset: 34.0,
            knockback_y: 76.0,
            ..preset
        },
        AttackAnimationStyle::UltimateRefRow(2) => KnifeAttackPreset {
            damage: preset.damage * 1.18,
            hitbox_size: Vec2::new(260.0, 82.0),
            x_offset: 142.0,
            y_offset: 24.0,
            knockback_x: preset.knockback_x * 1.35,
            knockback_y: 54.0,
            hit_stop_secs: preset.hit_stop_secs + 0.026,
            ..preset
        },
        AttackAnimationStyle::UltimateRefRow(3) => KnifeAttackPreset {
            damage: preset.damage * 1.30,
            cooldown: preset.cooldown.max(1.20),
            windup_secs: 0.26,
            hitbox_size: Vec2::new(248.0, 168.0),
            x_offset: 76.0,
            y_offset: 54.0,
            knockback_x: preset.knockback_x * 1.20,
            knockback_y: 124.0,
            hit_stop_secs: preset.hit_stop_secs + 0.04,
            ..preset
        },
        AttackAnimationStyle::WeaponProjRefRow(1) => KnifeAttackPreset {
            damage: preset.damage * 0.94,
            hitbox_size: Vec2::new(92.0, 46.0),
            x_offset: 68.0,
            ..preset
        },
        AttackAnimationStyle::WeaponProjRefRow(2) => KnifeAttackPreset {
            damage: preset.damage * 1.08,
            hitbox_size: Vec2::new(116.0, 58.0),
            x_offset: 64.0,
            knockback_y: preset.knockback_y + 18.0,
            ..preset
        },
        AttackAnimationStyle::WeaponProjRefRow(3) => KnifeAttackPreset {
            damage: preset.damage * 1.22,
            cooldown: preset.cooldown.max(0.50),
            hitbox_size: Vec2::new(158.0, 50.0),
            x_offset: 106.0,
            knockback_x: preset.knockback_x * 1.34,
            ..preset
        },
        AttackAnimationStyle::WeaponProjRefRow(4) => KnifeAttackPreset {
            damage: preset.damage * 1.16,
            cooldown: preset.cooldown.max(0.54),
            windup_secs: 0.15,
            hitbox_size: Vec2::new(136.0, 78.0),
            x_offset: 86.0,
            y_offset: 30.0,
            knockback_x: preset.knockback_x * 1.16,
            knockback_y: preset.knockback_y + 44.0,
            hit_stop_secs: preset.hit_stop_secs + 0.018,
            ..preset
        },
        _ => preset,
    }
}

fn reference_action_lock_floor(style: AttackAnimationStyle) -> Option<f32> {
    match style {
        AttackAnimationStyle::GroundLightRow(1) => Some(0.18),
        AttackAnimationStyle::GroundLightRow(2) => Some(0.22),
        AttackAnimationStyle::GroundLightRow(3) => Some(0.28),
        AttackAnimationStyle::GroundLightRow(4) => Some(0.30),
        AttackAnimationStyle::GroundLightRow(5) => Some(0.34),
        AttackAnimationStyle::GroundLightRow(_) => Some(0.24),
        AttackAnimationStyle::AirComboRow(1) => Some(0.22),
        AttackAnimationStyle::AirComboRow(2) => Some(0.24),
        AttackAnimationStyle::AirComboRow(3) => Some(0.30),
        AttackAnimationStyle::AirComboRow(4) => Some(0.32),
        AttackAnimationStyle::AirComboRow(5) => Some(0.38),
        AttackAnimationStyle::AirComboRow(_) => Some(0.26),
        AttackAnimationStyle::HeavyRefRow(1) => Some(0.36),
        AttackAnimationStyle::HeavyRefRow(2) => Some(0.42),
        AttackAnimationStyle::HeavyRefRow(3) => Some(0.46),
        AttackAnimationStyle::HeavyRefRow(4) => Some(0.48),
        AttackAnimationStyle::HeavyRefRow(5) => Some(0.58),
        AttackAnimationStyle::HeavyRefRow(_) => Some(0.40),
        AttackAnimationStyle::UltimateRefRow(1) => Some(0.78),
        AttackAnimationStyle::UltimateRefRow(2) => Some(0.86),
        AttackAnimationStyle::UltimateRefRow(3) => Some(0.96),
        AttackAnimationStyle::UltimateRefRow(_) => Some(0.80),
        AttackAnimationStyle::MobilityRefRow(1) | AttackAnimationStyle::MobilityRefRow(2) => {
            Some(0.18)
        }
        AttackAnimationStyle::MobilityRefRow(3) => Some(0.26),
        AttackAnimationStyle::MobilityRefRow(4) => Some(0.32),
        AttackAnimationStyle::NinjutsuRefRow(4) => Some(0.50),
        AttackAnimationStyle::NinjutsuRefRow(_) => Some(0.44),
        AttackAnimationStyle::WeaponProjRefRow(1) => Some(0.32),
        AttackAnimationStyle::WeaponProjRefRow(2) => Some(0.36),
        AttackAnimationStyle::WeaponProjRefRow(3) => Some(0.42),
        AttackAnimationStyle::WeaponProjRefRow(4) => Some(0.46),
        AttackAnimationStyle::WeaponProjRefRow(_) => Some(0.34),
        _ => None,
    }
}

fn slash_feedback_for_style(
    combo_step: u8,
    style: AttackAnimationStyle,
    base_alpha: f32,
    facing: f32,
) -> KnifeSlashFeedback {
    let combo_weight = combo_step as f32;
    let (
        mut camera_intensity,
        mut camera_duration,
        mut hit_stop_freeze_speed,
        mut visual_expand,
        mut visual_spin,
    ): (f32, f32, f32, f32, f32) = match style {
        AttackAnimationStyle::UltimateRef | AttackAnimationStyle::UltimateRefRow(_) => {
            (9.0 + combo_weight * 0.7, 0.13, 0.06, 0.38, 0.46)
        }
        AttackAnimationStyle::HeavyRef
        | AttackAnimationStyle::HeavyRefRow(_)
        | AttackAnimationStyle::OveredgeHeavy => (5.4 + combo_weight * 0.9, 0.09, 0.09, 0.30, 0.34),
        AttackAnimationStyle::WeaponProjRef | AttackAnimationStyle::WeaponProjRefRow(_) => {
            (4.6 + combo_weight * 0.55, 0.075, 0.11, 0.26, 0.30)
        }
        AttackAnimationStyle::MobilityRef | AttackAnimationStyle::MobilityRefRow(_) => {
            (3.4 + combo_weight * 0.45, 0.055, 0.14, 0.24, 0.24)
        }
        AttackAnimationStyle::AirCombo | AttackAnimationStyle::AirComboRow(_) => {
            (3.2 + combo_weight * 0.55, 0.06, 0.13, 0.22, 0.28)
        }
        _ => (2.2 + combo_weight * 0.8, 0.06, 0.14, 0.18, 0.18),
    };

    match style {
        AttackAnimationStyle::GroundLightRow(1) => {
            camera_intensity *= 0.75;
            camera_duration *= 0.80;
            visual_expand *= 0.85;
        }
        AttackAnimationStyle::GroundLightRow(3) | AttackAnimationStyle::AirComboRow(2) => {
            camera_intensity *= 1.12;
            visual_expand *= 1.15;
            visual_spin *= 0.60;
        }
        AttackAnimationStyle::GroundLightRow(5)
        | AttackAnimationStyle::AirComboRow(5)
        | AttackAnimationStyle::WeaponProjRefRow(4) => {
            camera_intensity *= 1.22;
            camera_duration *= 1.12;
            hit_stop_freeze_speed *= 0.86;
            visual_expand *= 1.24;
        }
        AttackAnimationStyle::HeavyRefRow(1) => {
            camera_intensity *= 0.86;
            camera_duration *= 0.88;
            visual_expand *= 0.92;
        }
        AttackAnimationStyle::HeavyRefRow(3) => {
            camera_intensity *= 1.18;
            visual_spin *= 0.55;
        }
        AttackAnimationStyle::HeavyRefRow(5) => {
            camera_intensity *= 1.58;
            camera_duration *= 1.24;
            hit_stop_freeze_speed *= 0.74;
            visual_expand *= 1.42;
        }
        AttackAnimationStyle::UltimateRefRow(3) => {
            camera_intensity *= 1.32;
            camera_duration *= 1.22;
            hit_stop_freeze_speed *= 0.78;
            visual_expand *= 1.34;
        }
        AttackAnimationStyle::MobilityRefRow(3) => {
            camera_intensity *= 0.78;
            hit_stop_freeze_speed *= 1.20;
        }
        AttackAnimationStyle::MobilityRefRow(4) => {
            camera_intensity *= 1.10;
            visual_expand *= 1.18;
        }
        _ => {}
    }

    KnifeSlashFeedback {
        camera_intensity,
        camera_duration,
        hit_stop_freeze_speed: hit_stop_freeze_speed.clamp(0.04, 1.0),
        base_alpha,
        visual_expand,
        visual_spin: visual_spin * if facing < 0.0 { -1.0 } else { 1.0 },
    }
}

fn spawn_knife_slash(
    commands: &mut Commands,
    player_transform: &Transform,
    pending: &PendingKnifeAttack,
    sheets: Option<&SpriteAnimationSheets>,
) {
    let PendingKnifeAttack {
        combo_step,
        facing,
        overedge_enabled,
        attack_style,
        is_crouching,
        ..
    } = *pending;
    let preset = knife_attack_preset_for_style(combo_step, overedge_enabled, attack_style);
    let base_alpha = match attack_style {
        AttackAnimationStyle::UltimateRef | AttackAnimationStyle::UltimateRefRow(_) => 0.40,
        AttackAnimationStyle::HeavyRef
        | AttackAnimationStyle::HeavyRefRow(_)
        | AttackAnimationStyle::OveredgeHeavy => 0.34,
        AttackAnimationStyle::WeaponProjRef | AttackAnimationStyle::WeaponProjRefRow(_) => 0.32,
        AttackAnimationStyle::MobilityRef | AttackAnimationStyle::MobilityRefRow(_) => 0.28,
        AttackAnimationStyle::AirCombo | AttackAnimationStyle::AirComboRow(_) => 0.26,
        _ => 0.22 + combo_step as f32 * 0.03,
    };
    let y_offset = if is_crouching {
        preset.crouch_y_offset
    } else {
        preset.y_offset
    };
    let slash_position = Vec3::new(
        player_transform.translation.x + preset.x_offset * facing,
        (player_transform.translation.y + y_offset).max(GameConfig::GROUND_LEVEL + 3.),
        2.4,
    );
    if let Some(sheets) = sheets {
        trails::burst(
            commands,
            sheets,
            pending,
            slash_position,
            preset.hitbox_size,
        );
    }
    let color = if sheets.is_none() {
        if overedge_enabled {
            Color::srgb_u8(251, 137, 243)
        } else {
            spells::VIOLET
        }
    } else if overedge_enabled {
        Color::srgb_u8(255, 60, 35)
    } else {
        match attack_style {
            AttackAnimationStyle::UltimateRefRow(1 | 3)
            | AttackAnimationStyle::WeaponProjRefRow(_) => super::bow::GOLD,
            AttackAnimationStyle::GroundLightRow(_) => Color::srgb_u8(255, 100, 68),
            _ => preset.slash_color,
        }
    };
    commands.spawn((
        trails::Trail {
            owner: pending.owner,
            serial: pending.serial,
            style: attack_style,
            facing,
            color,
            targets: Vec::new(),
            connected: false,
            deflected: false,
        },
        Transform::from_translation(slash_position),
        KnifeSlash {
            damage: preset.damage,
            lifetime: Timer::from_seconds(preset.lifetime, TimerMode::Once),
            combo_step,
            knockback_x: preset.knockback_x * facing,
            knockback_y: preset.knockback_y,
            hit_stop_secs: preset.hit_stop_secs,
        },
        crate::systems::collision::CollisionBox::new(preset.hitbox_size),
        slash_feedback_for_style(combo_step, attack_style, base_alpha, facing),
    ));
}

fn should_spawn_reference_action_vfx(style: AttackAnimationStyle) -> bool {
    matches!(
        style,
        AttackAnimationStyle::MobilityRefRow(3)
            | AttackAnimationStyle::MobilityRefRow(4)
            | AttackAnimationStyle::NinjutsuRefRow(4)
    )
}

fn reference_action_vfx_frame_range(style: AttackAnimationStyle) -> Option<(usize, usize)> {
    match style {
        AttackAnimationStyle::MobilityRefRow(row) if (3..=4).contains(&row) => Some((
            (row as usize - 1) * asset_paths::REFERENCE_BOARD_MOBILITY_COLS as usize,
            asset_paths::REFERENCE_BOARD_MOBILITY_COLS as usize,
        )),
        AttackAnimationStyle::NinjutsuRefRow(4) => Some((
            3 * asset_paths::REFERENCE_BOARD_NINJUTSU_COLS as usize,
            asset_paths::REFERENCE_BOARD_NINJUTSU_COLS as usize,
        )),
        _ => None,
    }
}

fn reference_action_vfx_profile(
    style: AttackAnimationStyle,
    facing: f32,
) -> (Vec3, Vec2, Vec2, Color, f32, f32) {
    let direction = if facing < 0.0 { -1.0 } else { 1.0 };

    match style {
        AttackAnimationStyle::MobilityRefRow(3) => (
            Vec3::new(-direction * 46.0, 18.0, 2.18),
            Vec2::new(138.0, 26.0),
            Vec2::new(-direction * 120.0, 28.0),
            Color::srgba(1.0, 0.16, 0.08, 0.24),
            0.24,
            -0.12 * direction,
        ),
        AttackAnimationStyle::MobilityRefRow(4) => (
            Vec3::new(direction * 24.0, 52.0, 2.18),
            Vec2::new(82.0, 34.0),
            Vec2::new(direction * 92.0, 118.0),
            Color::srgba(0.54, 0.86, 1.0, 0.22),
            0.22,
            0.54 * direction,
        ),
        AttackAnimationStyle::NinjutsuRefRow(4) => (
            Vec3::new(-direction * 24.0, 18.0, 2.17),
            Vec2::new(170.0, 22.0),
            Vec2::new(-direction * 76.0, 8.0),
            Color::srgba(1.0, 0.05, 0.05, 0.22),
            0.22,
            -0.04 * direction,
        ),
        _ => (
            Vec3::new(0.0, 0.0, 2.16),
            Vec2::new(120.0, 22.0),
            Vec2::ZERO,
            Color::srgba(1.0, 0.20, 0.12, 0.20),
            0.20,
            0.0,
        ),
    }
}

fn reference_action_uses_split_row_sheet(
    sprite_sheets: Option<&SpriteAnimationSheets>,
    style: AttackAnimationStyle,
) -> bool {
    let Some(sprite_sheets) = sprite_sheets else {
        return false;
    };

    match style {
        AttackAnimationStyle::GroundLight | AttackAnimationStyle::GroundLightRow(_) => {
            !sprite_sheets.reference_ground_light_row_textures.is_empty()
        }
        AttackAnimationStyle::AirCombo | AttackAnimationStyle::AirComboRow(_) => {
            !sprite_sheets.reference_air_combo_row_textures.is_empty()
        }
        AttackAnimationStyle::HeavyRef | AttackAnimationStyle::HeavyRefRow(_) => {
            !sprite_sheets.reference_heavy_row_textures.is_empty()
        }
        AttackAnimationStyle::UltimateRef | AttackAnimationStyle::UltimateRefRow(_) => {
            !sprite_sheets.reference_ultimate_row_textures.is_empty()
        }
        AttackAnimationStyle::MobilityRef | AttackAnimationStyle::MobilityRefRow(_) => {
            !sprite_sheets.reference_mobility_row_textures.is_empty()
        }
        AttackAnimationStyle::NinjutsuRef | AttackAnimationStyle::NinjutsuRefRow(_) => {
            !sprite_sheets.reference_ninjutsu_row_textures.is_empty()
        }
        AttackAnimationStyle::WeaponProjRef | AttackAnimationStyle::WeaponProjRefRow(_) => {
            !sprite_sheets.reference_weapon_proj_row_textures.is_empty()
        }
        _ => false,
    }
}

fn reference_action_vfx_sheet(
    sprite_sheets: Option<&SpriteAnimationSheets>,
    style: AttackAnimationStyle,
) -> Option<(&Handle<Image>, &Handle<TextureAtlasLayout>, usize, usize)> {
    let sprite_sheets = sprite_sheets?;
    let (texture, layout) =
        sprite_sheets.select_sheet_for_attack_style(&AnimationType::Attacking, style)?;
    let (mut frame_start, frame_count) = reference_action_vfx_frame_range(style)?;
    if reference_action_uses_split_row_sheet(Some(sprite_sheets), style) {
        frame_start = 0;
    }

    let available_frame_count = sprite_sheets.attacking_frame_count(style)?;
    let frame_end = frame_start.checked_add(frame_count)?;
    if frame_count == 0 || frame_end > available_frame_count {
        warn!(
            "Skipping reference action VFX for {:?}: frame range {}..{} exceeds {} available frames",
            style, frame_start, frame_end, available_frame_count
        );
        return None;
    }

    // The start of the wall kick contains scenery. Use only the free poses.
    if style == AttackAnimationStyle::MobilityRefRow(4) {
        return Some((texture, layout, frame_start + 3, frame_count - 3));
    }
    Some((texture, layout, frame_start, frame_count))
}

fn spawn_reference_action_vfx(
    commands: &mut Commands,
    owner: Entity,
    player_transform: &Transform,
    sprite_sheets: Option<&SpriteAnimationSheets>,
    facing: f32,
    attack_style: AttackAnimationStyle,
) {
    let Some((texture, layout, frame_start, frame_count)) =
        reference_action_vfx_sheet(sprite_sheets, attack_style)
    else {
        return;
    };

    let (offset, mut size, drift, color, alpha, rotation) =
        reference_action_vfx_profile(attack_style, facing);
    size = size.max(Vec2::new(156.0, 144.0));
    let duration = frame_count as f32 * REFERENCE_ACTION_VFX_FRAME_SECS + 0.08;
    let transform = Transform::from_translation(player_transform.translation + offset)
        .with_rotation(Quat::from_rotation_z(rotation));

    commands.spawn((
        Sprite {
            image: texture.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: layout.clone(),
                index: frame_start,
            }),
            color,
            custom_size: Some(size),
            flip_x: facing < 0.0,
            ..default()
        },
        transform,
        AttackReferenceActionVfx {
            owner,
            timer: Timer::from_seconds(duration, TimerMode::Once),
            frame_start,
            frame_count,
            base_alpha: alpha,
            drift,
        },
    ));
}

fn despawn_reference_action_vfx_for_owner(
    commands: &mut Commands,
    owner: Entity,
    reference_vfx_query: &Query<(Entity, &AttackReferenceActionVfx)>,
) {
    for (entity, vfx) in reference_vfx_query.iter() {
        if vfx.owner == owner {
            commands.entity(entity).despawn();
        }
    }
}

fn stable_player_visual_style(style: AttackAnimationStyle) -> AttackAnimationStyle {
    match style {
        AttackAnimationStyle::MobilityRefRow(3) => AttackAnimationStyle::MobilityRefRow(1),
        AttackAnimationStyle::MobilityRefRow(4) => AttackAnimationStyle::MobilityRefRow(2),
        AttackAnimationStyle::NinjutsuRefRow(4) => AttackAnimationStyle::NinjutsuRefRow(1),
        _ => style,
    }
}

fn spawn_attack_reference_action_vfx(
    commands: &mut Commands,
    owner: Entity,
    player_transform: Option<&Transform>,
    _player_sprite: Option<&Sprite>,
    sprite_sheets: Option<&SpriteAnimationSheets>,
    facing: f32,
    attack_style: AttackAnimationStyle,
) {
    if !should_spawn_reference_action_vfx(attack_style) {
        return;
    }

    let Some(player_transform) = player_transform else {
        return;
    };
    spawn_reference_action_vfx(
        commands,
        owner,
        player_transform,
        sprite_sheets,
        facing,
        attack_style,
    );
}

fn apply_attack_movement(
    velocity: &mut Velocity,
    player_state: &PlayerState,
    combo_step: u8,
    facing: f32,
    attack_style: AttackAnimationStyle,
) {
    let direction = if facing < 0.0 { -1.0 } else { 1.0 };

    match attack_style {
        AttackAnimationStyle::GroundLightRow(1) => {
            let target = direction * 92.0;
            if velocity.x.signum() != direction || velocity.x.abs() < target.abs() {
                velocity.x = target;
            }
        }
        AttackAnimationStyle::GroundLightRow(2) => {
            let target = direction * 118.0;
            if velocity.x.signum() != direction || velocity.x.abs() < target.abs() {
                velocity.x = target;
            }
        }
        AttackAnimationStyle::GroundLightRow(3) => {
            velocity.x = velocity.x * 0.28 + direction * 172.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::GroundLightRow(4) => {
            velocity.x = velocity.x * 0.34 + direction * 88.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::GroundLightRow(5) => {
            velocity.x = velocity.x * 0.42 + direction * 110.0;
        }
        AttackAnimationStyle::GroundLightRow(_) | AttackAnimationStyle::GroundLight => {
            let target = direction * (96.0 + combo_step as f32 * 18.0);
            if velocity.x.signum() != direction || velocity.x.abs() < target.abs() {
                velocity.x = target;
            }
        }
        AttackAnimationStyle::HeavyRefRow(2) => {
            velocity.x = velocity.x * 0.30 + direction * 42.0;
            velocity.y = velocity.y.max(48.0);
        }
        AttackAnimationStyle::HeavyRefRow(3) => {
            velocity.x = velocity.x * 0.28 + direction * 122.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::HeavyRefRow(4) => {
            velocity.x *= 0.18;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::HeavyRefRow(5) => {
            velocity.x = velocity.x * 0.16 + direction * 36.0;
            velocity.y = velocity.y.max(28.0);
        }
        AttackAnimationStyle::HeavyRefRow(_) | AttackAnimationStyle::HeavyRef => {
            velocity.x = velocity.x * 0.36 + direction * 54.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::UltimateRefRow(2) => {
            velocity.x = direction * 86.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::UltimateRefRow(3) => {
            velocity.x *= 0.10;
            velocity.y = velocity.y.max(44.0);
        }
        AttackAnimationStyle::UltimateRefRow(_) | AttackAnimationStyle::UltimateRef => {
            velocity.x *= 0.18;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::MobilityRefRow(1) | AttackAnimationStyle::MobilityRef => {
            velocity.x = direction * 420.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::MobilityRefRow(2) => {
            velocity.x = direction * 330.0;
            velocity.y = velocity.y.max(18.0);
        }
        AttackAnimationStyle::MobilityRefRow(3) => {
            velocity.x = -direction * 300.0;
            velocity.y = velocity.y.max(92.0);
        }
        AttackAnimationStyle::MobilityRefRow(4) => {
            velocity.x = direction * 380.0;
            velocity.y = velocity.y.max(220.0);
        }
        AttackAnimationStyle::AirComboRow(2) => {
            velocity.x += direction * 126.0;
            if !player_state.is_grounded {
                velocity.y = velocity.y.max(82.0);
            }
        }
        AttackAnimationStyle::AirComboRow(3) => {
            velocity.x += direction * 58.0;
            if !player_state.is_grounded {
                velocity.y = velocity.y.min(-80.0);
            }
        }
        AttackAnimationStyle::AirComboRow(4) => {
            velocity.x += direction * 42.0;
            if !player_state.is_grounded {
                velocity.y = velocity.y.max(58.0);
            }
        }
        AttackAnimationStyle::AirComboRow(5) => {
            velocity.x += direction * 76.0;
            if !player_state.is_grounded {
                velocity.y = velocity.y.min(-160.0);
            }
        }
        AttackAnimationStyle::AirComboRow(_) | AttackAnimationStyle::AirCombo => {
            velocity.x += direction * 72.0;
            if !player_state.is_grounded {
                velocity.y = velocity.y.max(115.0);
            }
        }
        AttackAnimationStyle::NinjutsuRefRow(4) => {
            velocity.x *= 0.25;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::WeaponProjRefRow(2) => {
            velocity.x = velocity.x * 0.45 + direction * 72.0;
            velocity.y = velocity.y.max(20.0);
        }
        AttackAnimationStyle::WeaponProjRefRow(3) => {
            velocity.x = velocity.x * 0.35 + direction * 128.0;
            velocity.y = velocity.y.max(0.0);
        }
        AttackAnimationStyle::WeaponProjRefRow(4) => {
            velocity.x = velocity.x * 0.42 + direction * 96.0;
            velocity.y = velocity.y.max(64.0);
        }
        AttackAnimationStyle::WeaponProjRefRow(_) | AttackAnimationStyle::WeaponProjRef => {
            velocity.x = velocity.x * 0.55 + direction * 88.0;
            velocity.y = velocity.y.max(0.0);
        }
        _ => {}
    }
}

fn attack_momentum_for_style(style: AttackAnimationStyle, facing: f32) -> Option<AttackMomentum> {
    let direction = if facing < 0.0 { -1.0 } else { 1.0 };

    match style {
        AttackAnimationStyle::GroundLightRow(3) => {
            Some(AttackMomentum::new(direction, 135.0, 0.08, 2.8, 0.0, 0.0))
        }
        AttackAnimationStyle::GroundLightRow(5) => {
            Some(AttackMomentum::new(direction, 90.0, 0.10, 2.6, 0.0, 0.0))
        }
        AttackAnimationStyle::HeavyRefRow(3) => {
            Some(AttackMomentum::new(direction, 104.0, 0.10, 2.4, 0.0, 0.0))
        }
        AttackAnimationStyle::HeavyRefRow(5) => {
            Some(AttackMomentum::new(direction, 36.0, 0.12, 3.2, 18.0, 0.05))
        }
        AttackAnimationStyle::UltimateRefRow(2) => {
            Some(AttackMomentum::new(direction, 72.0, 0.12, 2.6, 0.0, 0.0))
        }
        AttackAnimationStyle::UltimateRefRow(3) => {
            Some(AttackMomentum::new(direction, 0.0, 0.14, 4.0, 36.0, 0.06))
        }
        AttackAnimationStyle::MobilityRef | AttackAnimationStyle::MobilityRefRow(1) => {
            Some(AttackMomentum::new(direction, 340.0, 0.16, 1.8, 0.0, 0.0))
        }
        AttackAnimationStyle::MobilityRefRow(2) => {
            Some(AttackMomentum::new(direction, 260.0, 0.14, 2.0, 18.0, 0.08))
        }
        AttackAnimationStyle::MobilityRefRow(3) => Some(AttackMomentum::new(
            -direction, 240.0, 0.20, 2.4, 74.0, 0.10,
        )),
        AttackAnimationStyle::MobilityRefRow(4) => Some(AttackMomentum::new(
            direction, 330.0, 0.24, 1.6, 178.0, 0.14,
        )),
        AttackAnimationStyle::AirComboRow(2) => {
            Some(AttackMomentum::new(direction, 122.0, 0.09, 2.4, 58.0, 0.05))
        }
        AttackAnimationStyle::AirComboRow(3) => {
            Some(AttackMomentum::new(direction, 48.0, 0.10, 2.8, 0.0, 0.0))
        }
        AttackAnimationStyle::AirComboRow(5) => {
            Some(AttackMomentum::new(direction, 68.0, 0.12, 2.8, 0.0, 0.0))
        }
        AttackAnimationStyle::AirCombo | AttackAnimationStyle::AirComboRow(_) => {
            Some(AttackMomentum::new(direction, 90.0, 0.08, 2.5, 84.0, 0.07))
        }
        AttackAnimationStyle::WeaponProjRefRow(3) => {
            Some(AttackMomentum::new(direction, 118.0, 0.10, 2.6, 0.0, 0.0))
        }
        AttackAnimationStyle::WeaponProjRefRow(4) => {
            Some(AttackMomentum::new(direction, 84.0, 0.12, 2.8, 48.0, 0.06))
        }
        AttackAnimationStyle::WeaponProjRef | AttackAnimationStyle::WeaponProjRefRow(_) => {
            Some(AttackMomentum::new(direction, 78.0, 0.08, 3.0, 0.0, 0.0))
        }
        _ => None,
    }
}

/// 玩家发射投射物。
pub fn player_shoot_projectile(
    mut commands: Commands,
    game_input: Res<GameInput>,
    player_query: Query<PlayerProjectileItem, With<Player>>,
    mut cooldown: Local<f32>,
    time: Res<Time>,
    shroud_query: Query<&ShroudState, With<Player>>,
) {
    *cooldown -= time.delta_secs();

    let projectile_pressed = game_input.action2_pressed_this_frame;
    let overedge_active = shroud_query
        .iter()
        .next()
        .map(|state| state.is_released)
        .unwrap_or(false);

    if projectile_pressed && overedge_active {
        return;
    }

    if projectile_pressed
        && *cooldown <= 0.0
        && let Some((player_transform, facing, attack_state)) = player_query.iter().next()
    {
        if attack_state.is_some() {
            return;
        }

        let facing_sign = facing.copied().unwrap_or_default().sign();

        *cooldown = 0.25;
        spells::cast(&mut commands, player_transform.translation, facing_sign, 1);
    }
}

/// A single fixed-step decision for both characters. The state clock is also
/// the recovery lock. Only an accepted follow-up can occupy the buffer.
pub fn player_knife_attack(
    mut commands: Commands,
    mut player_query: Query<PlayerKnifeAttackItem, With<Player>>,
    reference_vfx_query: Query<(Entity, &AttackReferenceActionVfx)>,
    level: Option<Res<crate::SkyLevelRuntime>>,
    mut input: ResMut<GameInput>,
    tuning: Option<Res<GameplayTuning>>,
    time: Res<Time>,
) {
    use AttackAnimationStyle::*;
    if let Some((_, seconds)) = &mut input.combat.notice {
        *seconds -= time.delta_secs();
        if *seconds <= 0. {
            input.combat.notice = None;
        }
    }
    let press = input
        .combat
        .pressed
        .take()
        .filter(|p| p.intent != Intent::Release);
    let Ok((
        owner,
        transform,
        sprite,
        sheets,
        mut velocity,
        state,
        facing,
        mut shroud,
        mut animation,
        mut action,
        traversal,
        guard,
    )) = player_query.single_mut()
    else {
        input.combat.queued = None;
        return;
    };
    if animation.is_added() {
        input.combat.queued = None;
    }
    if traversal.is_some_and(LedgeTraversal::is_active) || input.pause {
        input.combat.queued = None;
        return;
    }
    if let Some(a) = action.as_deref_mut() {
        a.combo_remaining = (a.combo_remaining - time.delta_secs()).max(0.);
    }
    let previous = action
        .as_deref()
        .filter(|a| a.serial == animation.trigger_serial);
    let Some(press) = routes::take_press(
        &mut input.combat.queued,
        press,
        previous,
        &animation,
        state,
        shroud.is_released,
    ) else {
        return;
    };
    if press.intent == Intent::Ultimate {
        if !shroud.is_released {
            input.combat.notify("Ultimate requires Overedge");
            return;
        }
        if shroud.ultimate_used {
            input.combat.notify("Ultimate already used");
            return;
        }
    }
    let defaults = GameplayTuning::default();
    let knife = &tuning.as_deref().unwrap_or(&defaults).knife;
    let active = animation.is_active();
    // Jump runs after combat. Resolve a simultaneous opener on the next
    // step, when takeoff has actually happened. Keep down inputs on their
    // ground routes and never bypass an active move's recovery.
    let jump_opener = !active
        && !input.crouch
        && !press.down
        && matches!(press.intent, Intent::Light | Intent::Heavy);
    let launcher_followup = active
        && press.intent == Intent::Light
        && previous.is_some_and(|a| {
            a.style == GroundLightRow(5)
                && (a.connected
                    || animation.duration - animation.remaining < a.windup + time.delta_secs())
        });
    if state.is_grounded
        && (input.jump_pressed_this_frame || input.jump_buffer_seconds > 0.)
        && (jump_opener || launcher_followup)
    {
        input.combat.queued = Some(BufferedAction::Attack(press));
        return;
    }
    let next = routes::resolve(press, state, previous, shroud.is_released, active);
    let style = next.style;
    // A Classic light sequence can resolve to the launcher even without
    // pressing the heavy key. Keep it on basic strikes until the scroll.
    let style = if style == GroundLightRow(5)
        && level
            .as_deref()
            .is_some_and(|l| !l.voyage.knows(crate::Skill::Heavy))
    {
        GroundLightRow(1)
    } else {
        style
    };
    let step = next.step.min(knife.max_combo_steps.max(1));
    if active
        && !routes::ready(
            &mut input.combat.queued,
            press,
            style,
            previous,
            &animation,
            knife.combo_buffer_window_secs,
        )
    {
        return;
    }
    if press.intent == Intent::Ultimate {
        shroud.ultimate_used = true;
        input.combat.notice = None;
    }
    let overedge_enabled = shroud.is_released;
    let preset = knife_attack_preset_for_style(step, overedge_enabled, style);
    let bow = sheets.is_some() && super::bow::is_shot(style);
    let duration = if bow {
        super::bow::DURATION
    } else {
        preset
            .cooldown
            .max(reference_action_lock_floor(style).unwrap_or_default())
    };
    let windup = if bow {
        super::bow::RELEASE
    } else if sheets.is_some() && style == WeaponProjRefRow(4) {
        duration * 4. / 6.
    } else {
        preset.windup_secs
    };
    let facing = if press.horizontal != 0 {
        press.horizontal as f32
    } else {
        facing.copied().unwrap_or_default().sign()
    };
    animation.trigger_with_style(duration, stable_player_visual_style(style));
    // Only an accepted step grants protection. The follow-up kick reuses
    // the slide's animation, so check the actual move before remapping.
    if matches!(style, MobilityRefRow(1..=3))
        && let Some(mut guard) = guard
    {
        guard.begin_step();
    }
    let serial = animation.trigger_serial;
    apply_attack_movement(&mut velocity, state, step, facing, style);
    if !press.classic
        && state.is_grounded
        && press.horizontal == 0
        && matches!(style, HeavyRefRow(_))
    {
        velocity.x = 0.;
    }
    let mut actor = commands.entity(owner);
    if let Some(momentum) = attack_momentum_for_style(style, facing)
        && (press.classic || press.horizontal != 0 || style != HeavyRefRow(5))
    {
        actor.insert(momentum);
    } else {
        actor.remove::<AttackMomentum>();
    }
    actor.insert(action::Action {
        style,
        facing,
        serial,
        windup,
        connected: false,
        combo_remaining: knife.combo_reset_window_secs.max(duration + 0.30),
    });
    despawn_reference_action_vfx_for_owner(&mut commands, owner, &reference_vfx_query);
    spawn_attack_reference_action_vfx(
        &mut commands,
        owner,
        transform,
        sprite,
        sheets,
        facing,
        style,
    );
    commands.spawn(PendingKnifeAttack {
        owner,
        serial,
        combo_step: step,
        facing,
        is_crouching: style != GroundLightRow(5)
            && state.is_grounded
            && (press.down || (press.classic && state.is_crouching)),
        overedge_enabled,
        attack_style: style,
    });
}

type AttackOwner<'a> = (
    &'a Transform,
    Option<&'a SpriteAnimationSheets>,
    &'a AttackAnimationState,
    &'a action::Action,
);

pub fn resolve_pending_knife_attacks(
    mut commands: Commands,
    pending_query: Query<(Entity, &PendingKnifeAttack)>,
    player_query: Query<AttackOwner, With<Player>>,
) {
    for (pending_entity, pending) in &pending_query {
        let Ok((player_transform, sheets, animation, action)) = player_query.get(pending.owner)
        else {
            commands.entity(pending_entity).despawn();
            continue;
        };
        if pending.serial != animation.trigger_serial
            || action.serial != pending.serial
            || !animation.is_active()
        {
            commands.entity(pending_entity).despawn();
            continue;
        }
        if animation.duration - animation.remaining + 1e-6 < action.windup {
            continue;
        }
        commands.spawn(AudioTrigger::new(SoundType::Swing));
        if sheets.is_some()
            && (super::bow::is_shot(pending.attack_style)
                || matches!(
                    pending.attack_style,
                    AttackAnimationStyle::WeaponProjRefRow(4)
                        | AttackAnimationStyle::NinjutsuRefRow(4)
                ))
        {
            super::bow::release(&mut commands, player_transform.translation, pending);
        } else if matches!(
            pending.attack_style,
            AttackAnimationStyle::NinjutsuRef | AttackAnimationStyle::NinjutsuRefRow(_)
        ) {
            spells::cast(
                &mut commands,
                player_transform.translation,
                pending.facing,
                pending.attack_style.reference_row().unwrap_or(1),
            );
        } else {
            spawn_knife_slash(&mut commands, player_transform, pending, sheets);
        }
        commands.entity(pending_entity).despawn();
    }
}

type PlayerShots<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static Velocity,
        &'static mut ProjectileData,
        Option<&'static super::bow::ProjectedArrow>,
        Option<&'static spells::Spell>,
    ),
    With<Projectile>,
>;

fn shot_lift(
    arrow: Option<&super::bow::ProjectedArrow>,
    spell: Option<&spells::Spell>,
    distance: f32,
) -> f32 {
    arrow.map_or_else(
        || spell.map_or(0., |s| s.lift(distance)),
        |a| a.lift(distance),
    )
}

/// 更新投射物移动。
pub fn update_projectiles(mut projectile_query: PlayerShots, time: Res<Time>) {
    for (mut transform, velocity, mut data, arrow, spell) in projectile_query.iter_mut() {
        let distance = data.elapsed * data.speed;
        let lift = |d| shot_lift(arrow, spell, d);
        transform.translation.y += lift(distance + data.speed * time.delta_secs()) - lift(distance);
        transform.translation.x += velocity.x * time.delta_secs();
        transform.translation.y += velocity.y * time.delta_secs();
        data.elapsed += time.delta_secs();
    }
}

/// 更新敌方投射物移动。
pub fn update_enemy_projectiles(
    mut commands: Commands,
    mut projectile_query: Query<(Entity, &mut Transform, &Velocity, &mut EnemyProjectile)>,
    encounters: Option<Res<SkyEncounterState>>,
    time: Res<Time>,
) {
    let arena = encounters
        .as_deref()
        .and_then(SkyEncounterState::closed_arena);
    for (id, mut transform, velocity, mut data) in projectile_query.iter_mut() {
        let x = transform.translation.x;
        let next_x = x + velocity.x * time.delta_secs();
        // Retire outside shots before they can be deflected or hurt the hero.
        if arena.is_some_and(|span| !span.contains_x(x) || !span.contains_x(next_x)) {
            commands.entity(id).despawn();
            continue;
        }
        transform.translation.x = next_x;
        transform.translation.y += velocity.y * time.delta_secs();
        data.elapsed += time.delta_secs();
    }
}

/// 清理超时投射物。
pub fn cleanup_expired_projectiles(
    mut commands: Commands,
    projectile_query: Query<(Entity, &ProjectileData), With<Projectile>>,
) {
    for (entity, data) in projectile_query.iter() {
        if data.is_expired() {
            commands.entity(entity).despawn();
        }
    }
}

/// 清理超时敌方投射物。
pub fn cleanup_expired_enemy_projectiles(
    mut commands: Commands,
    projectile_query: Query<(Entity, &EnemyProjectile)>,
) {
    for (entity, data) in projectile_query.iter() {
        if data.is_expired() {
            commands.entity(entity).despawn();
        }
    }
}

/// 清理超时刀攻击命中盒。
pub fn cleanup_expired_knife_slashes(
    mut commands: Commands,
    mut knife_query: Query<KnifeSlashCleanupItem>,
    time: Res<Time>,
) {
    for (entity, mut knife_slash, feedback, sprite, transform) in knife_query.iter_mut() {
        knife_slash.lifetime.tick(time.delta());
        if knife_slash.lifetime.is_finished() {
            commands.entity(entity).despawn();
            continue;
        }

        if let Some(feedback) = feedback {
            let duration = knife_slash
                .lifetime
                .duration()
                .as_secs_f32()
                .max(f32::EPSILON);
            let progress = (knife_slash.lifetime.elapsed_secs() / duration).clamp(0.0, 1.0);
            let fade = 1.0 - progress;

            if let Some(mut sprite) = sprite {
                sprite.color.set_alpha(feedback.base_alpha * fade);
            }

            if let Some(mut transform) = transform {
                transform.scale = Vec3::new(
                    1.0 + feedback.visual_expand * progress,
                    1.0 + feedback.visual_expand * 0.35 * progress,
                    1.0,
                );
                transform.rotate_z(feedback.visual_spin * time.delta_secs() * fade);
            }
        }
    }
}

pub fn animate_attack_reference_action_vfx(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(
        Entity,
        &mut AttackReferenceActionVfx,
        &mut Sprite,
        &mut Transform,
    )>,
) {
    let delta = time.delta_secs();

    for (entity, mut vfx, mut sprite, mut transform) in query.iter_mut() {
        vfx.timer.tick(time.delta());
        if vfx.timer.is_finished() {
            commands.entity(entity).despawn();
            continue;
        }

        let elapsed = vfx.timer.elapsed_secs();
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            let frame_offset = (elapsed / REFERENCE_ACTION_VFX_FRAME_SECS).floor() as usize;
            atlas.index = vfx.frame_start + frame_offset.min(vfx.frame_count.saturating_sub(1));
        }

        let duration = vfx.timer.duration().as_secs_f32().max(f32::EPSILON);
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        let fade = 1.0 - progress;
        sprite.color.set_alpha(vfx.base_alpha * fade);
        transform.translation +=
            Vec3::new(vfx.drift.x * delta * fade, vfx.drift.y * delta * fade, 0.0);
        let grow = 1.0 + 0.08 * progress;
        transform.scale.y = grow;
        transform.scale.x = transform.scale.x.signum() * grow;
    }
}

/// 维护战斗 HitStop，全局时间缩放使用 `Time<Virtual>`。
pub fn maintain_hit_stop_timescale(
    time_real: Res<Time<Real>>,
    mut time_virtual: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStopState>,
) {
    if hit_stop.remaining > 0.0 {
        // Only bill time which actually ran at the reduced speed.
        if time_virtual.relative_speed() < 1.0 {
            hit_stop.remaining = (hit_stop.remaining - time_real.delta_secs()).max(0.0);
        }
        time_virtual.set_relative_speed(hit_stop.freeze_speed);

        if hit_stop.remaining <= 0.0 {
            time_virtual.set_relative_speed(1.0);
            hit_stop.freeze_speed = 1.0;
        }
        return;
    }

    if (time_virtual.relative_speed() - 1.0).abs() > 0.001 {
        time_virtual.set_relative_speed(1.0);
    }
}

/// 刀攻击命中敌人后统一发伤害事件，并施加击退/硬直。
type StrikeTargets<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static mut EnemyState,
        &'static mut Velocity,
        &'static super::collision::CollisionBox,
        Option<&'static super::boss::Duel>,
        Has<SkyEncounterEnemy>,
        Has<super::boss::BossPart>,
    ),
    With<Enemy>,
>;
type Slashes<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static KnifeSlash,
        Option<&'static KnifeSlashFeedback>,
        &'static super::collision::CollisionBox,
        Option<&'static mut trails::Trail>,
    ),
>;

pub fn knife_enemy_collision(
    mut commands: Commands,
    mut damage_writer: MessageWriter<DamageEvent>,
    mut camera_impulse_writer: MessageWriter<CameraImpulseEvent>,
    mut slashes: Slashes,
    mut actions: Query<&mut action::Action>,
    mut enemies: StrikeTargets,
    mut hit_stop: Option<ResMut<HitStopState>>,
) {
    for (id, pose, slash, feedback, body, mut trail) in &mut slashes {
        let area = body.world_bounds(pose.translation);
        for (target, enemy_pose, mut state, mut velocity, hurtbox, duel, authored, boss) in
            &mut enemies
        {
            if !state.is_alive || trail.as_ref().is_some_and(|t| t.targets.contains(&target)) {
                continue;
            }
            let contact = area.intersect(hurtbox.world_bounds(enemy_pose.translation));
            if contact.is_empty() {
                continue;
            }
            if let Some(trace) = trail.as_deref_mut() {
                trace.targets.push(target);
            } else {
                commands.entity(id).despawn();
            }
            let point = contact.center().extend(3.);
            if duel.is_some_and(|d| !d.vulnerable()) {
                super::bow::flash(&mut commands, point, 25., Color::srgb_u8(99, 191, 255));
                commands.spawn(AudioTrigger::new(SoundType::Guard));
                if trail.is_none() {
                    break;
                }
                continue;
            }
            if duel.is_none() && !boss {
                use AttackAnimationStyle::*;
                velocity.x = slash.knockback_x;
                velocity.y = match trail.as_ref().map(|t| t.style) {
                    Some(GroundLightRow(5)) if authored => {
                        state.launched = true;
                        slash.knockback_y
                    }
                    Some(AirComboRow(1 | 2)) if state.launched => velocity.y.max(180.),
                    Some(AirComboRow(3 | 5)) if state.launched => -580.,
                    _ => slash.knockback_y,
                };
                state.apply_hit_stun(0.12 + slash.hit_stop_secs * 3.);
            }
            damage_writer.write(DamageEvent {
                target,
                amount: slash.damage,
                source: DamageSource::Knife,
            });
            let weight = feedback.map_or(3., |f| f.camera_intensity);
            super::bow::flash(
                &mut commands,
                point,
                31. + weight * 3.,
                trail.as_ref().map_or(super::bow::GOLD, |t| t.color),
            );
            // A crowd hit should not stack shake, sound or hitstop.
            if let Some(trace) = trail.as_deref_mut() {
                if trace.connected {
                    continue;
                }
                trace.connected = true;
                if let Ok(mut action) = actions.get_mut(trace.owner)
                    && action.serial == trace.serial
                {
                    action.connected = true;
                }
            }
            commands.spawn(AudioTrigger::new(if weight >= 5. {
                SoundType::Smash
            } else {
                SoundType::Hit
            }));
            camera_impulse_writer.write(CameraImpulseEvent {
                intensity: weight,
                duration: feedback.map_or(0.06, |f| f.camera_duration),
            });
            if let Some(stop) = hit_stop.as_deref_mut() {
                stop.trigger(
                    slash.hit_stop_secs,
                    feedback.map_or(0.12, |f| f.hit_stop_freeze_speed),
                );
            }
            if trail.is_none() {
                break;
            }
        }
    }
}

type ProjectileTargets<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static mut EnemyState,
        Option<&'static mut Velocity>,
        &'static super::collision::CollisionBox,
        Option<&'static super::boss::Duel>,
    ),
    With<Enemy>,
>;

type ImpactShots<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static ProjectileData,
        &'static super::collision::CollisionBox,
        Option<&'static super::bow::ProjectedArrow>,
        Option<&'static spells::Spell>,
    ),
    With<Projectile>,
>;

pub fn projectile_enemy_collision(
    mut commands: Commands,
    mut damage_writer: MessageWriter<DamageEvent>,
    encounters: Option<Res<SkyEncounterState>>,
    projectiles: ImpactShots,
    mut enemies: ProjectileTargets,
    mut stop: Option<ResMut<HitStopState>>,
) {
    let arena = encounters
        .as_deref()
        .and_then(SkyEncounterState::closed_arena);
    for (id, pose, data, body, arrow, spell) in &projectiles {
        if arena.is_some_and(|span| !span.contains_x(pose.translation.x)) {
            commands.entity(id).despawn();
            continue;
        }
        let mut area = body.world_bounds(pose.translation);
        // At release, cover the gap between the hand and the level flight
        // path. A low target can be behind the shot by the time it drops.
        if data.elapsed == 0. {
            area.min.y -= shot_lift(arrow, spell, 0.);
        }
        for (target, enemy_pose, mut state, velocity, hurtbox, duel) in &mut enemies {
            if !state.is_alive
                || arena.is_some_and(|span| !span.contains_x(enemy_pose.translation.x))
            {
                continue;
            }
            let contact = area.intersect(hurtbox.world_bounds(enemy_pose.translation));
            if contact.is_empty() {
                continue;
            }
            let blocked = duel.is_some_and(|d| !d.vulnerable());
            if !blocked {
                damage_writer.write(DamageEvent {
                    target,
                    amount: data.damage as f32,
                    source: DamageSource::Projectile,
                });
                if duel.is_none() {
                    state.apply_hit_stun(0.14);
                    if let Some(mut velocity) = velocity {
                        velocity.x = 0.;
                    }
                }
            }
            {
                let (color, radius, sound) = if blocked {
                    (Color::srgb_u8(99, 191, 255), 26., SoundType::Guard)
                } else {
                    if let Some(stop) = stop.as_deref_mut() {
                        stop.trigger(0.032, 0.18);
                    }
                    (
                        arrow.map_or(spells::VIOLET, |a| a.color),
                        62.,
                        SoundType::Hit,
                    )
                };
                super::bow::flash(&mut commands, contact.center().extend(3.), radius, color);
                commands.spawn(AudioTrigger::new(sound));
            }
            commands.entity(id).despawn();
            break;
        }
    }
}

/// 敌方投射物命中玩家。
pub fn enemy_projectile_player_collision(
    mut commands: Commands,
    mut damage_writer: MessageWriter<DamageEvent>,
    projectile_query: Query<(
        Entity,
        &Transform,
        &EnemyProjectile,
        &crate::systems::collision::CollisionBox,
    )>,
    player_query: Query<
        (Entity, &Transform, &crate::systems::collision::CollisionBox),
        With<Player>,
    >,
) {
    let Some((player_entity, player_transform, player_box)) = player_query.iter().next() else {
        return;
    };

    let hurtbox = player_box.world_bounds(player_transform.translation);
    for (projectile_entity, projectile_transform, projectile_data, projectile_box) in
        projectile_query.iter()
    {
        let area = projectile_box.world_bounds(projectile_transform.translation);
        if !area.intersect(hurtbox).is_empty() {
            damage_writer.write(DamageEvent {
                target: player_entity,
                amount: projectile_data.damage,
                source: DamageSource::EnemyProjectile,
            });
            commands.entity(projectile_entity).despawn();
        }
    }
}

/// 玩家与敌人接触伤害（带冷却），伤害通过事件统一结算。
pub fn player_enemy_collision(
    player_query: Query<
        (Entity, &Transform, &crate::systems::collision::CollisionBox),
        With<Player>,
    >,
    enemy_query: Query<
        (
            &Transform,
            &EnemyState,
            &crate::systems::collision::CollisionBox,
        ),
        super::boss::OrdinaryEnemy,
    >,
    tide: Option<Res<super::tide::Tide>>,
    mut last_damage_time: Local<f32>,
    time: Res<Time>,
    mut damage_writer: MessageWriter<DamageEvent>,
) {
    *last_damage_time += time.delta_secs();

    if let Some((player_entity, player_transform, player_box)) = player_query.iter().next() {
        let hurtbox = player_box.world_bounds(player_transform.translation);
        for (enemy_transform, enemy_state, enemy_box) in enemy_query.iter() {
            let phase = enemy_state.phase();
            if !matches!(phase, EnemyPhase::Patrol | EnemyPhase::Strike) {
                continue;
            }

            let area = enemy_box.world_bounds(enemy_transform.translation);
            if !area.intersect(hurtbox).is_empty()
                && *last_damage_time >= PLAYER_CONTACT_DAMAGE_COOLDOWN
            {
                if phase == EnemyPhase::Patrol
                    && tide.as_ref().is_some_and(|t| {
                        t.closing_on(
                            player_transform.translation.truncate(),
                            enemy_transform.translation.truncate(),
                        )
                    })
                {
                    continue;
                }
                damage_writer.write(DamageEvent {
                    target: player_entity,
                    amount: enemy_state.contact_damage,
                    source: DamageSource::EnemyContact,
                });
                *last_damage_time = 0.0;
                break;
            }
        }
    }
}

type DamageTargets<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut EnemyState,
        Option<&'static super::boss::Duel>,
        Option<&'static Transform>,
        Option<&'static super::collision::CollisionBox>,
        Has<super::boss::BossPart>,
    ),
    With<Enemy>,
>;
/// 统一伤害结算管线，处理玩家和敌人的受击逻辑。
pub fn apply_damage_events(
    mut damage_events: MessageReader<DamageEvent>,
    mut player_query: Query<&mut Health, With<Player>>,
    mut player_guard_query: Query<&mut DamageInvulnerability, With<Player>>,
    mut enemy_query: DamageTargets,
    (mut tide, hero): (
        Option<ResMut<super::tide::Tide>>,
        Query<&Transform, With<Player>>,
    ),
    (mut next_state, level): (
        ResMut<NextState<GameState>>,
        Option<Res<crate::SkyLevelRuntime>>,
    ),
    mut camera_impulse_writer: MessageWriter<CameraImpulseEvent>,
) {
    for event in damage_events.read() {
        if let Ok(mut health) = player_query.get_mut(event.target) {
            if health.is_dead() {
                continue;
            }

            let is_hostile_damage = matches!(
                event.source,
                DamageSource::EnemyContact | DamageSource::EnemyProjectile
            );

            if is_hostile_damage && let Ok(mut guard) = player_guard_query.get_mut(event.target) {
                if guard.is_active() {
                    if guard.dodging()
                        && let Some(tide) = tide.as_deref_mut()
                    {
                        tide.on_dodge();
                    }
                    continue;
                }
                *guard = DamageInvulnerability::new(Protection::Hit);
            }

            health.take_damage(event.amount);

            if is_hostile_damage {
                if let Some(t) = tide.as_deref_mut() {
                    t.struck = true;
                }
                camera_impulse_writer.write(CameraImpulseEvent {
                    intensity: 3.0,
                    duration: 0.08,
                });
            }

            if health.is_dead() {
                NextState::set_if_neq(&mut next_state, GameState::GameOver);
                camera_impulse_writer.write(CameraImpulseEvent {
                    intensity: 8.0,
                    duration: 0.2,
                });
            }

            continue;
        }

        if let Ok((mut enemy_state, duel, pose, body, boss)) = enemy_query.get_mut(event.target) {
            if !enemy_state.is_alive || duel.is_some_and(|d| !d.vulnerable()) {
                continue;
            }

            enemy_state.take_damage(event.amount.ceil() as i32);
            if !enemy_state.is_alive
                && !boss
                && event.source == DamageSource::Knife
                && level
                    .as_deref()
                    .is_none_or(|l| l.voyage.knows(crate::Skill::Rebound))
                && let (Some(tide), Some(t), Some(c), Ok(player)) =
                    (tide.as_deref_mut(), pose, body, hero.single())
            {
                let bounds = c.world_bounds(t.translation);
                tide.kill(
                    Vec2::new(bounds.center().x, bounds.max.y),
                    player.translation.truncate() - Vec2::Y * 30.,
                );
            }
        }
    }
}

/// 供敌人系统生成敌方飞弹使用。
pub fn spawn_enemy_projectile(
    commands: &mut Commands,
    position: Vec3,
    direction: Vec2,
    speed: f32,
    damage: f32,
    lifetime: f32,
) {
    let dir = direction.normalize_or_zero();
    if dir == Vec2::ZERO {
        return;
    }

    commands.spawn((
        Sprite {
            color: Color::srgba(0.96, 0.55, 0.86, 0.9),
            custom_size: Some(ENEMY_PROJECTILE_RENDER_SIZE),
            ..default()
        },
        Transform::from_xyz(position.x, position.y, 2.1),
        EnemyProjectile::new(damage, lifetime),
        Velocity {
            x: dir.x * speed,
            y: dir.y * speed,
        },
        crate::systems::collision::CollisionBox::new(ENEMY_PROJECTILE_COLLISION_SIZE),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::marker::PhantomData;

    #[derive(Resource)]
    struct TestOwner(Entity);

    fn test_image_handle(id: u128) -> Handle<Image> {
        Handle::Uuid(uuid::Uuid::from_u128(id), PhantomData)
    }

    fn test_layout_handle(id: u128) -> Handle<TextureAtlasLayout> {
        Handle::Uuid(uuid::Uuid::from_u128(id), PhantomData)
    }

    fn test_sprite_animation_sheets() -> SpriteAnimationSheets {
        SpriteAnimationSheets {
            core_texture: test_image_handle(0xC001),
            core_layout: test_layout_handle(0xD001),
            running_texture: test_image_handle(0xC002),
            running_layout: test_layout_handle(0xD002),
            attacking_texture: test_image_handle(0xC003),
            attacking_layout: test_layout_handle(0xD003),
            overedge_light_attacking_texture: None,
            overedge_light_attacking_layout: None,
            overedge_light_attacking_frame_count: 0,
            overedge_heavy_attacking_texture: None,
            overedge_heavy_attacking_layout: None,
            overedge_heavy_attacking_frame_count: 0,
            reference_ground_light_texture: None,
            reference_ground_light_row_textures: Vec::new(),
            reference_ground_light_layout: None,
            reference_ground_light_frame_count: 0,
            reference_air_combo_texture: None,
            reference_air_combo_row_textures: Vec::new(),
            reference_air_combo_layout: None,
            reference_air_combo_frame_count: 0,
            reference_heavy_texture: None,
            reference_heavy_row_textures: Vec::new(),
            reference_heavy_layout: None,
            reference_heavy_frame_count: 0,
            reference_ultimate_texture: None,
            reference_ultimate_row_textures: Vec::new(),
            reference_ultimate_layout: None,
            reference_ultimate_frame_count: 0,
            reference_mobility_texture: None,
            reference_mobility_row_textures: Vec::new(),
            reference_mobility_layout: None,
            reference_mobility_frame_count: 0,
            reference_ninjutsu_texture: None,
            reference_ninjutsu_row_textures: Vec::new(),
            reference_ninjutsu_layout: None,
            reference_ninjutsu_frame_count: 0,
            reference_weapon_proj_texture: None,
            reference_weapon_proj_row_textures: Vec::new(),
            reference_weapon_proj_layout: None,
            reference_weapon_proj_frame_count: 0,
            reference_advance_texture: None,
            reference_advance_layout: None,
            reference_advance_frame_count: 0,
        }
    }

    fn test_reference_action_vfx(owner: Entity) -> AttackReferenceActionVfx {
        AttackReferenceActionVfx {
            owner,
            timer: Timer::from_seconds(0.2, TimerMode::Once),
            frame_start: 0,
            frame_count: 1,
            base_alpha: 0.2,
            drift: Vec2::ZERO,
        }
    }

    #[test]
    fn arrows_and_spells_hit_low_targets_at_point_blank_range() {
        use crate::systems::collision::CollisionBox;
        for bow in [true, false] {
            for facing in [-1., 1.] {
                let mut app = App::new();
                app.init_resource::<Time>()
                    .add_message::<DamageEvent>()
                    .add_systems(
                        Update,
                        (
                            update_projectiles,
                            resolve_pending_knife_attacks,
                            projectile_enemy_collision,
                        )
                            .chain(),
                    );
                let world = app.world_mut();
                world
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
                let style = AttackAnimationStyle::NinjutsuRefRow(1);
                let mut animation = AttackAnimationState::default();
                animation.trigger_with_style(0.64, style);
                animation.remaining = 0.2;
                let serial = animation.trigger_serial;
                let mut hero = world.spawn((
                    Player,
                    Transform::from_xyz(100., 30., 1.),
                    animation,
                    action::Action {
                        style,
                        facing,
                        serial,
                        windup: 0.4,
                        connected: false,
                        combo_remaining: 0.,
                    },
                ));
                if bow {
                    hero.insert(test_sprite_animation_sheets());
                }
                let owner = hero.id();
                world.spawn(PendingKnifeAttack {
                    owner,
                    serial,
                    combo_step: 1,
                    facing,
                    is_crouching: false,
                    overedge_enabled: false,
                    attack_style: style,
                });
                let body = EnemyType::Slime.footprint();
                let target = world
                    .spawn((
                        Enemy,
                        EnemyState::new(10, 0.),
                        Transform::from_xyz(100. + 18. * facing, body.y * 0.5, 1.),
                        CollisionBox::new(body),
                    ))
                    .id();
                app.update();
                let hits: Vec<_> = app
                    .world_mut()
                    .resource_mut::<Messages<DamageEvent>>()
                    .drain()
                    .map(|hit| hit.target)
                    .collect();
                assert_eq!(hits, [target], "bow={bow} facing={facing}");
                assert_eq!(
                    app.world_mut()
                        .query::<&Projectile>()
                        .iter(app.world())
                        .count(),
                    0
                );
            }
        }
    }

    #[test]
    fn a_closed_gate_stops_incoming_and_outgoing_shots_until_cleared() {
        use crate::systems::collision::CollisionBox;
        for closed in [true, false] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .insert_resource(SkyEncounterState {
                    active_arena: closed.then_some(1),
                    route: vec![ArenaSpan {
                        id: 1,
                        left: 100.,
                        right: 500.,
                    }],
                    ..default()
                })
                .add_message::<DamageEvent>()
                .add_systems(
                    Update,
                    (
                        update_projectiles,
                        update_enemy_projectiles,
                        projectile_enemy_collision,
                        enemy_projectile_player_collision,
                    )
                        .chain(),
                );
            let world = app.world_mut();
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
            let body = || CollisionBox::new(Vec2::splat(16.));
            for (x, dir) in [(100., 1.), (500., -1.)] {
                world.spawn((
                    Transform::from_xyz(x, 300., 1.),
                    Velocity::new(300. * dir, 0.),
                    body(),
                    EnemyProjectile::new(10., 2.),
                ));
                world.spawn((
                    Transform::from_xyz(x + 16. * dir, 300., 1.),
                    Velocity::new(-600. * dir, 0.),
                    body(),
                    Projectile,
                    ProjectileData::new(10, 600., 2.),
                ));
            }
            world.spawn((
                Transform::from_xyz(300., 300., 1.),
                Velocity::default(),
                body(),
                EnemyProjectile::new(10., 2.),
            ));
            app.update();
            let world = app.world_mut();
            assert_eq!(
                world.query::<&EnemyProjectile>().iter(world).count(),
                if closed { 1 } else { 3 }
            );
            assert_eq!(
                world.query::<&Projectile>().iter(world).count(),
                if closed { 0 } else { 2 }
            );
        }
    }

    #[test]
    fn closing_a_gate_cancels_outside_aim_and_reopening_starts_a_fresh_warning() {
        let mut app = App::new();
        app.insert_resource(SkyEncounterState {
            route: vec![ArenaSpan {
                id: 1,
                left: 100.,
                right: 500.,
            }],
            ..default()
        })
        .add_systems(Update, crate::systems::enemy::enemy_ranged_attack);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(300., 300., 1.)));
        let [inside, outside] = [150., 550.].map(|x| {
            app.world_mut()
                .spawn((
                    Enemy,
                    EnemyType::Familiar,
                    SkyEncounterEnemy::default(),
                    EnemyState::default(),
                    Transform::from_xyz(x, 300., 1.),
                ))
                .id()
        });
        for locked in [false, true, false] {
            app.world_mut()
                .resource_mut::<SkyEncounterState>()
                .active_arena = locked.then_some(1);
            app.update();
            assert!(
                app.world()
                    .get::<EnemyState>(inside)
                    .unwrap()
                    .pending_ranged_shot
            );
            let enemy = app.world().get::<EnemyState>(outside).unwrap();
            assert_eq!(enemy.pending_ranged_shot, !locked);
            assert_eq!(enemy.ranged_windup_timer > 0., !locked);
        }
    }

    fn cleanup_reference_vfx_test_system(
        mut commands: Commands,
        owner: Res<TestOwner>,
        query: Query<(Entity, &AttackReferenceActionVfx)>,
    ) {
        despawn_reference_action_vfx_for_owner(&mut commands, owner.0, &query);
    }

    #[test]
    fn reference_action_vfx_cleanup_is_scoped_to_owner() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);

        let owner = app.world_mut().spawn_empty().id();
        let other_owner = app.world_mut().spawn_empty().id();
        let owned_vfx = app.world_mut().spawn(test_reference_action_vfx(owner)).id();
        let other_vfx = app
            .world_mut()
            .spawn(test_reference_action_vfx(other_owner))
            .id();

        app.insert_resource(TestOwner(owner))
            .add_systems(Update, cleanup_reference_vfx_test_system);
        app.update();

        assert!(
            app.world().get_entity(owned_vfx).is_err(),
            "new attacks should despawn existing reference VFX for the same player"
        );
        assert!(
            app.world().get_entity(other_vfx).is_ok(),
            "reference VFX for other owners should not be despawned"
        );
    }

    #[test]
    fn reference_action_vfx_requires_matching_reference_sheet_frames() {
        let mut sheets = test_sprite_animation_sheets();

        assert!(
            reference_action_vfx_sheet(Some(&sheets), AttackAnimationStyle::MobilityRefRow(3))
                .is_none(),
            "reference VFX should not fall back to the base attack sheet"
        );

        sheets.reference_mobility_row_textures = vec![test_image_handle(0xC101)];
        sheets.reference_mobility_layout = Some(test_layout_handle(0xD101));
        sheets.reference_mobility_frame_count = asset_paths::REFERENCE_BOARD_MOBILITY_COLS as usize;

        let (_, _, frame_start, frame_count) =
            reference_action_vfx_sheet(Some(&sheets), AttackAnimationStyle::MobilityRefRow(3))
                .expect("valid split-row reference sheet should spawn VFX");
        assert_eq!(frame_start, 0);
        assert_eq!(
            frame_count,
            asset_paths::REFERENCE_BOARD_MOBILITY_COLS as usize
        );
    }
}

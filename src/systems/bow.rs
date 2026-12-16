//! The eight-pose draw releases on exposure six. The projection board has a
//! separate six-pose quick shot. Both use ordinary projectile physics.
use super::{collision::CollisionBox, combat::PendingKnifeAttack};
use crate::components::*;
use bevy::prelude::*;

pub const DURATION: f32 = 0.64;
pub const RELEASE: f32 = DURATION * 5. / 8.;
pub const GOLD: Color = Color::srgb_u8(255, 215, 96);
const VERMILION: Color = Color::srgb_u8(255, 67, 22);

pub fn is_shot(style: AttackAnimationStyle) -> bool {
    matches!(style, AttackAnimationStyle::NinjutsuRefRow(1..=3))
}

#[derive(Component)]
pub struct ProjectedArrow {
    pub color: Color,
    pub style: AttackAnimationStyle,
}

impl ProjectedArrow {
    // Leave the bowstring at hand height, then level out at the low guards.
    // Use distance rather than frame count for all three arrow speeds.
    pub(super) fn lift(&self, distance: f32) -> f32 {
        if is_shot(self.style) {
            25. * (1. - distance / 48.).max(0.).powi(2)
        } else {
            0.
        }
    }
}

#[derive(Component)]
pub struct ArcFlash {
    age: f32,
    radius: f32,
    color: Color,
}

pub fn release(commands: &mut Commands, origin: Vec3, shot: &PendingKnifeAttack) {
    use AttackAnimationStyle::*;
    let dir = shot.facing;
    let (kind, color, damage, speed, size) = match shot.attack_style {
        NinjutsuRefRow(1) => (
            ProjectileType::Fireball,
            VERMILION,
            10,
            790.,
            Vec2::new(58., 46.),
        ),
        NinjutsuRefRow(2) => (
            ProjectileType::MagicWave,
            Color::srgb_u8(91, 221, 255),
            8,
            940.,
            Vec2::new(78., 64.),
        ),
        NinjutsuRefRow(3) => (
            ProjectileType::MagicWave,
            Color::srgb_u8(201, 143, 255),
            12,
            550.,
            Vec2::new(36., 132.),
        ),
        NinjutsuRefRow(4) => (
            ProjectileType::Overedge,
            Color::srgb_u8(255, 46, 95),
            10,
            615.,
            Vec2::new(92., 58.),
        ),
        WeaponProjRefRow(4) => (
            ProjectileType::MagicWave,
            GOLD,
            14,
            1020.,
            Vec2::new(80., 34.),
        ),
        _ => return,
    };
    let arrow = ProjectedArrow {
        color,
        style: shot.attack_style,
    };
    let muzzle = (origin.truncate()
        + Vec2::new(
            dir * 38.,
            if is_shot(shot.attack_style) {
                21. + arrow.lift(0.)
            } else {
                11.
            },
        ))
    .extend(2.);
    commands.spawn((
        arrow,
        Projectile,
        kind,
        ProjectileData::new(
            damage + i32::from(shot.combo_step) + if shot.overedge_enabled { 3 } else { 0 },
            speed,
            1.1,
        ),
        Velocity::new(dir * speed, 0.),
        CollisionBox::new(size),
        Transform::from_translation(muzzle),
    ));
    flash(commands, muzzle, 36., color);
}

pub fn flash(commands: &mut Commands, at: Vec3, radius: f32, color: Color) {
    commands.spawn((
        ArcFlash {
            age: 0.,
            radius,
            color,
        },
        Transform::from_translation(at),
    ));
}

pub fn draw_arrows(
    mut commands: Commands,
    time: Res<Time>,
    arrows: Query<(&Transform, &Velocity, &ProjectileData, &ProjectedArrow)>,
    mut sparks: Query<(Entity, &Transform, &mut ArcFlash)>,
    mut lines: Gizmos,
) {
    use AttackAnimationStyle::*;
    for (pose, velocity, data, arrow) in &arrows {
        let at = pose.translation.truncate();
        let axis = Vec2::X * velocity.x.signum();
        let tip = at + axis * 32.;
        let travelled = data.elapsed * data.speed;
        let length = travelled.min(154.);
        let tail_lift = Vec2::Y * (arrow.lift(travelled - length) - arrow.lift(travelled));
        let color = arrow.color;
        for i in -3..=3 {
            let tail = at + tail_lift - axis * (length + 28. - (i as f32).abs() * 8.);
            lines.line_2d(tail + Vec2::Y * i as f32 * 1.8, tip, color.with_alpha(0.74));
        }
        match arrow.style {
            NinjutsuRefRow(3) => {
                let mut last = at - Vec2::Y * 66.;
                for i in 1..=12 {
                    let next = at
                        + Vec2::new(
                            14. * (data.elapsed * 61. + i as f32 * 2.5).sin(),
                            i as f32 * 11. - 66.,
                        );
                    lines.line_2d(last, next, Color::WHITE);
                    lines.line_2d(last + axis * 3., next + axis * 3., color);
                    last = next;
                }
            }
            NinjutsuRefRow(2 | 4) => {
                for side in [-1., 1.] {
                    let mut last = tip;
                    for i in 1..=12 {
                        let t = i as f32 / 12.;
                        let next = tip - axis * t * t * 63. + Vec2::Y * side * t * 30.;
                        lines.line_2d(last, next, color);
                        lines.line_2d(last - axis * 3., next - axis * 3., Color::WHITE);
                        last = next;
                    }
                }
            }
            _ => {
                for side in [-1., 1.] {
                    let wing = at + Vec2::Y * side * 9.;
                    lines.line_2d(tip, wing, GOLD);
                    lines.line_2d(wing, at + axis * 9., Color::WHITE);
                    let mut prev = tip;
                    for i in 1..=18 {
                        let t = i as f32 / 18.;
                        let offset = (t * 9. - data.elapsed * 36.).sin() * 10. * t;
                        let next = tip - axis * t * (length + 42.) + Vec2::Y * side * offset;
                        lines.line_2d(prev, next, color.with_alpha(1. - t));
                        prev = next;
                    }
                }
            }
        }
        lines.line_2d(at - axis * 64., tip, Color::WHITE);
    }
    for (entity, pose, mut flash) in &mut sparks {
        flash.age += time.delta_secs();
        let t = (flash.age / 0.21).min(1.);
        if t >= 1. {
            commands.entity(entity).despawn();
            continue;
        }
        let at = pose.translation.truncate();
        let distance = flash.radius * t.sqrt();
        lines.circle_2d(at, distance * 0.65, flash.color.with_alpha(1. - t));
        for i in 0..16 {
            let ray = Vec2::from_angle(i as f32 * 2.4) * distance * (0.65 + (i % 4) as f32 * 0.22);
            let color = if i % 2 == 0 {
                Color::WHITE
            } else {
                flash.color
            };
            lines.line_2d(at + ray * t, at + ray, color.with_alpha(1. - t));
        }
    }
}

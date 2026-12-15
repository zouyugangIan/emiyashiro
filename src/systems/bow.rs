//! The arrow leaves on the sixth exposure of the eight-frame authored draw.
//! Use normal projectile movement, collision and expiry for the whole flight.
use super::collision::CollisionBox;
use crate::components::*;
use bevy::prelude::*;

pub const DURATION: f32 = 0.64;
pub const RELEASE: f32 = DURATION * 5. / 8.;
const GOLD: Color = Color::srgb_u8(255, 215, 96);
const VERMILION: Color = Color::srgb_u8(255, 67, 22);

pub fn is_shot(style: AttackAnimationStyle) -> bool {
    matches!(style, AttackAnimationStyle::NinjutsuRefRow(1..=3))
}

#[derive(Component)]
pub struct ProjectedArrow;

#[derive(Component)]
pub struct ArcFlash {
    age: f32,
    radius: f32,
}

pub fn release(commands: &mut Commands, origin: Vec3, dir: f32, step: u8) {
    let muzzle = (origin.truncate() + Vec2::new(dir * 42., 46.)).extend(2.);
    commands.spawn((
        ProjectedArrow,
        Projectile,
        ProjectileType::MagicWave,
        ProjectileData::new(9 + step as i32, 860., 1.1),
        Velocity::new(dir * 860., 0.),
        CollisionBox::new(Vec2::new(66., 30.)),
        Transform::from_translation(muzzle),
    ));
    commands.spawn((
        ArcFlash {
            age: 0.,
            radius: 38.,
        },
        Transform::from_translation(muzzle),
    ));
}

pub fn impact(commands: &mut Commands, at: Vec3) {
    commands.spawn((
        ArcFlash {
            age: 0.,
            radius: 65.,
        },
        Transform::from_translation(at),
    ));
}

pub fn draw_arrows(
    mut commands: Commands,
    time: Res<Time>,
    arrows: Query<(&Transform, &Velocity, &ProjectileData), With<ProjectedArrow>>,
    mut sparks: Query<(Entity, &Transform, &mut ArcFlash)>,
    mut lines: Gizmos,
) {
    for (pose, velocity, data) in &arrows {
        let at = pose.translation.truncate();
        let axis = Vec2::X * velocity.x.signum();
        let tip = at + axis * 32.;
        let length = (data.elapsed * data.speed).min(154.);
        for i in -3..=3 {
            let tail = at - axis * (length + 28. - (i as f32).abs() * 8.);
            lines.line_2d(
                tail + Vec2::Y * i as f32 * 1.8,
                tip,
                VERMILION.with_alpha(0.65),
            );
        }
        for side in [-1., 1.] {
            let wing = at + Vec2::Y * side * 9.;
            lines.line_2d(tip, wing, GOLD);
            lines.line_2d(wing, at + axis * 9., Color::WHITE);
            let mut prev = tip;
            for i in 1..=18 {
                let t = i as f32 / 18.;
                let offset = (t * 9. - data.elapsed * 36.).sin() * 10. * t;
                let next = tip - axis * t * (length + 42.) + Vec2::Y * side * offset;
                lines.line_2d(prev, next, GOLD.with_alpha(1. - t));
                prev = next;
            }
        }
        lines.line_2d(at - axis * 64., tip, Color::WHITE);
    }
    for (entity, pose, mut flash) in &mut sparks {
        flash.age += time.delta_secs();
        let t = (flash.age / 0.24).min(1.);
        if t >= 1. {
            commands.entity(entity).despawn();
            continue;
        }
        let at = pose.translation.truncate();
        let distance = flash.radius * t.sqrt();
        lines.circle_2d(at, distance * 0.65, GOLD.with_alpha(1. - t));
        for i in 0..18 {
            let ray = Vec2::from_angle(i as f32 * 2.4) * distance * (0.65 + (i % 4) as f32 * 0.22);
            let color = if i % 2 == 0 { GOLD } else { VERMILION };
            lines.line_2d(at + ray * t, at + ray, color.with_alpha(1. - t));
        }
    }
}

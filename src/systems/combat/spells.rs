//! Free-flight portion of Sakura's hand-drawn casts, sized in hitbox space.
use super::*;
use crate::systems::collision::CollisionBox;
use std::f32::consts::TAU;

pub(super) const VIOLET: Color = Color::srgb_u8(190, 91, 255);
const INK: Color = Color::srgb_u8(36, 11, 68);
const EDGE: Color = Color::srgb_u8(248, 219, 255);

#[derive(Component)]
pub struct Spell(u8);

pub(super) fn cast(commands: &mut Commands, origin: Vec3, facing: f32, row: u8) {
    use ProjectileType::*;
    let (kind, damage, speed, ttl, size) = match row {
        1 => (Fireball, 7, 380., 1.35, Vec2::new(58., 42.)),
        2 => (MagicWave, 5, 500., 1.05, Vec2::new(76., 48.)),
        3 => (MagicWave, 8, 260., 0.8, Vec2::new(42., 108.)),
        4 => (Overedge, 9, 440., 1., Vec2::new(96., 52.)),
        _ => return,
    };
    let spell = Spell(row);
    let at = (origin.truncate() + Vec2::new(49. * facing, 18. + spell.lift(0.))).extend(2.);
    commands.spawn((
        spell,
        Projectile,
        kind,
        ProjectileData::new(damage, speed, ttl),
        Velocity::new(speed * facing, 0.),
        CollisionBox::new(size),
        Transform::from_translation(at),
    ));
}

impl Spell {
    pub(super) fn lift(&self, distance: f32) -> f32 {
        let height = match self.0 {
            1 => 33.,
            2 => 11.,
            _ => 0.,
        };
        height * (1. - distance / 66.).max(0.).powi(2)
    }
}

pub fn draw(
    spells: Query<(
        &Spell,
        &Transform,
        &Velocity,
        &ProjectileData,
        &CollisionBox,
    )>,
    mut lines: Gizmos,
) {
    for (spell, pose, velocity, data, body) in &spells {
        let axis = Vec2::new(velocity.x.signum(), 1.);
        let center = pose.translation.truncate();
        let t = data.elapsed;
        let half = body.size * 0.5;
        let at = |x, y| center + Vec2::new(x, y) * axis * half;
        // Sharp ink silhouette with a bright, tapered interior. No filled
        // rectangles rotating outside the collision area.
        let mut stroke = |path: &dyn Fn(f32) -> Vec2, width: f32| {
            let mut prev = path(0.);
            for i in 1..=24 {
                let u = i as f32 / 24.;
                let next = path(u);
                let n = (next - prev).normalize_or_zero().perp();
                for k in -5_i32..=5 {
                    let d = k as f32 / 5.;
                    let offset = n * d * width * (u * (1. - u) * 4.).sqrt();
                    let color = match k {
                        -5 | 5 | -1 | 1 => VIOLET,
                        0 => EDGE,
                        _ => INK,
                    };
                    lines.line_2d(prev + offset, next + offset, color);
                }
                prev = next;
            }
        };
        match spell.0 {
            1 => {
                for side in [-1., 1.] {
                    stroke(
                        &|u| {
                            at(
                                1. - 2.3 * u,
                                side * (u * TAU * 0.65).sin() * (1. - u) * 0.85,
                            )
                        },
                        5.,
                    );
                }
                stroke(
                    &|u| {
                        let a = u * TAU + t * 10.;
                        at(0.2 + 0.46 * a.cos(), 0.6 * a.sin())
                    },
                    4.,
                );
            }
            2 => {
                for side in [-1., 1.] {
                    stroke(
                        &|u| at(1. - 2. * u, side * (u * (1. - u)).sqrt() * (1.5 - u)),
                        5.,
                    );
                }
            }
            3 => {
                for side in [-1., 1.] {
                    stroke(
                        &|u| {
                            at(
                                (u * 24. + t * 18.).sin() * 0.28 + side * (u * TAU).sin() * 0.42,
                                2. * u - 1.,
                            )
                        },
                        4.,
                    );
                }
            }
            _ => {
                for side in [-1., 1.] {
                    stroke(&|u| at(1. - 2. * u, side * ((u * 4.).sin() - u) * 0.55), 6.);
                }
            }
        }
        for i in 0..8 {
            let u = (i as f32 * 0.137 + t * 2.).fract();
            let p = at(
                0.6 - 2.2 * u,
                (i as f32 * 2.43 + t * 6.).sin() * u.sqrt() * 0.88,
            );
            lines.line_2d(p, p + axis * Vec2::new(7., 2.), EDGE.with_alpha(1. - u));
        }
    }
}

//! Strike paths are expressed in local, facing-relative hitbox coordinates.
//! Each target can take one hit, while the visible arc completes on contact.
use super::*;
use AttackAnimationStyle::*;

#[derive(Component)]
pub struct Trail {
    pub owner: Entity,
    pub serial: u32,
    pub style: AttackAnimationStyle,
    pub facing: f32,
    pub color: Color,
    pub targets: Vec<Entity>,
    pub connected: bool,
    pub deflected: bool,
}

impl Trail {
    fn point(&self, t: f32) -> Vec2 {
        let x = 2. * t - 1.;
        let y = 1. - x * x;
        let a = std::f32::consts::TAU * t;
        match self.style {
            GroundLightRow(2 | 5) | HeavyRefRow(2) | MobilityRefRow(4) => {
                Vec2::new(1.7 * y - 0.72, x)
            }
            GroundLightRow(4) | HeavyRefRow(4) | AirComboRow(4) | UltimateRefRow(1 | 3) => {
                Vec2::new(a.cos(), a.sin() * 0.58)
            }
            AirComboRow(3 | 5) => Vec2::new(x * 0.78, -x - 0.16 * y),
            GroundLightRow(1 | 3)
            | HeavyRefRow(3)
            | AirComboRow(2)
            | WeaponProjRefRow(1 | 3)
            | MobilityRefRow(1 | 2) => Vec2::new(x, y * 0.18),
            UltimateRefRow(2) | WeaponProjRefRow(2) => Vec2::new(x, x * 0.85),
            HeavyRefRow(5) => Vec2::from_angle(a) * t,
            MobilityRefRow(3) => Vec2::new(-x, y * 1.6 - 0.75),
            _ => Vec2::new(1.55 * y - 0.65, -x),
        }
    }
}

pub fn draw(
    trails: Query<(
        &Transform,
        &KnifeSlash,
        &Trail,
        &crate::systems::collision::CollisionBox,
    )>,
    mut lines: Gizmos,
) {
    for (pose, slash, trail, body) in &trails {
        let t = slash.lifetime.fraction();
        let half = body.size * Vec2::new(0.5 * trail.facing, 0.5);
        let center = pose.translation.truncate();
        let end = (0.36 + t * 1.8).min(1.);
        let start = (t * 1.2 - 0.3).max(0.);
        let fade = 1. - t * t;
        let twin = matches!(trail.style, UltimateRefRow(2) | WeaponProjRefRow(2));
        for side in if twin { &[1., -1.][..] } else { &[1.][..] } {
            let point = |u| center + half * trail.point(u) * Vec2::new(1., *side);
            let mut prev = point(start);
            for i in 1..=24 {
                let u = i as f32 / 24.;
                let next = point(start + (end - start) * u);
                let normal = (next - prev).normalize_or_zero().perp();
                let width = (std::f32::consts::PI * u).sin() * (2. + slash.hit_stop_secs * 50.);
                for k in -3..=3 {
                    let offset = normal * width * (k as f32 / 3.);
                    let color = if k == 0 { Color::WHITE } else { trail.color };
                    lines.line_2d(
                        prev + offset,
                        next + offset,
                        color.with_alpha(fade * (1. - 0.17 * (k as f32).abs())),
                    );
                }
                prev = next;
            }
        }
    }
}

// Play only effect-only exposures. They stay where the damage occurred even
// after the attacker moves on. A new input or a stage change retires the VFX.
pub(super) fn burst(
    commands: &mut Commands,
    sheets: &SpriteAnimationSheets,
    attack: &PendingKnifeAttack,
    at: Vec3,
    bounds: Vec2,
) {
    let style = attack.attack_style;
    let (column, count) = match style {
        HeavyRefRow(5) | UltimateRefRow(_) => (4, 3),
        AirComboRow(3 | 5) => (5, 1),
        _ => return,
    };
    let Some((texture, layout)) =
        sheets.select_sheet_for_attack_style(&AnimationType::Attacking, style)
    else {
        return;
    };
    let row = if reference_action_uses_split_row_sheet(Some(sheets), style) {
        0
    } else {
        usize::from(style.reference_row().unwrap() - 1)
    };
    let start = row * 8 + column;
    let size = Vec2::new(bounds.x * 1.22, bounds.y * 1.38);
    commands.spawn((
        Sprite {
            image: texture.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: layout.clone(),
                index: start,
            }),
            custom_size: Some(size),
            flip_x: attack.facing < 0.,
            ..default()
        },
        Transform::from_translation(at + Vec3::Z * 0.1),
        AttackReferenceActionVfx {
            owner: attack.owner,
            timer: Timer::from_seconds(0.22, TimerMode::Once),
            frame_start: start,
            frame_count: count,
            base_alpha: 0.94,
            drift: Vec2::ZERO,
        },
    ));
}

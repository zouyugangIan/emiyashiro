//! Shape and motion carry the warning even with muted audio or reduced colour.
use super::*;
use bevy_ecs_ldtk::prelude::GridCoords;

const WHITE: Color = Color::srgb_u8(255, 249, 221);
const INK: Color = Color::srgb_u8(36, 19, 54);
const FLARE: Color = Color::srgb_u8(255, 91, 68);

fn draw_strike(lines: &mut Gizmos, duel: &Duel, strike: Strike, accent: Color) {
    let area = duel.active_area().unwrap_or(strike.area);
    let center = area.center();
    let progress = (duel.tick as f32 / strike.warning as f32).min(1.);
    let color = if progress == 1. { WHITE } else { accent };
    lines.rect_2d(center, area.size() + Vec2::splat(4.), INK);
    lines.rect_2d(center, area.size(), color);
    // The two brackets meet exactly when this shape becomes dangerous.
    let offset = (1. - progress) * area.width() * 0.5;
    for x in [center.x - offset, center.x + offset] {
        lines.line_2d(Vec2::new(x, area.min.y), Vec2::new(x, area.max.y), WHITE);
    }
    if progress == 1. {
        for i in 1..6 {
            let y = area.min.y + area.height() * i as f32 / 6.;
            lines.line_2d(Vec2::new(area.min.x, y), Vec2::new(area.max.x, y), FLARE);
        }
    }
    match strike.attack {
        Attack::Ring(_) | Attack::Shadow | Attack::Echo => {
            let mark = Vec2::new(center.x, area.min.y + 36.);
            lines.circle_2d(mark, 28., INK);
            lines.circle_2d(mark, 26., color);
            lines.circle_2d(mark, 28. + (1. - progress) * 35., color);
        }
        Attack::Rush { from, to } => {
            let direction = (to - from).signum();
            let tip = Vec2::new(to, center.y);
            for y in [-12., 12.] {
                lines.line_2d(tip, tip + Vec2::new(-direction * 20., y), WHITE);
            }
            // A second tell at the end of the half-health feint.
            if strike.warning - duel.tick.min(strike.warning) <= 12 {
                lines.circle_2d(Vec2::new(from, area.min.y), 20. + progress * 14., WHITE);
            }
        }
        Attack::Tide | Attack::Swarm | Attack::Undertow => {
            let phase = duel.tick as f32 * 0.18;
            for i in 0..32 {
                let f = (i as f32 / 32. + phase * 0.052).fract();
                let tip = Vec2::new(
                    area.min.x + f * area.width(),
                    center.y + (f * 32. + phase).sin() * area.height() * 0.3,
                );
                let width = if progress < 1. { 6. } else { 22. };
                for side in [-1., 1.] {
                    lines.line_2d(tip, tip + Vec2::new(-width, side * 5.), color);
                }
            }
        }
        Attack::Quake | Attack::Toll => {
            let down = strike.attack == Attack::Quake;
            let edge = if down { area.min.y } else { area.max.y };
            let sign = if down { 1. } else { -1. };
            for i in 0..16 {
                let x = area.min.x + area.width() * (i as f32 + 0.5) / 16.;
                let y = edge + sign * (area.height() - 16.) * (1. - progress);
                let tip = Vec2::new(x, y);
                for dx in [-7., 7.] {
                    lines.line_2d(tip, tip + Vec2::new(dx, sign * 14.), WHITE);
                }
                if progress == 1. {
                    let h = area.height() * (0.5 + 0.5 * (i as f32 * 4.1).sin().abs());
                    lines.line_2d(tip, tip + Vec2::new(6., sign * h), accent);
                }
            }
        }
        Attack::Pursuit | Attack::Sweep => {
            for side in [-1., 1.] {
                let mut prev = center;
                for j in 1..=16 {
                    let u = j as f32 / 16.;
                    let next = center
                        + Vec2::new(
                            side * u * area.width() * 0.5,
                            (u * std::f32::consts::PI).sin() * area.height() * 0.4 * side,
                        );
                    if u <= progress {
                        lines.line_2d(prev, next, color);
                    }
                    prev = next;
                }
            }
        }
        _ => {}
    }
}

type ActorQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static EnemyState,
        &'static BossPart,
        &'static mut bevy::sprite::Anchor,
        &'static mut Sprite,
    ),
>;

pub fn draw_battle(
    mut lines: Gizmos,
    duels: Query<&Duel>,
    mut actors: ActorQuery,
    winds: Query<&GridCoords, With<SkyWindCell>>,
) {
    let Ok(duel) = duels.single() else { return };
    if duel.stage == Stage::DuskCoast {
        return;
    }
    let accent = duel.stage.spec().accent;
    let mut core = None;
    let mut ward = None;
    for (pose, state, part, mut anchor, mut sprite) in &mut actors {
        let pos = pose.translation.truncate();
        if !state.is_alive {
            sprite.color = Color::NONE;
            continue;
        }
        match part {
            BossPart::Core => {
                core = Some(pos);
                artwork::animate(duel, &mut sprite, &mut anchor);
                if duel.vulnerable() {
                    let left = 1. - duel.tick as f32 / duel.recovery_time() as f32;
                    lines.arc_2d(
                        Isometry2d::from_translation(pos),
                        left * std::f32::consts::TAU,
                        58.,
                        WHITE,
                    );
                }
                if !duel.vulnerable() {
                    lines.circle_2d(pos, 51., INK);
                    lines.circle_2d(pos, 49., accent);
                }
            }
            BossPart::Ward => {
                ward = Some(pos);
                sprite.color = Color::WHITE;
                lines.circle_2d(pos, 36., WHITE);
            }
        }
    }
    let Some(core) = core else { return };
    if let Some(ward) = ward {
        lines.line_2d(ward, core, INK);
        lines.line_2d(ward + Vec2::Y * 3., core + Vec2::Y * 3., WHITE);
        for c in &winds {
            let pos =
                bevy_ecs_ldtk::utils::grid_coords_to_translation(*c, IVec2::splat(SKY_LEVEL_GRID));
            if duel.wind_sealed(pos.x) {
                for side in [-1., 1.] {
                    let half = Vec2::new(14., side * 14.);
                    lines.line_2d(pos - half, pos + half, FLARE);
                }
            }
        }
    }
    if let Phase::Strike(strike) = duel.phase {
        draw_strike(&mut lines, duel, strike, accent);
    }
}

/// Children follow their owner through victory, death and map unload. One fill
/// is reused for all strikes. The harbor also projects a reversed silhouette.
#[derive(Component)]
pub enum Signal {
    Area,
    Reflection,
}

pub fn attach_signals(
    mut commands: Commands,
    actors: Query<(Entity, &Duel, &Sprite), Added<Duel>>,
) {
    for (entity, duel, sprite) in &actors {
        if duel.stage == Stage::DuskCoast {
            continue;
        }
        commands
            .entity(entity)
            .with_child((Signal::Area, Sprite::from_color(Color::NONE, Vec2::ONE)));
        if duel.stage == Stage::InvertedHarbor {
            commands.entity(entity).with_child((
                Signal::Reflection,
                Sprite {
                    image: sprite.image.clone(),
                    custom_size: sprite.custom_size,
                    flip_y: true,
                    color: Color::NONE,
                    ..default()
                },
            ));
        }
    }
}

type SignalQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ChildOf,
        &'static Signal,
        &'static mut Transform,
        &'static mut Sprite,
    ),
    Without<Duel>,
>;

pub fn update_signals(
    actors: Query<(&Duel, &Transform, &EnemyState, &Sprite)>,
    mut signals: SignalQuery,
) {
    for (owner, signal, mut pose, mut sprite) in &mut signals {
        let Ok((duel, actor, enemy, source)) = actors.get(owner.parent()) else {
            continue;
        };
        sprite.color = Color::NONE;
        let Phase::Strike(strike) = duel.phase else {
            continue;
        };
        if !enemy.is_alive {
            continue;
        }
        let active = duel.active_area();
        let area = active.unwrap_or(strike.area);
        pose.translation = (area.center() - actor.translation.truncate()).extend(-0.65);
        match signal {
            Signal::Area => {
                sprite.custom_size = Some(area.size());
                sprite.color = if active.is_some() {
                    FLARE.with_alpha(0.47)
                } else {
                    let progress = duel.tick as f32 / strike.warning as f32;
                    duel.stage.spec().accent.with_alpha(0.08 + 0.18 * progress)
                };
            }
            Signal::Reflection if strike.attack == Attack::Echo => {
                sprite.rect = source.rect;
                sprite.custom_size = source.custom_size;
                sprite.flip_x = source.flip_x;
                sprite.color = Color::srgba(0.50, 0.12, 0.53, 0.76);
                pose.translation.z += 0.05;
            }
            _ => {}
        }
    }
}

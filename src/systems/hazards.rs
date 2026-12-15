//! Pump vents only damage during the visible burst. Their phase is local to
//! the map, so opening a menu cannot skip the warning.
use super::{collision::CollisionBox, sky_level::grid_translation};
use crate::{
    components::*,
    events::{DamageEvent, DamageSource},
};
use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::GridCoords;

#[derive(Debug, PartialEq)]
enum Vent {
    Idle,
    Warning(f32),
    Burst,
}

impl Vent {
    fn at(tick: u32, column: i32) -> Self {
        match (tick % 180 + column as u32 * 13) % 180 {
            0..96 => Self::Idle,
            n @ 96..132 => Self::Warning((n - 96) as f32 / 36.),
            _ => Self::Burst,
        }
    }

    fn area(cell: GridCoords) -> Rect {
        let base = grid_translation(cell, 0.).truncate() - Vec2::Y * 16.;
        Rect::from_center_size(base + Vec2::Y * 40., Vec2::new(48., 80.))
    }
}

pub fn tick_hazards(
    mut level: ResMut<SkyLevelRuntime>,
    hazards: Query<&GridCoords, With<SkyHazardCell>>,
    players: Query<(Entity, &Transform, &CollisionBox), With<Player>>,
    mut damage: MessageWriter<DamageEvent>,
) {
    level.elapsed_ticks = level.elapsed_ticks.wrapping_add(1);
    let Ok((player, pose, collision)) = players.single() else {
        return;
    };
    let body = collision.world_bounds(pose.translation);
    for &cell in &hazards {
        let area = if level.stage == Stage::TidalStation {
            if Vent::at(level.elapsed_ticks, cell.x) != Vent::Burst {
                continue;
            }
            Vent::area(cell)
        } else {
            Rect::from_center_size(grid_translation(cell, 0.).truncate(), Vec2::new(24., 26.))
        };
        if !body.intersect(area).is_empty() {
            damage.write(DamageEvent {
                target: player,
                amount: 24.,
                source: DamageSource::EnemyContact,
            });
            break;
        }
    }
}

pub fn draw_vents(
    level: Res<SkyLevelRuntime>,
    hazards: Query<&GridCoords, With<SkyHazardCell>>,
    mut lines: Gizmos,
) {
    if level.stage != Stage::TidalStation {
        return;
    }
    let copper = Color::srgb_u8(255, 176, 84);
    for &cell in &hazards {
        let area = Vent::area(cell);
        let base = Vec2::new(area.center().x, area.min.y);
        lines.rect_2d(base, Vec2::new(48., 8.), copper);
        match Vent::at(level.elapsed_ticks, cell.x) {
            Vent::Idle => {}
            Vent::Warning(progress) => {
                lines.rect_2d(area.center(), area.size(), copper);
                let y = base.y + progress * area.height();
                lines.line_2d(
                    Vec2::new(area.min.x, y),
                    Vec2::new(area.max.x, y),
                    Color::WHITE,
                );
            }
            Vent::Burst => {
                for i in -3..=3 {
                    let pos = base + Vec2::X * i as f32 * 7.;
                    let rise = (level.elapsed_ticks as f32 * 0.4 + i as f32).sin() * 6.;
                    lines.line_2d(pos, pos + Vec2::Y * (74. + rise), Color::WHITE);
                }
                lines.rect_2d(area.center(), area.size(), level.stage.spec().accent);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_has_36_warning_ticks_and_a_safe_lower_lane() {
        let cell = GridCoords::new(70, 11);
        let cycle = (0..180).map(|t| Vent::at(t, cell.x)).collect::<Vec<_>>();
        assert_eq!(
            cycle
                .iter()
                .filter(|v| matches!(v, Vent::Warning(_)))
                .count(),
            36
        );
        assert_eq!(
            cycle.iter().filter(|v| matches!(v, Vent::Burst)).count(),
            48
        );
        let lower = Rect::from_center_size(Vec2::new(2256., 286.), crate::GameConfig::PLAYER_SIZE);
        assert!(lower.intersect(Vent::area(cell)).is_empty());
    }
}

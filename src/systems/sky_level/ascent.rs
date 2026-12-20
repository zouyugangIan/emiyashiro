//! Cinder Rise shares the campaign's collision surfaces and actions. The climb
//! advances by standing on a landing, never by crossing its horizontal column.
pub mod gifts;
use super::grid_translation;
use crate::{GameState, components::*, systems::collision::CollisionBox};
use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::GridCoords;

const CELL: f32 = SKY_LEVEL_GRID as f32;
const BASE: i32 = 7;
const RISE: i32 = 30;
const WARNING: u32 = 120;
// Centre columns for nine intervening one-way ledges per chamber.
// A normal held jump clears three rows. Outer rails provide faster routes.
const PATHS: [[i32; 9]; 3] = [
    [23, 27, 23, 19, 15, 11, 15, 19, 23],
    [16, 12, 16, 20, 24, 28, 24, 20, 16],
    [24, 28, 24, 20, 16, 12, 16, 20, 24],
];
pub const LAMPS: usize = PATHS.len() + 1;
const SUMMIT: i32 = PATHS.len() as i32 * RISE;

#[derive(Component)]
pub struct Lava;

impl Ascent {
    pub fn summary(&self) -> String {
        format!(
            "Cinder Rise    /    {SUMMIT} tiles    /    {:.2} s    /    {} retries    /    {} pts",
            self.ticks as f32 / 60.,
            self.retries,
            self.points()
        )
    }

    pub fn hint(&self, leg: i32) -> &'static str {
        if self.leg_ticks == 0 {
            if self.gifts.get(leg as usize).is_some_and(Option::is_none) {
                return "Walk to one shrine to take its gift    /    Jump to skip";
            }
            match leg {
                0 => "Hold jump to climb   /   First jump starts the lava",
                1 => "Draft on the right   /   Hold jump without steering to ride it",
                _ => "Final climb   /   Reach the lantern at the summit",
            }
        } else if self.leg_ticks < WARNING {
            "Lava rising soon!   /   Climb to the next lantern"
        } else {
            "Climb the ledges   /   Land on the wide deck to cool the shaft"
        }
    }

    fn surface(&self, leg: i32) -> f32 {
        let multiplier = if self.has(Gift::Overheat) {
            1.4
        } else if self.has(Gift::Shelter) {
            0.6
        } else {
            1.
        };
        let speed = multiplier * [0.70, 0.90, 1.12][(leg as usize).min(PATHS.len() - 1)];
        let base = (BASE + RISE * leg - 5) as f32;
        (base + self.leg_ticks.saturating_sub(WARNING) as f32 * speed / 60.) * CELL
    }

    pub fn status(&self, leg: i32) -> String {
        let margin = (BASE + self.height) as f32 - self.surface(leg) / CELL;
        let state = if self.freeze_ticks > 0 {
            format!("Frozen {:.1}s", self.freeze_ticks as f32 / 60.)
        } else if self.leg_ticks == 0 {
            "Safe".to_owned()
        } else if self.leg_ticks < WARNING {
            format!("Rise in {}", (WARNING - self.leg_ticks).div_ceil(60))
        } else {
            format!("Lava  {:.0} below", margin.max(0.))
        };
        format!("{} / {SUMMIT} up    ·    {state}", self.height)
    }
}

fn platform(commands: &mut Commands, x: i32, top: i32, radius: i32, depth: i32) {
    for col in x - radius..=x + radius {
        for row in top - depth..top {
            commands.spawn((SkyLevelOwned, SkyWallCell, GridCoords::new(col, row)));
        }
    }
}

pub fn build(commands: &mut Commands, level: &mut SkyLevelRuntime) {
    level.bounds = Rect::new(0., 0., 41. * CELL, (BASE + SUMMIT + 12) as f32 * CELL);
    commands.spawn((SkyLevelOwned, SkyLevelWorld));
    commands.spawn((SkyLevelOwned, SkyPlayerStart, GridCoords::new(20, BASE)));
    for leg in 0..LAMPS as i32 {
        let y = BASE + leg * RISE;
        let lamp = GridCoords::new(20, y);
        commands.spawn((
            SkyLevelOwned,
            SkyCheckpoint { id: leg },
            lamp,
            Transform::from_translation(grid_translation(lamp, -1.)),
        ));
        // Leave an air row above the last ledge or the surface merger
        // would absorb it into the landing's underside.
        platform(commands, 20, y, 20, 2);
        let Some(path) = PATHS.get(leg as usize) else {
            break;
        };
        for (i, &x) in path.iter().enumerate() {
            let top = y + (i as i32 + 1) * 3;
            platform(
                commands,
                x,
                top,
                if leg == 2 && i % 2 == 1 { 1 } else { 2 },
                1,
            );
        }
        // An optional updraft in the second chamber. Catch its lip then
        // drift left to the main route. No equipment is required.
        if leg == 1 {
            for col in 25..=26 {
                for row in 0..12 {
                    commands.spawn((SkyLevelOwned, SkyWindCell, GridCoords::new(col, y + row)));
                }
            }
            platform(commands, 25, y + 14, 1, 1);
        }
        for (x, dy, length) in [(path[1], 5, 8), (path[5], 17, 8)] {
            let side = if x > 20 { -1 } else { 1 };
            let col = x - side * 2;
            commands.spawn((
                SkyLevelOwned,
                TidePoint::Rail(side * length),
                GridCoords::new(col, y + dy),
            ));
            let dest = GridCoords::new(col, y + dy + length);
            platform(commands, col, dest.y, 1, 1);
            commands.spawn((
                SkyLevelOwned,
                TidePoint::Socket,
                GridCoords::new(col + 9 * side, dest.y + 1),
            ));
        }
    }

    // The collision line is the top of the bright crust. Keep the deeper
    // bands opaque so platforms submerged by the flow cannot look playable.
    commands
        .spawn((
            SkyLevelOwned,
            Lava,
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|parent| {
            for (height, tint) in [
                (1450., Color::srgb_u8(114, 19, 34)),
                (128., Color::srgb_u8(192, 40, 21)),
                (54., Color::srgb_u8(239, 75, 19)),
                (21., Color::srgb_u8(255, 154, 37)),
                (6., Color::srgb_u8(255, 235, 143)),
            ] {
                parent.spawn((
                    Sprite::from_color(tint, Vec2::new(4200., height)),
                    Transform::from_xyz(0., -height * 0.5, 1. / height),
                ));
            }
        });
}

pub fn tick(
    mut level: ResMut<SkyLevelRuntime>,
    mut player: Query<(&Transform, &mut PlayerState, &CollisionBox, &mut Velocity), With<Player>>,
    mut next: ResMut<NextState<GameState>>,
    mut commands: Commands,
) {
    if level.ascent.is_none() || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let Ok((pose, mut state, body, mut velocity)) = player.single_mut() else {
        return;
    };
    let feet = body.world_bounds(pose.translation).min.y;
    let leg = level.checkpoint_id;
    let floor = (BASE + leg * RISE) as f32 * CELL;
    let run = level.ascent.as_mut().unwrap();
    run.height = ((feet / CELL).floor() as i32 - BASE).clamp(0, SUMMIT);
    // Jumping past a lamp cannot light it until landing on the safe deck.
    if state.is_grounded {
        run.spent_jump = false;
    }
    let position = Vec2::new(pose.translation.x, feet);
    if state.is_grounded && run.leg_ticks == 0 {
        run.offer(leg, position, &mut commands);
    }
    if run.freeze_ticks > 0 {
        run.freeze_ticks -= 1;
    } else if run.leg_ticks > 0 || feet > floor + 2. {
        run.leg_ticks += 1;
    }
    if run.leg_ticks > 0 || leg > 0 || run.retries > 0 {
        run.ticks += 1;
    }
    if feet <= run.surface(leg) && run.boost_ticks == 0 {
        if run.has(Gift::Backdraft) && !run.spent_rescue {
            run.spent_rescue = true;
            run.boost_ticks = 45;
            run.freeze_ticks = 120;
            crate::systems::tide::cue(&mut commands, 7, position, 0.);
        } else {
            commands.spawn(AudioTrigger::new(SoundType::Smash));
            next.set(GameState::Reviving);
            return;
        }
    }
    run.collect(leg, position, &mut commands);
    if run.boost_ticks > 0 {
        run.boost_ticks -= 1;
        state.is_grounded = false;
        velocity.y = velocity.y.max(420.);
    } else if state.is_grounded && feet >= floor + RISE as f32 * CELL - 0.5 {
        run.reset_chamber();
        level.checkpoint_id += 1;
        level.checkpoint_position =
            level.start_position + Vec3::Y * (level.checkpoint_id * RISE) as f32 * CELL;
        level.lantern_lit_at = Some(level.elapsed_ticks);
        commands.spawn(AudioTrigger::new(SoundType::Jump));
        if level.checkpoint_id as usize == PATHS.len() {
            next.set(GameState::Victory);
        }
    }
}

pub fn draw(
    level: Res<SkyLevelRuntime>,
    mut lava: Query<&mut Transform, With<Lava>>,
    mut lines: Gizmos,
) {
    let (Some(run), Ok(mut pose)) = (&level.ascent, lava.single_mut()) else {
        return;
    };
    let y = run.surface(level.checkpoint_id);
    pose.translation = Vec3::new(level.bounds.center().x, y, 12.);
    let t = level.elapsed_ticks as f32 / 60.;
    let hot = Color::srgb_u8(255, 215, 77);
    let warm = Color::srgb_u8(255, 123, 20);
    for i in 0..68 {
        let x = i as f32 * 23. - 108.;
        let phase = t * 2.8 + x * 0.031;
        let u = (t * 0.57 + i as f32 * 0.618).fract();
        let ember = Vec2::new(x + phase.sin() * 9., y + u * u * 100.);
        lines.line_2d(
            ember,
            ember + Vec2::Y * (1. + 5. * u),
            hot.with_alpha(1. - u),
        );
        if i % 4 == 0 {
            let bubble = Vec2::new(x + 24. * phase.sin(), y - 3. - u * 16.);
            lines.circle_2d(bubble, 2. + 9. * u, hot.with_alpha(1. - u));
        }
        let a = Vec2::new(x, y - 15. + phase.cos() * 9.);
        lines.line_2d(a, a + Vec2::new(19., 4. * phase.sin()), warm);
        for j in 1..5 {
            let a = Vec2::new(x, y - j as f32 * 24. + (phase + j as f32).sin() * 7.);
            lines.line_2d(
                a,
                a + Vec2::new(16., phase.cos() * 6.),
                hot.with_alpha(0.48 / j as f32),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        GameConfig, GameStats,
        systems::{collision::collision_detection_system, input::GameInput, player::*},
    };
    use std::{collections::HashSet, time::Duration};

    fn course() -> (App, Entity) {
        let mut app = App::new();
        let start = Vec3::new(
            20.5 * CELL,
            BASE as f32 * CELL + GameConfig::PLAYER_SIZE.y / 2.,
            1.,
        );
        let mut level = SkyLevelRuntime {
            stage: Stage::RedCanyon,
            ascent: Some(default()),
            start_position: start,
            checkpoint_position: start,
            level_ready: true,
            player_initialized: true,
            ..default()
        };
        build(&mut app.world_mut().commands(), &mut level);
        app.world_mut().flush();
        let w = app.world_mut();
        let cells: HashSet<_> = w
            .query_filtered::<&GridCoords, With<SkyWallCell>>()
            .iter(w)
            .copied()
            .collect();
        for s in super::super::sky_surfaces(&cells) {
            w.spawn((
                Ground,
                SkyMergedCollider {
                    can_drop: s.can_drop && s.width < level.bounds.width(),
                },
                Transform::from_xyz(s.left + s.width * 0.5, s.top - 4., 0.),
                CollisionBox::new(Vec2::new(s.width, 8.)),
            ));
        }
        let id = w
            .spawn((
                Player,
                Transform::from_translation(start),
                Velocity::new(0., 0.),
                PlayerState::new(true, false),
                SkyMotion::default(),
                CollisionBox::new(GameConfig::PLAYER_SIZE),
                FacingDirection::Right,
                AttackAnimationState::default(),
                LedgeTraversal::default(),
            ))
            .id();
        app.insert_resource(level)
            .init_resource::<NextState<GameState>>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<GameStats>()
            .init_resource::<GameInput>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(
                Update,
                (
                    player_movement,
                    player_jump,
                    physics_update_system,
                    collision_detection_system,
                    tick,
                    super::super::activate_checkpoints,
                )
                    .chain(),
            );
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1. / 60.));
        app.update();
        (app, id)
    }

    #[test]
    fn ordinary_jumps_reach_the_summit_without_triggering_lamps_overhead() {
        let (mut app, id) = course();
        for (leg, path) in PATHS.iter().enumerate() {
            let level = app.world().resource::<SkyLevelRuntime>();
            assert_eq!(level.checkpoint_id, leg as i32);
            assert_eq!(level.ascent.as_ref().unwrap().leg_ticks, 0);
            assert!(!level.can_save());
            for (step, col) in path.iter().copied().chain([20]).enumerate() {
                for frame in 0..74 {
                    let dx = (col as f32 + 0.5) * CELL
                        - app.world().get::<Transform>(id).unwrap().translation.x;
                    *app.world_mut().resource_mut::<GameInput>() = GameInput {
                        jump: true,
                        jump_pressed_this_frame: frame == 0,
                        move_right: dx > 10.,
                        move_left: dx < -10.,
                        ..default()
                    };
                    app.update();
                    if frame > 10 && app.world().get::<PlayerState>(id).unwrap().is_grounded {
                        break;
                    }
                }
                let feet = app.world().get::<Transform>(id).unwrap().translation.y - 30.;
                assert_eq!(
                    feet,
                    (BASE + leg as i32 * RISE + (step as i32 + 1) * 3) as f32 * CELL,
                    "{leg}/{step}"
                );
            }
        }
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Victory)
        ));
    }

    #[test]
    fn walking_through_both_altars_takes_only_the_first_then_a_second_jump_costs_one_charge() {
        let (mut app, id) = course();
        for x in [8.5, 32.5] {
            app.world_mut()
                .get_mut::<Transform>(id)
                .unwrap()
                .translation
                .x = x * CELL;
            app.update();
        }
        assert_eq!(
            app.world()
                .resource::<SkyLevelRuntime>()
                .ascent
                .as_ref()
                .unwrap()
                .gifts,
            [Some(Gift::Cloudstep), None, None]
        );
        for frame in 0..40 {
            *app.world_mut().resource_mut::<GameInput>() = GameInput {
                jump: true,
                jump_pressed_this_frame: matches!(frame, 0 | 18 | 30),
                ..default()
            };
            app.update();
        }
        assert_eq!(app.world().resource::<GameStats>().jump_count, 2);
        assert!(
            app.world()
                .resource::<SkyLevelRuntime>()
                .ascent
                .as_ref()
                .unwrap()
                .spent_jump
        );
        for _ in 0..75 {
            app.update();
        }
        assert!(
            !app.world()
                .resource::<SkyLevelRuntime>()
                .ascent
                .as_ref()
                .unwrap()
                .spent_jump
        );
    }

    #[test]
    fn rescue_expires_and_retry_keeps_picks_but_discards_unbanked_points() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, id) = course();
        let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
        let run = level.ascent.as_mut().unwrap();
        run.gifts[0] = Some(Gift::Backdraft);
        run.leg_ticks = WARNING + 428;
        app.update();
        let run = app
            .world()
            .resource::<SkyLevelRuntime>()
            .ascent
            .as_ref()
            .unwrap();
        assert!(run.spent_rescue && run.freeze_ticks > 0);
        assert!(app.world().get::<Velocity>(id).unwrap().y > 0.);
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
        let run = level.ascent.as_mut().unwrap();
        run.boost_ticks = 0;
        run.leg_ticks += 100;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Reviving)
        ));
        let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
        level.checkpoint_id = 1;
        level.ascent.as_mut().unwrap().embers = 0b101_111;
        app.world_mut()
            .run_system_once(super::super::clear_combat_effects)
            .unwrap();
        let run = app
            .world()
            .resource::<SkyLevelRuntime>()
            .ascent
            .as_ref()
            .unwrap();
        assert!(run.has(Gift::Backdraft) && !run.spent_rescue);
        assert_eq!(
            (run.embers, run.points(), run.freeze_ticks, run.retries),
            (7, 300, 0, 1)
        );
    }

    #[test]
    fn lava_waits_for_launch_then_requests_only_a_section_retry() {
        let (mut app, _) = course();
        for _ in 0..130 {
            app.update();
        }
        assert_eq!(
            app.world()
                .resource::<SkyLevelRuntime>()
                .ascent
                .as_ref()
                .unwrap()
                .ticks,
            0
        );
        let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
        level.ascent.as_mut().unwrap().leg_ticks = WARNING + 428;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Reviving)
        ));
        assert_eq!(app.world().resource::<SkyLevelRuntime>().checkpoint_id, 0);
    }
}

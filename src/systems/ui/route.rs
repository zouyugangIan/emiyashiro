//! The strip belongs to the loaded map. Pausing keeps it, loading a save
//! (even in the same stage) replaces it along with the LDtk placements.
use super::HudReadout;
use crate::{components::*, resources::GameAssets, systems::sky_level::grid_translation};
use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::GridCoords;

#[derive(Component)]
pub(crate) struct RouteStrip {
    start: f32,
    exit: f32,
    lanterns: Vec<(i32, f32)>,
}

#[derive(Component)]
pub(crate) struct RouteFill;
#[derive(Component)]
pub(crate) struct RouteLamp(i32);
#[derive(Component)]
pub(crate) struct RouteCaption;

const TRACK_WIDTH: f32 = 188.;
const DIM: Color = Color::srgb_u8(109, 129, 151);
const LIT: Color = Color::srgb_u8(255, 217, 140);

impl RouteStrip {
    fn fraction(&self, x: f32) -> f32 {
        ((x - self.start) / (self.exit - self.start)).clamp(0., 1.)
    }

    fn caption(&self, x: f32, lit: Option<i32>, encounters: &SkyEncounterState) -> String {
        if encounters.active_arena.is_some() {
            let targets = encounters.remaining;
            if targets.above + targets.below > 0 {
                return format!(
                    "Defeat {}   /   Left {}   Right {}   Up {}   Down {}",
                    targets.total(),
                    targets.left,
                    targets.right,
                    targets.above,
                    targets.below
                );
            }
            return format!(
                "Defeat {}   /   Left {}    Near {}    Right {}",
                targets.total(),
                targets.left,
                targets.nearby,
                targets.right
            );
        }

        let mut target = ("Exit".to_owned(), self.exit);
        if !encounters.completed_arenas.contains(&BOSS_ARENA) {
            if let Some(&(id, pos)) = self
                .lanterns
                .iter()
                .find(|(id, _)| lit.is_none_or(|last| *id > last))
            {
                target = (format!("Lantern {}", id + 1), pos);
            }
            if let Some((i, arena)) = encounters
                .route
                .iter()
                .enumerate()
                .find(|(_, a)| a.right >= x && !encounters.completed_arenas.contains(&a.id))
                && arena.left < target.1
            {
                let title = if arena.id == BOSS_ARENA {
                    "Boss".into()
                } else {
                    format!("Arena {}", i + 1)
                };
                target = (title, arena.left);
            }
        }
        let tiles = ((target.1 - x).max(0.) / SKY_LEVEL_GRID as f32).ceil() as u32;
        let percent = (100. * self.fraction(x)) as u32;
        if tiles == 0 {
            format!("{percent}%   /   {} ahead", target.0)
        } else {
            let unit = if tiles == 1 { "tile" } else { "tiles" };
            format!("{percent}%   /   {} in {tiles} {unit}", target.0)
        }
    }
}

pub(crate) fn setup_route(
    mut commands: Commands,
    level: Res<SkyLevelRuntime>,
    panel: Single<Entity, With<HudReadout>>,
    goals: Query<&GridCoords, With<SkyGoal>>,
    checkpoints: Query<(&SkyCheckpoint, &GridCoords)>,
    assets: Option<Res<GameAssets>>,
) {
    if level.ascent.is_some() || level.boss_practice.is_some() || !level.active || !level.ready() {
        return;
    }
    let Ok(goal) = goals.single() else { return };
    let mut strip = RouteStrip {
        start: level.start_position.x,
        exit: grid_translation(*goal, 0.).x,
        lanterns: checkpoints
            .iter()
            .map(|(lamp, cell)| (lamp.id, grid_translation(*cell, 0.).x))
            .collect(),
    };
    if strip.exit <= strip.start || strip.lanterns.is_empty() {
        return;
    }
    strip.lanterns.sort_by(|a, b| a.1.total_cmp(&b.1));
    let accent = level.stage.spec().accent;
    let mut row = commands.spawn((
        ChildOf(*panel),
        SkyLevelOwned,
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(18.),
            padding: UiRect::axes(Val::Px(18.), Val::Px(6.)),
            border: UiRect::left(Val::Px(3.)),
            ..default()
        },
        BorderColor::all(accent),
        BackgroundColor(Color::srgba(0.025, 0.06, 0.11, 0.86)),
    ));
    row.with_children(|row| {
        row.spawn((
            Node {
                width: Val::Px(TRACK_WIDTH),
                height: Val::Px(4.),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(60, 76, 94)),
        ))
        .with_children(|track| {
            track.spawn((
                RouteFill,
                Node {
                    height: Val::Percent(100.),
                    ..default()
                },
                BackgroundColor(accent),
            ));
            for &(id, x) in &strip.lanterns {
                track.spawn((
                    RouteLamp(id),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(strip.fraction(x) * TRACK_WIDTH - 2.),
                        top: Val::Px(-3.),
                        width: Val::Px(4.),
                        height: Val::Px(10.),
                        ..default()
                    },
                    BackgroundColor(DIM),
                ));
            }
        });
        row.spawn((
            RouteCaption,
            Text::default(),
            TextFont {
                font: assets
                    .as_ref()
                    .map(|a| a.font.clone().into())
                    .unwrap_or_default(),
                font_size: FontSize::Px(15.),
                ..default()
            },
            TextColor(Color::WHITE),
        ));
    });
    row.insert(strip);
}

pub(crate) fn update_route(
    level: Res<SkyLevelRuntime>,
    encounters: Res<SkyEncounterState>,
    player: Single<&Transform, With<Player>>,
    row: Single<(&RouteStrip, &mut Node), Without<RouteFill>>,
    mut fill: Single<&mut Node, With<RouteFill>>,
    mut caption: Single<&mut Text, With<RouteCaption>>,
    mut lamps: Query<(&RouteLamp, &mut BackgroundColor)>,
) {
    let (strip, mut node) = row.into_inner();
    let hidden = encounters.active_arena == Some(BOSS_ARENA);
    let display = if hidden { Display::None } else { Display::Flex };
    if node.display != display {
        node.display = display;
    }
    if hidden {
        return;
    }

    let lit = (level.checkpoint_position != level.start_position).then_some(level.checkpoint_id);
    let x = player.translation.x;
    let width = Val::Px((strip.fraction(x) * TRACK_WIDTH).round());
    if fill.width != width {
        fill.width = width;
    }
    for (lamp, mut color) in &mut lamps {
        let active = lit.is_some_and(|id| id >= lamp.0);
        color.set_if_neq(BackgroundColor(if active { LIT } else { DIM }));
    }
    caption.set_if_neq(Text::new(strip.caption(x, lit, &encounters)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::{sky_level, ui};

    fn caption(world: &mut World) -> String {
        world
            .query_filtered::<&Text, With<RouteCaption>>()
            .single(world)
            .unwrap()
            .to_string()
    }

    #[test]
    fn route_tracks_backtracking_live_and_pending_targets_and_map_cleanup() {
        let mut app = App::new();
        app.insert_resource(SkyLevelRuntime {
            level_ready: true,
            player_initialized: true,
            start_position: Vec3::new(16., 0., 1.),
            checkpoint_position: Vec3::new(48., 0., 1.),
            ..default()
        })
        .init_resource::<SkyEncounterState>()
        .add_systems(Startup, ui::setup_game_hud)
        .add_systems(
            Update,
            (
                sky_level::update_combat_gates,
                setup_route.run_if(not(any_with_component::<RouteStrip>)),
                update_route,
            )
                .chain(),
        );
        let world = app.world_mut();
        let player = world
            .spawn((Player, Transform::from_xyz(336., 0., 1.)))
            .id();
        world.spawn((SkyGoal, GridCoords::new(100, 0)));
        world.spawn((SkyCheckpoint { id: 0 }, GridCoords::new(1, 0)));
        world.spawn((SkyCheckpoint { id: 1 }, GridCoords::new(60, 0)));
        for (arena, column) in [(3, 90), (4, 40), (3, 97), (4, 20)] {
            world.spawn((
                SkyCombatGate { arena, ..default() },
                GridCoords::new(column, 0),
                SkyGateVisual,
                Sprite::default(),
            ));
        }
        let pending = world
            .spawn((
                SkyEnemySpawn {
                    arena: 4,
                    ..default()
                },
                GridCoords::new(37, 0),
            ))
            .id();
        let enemy = world
            .spawn((
                Enemy,
                SkyEncounterEnemy {
                    arena: 4,
                    ..default()
                },
                EnemyState::default(),
                Transform::from_xyz(730., 0., 1.),
            ))
            .id();
        app.update();
        assert_eq!(caption(app.world_mut()), "10%   /   Arena 1 in 10 tiles");
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation
            .x = 976.;
        app.update();
        assert_eq!(
            caption(app.world_mut()),
            "Defeat 2   /   Left 1    Near 0    Right 1"
        );
        app.world_mut()
            .get_mut::<Transform>(enemy)
            .unwrap()
            .translation
            .y = 192.;
        app.update();
        assert!(caption(app.world_mut()).ends_with("Up 1   Down 0"));
        app.world_mut()
            .get_mut::<Transform>(enemy)
            .unwrap()
            .translation
            .y = -192.;
        app.update();
        assert!(caption(app.world_mut()).ends_with("Up 0   Down 1"));
        app.world_mut()
            .get_mut::<EnemyState>(enemy)
            .unwrap()
            .is_alive = false;
        app.update();
        assert!(caption(app.world_mut()).starts_with("Defeat 1"));
        app.world_mut().despawn(pending);
        app.update();
        assert_eq!(caption(app.world_mut()), "30%   /   Lantern 2 in 30 tiles");

        let world = app.world_mut();
        world.get_mut::<Transform>(player).unwrap().translation.x = 336.;
        let mut level = world.resource_mut::<SkyLevelRuntime>();
        level.checkpoint_id = 1;
        level.checkpoint_position.x = 1936.;
        app.update();
        assert_eq!(caption(app.world_mut()), "10%   /   Boss in 80 tiles");

        use bevy::ecs::system::RunSystemOnce;
        let world = app.world_mut();
        world
            .resource_mut::<SkyEncounterState>()
            .completed_arenas
            .insert(BOSS_ARENA);
        world.run_system_once(update_route).unwrap();
        assert!(caption(world).contains("Exit"));
        world.run_system_once(sky_level::cleanup_sky_level).unwrap();
        assert_eq!(world.query::<&RouteCaption>().iter(world).count(), 0);
        assert!(world.resource::<SkyEncounterState>().route.is_empty());
    }
}

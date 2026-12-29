//! Replay inputs in gameplay order, counting simulation steps (hit stop excluded).
use crate::{
    components::*,
    events::{CameraImpulseEvent, DamageEvent},
    resources::{GameConfig, GameStats},
    states::GameState,
    systems::{
        collision::{CollisionBox, collision_detection_system},
        combat, enemy,
        input::{
            GameInput,
            controls::{Intent, Press},
        },
        player, sprite_animation, tide,
    },
};
use bevy::prelude::*;
use std::time::Duration;

const FLOOR: f32 = 288.;
const HOME: f32 = FLOOR + 40.;

struct Fight {
    app: App,
    hero: Entity,
    guard: Entity,
}

impl Fight {
    fn new(stage: Stage, side: i8) -> Self {
        let mut app = App::new();
        let mut level = SkyLevelRuntime {
            level_ready: true,
            player_initialized: true,
            stage,
            ..default()
        };
        level.voyage.arrive(stage);
        app.insert_resource(level)
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<GameStats>()
            .init_resource::<GameInput>()
            .init_resource::<SkyEncounterState>()
            .init_resource::<tide::Tide>()
            .init_resource::<combat::HitStopState>()
            .init_resource::<NextState<GameState>>()
            .add_message::<DamageEvent>()
            .add_message::<CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    (
                        sprite_animation::tick_attack_animation_states,
                        player::update_player_facing_from_input,
                        tide::step,
                        combat::player_knife_attack,
                        player::player_movement,
                        player::player_jump,
                        player::player_crouch,
                        player::physics_update_system,
                        tide::move_body,
                        collision_detection_system,
                    )
                        .chain(),
                    (
                        enemy::enemy_patrol_ai,
                        combat::resolve_pending_knife_attacks,
                        combat::knife_enemy_collision,
                        combat::cleanup_expired_knife_slashes,
                        combat::player_enemy_collision,
                        combat::apply_damage_events,
                    )
                        .chain(),
                )
                    .chain(),
            );
        let w = app.world_mut();
        w.resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(1. / 60.));
        w.spawn((
            Ground,
            SkyMergedCollider { can_drop: true },
            Transform::from_xyz(512., FLOOR - 4., 0.),
            CollisionBox::new(Vec2::new(1024., 8.)),
        ));
        let hero = w
            .spawn((
                Player,
                Transform::from_xyz(512., FLOOR + 30., 1.),
                Velocity::default(),
                PlayerState::new(true, false),
                SkyMotion::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
                LedgeTraversal::default(),
                Health::default(),
                CollisionBox::new(GameConfig::PLAYER_SIZE),
            ))
            .id();
        let x = 512. + side as f32 * 72.;
        let guard = w
            .spawn((
                Enemy,
                EnemyType::EnemyHeroicSpirit,
                Transform::from_xyz(x, HOME, 1.),
                EnemyState::new(40, 180.).with_spawn_origin(x),
                Velocity::default(),
                CollisionBox::new(EnemyType::EnemyHeroicSpirit.footprint()),
                SkyEncounterEnemy {
                    stage,
                    arena: 5,
                    anchor_y: HOME,
                },
            ))
            .id();
        Self { app, hero, guard }
    }

    fn input(&mut self) -> Mut<'_, GameInput> {
        self.app.world_mut().resource_mut::<GameInput>()
    }

    fn press(&mut self, intent: Intent, down: bool, horizontal: i8) {
        self.input().combat.pressed = Some(Press {
            intent,
            horizontal,
            down,
            shift: false,
            classic: false,
        });
    }

    fn tick(&mut self, n: usize) {
        for _ in 0..n {
            self.app
                .world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(1. / 60.));
            self.app.update();
        }
    }

    fn target(&self) -> &EnemyState {
        self.app.world().get(self.guard).unwrap()
    }

    fn y(&self, entity: Entity) -> f32 {
        self.app
            .world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
            .y
    }

    fn action(&self) -> &combat::action::Action {
        self.app.world().get(self.hero).unwrap()
    }
}

#[test]
fn jump_and_attack_together_match_attacking_just_after_takeoff() {
    for (intent, row) in [(Intent::Light, 1), (Intent::Heavy, 5)] {
        for side in [-1, 1] {
            let mut f = Fight::new(Stage::DuskCoast, side);
            f.input().jump = true;
            f.input().jump_pressed_this_frame = true;
            f.press(intent, false, side);
            f.tick(2);
            assert_eq!(f.action().style, AttackAnimationStyle::AirComboRow(row));
            assert_eq!(f.action().facing, side as f32);
            assert_eq!(f.app.world().resource::<GameStats>().jump_count, 1);
            f.tick(12);
            assert_eq!(f.action().serial, 1);
        }
    }
}

#[test]
fn jumping_with_down_heavy_keeps_the_ground_launcher() {
    let mut f = Fight::new(Stage::DuskCoast, 1);
    f.input().jump = true;
    f.input().jump_pressed_this_frame = true;
    f.input().crouch = true;
    f.press(Intent::Heavy, true, 1);
    f.tick(7);
    assert_eq!(f.action().style, AttackAnimationStyle::GroundLightRow(5));
    assert!(f.target().launched);
}

#[test]
fn launcher_carries_a_simultaneous_jump_and_light_into_a_real_air_string() {
    for stage in Stage::ALL {
        for (side, delay) in [(1, 0), (-1, 5)] {
            let mut f = Fight::new(stage, side);
            f.input().crouch = true;
            f.press(Intent::Heavy, true, side);
            f.tick(7 + delay);
            assert!(f.target().launched);
            assert_eq!(f.target().health, 32);
            f.input().jump = true;
            f.input().jump_pressed_this_frame = true;
            f.press(Intent::Light, true, side);
            f.tick(7);
            assert_eq!(f.action().style, AttackAnimationStyle::AirComboRow(1));
            assert!(f.action().connected);
            assert_eq!(f.target().health, 26);
            assert!(f.y(f.hero) > FLOOR + 70.);
            f.press(Intent::Light, false, side);
            f.tick(8);
            assert_eq!(f.target().health, 17);
            assert!(f.y(f.guard) > HOME + 90.);
            f.press(Intent::Heavy, true, side);
            f.tick(9);
            assert_eq!(f.target().health, 10);
            f.tick(15);
            assert_eq!(f.y(f.guard), HOME);
            assert!(!f.target().launched);
        }
    }
}

#[test]
fn unattended_launch_lands_on_the_original_platform_and_releases_patrol() {
    let mut f = Fight::new(Stage::MoonCity, 1);
    f.press(Intent::Heavy, true, 1);
    f.tick(37);
    assert!((130. ..150.).contains(&(f.y(f.guard) - HOME)));
    assert_eq!(f.target().phase(), EnemyPhase::Stagger);
    f.tick(32);
    assert_eq!(f.y(f.guard), HOME);
    assert_ne!(f.target().phase(), EnemyPhase::Stagger);
}

#[test]
fn missed_launcher_cannot_turn_jump_and_light_into_an_air_cancel() {
    let mut f = Fight::new(Stage::MoonCity, 1);
    f.press(Intent::Heavy, true, -1);
    f.tick(7);
    f.input().jump_pressed_this_frame = true;
    f.input().jump_buffer_seconds = 0.15;
    f.press(Intent::Light, false, 1);
    f.tick(20);
    assert_eq!(f.y(f.hero), FLOOR + 30.);
    assert_eq!(f.action().serial, 1);
    assert_eq!(f.target().health, 40);
}

#[test]
fn a_ward_takes_damage_without_leaving_its_post() {
    let mut f = Fight::new(Stage::InvertedHarbor, 1);
    f.app
        .world_mut()
        .entity_mut(f.guard)
        .insert(crate::systems::boss::BossPart::Ward);
    f.press(Intent::Heavy, true, 1);
    f.tick(8);
    assert_eq!(f.target().health, 32);
    assert!(!f.target().launched);
    assert_eq!(f.app.world().get::<Velocity>(f.guard).unwrap().y, 0.);
}

#[test]
fn a_lethal_air_finish_can_feed_one_rebound_at_campaign_guard_health() {
    // The coast's early guards die to the opener. Later guards survive for
    // the second light, leaving the ember closer to the jump's apex.
    for hp in [11, 14, 15, 20] {
        let mut f = Fight::new(Stage::InvertedHarbor, 1);
        f.app
            .world_mut()
            .get_mut::<EnemyState>(f.guard)
            .unwrap()
            .health = hp;
        f.press(Intent::Heavy, true, 1);
        f.tick(7);
        f.input().jump = true;
        f.input().jump_pressed_this_frame = true;
        f.press(Intent::Light, false, 1);
        f.tick(7);
        if f.target().is_alive {
            f.press(Intent::Light, false, 1);
            f.tick(8);
        }
        assert!(!f.target().is_alive);
        f.tick(14);
        f.input().jump = false;
        f.tick(1);
        f.input().jump = true;
        f.input().jump_pressed_this_frame = true;
        f.input().jump_buffer_seconds = 0.15;
        f.tick(9);
        assert!(f.y(f.hero) > FLOOR + 210., "guard with {hp} HP");
    }
}

#[test]
fn buffering_jump_and_light_before_contact_requires_a_successful_launch() {
    for (side, hit) in [(1, true), (-1, false)] {
        for early in 1..=6 {
            let mut f = Fight::new(Stage::RedCanyon, 1);
            f.press(Intent::Heavy, true, side);
            f.tick(7 - early);
            f.input().jump = true;
            f.input().jump_pressed_this_frame = true;
            f.input().jump_buffer_seconds = 0.15;
            f.press(Intent::Light, false, side);
            f.tick(early + 15);
            assert_eq!(f.target().health, if hit { 26 } else { 40 });
            assert_eq!(f.action().serial, if hit { 2 } else { 1 });
            assert!(f.input().combat.queued.is_none());
        }
    }
}

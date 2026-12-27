use super::*;
use crate::{
    events::*,
    systems::{
        collision::CollisionBox,
        combat::{self, HitStopState},
        input::GameInput,
    },
};

fn game(stage: Stage, tool: Tool) -> (App, Entity) {
    let mut app = App::new();
    let mut level = SkyLevelRuntime {
        level_ready: true,
        player_initialized: true,
        stage,
        ..default()
    };
    level.voyage.arrive(stage);
    level.voyage.main = tool;
    app.add_plugins(MinimalPlugins)
        .insert_resource(level)
        .init_resource::<SkyEncounterState>()
        .init_resource::<HitStopState>()
        .init_resource::<Tide>()
        .init_resource::<GameInput>()
        .init_resource::<NextState<GameState>>()
        .add_message::<DamageEvent>()
        .add_message::<CameraImpulseEvent>()
        .add_systems(
            Update,
            (step, move_body, combat::apply_damage_events).chain(),
        );
    let hero = app
        .world_mut()
        .spawn((
            Player,
            Transform::from_xyz(144., 318., 1.),
            Velocity::default(),
            PlayerState::default(),
            AttackAnimationState::default(),
            FacingDirection::Right,
            Health::default(),
            ShroudState::default(),
            LedgeTraversal::default(),
            SkyMotion::default(),
        ))
        .id();
    (app, hero)
}

fn foe(app: &mut App, x: f32, y: f32, hp: i32) -> Entity {
    app.world_mut()
        .spawn((
            Enemy,
            Transform::from_xyz(x, y, 1.),
            EnemyState::new(hp, 160.),
            CollisionBox::new(Vec2::splat(32.)),
        ))
        .id()
}
fn advance(app: &mut App, n: usize, press: Option<i8>) {
    app.world_mut().resource_mut::<GameInput>().tide = press.map(|d| (d, false));
    for _ in 0..n {
        app.update();
    }
}

#[test]
fn four_projectiles_hit_once_per_leg_and_chasing_trades_the_return_for_position() {
    for (tool, x, y, damage) in [
        (Tool::Dart, 340., 318., 10),
        (Tool::Wheel, 340., 318., 7),
        (Tool::Bell, 300., 474., 6),
        (Tool::Anchor, 240., 65., 13),
    ] {
        for chase in [false, true] {
            let (mut app, hero) = game(Stage::MoonCity, tool);
            let target = foe(&mut app, x, y, 30);
            advance(&mut app, 32, Some(0));
            let hit = app.world().get::<EnemyState>(target).unwrap().health;
            assert!(hit < 30, "{tool:?}");
            advance(&mut app, 24, Some(if chase { 1 } else { 0 }));
            let at = app.world().get::<Transform>(hero).unwrap().translation;
            assert_eq!(at.x > 144., chase);
            assert_eq!(
                app.world().get::<EnemyState>(target).unwrap().health,
                if chase { hit - 6 } else { 30 - damage }
            );
            assert!(app.world().resource::<Tide>().shot.is_none());
        }
    }
}

#[test]
fn wheel_ignores_a_third_enemy_and_seals_the_lens_on_double_recall() {
    let (mut app, _) = game(Stage::TidalStation, Tool::Wheel);
    let a = foe(&mut app, 200., 318., 20);
    let b = foe(&mut app, 300., 318., 20);
    let c = foe(&mut app, 394., 318., 20);
    app.world_mut()
        .resource_mut::<SkyLevelRuntime>()
        .voyage
        .found
        .insert(Relic::Lens);
    advance(&mut app, 30, Some(0));
    advance(&mut app, 20, Some(0));
    assert_eq!(
        [a, b, c].map(|id| app.world().get::<EnemyState>(id).unwrap().health),
        [13, 13, 20]
    );
    assert!(
        app.world()
            .resource::<SkyLevelRuntime>()
            .voyage
            .seals
            .contains(&Relic::Lens)
    );
}

#[test]
fn recall_cannot_damage_across_a_new_gate_or_chase_past_it() {
    for d in [0, 1] {
        let (mut app, hero) = game(Stage::TidalStation, Tool::Dart);
        let target = foe(&mut app, 330., 318., 21);
        advance(&mut app, 26, Some(0));
        let mut gates = app.world_mut().resource_mut::<SkyEncounterState>();
        gates.active_arena = Some(1);
        gates.route.push(ArenaSpan {
            id: 1,
            left: 48.,
            right: 270.,
        });
        advance(&mut app, 24, Some(d));
        assert_eq!(app.world().get::<EnemyState>(target).unwrap().health, 18);
        assert_eq!(
            app.world().get::<Transform>(hero).unwrap().translation.x,
            144.
        );
    }
}

#[test]
fn final_harbor_echo_keeps_original_line_and_respects_hourglass_timing() {
    for wait in [42, 24] {
        let (mut app, hero) = game(Stage::InvertedHarbor, Tool::Dart);
        app.world_mut()
            .get_mut::<ShroudState>(hero)
            .unwrap()
            .enable_release();
        if wait == 24 {
            app.world_mut()
                .resource_mut::<SkyLevelRuntime>()
                .voyage
                .worn
                .push(Relic::Glass);
        }
        let id = foe(&mut app, 311., 318., 24);
        advance(&mut app, 25, Some(0));
        advance(&mut app, 12, Some(0));
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation
            .y += 140.;
        advance(&mut app, wait - 1, None);
        assert_eq!(app.world().get::<EnemyState>(id).unwrap().health, 14);
        app.update();
        assert_eq!(app.world().get::<EnemyState>(id).unwrap().health, 11);
    }
}

#[test]
fn kills_leave_one_consumable_ember_and_ranged_hits_leave_none() {
    let (mut app, hero) = game(Stage::DuskCoast, Tool::Dart);
    for source in [DamageSource::Projectile, DamageSource::Knife] {
        let target = foe(&mut app, 175., 304., 5);
        app.world_mut().write_message(DamageEvent {
            target,
            amount: 8.,
            source,
        });
        app.update();
        assert_eq!(
            app.world().resource::<Tide>().ember.is_some(),
            source == DamageSource::Knife
        );
    }
    app.world_mut()
        .resource_mut::<GameInput>()
        .jump_pressed_this_frame = true;
    app.update();
    assert!(app.world().resource::<Tide>().ember.is_none());
    assert_eq!(app.world().get::<Velocity>(hero).unwrap().y, 460.);
    assert!(app.world().get::<Velocity>(hero).unwrap().x > 250.);
}

#[test]
fn copper_rail_requires_three_steps_and_kicks_away_before_regrab() {
    let (mut app, hero) = game(Stage::RedCanyon, Tool::Dart);
    app.world_mut()
        .get_mut::<PlayerState>(hero)
        .unwrap()
        .is_grounded = false;
    app.world_mut()
        .spawn((TidePoint::Rail(6), GridCoords::new(3, 8)));
    app.world_mut().resource_mut::<GameInput>().move_left = true;
    advance(&mut app, 2, None);
    assert!(app.world().resource::<Tide>().wall.is_none());
    app.update();
    assert!(app.world().resource::<Tide>().wall.is_some());
    assert!(app.world().get::<Transform>(hero).unwrap().translation.y > 318.);
    let mut input = app.world_mut().resource_mut::<GameInput>();
    input.move_left = false;
    input.jump_pressed_this_frame = true;
    app.update();
    assert!(app.world().resource::<Tide>().wall.is_none());
    assert!(app.world().get::<Velocity>(hero).unwrap().x > 0.);
}

#[test]
fn pickups_are_unique_and_revisits_keep_the_original_route() {
    for stage in Stage::ALL {
        let (mut app, _) = game(stage, Tool::Dart);
        let home = CampaignProgress {
            stage: Stage::InvertedHarbor,
            checkpoint_id: 5,
            completed_arenas: [1, 2, 4].into(),
        };
        app.world_mut().resource_mut::<SkyLevelRuntime>().visiting = Some(home.clone());
        app.world_mut()
            .spawn((TidePoint::Relic, GridCoords::new(4, 9)));
        advance(&mut app, 3, None);
        let l = app.world().resource::<SkyLevelRuntime>();
        assert_eq!(l.progress(&SkyEncounterState::default()), home);
        assert_eq!(l.voyage.found.len(), 1);
        assert_eq!(l.voyage.worn, [Relic::ALL[stage.number() - 1]]);
    }
}

#[test]
fn practice_allows_coast_chase_without_faking_cleared_arenas() {
    let (mut app, hero) = game(Stage::DuskCoast, Tool::Dart);
    app.world_mut()
        .resource_mut::<SkyLevelRuntime>()
        .boss_practice = Some(crate::components::PracticeStart::Full);
    let target = foe(&mut app, 340., 318., 30);
    advance(&mut app, 24, Some(0));
    advance(&mut app, 22, Some(1));
    assert_eq!(app.world().get::<EnemyState>(target).unwrap().health, 21);
    assert!(app.world().get::<Transform>(hero).unwrap().translation.x > 290.);
    assert!(
        app.world()
            .resource::<SkyEncounterState>()
            .completed_arenas
            .is_empty()
    );
    assert_eq!(
        app.world().resource::<SkyLevelRuntime>().voyage.lamps,
        [None; 6]
    );
}

#[test]
fn practice_rematches_keep_gear_but_discard_pending_echoes_and_marks() {
    use crate::systems::sky_level::clear_combat_effects;
    use bevy::ecs::system::RunSystemOnce;
    let (mut app, hero) = game(Stage::InvertedHarbor, Tool::Dart);
    let mut kit = Voyage::practice(Stage::InvertedHarbor);
    kit.equip(Tool::Dart, false);
    kit.wear(Relic::Glass);
    let mut level = app.world_mut().resource_mut::<SkyLevelRuntime>();
    level.boss_practice = Some(crate::components::PracticeStart::Full);
    level.voyage = kit.clone();
    let id = foe(&mut app, 311., 318., 100);
    for retry in 0..2 {
        app.world_mut()
            .get_mut::<ShroudState>(hero)
            .unwrap()
            .enable_release();
        advance(&mut app, 25, Some(0));
        assert!(app.world().resource::<Tide>().shot.is_some());
        if retry == 0 {
            advance(&mut app, 12, Some(0));
            assert_eq!(app.world().resource::<Tide>().echo.unwrap().2, 24);
        }
        app.world_mut()
            .run_system_once(clear_combat_effects)
            .unwrap();
        assert!(app.world().resource::<Tide>().shot.is_none());
        assert!(app.world().resource::<Tide>().echo.is_none());
        assert_eq!(app.world().resource::<SkyLevelRuntime>().voyage, kit);
        advance(&mut app, 42, None);
    }
    assert_eq!(app.world().get::<EnemyState>(id).unwrap().health, 87);
}

#[test]
fn chase_beats_passive_contact_at_the_finish_but_can_be_intercepted() {
    for (enemy_x, striking, lands) in [
        (340., false, true),
        (303., false, true),
        (303., true, false),
        (235., false, false),
    ] {
        let (mut app, hero) = game(Stage::TidalStation, Tool::Dart);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f32(1. / 60.),
        ))
        .add_systems(
            Update,
            combat::player_enemy_collision
                .after(move_body)
                .before(combat::apply_damage_events),
        );
        app.world_mut()
            .entity_mut(hero)
            .insert(CollisionBox::new(crate::GameConfig::PLAYER_SIZE));
        // Let the ordinary contact cooldown expire before entering the fight.
        advance(&mut app, 65, None);
        let target = foe(&mut app, 340., 318., 30);
        app.world_mut()
            .entity_mut(target)
            .insert(CollisionBox::new(Vec2::new(48., 32.)));
        advance(&mut app, 24, Some(0));
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .x = enemy_x;
        if striking {
            app.world_mut()
                .get_mut::<EnemyState>(target)
                .unwrap()
                .dash_active_timer = 0.5;
        }
        advance(&mut app, 20, Some(1));
        let hp = app.world().get::<Health>(hero).unwrap();
        assert_eq!(hp.current == hp.max, lands, "x={enemy_x} strike={striking}");
        let enemy = app.world().get::<EnemyState>(target).unwrap();
        assert_eq!(enemy.health, if lands { 21 } else { 27 });
        assert_eq!(enemy.phase() == EnemyPhase::Stagger, lands);
    }
}

fn with_melee(app: &mut App) {
    use crate::systems::sprite_animation::tick_attack_animation_states;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f32(1. / 60.),
    ))
    .add_systems(
        Update,
        (
            tick_attack_animation_states.before(step),
            combat::player_knife_attack.after(step).before(move_body),
        ),
    );
    app.update();
}

#[test]
fn buffered_throw_keeps_first_direction_and_slot_for_six_simulation_ticks() {
    for lock in [7, 8] {
        let (mut app, hero) = game(Stage::TidalStation, Tool::Wheel);
        with_melee(&mut app);
        app.world_mut().resource_mut::<Tide>().lock = lock;
        app.world_mut().resource_mut::<GameInput>().tide = Some((-1, true));
        app.update();
        if lock == 7 {
            advance(&mut app, 1, Some(1));
            *app.world_mut().get_mut::<FacingDirection>(hero).unwrap() = FacingDirection::Right;
            advance(&mut app, 4, None);
            assert!(app.world().resource::<Tide>().shot.is_none());
            app.update();
            let shot = app.world().resource::<Tide>().shot.as_ref().unwrap();
            assert_eq!((shot.tool, shot.dir, shot.age), (Tool::Dart, -1., 1));
        } else {
            advance(&mut app, 10, None);
            assert!(app.world().resource::<Tide>().shot.is_none());
        }
    }
}

#[test]
fn confirmed_light_buffers_into_throw_but_a_miss_cannot_skip_recovery() {
    use crate::systems::combat::action::Action;
    for connected in [false, true] {
        let (mut app, hero) = game(Stage::DuskCoast, Tool::Dart);
        with_melee(&mut app);
        let style = AttackAnimationStyle::GroundLightRow(1);
        let mut anim = app
            .world_mut()
            .get_mut::<AttackAnimationState>(hero)
            .unwrap();
        anim.trigger_with_style(0.22, style);
        let serial = anim.trigger_serial;
        anim.remaining = 0.22 - 3. / 60.;
        app.world_mut().entity_mut(hero).insert(Action {
            style,
            serial,
            facing: 1.,
            windup: 0.055,
            connected,
            combo_remaining: 0.8,
        });
        advance(&mut app, 4, Some(0));
        assert!(app.world().resource::<Tide>().shot.is_none());
        app.update();
        assert_eq!(app.world().resource::<Tide>().shot.is_some(), connected);
        if !connected {
            advance(&mut app, 8, None);
            assert!(app.world().resource::<Tide>().shot.is_none());
        }
    }
}

#[test]
fn melee_and_throw_share_one_followup_slot() {
    use crate::systems::input::controls::{Intent, Press};
    for throw_first in [false, true] {
        let (mut app, hero) = game(Stage::DuskCoast, Tool::Dart);
        with_melee(&mut app);
        app.world_mut()
            .get_mut::<AttackAnimationState>(hero)
            .unwrap()
            .trigger(6. / 60.);
        for throw in [throw_first, !throw_first] {
            let mut input = app.world_mut().resource_mut::<GameInput>();
            if throw {
                input.tide = Some((1, false));
            } else {
                input.combat.pressed = Some(Press {
                    intent: Intent::Light,
                    horizontal: 0,
                    down: false,
                    shift: false,
                    classic: false,
                });
            }
            app.update();
        }
        advance(&mut app, 8, None);
        assert_eq!(app.world().resource::<Tide>().shot.is_some(), throw_first);
        if !throw_first {
            assert_eq!(
                app.world().get::<AttackAnimationState>(hero).unwrap().style,
                AttackAnimationStyle::GroundLightRow(1)
            );
        }
    }
}

#[test]
fn interruption_drops_pending_throws_and_pause_clears_only_unspent_followups() {
    use crate::systems::input::clear_input;
    use bevy::ecs::system::RunSystemOnce;
    for pause in [false, true] {
        let (mut app, _) = game(Stage::DuskCoast, Tool::Dart);
        app.world_mut().resource_mut::<Tide>().lock = 5;
        advance(&mut app, 1, Some(1));
        if pause {
            app.world_mut().run_system_once(clear_input).unwrap();
        } else {
            app.world_mut().resource_mut::<Tide>().struck = true;
        }
        advance(&mut app, 10, None);
        assert!(app.world().resource::<Tide>().shot.is_none());
    }
    let (mut app, _) = game(Stage::TidalStation, Tool::Dart);
    foe(&mut app, 340., 318., 30);
    advance(&mut app, 13, Some(0));
    advance(&mut app, 1, Some(1));
    app.world_mut().run_system_once(clear_input).unwrap();
    advance(&mut app, 20, None);
    assert_eq!(
        app.world().resource::<Tide>().shot.as_ref().unwrap().phase,
        flight::Phase::Eye
    );
}

fn parry_game(grounded: bool, side: i8) -> (App, Entity) {
    use crate::systems::input::controls::{Intent, Press};
    let (mut app, hero) = game(Stage::DuskCoast, Tool::Dart);
    with_melee(&mut app);
    app.world_mut().entity_mut(hero).insert((
        CollisionBox::new(crate::GameConfig::PLAYER_SIZE),
        PlayerState::new(grounded, false),
    ));
    app.add_systems(
        Update,
        (
            combat::update_projectiles,
            combat::update_enemy_projectiles,
            combat::resolve_pending_knife_attacks,
            combat::deflect_bolt,
            combat::projectile_enemy_collision,
            combat::cleanup_expired_knife_slashes,
            combat::enemy_projectile_player_collision,
        )
            .chain()
            .after(move_body)
            .before(combat::apply_damage_events),
    );
    app.world_mut().resource_mut::<GameInput>().combat.pressed = Some(Press {
        intent: Intent::Light,
        horizontal: side,
        down: false,
        shift: false,
        classic: false,
    });
    (app, hero)
}

fn bolt(app: &mut App, delta: Vec2, v: Vec2) -> Entity {
    app.world_mut()
        .spawn((
            Transform::from_xyz(144. + delta.x, 318. + delta.y, 2.),
            Velocity::new(v.x, v.y),
            combat::EnemyProjectile::new(10., 3.),
            CollisionBox::new(Vec2::splat(16.)),
        ))
        .id()
}

#[test]
fn dodging_a_bolt_resets_throw_recovery() {
    use crate::systems::input::controls::Intent;
    let (mut app, hero) = parry_game(true, 1);
    let world = app.world_mut();
    world
        .entity_mut(hero)
        .insert(DamageInvulnerability::default());
    world.resource_mut::<Tide>().lock = 25;
    world
        .resource_mut::<GameInput>()
        .combat
        .pressed
        .as_mut()
        .unwrap()
        .intent = Intent::Step;
    bolt(&mut app, Vec2::ZERO, Vec2::NEG_X);
    app.update();
    assert_eq!(app.world().get::<Health>(hero).unwrap().current, 100.);
    assert_eq!(app.world().resource::<Tide>().lock, 0);
}

#[test]
fn light_openers_send_the_bolt_back_along_its_line_and_confirm_the_hit() {
    for (grounded, side) in [(true, 1), (false, -1)] {
        let (mut app, hero) = parry_game(grounded, side);
        let dir = side as f32;
        let id = bolt(
            &mut app,
            Vec2::new(dir * 84., 32.),
            Vec2::new(-dir * 240., -80.),
        );
        let victim = foe(&mut app, 144. + dir * 216., 394., 18);
        advance(&mut app, 10, None);
        assert!(app.world().get::<combat::EnemyProjectile>(id).is_none());
        assert!(app.world().get::<Projectile>(id).is_some());
        assert!(
            app.world()
                .get::<combat::action::Action>(hero)
                .unwrap()
                .connected
        );
        advance(&mut app, 24, None);
        assert!(app.world().get_entity(id).is_err());
        assert_eq!(app.world().get::<EnemyState>(victim).unwrap().health, 12);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 100.);
    }
}

#[test]
fn one_blade_catches_only_the_nearest_bolt_and_never_grants_immunity() {
    let (mut app, hero) = parry_game(true, 1);
    let v = Vec2::new(-240., 0.);
    let far = bolt(&mut app, Vec2::new(100., 10.), v);
    let near = bolt(&mut app, Vec2::new(62., 10.), v);
    let leaving = bolt(&mut app, Vec2::new(32., 10.), -v);
    advance(&mut app, 9, None);
    assert!(app.world().get::<Projectile>(near).is_some());
    for id in [far, leaving] {
        assert!(app.world().get::<combat::EnemyProjectile>(id).is_some());
    }
    advance(&mut app, 16, None);
    assert_eq!(app.world().get::<Health>(hero).unwrap().current, 90.);
    for x in [-80., 165.] {
        // From behind, or after the blade has already expired.
        let (mut app, hero) = parry_game(true, 1);
        bolt(&mut app, Vec2::new(x, 10.), v * x.signum());
        advance(&mut app, 40, None);
        assert_eq!(app.world().get::<Health>(hero).unwrap().current, 90.);
    }
}

#[test]
fn early_followup_waits_for_contact_and_never_fires_on_a_miss_or_guard() {
    use crate::systems::{
        boss,
        combat::action::Action,
        input::controls::{Intent, Press},
    };
    use AttackAnimationStyle::*;
    for (ground, intent, style, cancel) in [
        (true, Intent::Light, GroundLightRow(2), 7),
        (true, Intent::Heavy, HeavyRefRow(2), 7),
        (true, Intent::Step, MobilityRefRow(1), 7),
        (false, Intent::Heavy, AirComboRow(5), 8),
        (false, Intent::Step, MobilityRefRow(1), 8),
    ] {
        for outcome in ["hit", "miss", "guard", "deflect"] {
            let (mut app, hero) = parry_game(ground, 1);
            app.add_systems(
                Update,
                combat::knife_enemy_collision
                    .after(combat::deflect_bolt)
                    .before(combat::cleanup_expired_knife_slashes),
            );
            if outcome == "deflect" {
                bolt(&mut app, Vec2::new(84., 16.), Vec2::new(-240., 0.));
            } else if outcome != "miss" {
                let target = foe(&mut app, 208., 336., 50);
                let mut enemy = app.world_mut().entity_mut(target);
                enemy.insert(Velocity::default());
                if outcome == "guard" {
                    enemy.insert(boss::Duel::new(
                        Stage::DuskCoast,
                        boss::Arena {
                            left: 0.,
                            right: 800.,
                            floor: 288.,
                        },
                        Vec2::new(208., 336.),
                        Vec2::new(144., 318.),
                    ));
                }
            }
            // Earliest possible input for the six-tick window, before contact.
            advance(&mut app, cancel - 6, None);
            app.world_mut().resource_mut::<GameInput>().combat.pressed = Some(Press {
                intent,
                horizontal: -1,
                down: false,
                shift: false,
                classic: false,
            });
            advance(&mut app, 1, None);
            advance(&mut app, 5, Some(1));
            assert_eq!(app.world().get::<Action>(hero).unwrap().serial, 1);
            app.update();
            let action = app.world().get::<Action>(hero).unwrap();
            if matches!(outcome, "hit" | "deflect") {
                assert_eq!(
                    (action.serial, action.style, action.facing),
                    (2, style, -1.)
                );
            } else {
                advance(&mut app, 25, None);
                assert_eq!(app.world().get::<Action>(hero).unwrap().serial, 1);
            }
            assert!(app.world().resource::<GameInput>().combat.queued.is_none());
            assert!(app.world().resource::<Tide>().shot.is_none());
        }
    }
}

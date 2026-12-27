//! Gold scrolls teach a movement or attack before the input can spend it.
//! The collection guard runs once per fixed step, upstream of release and
//! throwing, so all layouts and buffered actions follow the same rules.
use super::*;
use crate::systems::{
    input::{
        GameInput,
        bindings::Binding,
        controls::{BufferedAction, CombatSettings, Intent, Layout, Press},
    },
    ui::theme::{Emblem, GOLD, INK, PAPER},
};

#[derive(Component)]
pub struct Scroll(Skill);

pub(super) fn center(skill: Skill) -> Vec2 {
    let (_, x, y) = skill.site();
    point(GridCoords::new(x, y)) + Vec2::Y * 25.
}

pub fn place(commands: &mut Commands, level: &SkyLevelRuntime, server: &AssetServer, art: &Art) {
    if level.voyage.learned.is_none() {
        return;
    }
    for skill in Skill::ALL {
        if skill.site().0 != level.stage || level.voyage.knows(skill) {
            continue;
        }
        let pos = center(skill);
        commands
            .spawn((
                Scroll(skill),
                SkyLevelOwned,
                Transform::from_translation(pos.extend(0.55)),
                Visibility::default(),
                Sprite {
                    image: art.emblems.clone(),
                    color: GOLD,
                    custom_size: Some(Vec2::splat(35.)),
                    rect: Some(Emblem::Technique(skill).rect()),
                    ..default()
                },
            ))
            .with_children(|parent| {
                parent.spawn((
                    Sprite::from_color(INK.with_alpha(0.9), Vec2::splat(46.)),
                    Transform::from_xyz(0., 0., -0.1)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                ));
                parent.spawn((
                    Sprite::from_color(INK.with_alpha(0.92), Vec2::new(155., 30.)),
                    Transform::from_xyz(0., 59., 0.),
                ));
                parent.spawn((
                    Text2d::new(skill.name()),
                    TextFont {
                        font: server.load("fonts/Lato-Semibold.ttf").into(),
                        font_size: FontSize::Px(17.),
                        ..default()
                    },
                    TextColor(PAPER),
                    Transform::from_xyz(0., 59., 0.1),
                ));
            });
    }
}

pub fn animate(
    mut commands: Commands,
    level: Res<SkyLevelRuntime>,
    mut scrolls: Query<(Entity, &Scroll, &mut Transform)>,
    mut lines: Gizmos,
) {
    let t = level.elapsed_ticks as f32 / 60.;
    for (entity, scroll, mut pose) in &mut scrolls {
        if level.voyage.knows(scroll.0) {
            commands.entity(entity).despawn();
            continue;
        }
        let p = center(scroll.0) + Vec2::Y * (t * 3.).sin() * 4.;
        pose.translation.y = p.y;
        let a = Vec2::from_angle(t * 1.7) * 35.;
        lines.circle_2d(p, 35., GOLD.with_alpha(0.78));
        for sign in [-1., 1.] {
            lines.circle_2d(p + sign * a, 3., PAPER);
        }
    }
}

pub(crate) fn basics(settings: &CombatSettings, pad: bool) -> String {
    if pad {
        return "Stick   Move     South   Jump     West   Light     RB   Dodge".into();
    }
    let key = |b| settings.keymap().label(b);
    let step = if settings.layout == Layout::Classic {
        String::new()
    } else {
        format!("     {}   Dodge", key(Binding::Step))
    };
    format!(
        "{}/{}   Move     {}   Jump     {}   Light{step}",
        key(Binding::Left),
        key(Binding::Right),
        key(Binding::Jump),
        key(Binding::Light)
    )
}

pub(super) fn prompt(skill: Skill, settings: &CombatSettings, pad: bool) -> String {
    let key = |b, button| {
        if pad {
            button
        } else {
            settings.keymap().label(b)
        }
    };
    let classic = !pad && settings.layout == Layout::Classic;
    let action = match skill {
        Skill::Dart => format!(
            "{} throw   /   press again to recall",
            key(Binding::Throw, "LT")
        ),
        Skill::Heavy => format!(
            "{} strike    /    after two light hits for a finisher",
            key(Binding::Heavy, "North")
        ),
        Skill::Chase => format!("Aim at the mark + {}", key(Binding::Throw, "LT")),
        Skill::Rebound => format!("{} on a melee kill's spark", key(Binding::Jump, "South")),
        Skill::Ranged => format!("{} to fire", key(Binding::Ranged, "East")),
        Skill::Projection => format!(
            "{} + {}",
            key(Binding::Down, "Down"),
            key(Binding::Ranged, "East")
        ),
        Skill::Climb => "Hold toward copper, jump to kick off".into(),
        Skill::Release => format!(
            "{} for 10 seconds   /   Costs 5 HP",
            if classic {
                "Ctrl + V"
            } else {
                key(Binding::Release, "LB")
            }
        ),
        Skill::Ultimate if classic => "Down + K".into(),
        Skill::Ultimate => format!("{} once during Overedge", key(Binding::Ultimate, "RT")),
        Skill::Echo => "First recall during Overedge repeats after 0.7s".into(),
    };
    format!("Learned   /   {}    ·    {action}", skill.name())
}

fn required(press: Press, crouched: bool) -> Option<Skill> {
    let down = press.down || (press.classic && crouched);
    match press.intent {
        Intent::Release => Some(Skill::Release),
        Intent::Ultimate => Some(Skill::Ultimate),
        Intent::Heavy if press.classic && down => Some(Skill::Ultimate),
        Intent::Heavy => Some(Skill::Heavy),
        Intent::Direct(row) if press.shift || row == 5 => Some(Skill::Heavy),
        Intent::Ranged if down && !press.shift => Some(Skill::Projection),
        Intent::Ranged => Some(Skill::Ranged),
        _ => None,
    }
}

fn filter(voyage: &Voyage, input: &mut GameInput, crouched: bool) {
    let locked = |press| required(press, crouched).filter(|&s| !voyage.knows(s));
    let mut denied = input.combat.pressed.and_then(locked);
    if denied.is_some() {
        input.combat.pressed = None;
    }
    if !voyage.knows(Skill::Ranged) || denied == Some(Skill::Projection) {
        input.action2 = false;
        input.action2_pressed_this_frame = false;
    }
    if !voyage.knows(Skill::Dart) && input.tide.take().is_some() {
        denied = Some(Skill::Dart);
    }
    let buffered = input.combat.queued.and_then(|slot| match slot {
        BufferedAction::Throw { .. } => (!voyage.knows(Skill::Dart)).then_some(Skill::Dart),
        BufferedAction::OnHit { press, .. } | BufferedAction::Attack(press) => locked(press),
    });
    if buffered.is_some() {
        input.combat.queued = None;
    }
    if let Some(skill) = denied.or(buffered) {
        input.combat.notify(match skill.site().0 {
            Stage::DuskCoast => "Scroll in Dusk Coast",
            Stage::TidalStation => "Scroll in Tidal Station",
            Stage::RedCanyon => "Scroll in Red Canyon",
            Stage::SkyCityOfWinds => "Scroll in Windheart",
            Stage::MoonCity => "Scroll in Moon City",
            Stage::InvertedHarbor => "Scroll in Inverted Harbor",
        });
    }
}

pub fn learn_and_filter(
    mut level: ResMut<SkyLevelRuntime>,
    mut tide: ResMut<Tide>,
    mut input: ResMut<GameInput>,
    players: Query<(&Transform, &PlayerState), With<Player>>,
    mut commands: Commands,
) {
    if level.voyage.learned.is_none() || !enabled(&level) {
        return;
    }
    let Ok((actor, state)) = players.single() else {
        return;
    };
    let hero = actor.translation.truncate();
    for skill in Skill::ALL {
        if skill.site().0 != level.stage || level.voyage.knows(skill) {
            continue;
        }
        let pos = center(skill);
        // Core techniques are mandatory. Jumping over one or taking a
        // parallel lane grants it at the same column, before filtering input.
        if hero.distance(pos) <= 52. || hero.x.max(level.checkpoint_position.x) >= pos.x {
            if let Some(book) = &mut level.voyage.learned {
                book.insert(skill);
            }
            tide.lesson = Some((skill, 220));
            tide.notice = None;
            input.combat.notice = None;
            cue(&mut commands, 9, hero, 0.);
        }
    }
    filter(&level.voyage, &mut input, state.is_crouching);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DamageEvent,
        systems::{
            shirou,
            sky_level::{StageSelection, begin_campaign},
        },
    };
    use bevy::ecs::system::RunSystemOnce;

    fn attack(intent: Intent) -> Press {
        Press {
            intent,
            down: false,
            shift: false,
            classic: false,
            horizontal: 0,
        }
    }

    fn player(stage: Stage) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<SkyLevelRuntime>()
            .insert_resource(StageSelection(stage))
            .init_resource::<GameInput>()
            .init_resource::<Tide>()
            .add_message::<DamageEvent>()
            .add_systems(
                Update,
                (learn_and_filter, shirou::handle_shroud_input).chain(),
            );
        let world = app.world_mut();
        world.run_system_once(begin_campaign).unwrap();
        let mut level = world.resource_mut::<SkyLevelRuntime>();
        level.voyage.arrive(stage);
        level.player_initialized = true;
        level.level_ready = true;
        let id = world
            .spawn((
                Player,
                PlayerState::default(),
                Health::default(),
                ShroudState::default(),
                Transform::from_xyz(144., 318., 1.),
            ))
            .id();
        (app, id)
    }

    #[test]
    fn new_save_is_empty_and_old_saves_keep_their_unrestricted_controls() {
        let (app, _) = player(Stage::DuskCoast);
        let v = &app.world().resource::<SkyLevelRuntime>().voyage;
        assert!(Skill::ALL.into_iter().all(|skill| !v.knows(skill)));
        let json = serde_json::to_string(v).unwrap();
        assert!(json.contains("\"learned\":[]"));
        assert_eq!(serde_json::from_str::<Voyage>(&json).unwrap(), *v);
        let legacy: Voyage = serde_json::from_str(r#"{"furthest":1,"id":42}"#).unwrap();
        assert!(!serde_json::to_string(&legacy).unwrap().contains("learned"));
        for skill in Skill::ALL {
            assert!(legacy.knows(skill) && Voyage::practice(Stage::DuskCoast).knows(skill));
        }
    }

    #[test]
    fn contact_crossing_and_checkpoint_restore_all_teach_skills() {
        let (mut app, id) = player(Stage::DuskCoast);
        app.world_mut().resource_mut::<GameInput>().tide = Some((1, false));
        app.update();
        assert!(app.world().resource::<GameInput>().tide.is_none());
        app.world_mut()
            .get_mut::<Transform>(id)
            .unwrap()
            .translation = center(Skill::Dart).extend(1.);
        app.world_mut().resource_mut::<GameInput>().tide = Some((1, false));
        app.update();
        assert_eq!(app.world().resource::<GameInput>().tide, Some((1, false)));
        assert_eq!(
            app.world()
                .resource::<SkyLevelRuntime>()
                .voyage
                .next_skill(Stage::DuskCoast),
            Some(Skill::Heavy)
        );
        app.world_mut()
            .get_mut::<Transform>(id)
            .unwrap()
            .translation = (center(Skill::Heavy) + Vec2::new(2., 128.)).extend(1.);
        app.world_mut().resource_mut::<GameInput>().combat.pressed = Some(attack(Intent::Heavy));
        app.update();
        assert!(app.world().resource::<GameInput>().combat.pressed.is_some());
        assert_eq!(
            app.world().resource::<Tide>().lesson.unwrap().0,
            Skill::Heavy
        );
        app.world_mut()
            .resource_mut::<SkyLevelRuntime>()
            .checkpoint_position
            .x = 182.5 * 32.;
        app.update();
        let v = &app.world().resource::<SkyLevelRuntime>().voyage;
        assert!(v.knows(Skill::Chase) && v.knows(Skill::Heavy));
        assert!(!v.knows(Skill::Rebound));
        let mut restored: Voyage =
            serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap();
        restored.arrive(Stage::DuskCoast);
        assert_eq!(*v, restored);
        restored.arrive(Stage::TidalStation);
        assert!(restored.knows(Skill::Rebound) && !restored.knows(Skill::Ranged));
    }

    #[test]
    fn release_cannot_cost_hp_before_learning_or_bypass_with_a_classic_or_buffered_move() {
        let (mut app, id) = player(Stage::SkyCityOfWinds);
        app.world_mut().resource_mut::<GameInput>().combat.pressed = Some(attack(Intent::Release));
        app.update();
        assert!(!app.world().get::<ShroudState>(id).unwrap().is_released);
        assert!(app.world().resource::<Messages<DamageEvent>>().is_empty());
        app.world_mut()
            .get_mut::<Transform>(id)
            .unwrap()
            .translation = center(Skill::Release).extend(1.);
        app.world_mut().resource_mut::<GameInput>().combat.pressed = Some(attack(Intent::Release));
        app.update();
        assert!(app.world().get::<ShroudState>(id).unwrap().is_released);
        assert_eq!(app.world().resource::<Messages<DamageEvent>>().len(), 1);
        let v = &app.world().resource::<SkyLevelRuntime>().voyage;
        let mut input = GameInput::default();
        input.combat.pressed = Some(Press {
            classic: true,
            ..attack(Intent::Heavy)
        });
        input.combat.queued = Some(BufferedAction::Attack(attack(Intent::Ultimate)));
        filter(v, &mut input, true);
        assert!(input.combat.pressed.is_none() && input.combat.queued.is_none());
        let fresh = Voyage {
            learned: Some(default()),
            ..default()
        };
        input.combat.pressed = Some(Press {
            classic: true,
            shift: true,
            ..attack(Intent::Direct(2))
        });
        input.combat.queued = Some(BufferedAction::Throw {
            direction: 1,
            reserve: false,
            ticks: 3,
        });
        filter(&fresh, &mut input, false);
        assert!(input.combat.pressed.is_none() && input.combat.queued.is_none());
    }

    #[test]
    fn every_scroll_is_on_a_real_surface_with_a_later_checkpoint() {
        for stage in Stage::ALL {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(stage.spec().map);
            let map: serde_json::Value =
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let layers = map["levels"][0]["layerInstances"].as_array().unwrap();
            let layer = |name: &str| layers.iter().find(|l| l["__identifier"] == name).unwrap();
            let grid = layer("Collision");
            let width = grid["__cWid"].as_i64().unwrap() as i32;
            let height = grid["__cHei"].as_i64().unwrap() as i32;
            let tile = |x, y| {
                grid["intGridCsv"][((height - 1 - y) * width + x) as usize]
                    .as_u64()
                    .unwrap()
            };
            for skill in Skill::ALL.into_iter().filter(|s| s.site().0 == stage) {
                let (_, x, y) = skill.site();
                assert!(
                    matches!(tile(x, y - 1), 1 | 2) && !matches!(tile(x, y), 1..=3),
                    "{skill:?}"
                );
                assert!(
                    layer("Gameplay")["entityInstances"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|e| e["__identifier"] == "Checkpoint"
                            && e["__grid"][0].as_i64().unwrap() > i64::from(x))
                );
            }
        }
    }
}

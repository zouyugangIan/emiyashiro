//! Derive every cue from the fixed clock. At rest only the points and HUD remain.
use super::{flight::Phase, *};
use crate::{
    AudioSettings,
    systems::{
        input::{bindings::Binding, controls::CombatSettings},
        ui::theme::*,
    },
};
use bevy::audio::Volume;

#[derive(Component)]
pub struct Marker(TidePoint);
#[derive(Component)]
pub struct Effect {
    start: u32,
    row: usize,
}
#[derive(Component)]
pub enum Token {
    Bolt,
    Ember,
}
#[derive(Component)]
pub struct Readout;
#[derive(Component)]
pub struct Equipped(bool);

pub fn landmarks(
    mut commands: Commands,
    art: Res<Art>,
    level: Res<SkyLevelRuntime>,
    anchors: Query<(&TidePoint, &GridCoords), Added<TidePoint>>,
    fresh: Query<(), Added<SkyLevelWorld>>,
    server: Res<AssetServer>,
) {
    if !fresh.is_empty() {
        for token in [Token::Bolt, Token::Ember] {
            commands.spawn((
                token,
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
                SkyLevelOwned,
            ));
        }
        let kit = Kit::new(Some(&server));
        commands
            .spawn((
                SkyLevelOwned,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(18),
                    top: px(104),
                    height: px(39),
                    column_gap: px(9),
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(px(11)),
                    ..default()
                },
                BackgroundColor(INK.with_alpha(0.84)),
            ))
            .with_children(|p| {
                for spare in [false, true] {
                    p.spawn((
                        Node {
                            display: if spare { Display::None } else { Display::Flex },
                            width: px(30),
                            height: px(30),
                            ..default()
                        },
                        ImageNode {
                            image: art.emblems.clone(),
                            rect: Some(Emblem::Chapter(level.stage).rect()),
                            color: level.stage.spec().accent,
                            ..default()
                        },
                        Equipped(spare),
                    ));
                }
                let hint = if level.ascent.is_some() {
                    "Cinder Rise   /   Climb above the lava"
                } else {
                    level.stage.spec().hint
                };
                p.spawn((Readout, label(&kit.body, hint, 15., GOLD)));
            });
    }
    for (&kind, &cell) in &anchors {
        if level.boss_practice.is_some() && !matches!(kind, TidePoint::Rail(_) | TidePoint::Socket)
        {
            continue;
        }
        let at = point(cell);
        match kind {
            TidePoint::Rail(n) => {
                for i in 0..n.abs() {
                    // The cap and foot share their inner edge with the repeat tile.
                    let index = if i == 0 {
                        6
                    } else if i == n.abs() - 1 {
                        4
                    } else {
                        5
                    };
                    let mut piece = art.cell(index, 64.);
                    piece.custom_size = Some(Vec2::new(64., 32.));
                    commands.spawn((
                        piece,
                        Transform::from_xyz(at.x, at.y + i as f32 * 32., -0.4),
                        SkyLevelOwned,
                    ));
                }
            }
            _ => {
                let visual = match kind {
                    TidePoint::Relic => {
                        let frame = rect(RELICS[level.stage.number() - 1]);
                        commands.spawn((
                            art.cell(10, 40.),
                            Transform::from_translation((at - Vec2::Y * 33.).extend(-0.35)),
                            SkyLevelOwned,
                        ));
                        Sprite {
                            image: art.relics.clone(),
                            rect: Some(frame),
                            custom_size: Some(frame.size() * 48. / frame.size().max_element()),
                            ..default()
                        }
                    }
                    TidePoint::Low => art.cell(1, 47.),
                    TidePoint::High => art.cell(2, 47.),
                    _ => art.cell(7, 37.),
                };
                let mut marker = commands.spawn((
                    Marker(kind),
                    Visibility::Hidden,
                    visual,
                    Transform::from_translation(at.extend(0.45)),
                    SkyLevelOwned,
                ));
                if matches!(kind, TidePoint::High | TidePoint::Low) {
                    let (boon, tint) = if kind == TidePoint::High {
                        (Blessing::High, GOLD)
                    } else {
                        (Blessing::Low, Color::srgb_u8(157, 238, 247))
                    };
                    marker.with_children(|root| {
                        root.spawn((
                            Sprite::from_color(INK.with_alpha(0.92), Vec2::new(314., 36.)),
                            Transform::from_xyz(196., 0., 0.01),
                            children![
                                (
                                    Sprite::from_color(tint, Vec2::new(3., 36.)),
                                    Transform::from_xyz(-156., 0., 0.01),
                                ),
                                (
                                    Text2d::new(blessing_hint(boon, level.stage)),
                                    TextFont {
                                        font: server.load("fonts/Lato-Semibold.ttf").into(),
                                        font_size: FontSize::Px(17.),
                                        ..default()
                                    },
                                    TextColor(tint),
                                    Transform::from_xyz(0., 0., 0.02),
                                ),
                            ],
                        ));
                    });
                }
            }
        }
    }
}

fn frame(art: &Art, row: usize, i: usize, size: f32) -> Sprite {
    let start = Vec2::new(i as f32, row as f32) * 128.;
    Sprite {
        image: art.fx.clone(),
        rect: Some(Rect::from_corners(start, start + Vec2::splat(128.))),
        custom_size: Some(Vec2::splat(size)),
        ..default()
    }
}

type Effects<'w, 's> =
    Query<'w, 's, (Entity, &'static Effect, &'static mut Sprite), Without<Token>>;
type Tokens<'w, 's> = Query<
    'w,
    's,
    (
        &'static Token,
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Player>, Without<Marker>),
>;
type Markers<'w, 's> =
    Query<'w, 's, (&'static Marker, &'static Transform, &'static mut Visibility), Without<Token>>;

pub fn visuals(
    mut commands: Commands,
    (art, tide, level, arenas): (
        Res<Art>,
        Res<Tide>,
        Res<SkyLevelRuntime>,
        Res<SkyEncounterState>,
    ),
    (mut effects, mut tokens, mut markers): (Effects, Tokens, Markers),
    mut lines: Gizmos,
    (server, sound): (Res<AssetServer>, Res<AudioSettings>),
    events: Query<(Entity, &Cue)>,
    hero: Query<&Transform, With<Player>>,
) {
    if !enabled(&level) {
        return;
    }
    let Ok(hero) = hero.single() else { return };
    let p = hero.translation.truncate();
    let accent = level.stage.spec().accent;
    let mut played = [false; 10];
    for (entity, event) in &events {
        commands.entity(entity).despawn();
        let i = event.index;
        let sample = if i == 10 { 4 } else { i };
        if sample < 10 && !played[sample] {
            let key = [
                "dart", "wheel", "bell", "anchor", "eye", "recall", "chase", "spring", "kick",
                "collect",
            ][sample];
            let volume = Volume::Linear(sound.master_volume * sound.sfx_volume);
            commands.spawn((
                AudioPlayer::new(server.load(format!("audio/sfx/return_tide/{key}.ogg"))),
                PlaybackSettings::DESPAWN.with_volume(volume),
            ));
            played[sample] = true;
        }
        if (5..=9).contains(&i) || i == 11 {
            let row = if i == 11 { 1 } else { i - 4 };
            commands.spawn((
                Effect {
                    start: tide.clock,
                    row,
                },
                frame(&art, row, 0, 96.),
                Transform::from_translation(event.at.extend(3.1))
                    .with_rotation(Quat::from_rotation_z(event.angle)),
                SkyLevelOwned,
            ));
        }
    }
    for (id, e, mut sprite) in &mut effects {
        let i = (tide.clock.wrapping_sub(e.start) / if e.row == 5 { 4 } else { 2 }) as usize;
        if i >= 8 {
            commands.entity(id).despawn();
        } else {
            sprite.rect = frame(&art, e.row, i, 96.).rect;
        }
    }
    for (m, t, mut vis) in &mut markers {
        let at = t.translation.truncate();
        let show = match m.0 {
            TidePoint::Relic => !level
                .voyage
                .found
                .contains(&Relic::ALL[level.stage.number() - 1]),
            TidePoint::Socket => true,
            _ => choice_open(&level, &arenas),
        };
        vis.set_if_neq(if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if show && (p.x - at.x).abs() < 820. && m.0 != TidePoint::Socket {
            let t = tide.clock as f32 * 0.025;
            for j in 0..6 {
                let c = at
                    + Vec2::from_angle(t + j as f32 * std::f32::consts::FRAC_PI_3)
                        * (32. + 4. * t.cos());
                lines.line_2d(c - Vec2::Y * 3., c + Vec2::Y * 3., GOLD);
                lines.line_2d(c - Vec2::X * 2., c + Vec2::X * 2., accent);
            }
        }
    }
    let mut line = |a: Vec2, b: Vec2, color: Color, solid: bool| {
        let normal = (b - a).normalize_or_zero().perp();
        for k in [-1., 1.] {
            lines.line_2d(a + normal * k, b + normal * k, INK.with_alpha(0.84));
        }
        if solid {
            lines.line_2d(a, b, color);
        } else {
            let n = (a.distance(b) / 13.).ceil().max(1.);
            for k in 0..n as usize {
                lines.line_2d(
                    a.lerp(b, k as f32 / n),
                    a.lerp(b, (k as f32 + 0.68) / n),
                    color,
                );
            }
        }
    };
    if let Some((a, b, n, _)) = tide.echo {
        line(a, b, if n > 6 { GOLD } else { Color::WHITE }, n <= 6);
    }
    if let Some((a, b, _)) = tide.trail {
        line(a, b, Color::srgb(0.84, 0.44, 1.), true);
    }
    for (token, mut sprite, mut t, mut visible) in &mut tokens {
        *visible = Visibility::Hidden;
        t.rotation = Quat::IDENTITY;
        match token {
            Token::Ember => {
                if let Some((at, left)) = tide.ember {
                    *visible = Visibility::Visible;
                    t.translation = at.extend(2.5);
                    *sprite = art.cell(8, 47. * (left as f32 / 10.).min(1.));
                }
            }
            Token::Bolt => {
                if let Some(b) = &tide.shot {
                    *visible = Visibility::Visible;
                    let at = if b.phase == Phase::Draw {
                        p + Vec2::new(24. * b.dir, 18.)
                    } else {
                        b.at
                    };
                    t.translation = at.extend(2.6);
                    if b.phase == Phase::Eye {
                        let duration: u16 = if level.voyage.worn.contains(&Relic::Lens) {
                            132
                        } else {
                            96
                        };
                        let size =
                            30. + 28. * (duration.saturating_sub(b.age) as f32 / 18.).min(1.);
                        *sprite = frame(&art, 0, (b.age as usize / 4) % 8, size);
                        line(
                            p,
                            at,
                            if tide.can_chase(p, at, &level, &arenas) {
                                GOLD
                            } else {
                                MIST
                            },
                            false,
                        );
                    } else {
                        if b.phase == Phase::Recall {
                            line(b.origin, b.end, Color::WHITE, true);
                        }
                        if b.phase == Phase::Chase {
                            line(p, at, accent, true);
                        }
                        *sprite = art.cell(
                            b.tool as usize,
                            if b.tool == Tool::Dart { 59. } else { 44. },
                        );
                        sprite.flip_x = b.dir < 0.;
                        if b.tool == Tool::Wheel {
                            t.rotation = Quat::from_rotation_z(b.age as f32 * 0.37);
                        }
                        if b.tool == Tool::Dart && b.phase == Phase::Recall {
                            sprite.flip_x = false;
                            t.rotation = Quat::from_rotation_z((b.end - b.origin).to_angle());
                        }
                    }
                }
            }
        }
    }
}

pub fn hud(
    (level, arenas): (Res<SkyLevelRuntime>, Res<SkyEncounterState>),
    (tide, art): (Res<Tide>, Res<Art>),
    hero: Query<(&Transform, &LedgeTraversal), With<Player>>,
    (settings, input): (Res<CombatSettings>, crate::systems::input::MenuInput),
    markers: Query<(&Marker, &Transform)>,
    mut icons: Query<(&Equipped, &mut ImageNode, &mut Node)>,
    mut texts: Query<&mut Text, With<Readout>>,
) {
    if !enabled(&level) {
        return;
    }
    let Ok((player, ledge)) = hero.single() else {
        return;
    };
    let key = if input.pad_prompts() {
        "LT"
    } else {
        settings.keymap().label(Binding::Throw)
    };
    let pause = if input.pad_prompts() { "Start" } else { "Esc" };
    let p = player.translation.truncate();
    let v = &level.voyage;
    let upcoming = v
        .next_skill(level.stage)
        .map(|s| (s, (lessons::center(s).x - p.x) / SKY_LEVEL_GRID as f32));
    let mut technique = None;
    let message = if ledge.is_hanging() {
        "In or Jump  Climb    /    Away + Jump  Kick off    /    Down  Drop".into()
    } else if let Some(b) = &tide.shot {
        match b.phase {
            Phase::Eye if tide.can_chase(p, b.at, &level, &arenas) => {
                format!("{key}  Recall     /     Toward + {key}  Chase")
            }
            Phase::Eye => format!("{key}  Recall"),
            Phase::Draw | Phase::Out => format!("{}   /   In flight", b.tool.name()),
            Phase::Recall => "Recall".to_owned(),
            Phase::Chase => "Chase".to_owned(),
        }
    } else if choice_open(&level, &arenas)
        && markers.iter().any(|(marker, at)| {
            marker.0 == TidePoint::Low && (at.translation.x - p.x).abs() <= 850.
        })
    {
        "Choose one tide for this stage   /   Jump up or run below".into()
    } else if let Some((skill, _)) = tide.lesson {
        technique = Some(skill);
        lessons::prompt(skill, &settings, input.pad_prompts())
    } else if let Some((msg, _)) = tide.notice {
        msg.into()
    } else if tide.ember.is_some() {
        "Jump near the ember   /   Rebound".into()
    } else if tide.wall.is_some() {
        format!("Climb    /    Jump off    /    {key}  Throw")
    } else if level.mirror_run {
        format!(
            "Mirror run   {:.2} s    /    {}",
            tide.finish.unwrap_or(level.elapsed_ticks) as f32 / 60.,
            if tide.finish.is_some() {
                if input.pad_prompts() {
                    "Start then North   Return"
                } else {
                    "Esc + R   Return"
                }
            } else {
                "Reach lantern 2"
            }
        )
    } else if level.visiting.is_some() {
        if input.pad_prompts() {
            "Revisit    /    Start then North to return".into()
        } else {
            "Revisit    /    Esc then R to return".into()
        }
    } else if let Some(run) = &level.ascent {
        run.kit()
    } else if tide.lock > 0 {
        format!("Recovering   {:.1} s", tide.lock as f32 / 60.)
    } else if arenas.active_arena.is_none()
        && let Some((skill, distance)) = upcoming.filter(|(_, d)| *d <= 22.)
    {
        technique = Some(skill);
        let tiles = distance.ceil().max(1.) as u32;
        let unit = if tiles == 1 { "tile" } else { "tiles" };
        format!("{}   /   {tiles} {unit} ahead", skill.name())
    } else {
        let spare = v
            .spare
            .map_or(String::new(), |w| format!("    Down + {key}  {}", w.name()));
        let menu = if level.boss_practice.is_some() {
            format!("{pause}  Practice gear")
        } else {
            format!("{} of 6    {pause}  Journal", v.found.len())
        };
        format!("{key}  {}{spare}    /    {menu}", v.main.name())
    };
    for (slot, mut image, mut node) in &mut icons {
        let tool = if slot.0 { v.spare } else { Some(v.main) };
        if let Some(skill) = technique.filter(|_| !slot.0) {
            node.display = Display::Flex;
            image.image = art.emblems.clone();
            image.rect = Some(Emblem::Technique(skill).rect());
            image.color = GOLD;
        } else if technique.is_none()
            && v.knows(Skill::Dart)
            && let Some(tool) = tool
        {
            node.display = Display::Flex;
            image.image = art.weapons.clone();
            image.rect = Some(rect(WEAPONS[tool as usize]));
            image.color = Color::WHITE.with_alpha(if tide.lock > 0 { 0.4 } else { 1. });
        } else {
            node.display = Display::None;
        }
    }
    for mut text in &mut texts {
        if text.as_str() != message {
            **text = message.clone()
        }
    }
}

type Shots<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static Velocity,
    ),
    Added<crate::systems::combat::EnemyProjectile>,
>;
pub fn missile_art(mut shots: Shots, art: Res<Art>) {
    for (mut sprite, mut pose, v) in &mut shots {
        sprite.image = art.volley.clone();
        sprite.custom_size = Some(Vec2::splat(28.));
        sprite.color = Color::WHITE;
        pose.rotation = Quat::from_rotation_z(v.y.atan2(v.x));
    }
}

use crate::systems::input::{
    GameInput,
    bindings::Binding,
    controls::{CombatSettings, Layout},
};
use crate::{
    components::*,
    resources::*,
    systems::boss::{BossPart, Duel},
};
use bevy::prelude::*;

#[derive(Component)]
pub struct HudReadout;

/// Gameplay HUD root marker.
#[derive(Component)]
pub struct GameHUD;

/// HUD score text marker.
#[derive(Component)]
pub struct ScoreDisplay;

/// HUD distance text marker.
#[derive(Component)]
pub struct DistanceDisplay;

/// HUD health text marker.
#[derive(Component)]
pub struct HealthDisplay;

#[derive(Component)]
pub struct ControlsHint;

#[derive(Component)]
pub struct BossBar(BossPart);

#[derive(Component)]
pub struct BossFill(BossPart);

#[derive(Component)]
pub struct BossName(BossPart);

type ScoreTextQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<ScoreDisplay>,
        Without<DistanceDisplay>,
        Without<HealthDisplay>,
    ),
>;

type DistanceTextQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<DistanceDisplay>,
        Without<ScoreDisplay>,
        Without<HealthDisplay>,
    ),
>;

type HealthTextQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<HealthDisplay>,
        Without<ScoreDisplay>,
        Without<DistanceDisplay>,
    ),
>;

pub fn setup_game_hud(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    existing_hud: Query<Entity, With<GameHUD>>,
) {
    if !existing_hud.is_empty() {
        return;
    }

    let font = |size| TextFont {
        font: game_assets
            .as_ref()
            .map(|a| a.font.clone().into())
            .unwrap_or_default(),
        font_size: FontSize::Px(size),
        ..default()
    };
    let panel = BackgroundColor(Color::srgba(0.025, 0.06, 0.11, 0.84));
    commands
        .spawn((
            GameHUD,
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                position_type: PositionType::Absolute,
                padding: UiRect::all(Val::Px(18.)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(autosave_notice(game_assets.as_deref(), false));
            root.spawn((
                HudReadout,
                Node {
                    flex_direction: FlexDirection::Column,
                    min_width: Val::Px(500.),
                    ..default()
                },
            ))
            .with_children(|readout| {
                readout.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(18.),
                        padding: UiRect::axes(Val::Px(18.), Val::Px(10.)),
                        border: UiRect::left(Val::Px(3.)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb_u8(240, 202, 139)),
                    panel,
                    children![
                        (
                            HealthDisplay,
                            Text::new(""),
                            font(20.),
                            TextColor(Color::srgb_u8(155, 240, 225))
                        ),
                        (
                            DistanceDisplay,
                            Text::new(""),
                            font(16.),
                            TextColor(Color::srgb_u8(246, 211, 157))
                        ),
                        (
                            ScoreDisplay,
                            Text::new(""),
                            font(16.),
                            TextColor(Color::srgb_u8(205, 222, 232))
                        ),
                    ],
                ));
            });
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Px(18.),
                right: Val::Px(18.),
                width: Val::Px(270.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.),
                ..default()
            })
            .with_children(|bars| {
                for part in [BossPart::Core, BossPart::Ward] {
                    bars.spawn((
                        BossBar(part),
                        panel,
                        Node {
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::axes(Val::Px(14.), Val::Px(8.)),
                            row_gap: Val::Px(5.),
                            ..default()
                        },
                        children![
                            (
                                BossName(part),
                                Text::new(""),
                                font(16.),
                                TextColor(Color::WHITE)
                            ),
                            (
                                Node {
                                    height: Val::Px(6.),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb_u8(64, 66, 83)),
                                children![(
                                    BossFill(part),
                                    Node {
                                        height: Val::Percent(100.),
                                        ..default()
                                    },
                                    BackgroundColor(if part == BossPart::Core {
                                        Color::srgb_u8(251, 129, 118)
                                    } else {
                                        Color::srgb_u8(255, 215, 133)
                                    })
                                )]
                            ),
                        ],
                    ));
                }
            });
            root.spawn((
                ControlsHint,
                Text::new(Layout::Standard.hint()),
                font(15.),
                TextColor(Color::srgb_u8(209, 232, 239)),
                panel,
                Node {
                    padding: UiRect::axes(Val::Px(14.), Val::Px(7.)),
                    ..default()
                },
            ));
        });
}

pub fn update_boss_hud(
    level: Option<Res<SkyLevelRuntime>>,
    enemies: Query<(&BossPart, &EnemyState)>,
    mut bars: Query<(&BossBar, &mut Node), Without<BossFill>>,
    mut fills: Query<(&BossFill, &mut Node)>,
    mut names: Query<(&BossName, &mut Text)>,
) {
    let Some(level) = level else { return };
    let spec = level.stage.spec();
    for (bar, mut node) in &mut bars {
        let Some((_, state)) = enemies
            .iter()
            .find(|(part, enemy)| **part == bar.0 && enemy.is_alive)
        else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        for (fill, mut meter) in &mut fills {
            if fill.0 == bar.0 {
                let width = Val::Percent(100. * state.health as f32 / state.max_health as f32);
                if meter.width != width {
                    meter.width = width;
                }
            }
        }
        for (name, mut text) in &mut names {
            if name.0 == bar.0 {
                let title = match bar.0 {
                    BossPart::Core => spec.boss,
                    BossPart::Ward => spec.support.unwrap_or_default(),
                };
                if text.as_str() != title {
                    **text = title.into();
                }
            }
        }
    }
}

type HintQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Visibility, &'static mut Text),
    (
        With<ControlsHint>,
        Without<ScoreDisplay>,
        Without<DistanceDisplay>,
        Without<HealthDisplay>,
    ),
>;

/// 更新游戏 HUD
pub fn update_game_hud(
    (mut hints, mut score_text_query, mut distance_text_query, mut health_text_query): (
        HintQuery,
        ScoreTextQuery,
        DistanceTextQuery,
        HealthTextQuery,
    ),
    player_health_query: Query<(&Health, Option<&ShroudState>), With<Player>>,
    (controls, input): (Option<Res<CombatSettings>>, Option<Res<GameInput>>),
    (game_stats, attempt): (
        Res<GameStats>,
        Option<Res<crate::systems::boss::practice::Attempt>>,
    ),
    (sky, encounters): (Option<Res<SkyLevelRuntime>>, Option<Res<SkyEncounterState>>),
    (duels, device): (
        Query<(&Duel, &EnemyState)>,
        crate::systems::input::MenuInput,
    ),
    (online, net): (
        Option<Res<crate::systems::network::OnlineRun>>,
        Option<Res<crate::systems::network::NetworkResource>>,
    ),
) {
    use crate::systems::text_constants::GameHUDText;
    let defaults = CombatSettings::default();
    let controls = controls.as_deref().unwrap_or(&defaults);
    let layout = controls.layout;
    let fight = duels.iter().find(|(_, enemy)| enemy.is_alive);
    let cleared = encounters
        .as_ref()
        .is_some_and(|e| e.completed_arenas.contains(&BOSS_ARENA));
    for (mut visibility, mut text) in &mut hints {
        let custom;
        let basic;
        let pad = device.pad_prompts();
        let tutorial = if pad {
            "South Jump   West Light   North Heavy   East Ranged   RB Step   LB Release   RT Ultimate"
        } else if layout == Layout::Custom && sky.as_ref().is_none_or(|l| l.elapsed_ticks <= 210) {
            custom = controls.custom.hint();
            custom.as_str()
        } else {
            layout.hint()
        };
        let hint = if sky
            .as_deref()
            .is_some_and(|l| l.loading == LoadPhase::Failed)
        {
            "Could not load this area.    R   Retry        M   Main menu"
        } else if let Some(level) = sky.as_deref()
            && let Some(run) = &level.ascent
        {
            run.hint(level.checkpoint_id)
        } else if sky.as_ref().is_some_and(|l| {
            l.stage == Stage::DuskCoast && !l.voyage.knows(Skill::Heavy) && l.elapsed_ticks < 320
        }) {
            basic = crate::systems::tide::lessons::basics(controls, pad);
            basic.as_str()
        } else if let Some((duel, _)) = fight {
            duel.hint()
        } else if cleared && sky.as_ref().is_some_and(|l| l.boss_practice.is_some()) {
            ""
        } else if let Some(start) = sky.as_ref().and_then(|l| l.boss_practice) {
            match start {
                PracticeStart::Full if pad => {
                    "Full fight   /   Move right to begin   ·   Start then West for Phase II"
                }
                PracticeStart::PhaseTwo if pad => {
                    "Phase II   /   Half HP   ·   Move right to begin   ·   Start then West for full fight"
                }
                PracticeStart::Full => {
                    "Full fight   /   Move right to begin   ·   Esc then P for Phase II"
                }
                PracticeStart::PhaseTwo => {
                    "Phase II   /   Half HP   ·   Move right to begin   ·   Esc then P for full fight"
                }
            }
        } else if cleared {
            "Gate open   /   Reach the last lantern"
        } else if sky.as_ref().is_some_and(|level| {
            level
                .lantern_lit_at
                .is_some_and(|t| level.elapsed_ticks.wrapping_sub(t) < 80)
                && level.checkpoint_id > 0
        }) {
            "Lantern lit   /   Respawn point updated"
        } else if let Some(level) = sky.as_ref() {
            match level.elapsed_ticks {
                0..=210 if level.stage == Stage::DuskCoast => tutorial,
                0..=600 => level.stage.spec().hint,
                _ => "",
            }
        } else if game_stats.play_time < 8. {
            tutorial
        } else {
            ""
        };
        visibility.set_if_neq(if hint.is_empty() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        if text.as_str() != hint {
            **text = hint.into();
        }
    }

    // 更新分数显示
    if let Ok(mut score_text) = score_text_query.single_mut() {
        let score = (game_stats.distance_traveled * 10.0) as u32 + game_stats.jump_count * 50;
        let caption = if let Some(run) = sky.as_ref().and_then(|l| l.ascent.as_ref()) {
            format!(
                "{:.1}s    /    {} retries",
                run.ticks as f32 / 60.,
                run.retries
            )
        } else if sky.as_ref().is_some_and(|l| l.boss_practice.is_some()) {
            attempt
                .as_deref()
                .map_or_else(|| "Practice".into(), |run| run.caption())
        } else if online.is_some()
            && let Some(net) = net
        {
            use crate::systems::network::NetworkStatus;
            match net.status {
                NetworkStatus::Connected => "Online",
                NetworkStatus::Connecting => "Connecting...",
                NetworkStatus::Disconnected => "Disconnected",
            }
            .into()
        } else {
            format!("{}{}", GameHUDText::SCORE_LABEL, score)
        };
        score_text.set_if_neq(Text::new(caption));
    }

    if let Ok(mut label) = distance_text_query.single_mut() {
        let caption = if let Some(level) = sky.as_deref().filter(|l| l.ready())
            && let Some(run) = &level.ascent
        {
            run.status(level.checkpoint_id)
        } else if let Some(level) = sky.as_deref().filter(|l| l.active) {
            let stage = level.stage;
            let status = match encounters.as_deref().and_then(|e| e.active_arena) {
                Some(BOSS_ARENA) if fight.is_some_and(|(duel, _)| duel.is_flood_tide()) => {
                    "Flood tide · II".to_string()
                }
                Some(BOSS_ARENA) if fight.is_some_and(|(duel, _)| duel.second_phase()) => {
                    "Phase II".to_string()
                }
                Some(BOSS_ARENA) => "Final gate".to_string(),
                Some(arena) => encounters
                    .as_ref()
                    .and_then(|e| e.route.iter().position(|span| span.id == arena))
                    .map_or_else(|| "Arena".into(), |i| format!("Arena {}", i + 1)),
                None if level.loading == LoadPhase::Failed => {
                    "Load failed / R retry / M menu".into()
                }
                None if !level.ready() => "Loading...".into(),
                None if level.boss_practice.is_some() => "Final gate".into(),
                None if cleared => "Exit open".to_string(),
                None if level.checkpoint_position == level.start_position => "Start".into(),
                None => format!("Lantern {}", level.checkpoint_id + 1),
            };
            format!(
                "{:02}  {}   /   {status}",
                stage.number(),
                stage.spec().title
            )
        } else {
            format!(
                "{}{}{}",
                GameHUDText::DISTANCE_LABEL,
                game_stats.distance_traveled as u32,
                GameHUDText::METERS_UNIT
            )
        };
        label.set_if_neq(Text::new(caption));
    }

    // 更新生命值显示
    if let (Ok(mut health_text), Ok((player_health, shroud))) =
        (health_text_query.single_mut(), player_health_query.single())
    {
        let mut caption = format!("HP: {:.0}/{:.0}", player_health.current, player_health.max);
        if let Some((notice, _)) = input.as_deref().and_then(|i| i.combat.notice) {
            caption.push_str(&format!("   {notice}"));
        } else if let Some(s) = shroud.filter(|s| s.is_released) {
            caption.push_str(&format!(
                "   Overedge {:.1}s",
                s.overedge_timer.remaining_secs()
            ));
            let ready =
                !s.ultimate_used && sky.as_ref().is_none_or(|l| l.voyage.knows(Skill::Ultimate));
            if ready && device.pad_prompts() {
                caption.push_str("   RT");
            } else if ready && layout != Layout::Classic {
                caption.push_str("   ");
                caption.push_str(controls.keymap().label(Binding::Ultimate));
            }
        }
        health_text.set_if_neq(Text::new(caption));
    }
}

/// 清理游戏 HUD
pub fn cleanup_game_hud(mut commands: Commands, hud_query: Query<Entity, With<GameHUD>>) {
    for entity in hud_query.iter() {
        commands.entity(entity).despawn();
    }
}

#[derive(Component)]
pub(crate) struct AutosaveNotice;

pub(crate) fn autosave_notice(assets: Option<&GameAssets>, menu: bool) -> impl Bundle {
    (
        AutosaveNotice,
        Text::default(),
        TextFont {
            font: assets.map(|a| a.font.clone().into()).unwrap_or_default(),
            font_size: FontSize::Px(15.),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.025, 0.06, 0.11, 0.94)),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: Val::Px(if menu { 18. } else { 151. }),
            left: if menu { Val::Auto } else { Val::Px(18.) },
            right: if menu { Val::Px(18.) } else { Val::Auto },
            padding: UiRect::axes(Val::Px(12.), Val::Px(6.)),
            ..default()
        },
    )
}

pub(crate) fn update_autosave_notice(
    queue: Res<crate::systems::save::Autosaves>,
    time: Res<Time<Real>>,
    mut notices: Query<(&mut Node, &mut Text, &mut TextColor), With<AutosaveNotice>>,
) {
    use crate::systems::save::SaveStatus;
    let (message, tone) = match queue.status(time.elapsed()) {
        SaveStatus::Idle => ("", Color::WHITE),
        SaveStatus::Saving => ("Saving campaign...", Color::WHITE),
        SaveStatus::Saved => ("Campaign saved", Color::srgb_u8(155, 240, 225)),
        SaveStatus::Retrying => (
            "Save failed   /   In memory only   ·   Retrying...",
            Color::srgb_u8(255, 190, 115),
        ),
    };
    for (mut node, mut text, mut color) in &mut notices {
        if text.as_str() != message {
            **text = message.into();
            color.0 = tone;
            node.display = if message.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
        }
    }
}

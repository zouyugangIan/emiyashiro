use crate::{
    StartLoadGame, StartSaveGame,
    systems::boss::{BossPart, Duel},
};
use crate::{components::*, resources::*, states::*, systems::settings_ui::PauseSettingsButton};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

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

// Enhanced Pause System UI Components
#[derive(Component)]
pub struct PauseMenuRoot;

#[derive(Component)]
pub struct SaveGameButton;

#[derive(Component)]
pub struct LoadGameButton;

#[derive(Component)]
pub struct ResumeButton;

#[derive(Component)]
pub struct MainMenuButton;

// Pause hotkey button markers.
#[derive(Component)]
pub struct EscKeyButton;

#[derive(Component)]
pub struct QKeyButton;

// Save dialog text input resource.
#[derive(Resource, Default)]
pub struct SaveNameInput {
    pub current_name: String,
    pub is_editing: bool,
}

// Loaded save handoff state.
#[derive(Resource, Default)]
pub struct LoadedGameState {
    pub state: Option<CompleteGameState>,
    pub should_restore: bool,
    pub previous_state: Option<GameState>,
}

/// Save/Load UI runtime state
#[derive(Resource, Default)]
pub struct SaveLoadUiState {
    pub is_busy: bool,
    pub status_message: String,
    pub error_message: String,
    pub pending_load_index: Option<usize>,
}

// Save Dialog Components
#[derive(Component)]
pub struct SaveDialog;

#[derive(Component)]
pub struct ConfirmSaveButton;

#[derive(Component)]
pub struct CancelSaveButton;

#[derive(Component)]
pub struct SaveNameInputBox;

#[derive(Component)]
pub struct TextCursor {
    pub blink_timer: f32,
    pub visible: bool,
}

#[derive(Component)]
pub struct SaveLoadStatusText;

// Load Table Components
#[derive(Component)]
pub struct LoadTableRoot;

#[derive(Component)]
pub struct SaveFileRow {
    pub save_index: usize,
}

#[derive(Component)]
pub struct LoadButton;

#[derive(Component)]
pub struct DeleteButton;

#[derive(Component)]
pub struct RenameButton;

#[derive(Component)]
pub struct RenameDialog;

#[derive(Component)]
pub struct RenameInputBox;

#[derive(Component)]
pub struct ConfirmRenameButton;

#[derive(Component)]
pub struct CancelRenameButton;

// 重命名输入资源
#[derive(Resource, Default)]
pub struct RenameInput {
    pub current_name: String,
    pub original_name: String,
    pub save_index: usize,
    pub is_editing: bool,
}

type SaveDialogInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Option<&'static ConfirmSaveButton>,
        Option<&'static CancelSaveButton>,
    ),
    (Changed<Interaction>, With<Button>),
>;

type LoadTableInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Option<&'static SaveFileRow>,
        Option<&'static CancelSaveButton>,
        Option<&'static LoadButton>,
        Option<&'static RenameButton>,
        Option<&'static DeleteButton>,
    ),
    (Changed<Interaction>, With<Button>),
>;

type RenameDialogInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Option<&'static ConfirmRenameButton>,
        Option<&'static CancelRenameButton>,
    ),
    (Changed<Interaction>, With<Button>),
>;

#[derive(SystemParam)]
pub struct SettingsOverlayResourceParams<'w, 's> {
    game_assets: Option<Res<'w, GameAssets>>,
    audio_settings: Option<Res<'w, AudioSettings>>,
    existing_settings: Query<'w, 's, (), With<crate::systems::settings_ui::SettingsOverlayRoot>>,
}

type PauseMenuInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Option<&'static ResumeButton>,
        Option<&'static SaveGameButton>,
        Option<&'static LoadGameButton>,
        Option<&'static PauseSettingsButton>,
        Option<&'static MainMenuButton>,
        Option<&'static EscKeyButton>,
        Option<&'static QKeyButton>,
    ),
    (
        Changed<Interaction>,
        With<Button>,
        Or<(
            With<ResumeButton>,
            With<SaveGameButton>,
            With<LoadGameButton>,
            With<PauseSettingsButton>,
            With<MainMenuButton>,
            With<EscKeyButton>,
            With<QKeyButton>,
        )>,
    ),
>;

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

/// 根据存档角色显示 1P 或 2P。
fn save_player_label(character: &CharacterType) -> &'static str {
    match character {
        CharacterType::Shirou => "1P",
        CharacterType::Sakura => "2P",
    }
}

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
            root.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(22.),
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
                Text::new(crate::systems::text_constants::PauseMenuText::CONTROLS_HINT),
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
    mut hints: HintQuery,
    (mut score_text_query, mut distance_text_query, mut health_text_query): (
        ScoreTextQuery,
        DistanceTextQuery,
        HealthTextQuery,
    ),
    player_health_query: Query<&Health, With<Player>>,
    game_stats: Res<GameStats>,
    sky: Option<Res<SkyLevelRuntime>>,
    encounters: Option<Res<SkyEncounterState>>,
    duels: Query<(&Duel, &EnemyState)>,
) {
    use crate::systems::text_constants::{GameHUDText, PauseMenuText};
    let fight = duels.iter().find(|(_, enemy)| enemy.is_alive);
    let cleared = encounters
        .as_ref()
        .is_some_and(|e| e.completed_arenas.contains(&BOSS_ARENA));
    for (mut visibility, mut text) in &mut hints {
        let hint = if let Some((duel, _)) = fight {
            duel.hint()
        } else if cleared {
            "Gate open   /   Reach the last lantern"
        } else if sky.as_ref().is_some_and(|level| {
            level
                .lantern_lit_at
                .is_some_and(|t| level.elapsed_ticks.wrapping_sub(t) < 80)
                && level.checkpoint_id > 0
        }) {
            "Lantern lit   /   Checkpoint saved"
        } else if let Some(level) = sky.as_ref() {
            match level.elapsed_ticks {
                0..=210 if level.stage == Stage::DuskCoast => PauseMenuText::CONTROLS_HINT,
                0..=600 => level.stage.spec().hint,
                _ => "",
            }
        } else if game_stats.play_time < 8. {
            PauseMenuText::CONTROLS_HINT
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
        **score_text = format!("{}{}", GameHUDText::SCORE_LABEL, score);
    }

    if let Ok(mut label) = distance_text_query.single_mut() {
        if let Some(level) = sky.as_deref().filter(|l| l.active) {
            let stage = level.stage;
            let status = match encounters.as_deref().and_then(|e| e.active_arena) {
                Some(BOSS_ARENA) if fight.is_some_and(|(duel, _)| duel.is_flood_tide()) => {
                    "Flood tide · II".to_string()
                }
                Some(BOSS_ARENA) if fight.is_some_and(|(duel, _)| duel.second_phase()) => {
                    "Phase II".to_string()
                }
                Some(BOSS_ARENA) => "Final gate".to_string(),
                Some(arena) => format!(
                    "Arena {}",
                    if arena > BOSS_ARENA { arena - 1 } else { arena }
                ),
                None if cleared => "Exit open".to_string(),
                None => format!("Lantern {}", level.checkpoint_id + 1),
            };
            **label = format!(
                "{:02}  {}   /   {status}",
                stage.number(),
                stage.spec().title
            );
        } else {
            **label = format!(
                "{}{}{}",
                GameHUDText::DISTANCE_LABEL,
                game_stats.distance_traveled as u32,
                GameHUDText::METERS_UNIT
            );
        }
    }

    // 更新生命值显示
    if let (Ok(mut health_text), Ok(player_health)) =
        (health_text_query.single_mut(), player_health_query.single())
    {
        **health_text = format!("HP: {:.0}/{:.0}", player_health.current, player_health.max);
    }
}

/// 清理游戏 HUD
pub fn cleanup_game_hud(mut commands: Commands, hud_query: Query<Entity, With<GameHUD>>) {
    for entity in hud_query.iter() {
        commands.entity(entity).despawn();
    }
}

/// 暂停菜单组件
#[derive(Component)]
pub struct PauseMenu;

/// 设置暂停菜单
pub fn setup_pause_menu(mut commands: Commands, game_assets: Option<Res<GameAssets>>) {
    use crate::systems::text_constants::PauseMenuText;

    let font_handle = game_assets
        .as_ref()
        .map(|a| a.font.clone())
        .unwrap_or_default();

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            PauseMenuRoot,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(400.0),
                        height: Val::Px(410.0),
                        border: UiRect::all(Val::Px(2.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceEvenly,
                        padding: UiRect::all(Val::Px(20.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.2, 0.2, 0.2, 0.95)),
                    BorderColor::all(Color::WHITE),
                ))
                .with_children(|parent| {
                    // 游戏暂停标题
                    parent.spawn((
                        Text::new(PauseMenuText::TITLE),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(36.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Node {
                            margin: UiRect::bottom(Val::Px(20.0)),
                            ..default()
                        },
                    ));

                    // 继续游戏按钮
                    parent
                        .spawn((
                            Button,
                            Node {
                                width: Val::Px(200.0),
                                height: Val::Px(50.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8)),
                            BorderColor::all(Color::srgba(0.3, 0.6, 0.3, 1.0)),
                            ResumeButton,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(PauseMenuText::RESUME_GAME),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });

                    // 保存游戏按钮
                    parent
                        .spawn((
                            Button,
                            Node {
                                width: Val::Px(200.0),
                                height: Val::Px(50.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.15, 0.15, 0.3, 0.8)),
                            BorderColor::all(Color::srgba(0.3, 0.3, 0.6, 1.0)),
                            SaveGameButton,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(PauseMenuText::SAVE_GAME),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });

                    // 加载游戏按钮
                    parent
                        .spawn((
                            Button,
                            Node {
                                width: Val::Px(200.0),
                                height: Val::Px(50.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8)),
                            BorderColor::all(Color::srgba(0.3, 0.6, 0.3, 1.0)),
                            LoadGameButton,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(PauseMenuText::LOAD_GAME),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });

                    parent
                        .spawn((
                            Button,
                            Node {
                                width: Val::Px(200.0),
                                height: Val::Px(50.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.18, 0.15, 0.12, 0.85)),
                            BorderColor::all(Color::srgba(0.75, 0.62, 0.38, 0.9)),
                            PauseSettingsButton,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(PauseMenuText::SETTINGS),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                                TextColor(Color::srgba(0.92, 0.88, 0.82, 1.0)),
                            ));
                        });

                    // 主菜单按钮
                    parent
                        .spawn((
                            Button,
                            Node {
                                width: Val::Px(200.0),
                                height: Val::Px(50.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8)),
                            BorderColor::all(Color::srgba(0.6, 0.3, 0.3, 1.0)),
                            MainMenuButton,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(PauseMenuText::MAIN_MENU),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(20.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });

                    // 键盘快捷键按钮
                    parent
                        .spawn((Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(60.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            margin: UiRect::top(Val::Px(20.0)),
                            ..default()
                        },))
                        .with_children(|parent| {
                            // Esc 键按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(35.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        margin: UiRect::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.2, 0.4, 0.2, 0.8)),
                                    BorderColor::all(Color::srgba(0.4, 0.8, 0.4, 1.0)),
                                    EscKeyButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                                        Text::new(PauseMenuText::ESC_RESUME),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(14.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });

                            // Q 键按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(35.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        margin: UiRect::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.4, 0.2, 0.2, 0.8)),
                                    BorderColor::all(Color::srgba(0.8, 0.4, 0.4, 1.0)),
                                    QKeyButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                                        Text::new(PauseMenuText::Q_MAIN_MENU),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(14.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });
                        });
                });
        });
}

/// 清理暂停菜单
pub fn cleanup_pause_menu(mut commands: Commands, pause_query: Query<Entity, With<PauseMenuRoot>>) {
    for entity in pause_query.iter() {
        commands.entity(entity).despawn();
    }
}

/// 设置保存对话框
pub fn setup_save_dialog(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    mut save_name_input: ResMut<SaveNameInput>,
    mut text_input_state: ResMut<crate::systems::text_input::TextInputState>,
    mut save_load_ui_state: ResMut<SaveLoadUiState>,
) {
    use crate::systems::text_constants::SaveLoadText;

    // 重置输入状态 - 清空输入框
    save_name_input.current_name.clear();
    save_name_input.is_editing = true;

    // 激活新的文本输入系统
    text_input_state.activate();

    save_load_ui_state.pending_load_index = None;
    if !save_load_ui_state.is_busy {
        save_load_ui_state.status_message.clear();
    }
    save_load_ui_state.error_message.clear();

    let (initial_status_text, initial_status_color) =
        if !save_load_ui_state.status_message.is_empty() {
            (
                save_load_ui_state.status_message.clone(),
                Color::srgba(0.65, 0.85, 1.0, 0.95),
            )
        } else {
            (
                SaveLoadText::INPUT_HINT.to_string(),
                Color::srgba(0.8, 0.8, 0.8, 0.6),
            )
        };

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            SaveDialog,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(450.0),
                        height: Val::Px(280.0),
                        border: UiRect::all(Val::Px(2.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceEvenly,
                        padding: UiRect::all(Val::Px(20.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.2, 0.2, 0.2, 0.95)),
                    BorderColor::all(Color::WHITE),
                ))
                .with_children(|parent| {
                    let font_handle = game_assets
                        .as_ref()
                        .map(|a| a.font.clone())
                        .unwrap_or_default();

                    // 标题
                    parent.spawn((
                        Text::new(SaveLoadText::SAVE_DIALOG_TITLE),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(28.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));

                    // 输入提示
                    parent.spawn((
                        Text::new(SaveLoadText::ENTER_SAVE_NAME),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
                    ));

                    // 输入框 (显示当前输入的名称)
                    parent
                        .spawn((
                            Node {
                                width: Val::Px(350.0),
                                height: Val::Px(45.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::FlexStart,
                                align_items: AlignItems::Center,
                                padding: UiRect::all(Val::Px(10.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.1, 0.1, 0.1, 0.9)),
                            BorderColor::all(Color::srgba(0.5, 0.8, 1.0, 1.0)), // Blue border to indicate active input
                        ))
                        .with_children(|parent| {
                            // 输入文本
                            parent.spawn((
                                Text::new(SaveLoadText::NAME_PLACEHOLDER),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(Color::srgba(0.7, 0.7, 0.7, 1.0)), // Placeholder color
                                SaveNameInputBox, // 将标记添加到文本组件上
                            ));

                            // 光标
                            parent.spawn((
                                Text::new("|"),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(Color::srgba(1.0, 1.0, 1.0, 1.0)),
                                TextCursor {
                                    blink_timer: 0.0,
                                    visible: true,
                                },
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(15.0), // 初始位置，会根据文本长度动态调整
                                    ..default()
                                },
                            ));
                        });

                    // 输入提示信息
                    parent.spawn((
                        Text::new(initial_status_text.clone()),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(initial_status_color),
                        SaveLoadStatusText,
                    ));

                    // 按钮容器
                    parent
                        .spawn((Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(60.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        },))
                        .with_children(|parent| {
                            // 确认按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(40.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8)),
                                    BorderColor::all(Color::srgba(0.3, 0.6, 0.3, 1.0)),
                                    ConfirmSaveButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                                        Text::new(SaveLoadText::SAVE_BUTTON),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(18.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });

                            // 取消按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(40.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8)),
                                    BorderColor::all(Color::srgba(0.6, 0.3, 0.3, 1.0)),
                                    CancelSaveButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                                        Text::new(SaveLoadText::CANCEL_BUTTON),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(18.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });
                        });
                });
        });
}

/// 清理保存对话框
pub fn cleanup_save_dialog(
    mut commands: Commands,
    dialog_query: Query<Entity, With<SaveDialog>>,
    mut text_input_state: ResMut<crate::systems::text_input::TextInputState>,
) {
    for entity in dialog_query.iter() {
        commands.entity(entity).despawn();
    }

    // 停用文本输入系统
    text_input_state.deactivate();
}

pub fn update_save_load_status_text(
    current_state: Res<State<GameState>>,
    save_load_ui_state: Res<SaveLoadUiState>,
    mut status_query: Query<(&mut Text, &mut TextColor), With<SaveLoadStatusText>>,
) {
    use crate::systems::text_constants::SaveLoadText;

    if status_query.is_empty() {
        return;
    }

    let default_message = match current_state.get() {
        GameState::SaveDialog => SaveLoadText::INPUT_HINT,
        GameState::LoadTable => SaveLoadText::CLICK_TO_LOAD,
        _ => "",
    };

    let (message, color) = if !save_load_ui_state.error_message.is_empty() {
        (
            format!("Error: {}", save_load_ui_state.error_message),
            Color::srgba(1.0, 0.45, 0.45, 1.0),
        )
    } else if !save_load_ui_state.status_message.is_empty() {
        (
            save_load_ui_state.status_message.clone(),
            Color::srgba(0.65, 0.85, 1.0, 0.95),
        )
    } else {
        (
            default_message.to_string(),
            Color::srgba(0.8, 0.8, 0.8, 0.6),
        )
    };

    for (mut text, mut text_color) in &mut status_query {
        text.0 = message.clone();
        text_color.0 = color;
    }
}

/// Text cursor blinking system
pub fn update_text_cursor(
    time: Res<Time>,
    mut cursor_query: Query<(&mut TextCursor, &mut Visibility, &mut Node)>,
    save_name_input: Res<SaveNameInput>,
) {
    for (mut cursor, mut visibility, mut node) in cursor_query.iter_mut() {
        cursor.blink_timer += time.delta_secs();

        if cursor.blink_timer >= 0.5 {
            cursor.blink_timer = 0.0;
            cursor.visible = !cursor.visible;
            *visibility = if cursor.visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }

        // 根据当前文本长度更新光标位置
        // 按每个 UTF-8 字节 8 像素估算宽度
        let text_width = save_name_input.current_name.len() as f32 * 8.0;
        node.left = Val::Px(15.0 + text_width);
    }
}

/// Enhanced text input handler for save names
pub fn handle_save_name_input(
    text_input_state: Res<crate::systems::text_input::TextInputState>,
    mut save_name_input: ResMut<SaveNameInput>,
    mut text_query: Query<&mut Text, With<SaveNameInputBox>>,
) {
    // 将输入框内容同步到存档名称
    if text_input_state.is_active {
        save_name_input.current_name = text_input_state.current_text.clone();
        save_name_input.is_editing = true;

        // 更新显示文本
        use crate::systems::text_constants::SaveLoadText;
        for mut text in text_query.iter_mut() {
            text.0 = if text_input_state.current_text.is_empty() {
                SaveLoadText::NAME_PLACEHOLDER.to_string()
            } else {
                format!("{}|", text_input_state.current_text)
            };
        }
    } else {
        save_name_input.is_editing = false;
    }
}

/// 处理保存对话框交互
pub fn handle_save_dialog_interactions(
    mut interaction_query: SaveDialogInteractionQuery,
    mut next_state: ResMut<NextState<GameState>>,
    pause_manager: Res<PauseManager>,
    mut ev_save: MessageWriter<StartSaveGame>,
    text_input_state: Res<crate::systems::text_input::TextInputState>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut save_load_ui_state: ResMut<SaveLoadUiState>,
) {
    use crate::systems::text_constants::SaveLoadText;

    let mut should_save = false;
    let mut should_cancel = false;

    // 处理键盘快捷键
    if keyboard_input.just_pressed(KeyCode::Enter) && text_input_state.is_active {
        should_save = true;
        crate::debug_log!("Enter key pressed - saving game");
    } else if keyboard_input.just_pressed(KeyCode::Escape) && text_input_state.is_active {
        should_cancel = true;
        crate::debug_log!("Escape key pressed - canceling save");
    }

    // 处理按钮交互
    for (interaction, mut color, confirm_btn, cancel_btn) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                if confirm_btn.is_some() {
                    crate::debug_log!("Save button pressed");
                    should_save = true;
                } else if cancel_btn.is_some() {
                    crate::debug_log!("Cancel button pressed");
                    should_cancel = true;
                }
                *color = BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.9));
            }
            Interaction::Hovered => {
                if confirm_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.5, 0.25, 0.9));
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.5, 0.25, 0.25, 0.9));
                }
            }
            Interaction::None => {
                if confirm_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8));
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8));
                }
            }
        }
    }

    if should_save {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message = "Save operation is already running...".to_string();
            return;
        }

        if let Some(state) = &pause_manager.preserved_state {
            let raw_save_name = if text_input_state.current_text.is_empty() {
                SaveLoadText::DEFAULT_SAVE_NAME.to_string()
            } else {
                text_input_state.current_text.clone()
            };

            let validator = crate::systems::text_input::InputValidator::new();
            match validator.validate_save_name(&raw_save_name) {
                Ok(save_name) => {
                    save_load_ui_state.is_busy = true;
                    save_load_ui_state.pending_load_index = None;
                    save_load_ui_state.error_message.clear();
                    save_load_ui_state.status_message = format!("Saving '{}'...", save_name);

                    crate::debug_log!("Firing StartSaveGame event with name: '{}'", save_name);
                    ev_save.write(StartSaveGame {
                        save_name,
                        state: state.clone(),
                    });
                    NextState::set_if_neq(&mut next_state, GameState::Paused);
                }
                Err(error) => {
                    save_load_ui_state.error_message =
                        format!("{}: {}", SaveLoadText::INVALID_NAME_ERROR, error);
                    save_load_ui_state.status_message.clear();
                    crate::debug_log!("Invalid save name: {}", error);
                }
            }
        } else {
            save_load_ui_state.error_message = "No paused game snapshot to save".to_string();
            save_load_ui_state.status_message.clear();
            crate::debug_log!("No game state to save: PauseManager snapshot is empty");
            NextState::set_if_neq(&mut next_state, GameState::Paused);
        }
    } else if should_cancel {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message = "Save is in progress, please wait...".to_string();
            return;
        }

        save_load_ui_state.pending_load_index = None;
        // 取消保存，返回暂停菜单
        NextState::set_if_neq(&mut next_state, GameState::Paused);
        crate::debug_log!("Save canceled");
    }
}

/// 创建存档加载界面
pub fn setup_load_table(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    save_file_manager: Res<SaveFileManager>,
    mut save_load_ui_state: ResMut<SaveLoadUiState>,
) {
    use crate::systems::text_constants::SaveLoadText;

    save_load_ui_state.pending_load_index = None;
    if !save_load_ui_state.is_busy {
        save_load_ui_state.status_message.clear();
        save_load_ui_state.error_message.clear();
    }

    let (initial_status_text, initial_status_color) =
        if !save_load_ui_state.error_message.is_empty() {
            (
                format!("Error: {}", save_load_ui_state.error_message),
                Color::srgba(1.0, 0.45, 0.45, 1.0),
            )
        } else if !save_load_ui_state.status_message.is_empty() {
            (
                save_load_ui_state.status_message.clone(),
                Color::srgba(0.65, 0.85, 1.0, 0.95),
            )
        } else {
            (
                SaveLoadText::CLICK_TO_LOAD.to_string(),
                Color::srgba(0.8, 0.8, 0.8, 0.7),
            )
        };

    commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            left: Val::Px(0.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
        LoadTableRoot,
    )).with_children(|parent| {
        parent.spawn((
            Node {
                width: Val::Px(700.0),
                height: Val::Px(550.0),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(20.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.2, 0.2, 0.2, 0.95)),
            BorderColor::all(Color::WHITE),
        )).with_children(|parent| {
            let font_handle = game_assets.as_ref().map(|a| a.font.clone()).unwrap_or_default();

            // 标题
            parent.spawn((
                Text::new(crate::systems::text_constants::SaveLoadText::LOAD_DIALOG_TITLE),
                TextFont {
                    font: font_handle.clone().into(),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Node {
                    margin: UiRect::bottom(Val::Px(20.0)),
                    ..default()
                },
            ));

            // 操作提示
            parent.spawn((
                Text::new(initial_status_text.clone()),
                TextFont {
                    font: font_handle.clone().into(),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(initial_status_color),
                SaveLoadStatusText,
                Node {
                    margin: UiRect::bottom(Val::Px(10.0)),
                    ..default()
                },
            ));

            // 表格头部
            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(40.0),
                    flex_direction: FlexDirection::Row,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.3, 0.3, 0.3, 0.8)),
                BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 1.0)),
            )).with_children(|parent| {
                use crate::systems::text_constants::SaveLoadText;
                let headers = [
                    SaveLoadText::COL_NAME,
                    SaveLoadText::COL_PLAYERS,
                    SaveLoadText::COL_SCORE,
                    SaveLoadText::COL_DISTANCE,
                    SaveLoadText::COL_TIME,
                    SaveLoadText::COL_DATE,
                    SaveLoadText::COL_ACTIONS
                ];
                let widths = [18.0, 8.0, 12.0, 12.0, 12.0, 18.0, 20.0];

                for (header, width) in headers.iter().zip(widths.iter()) {
                    parent.spawn((
                        Node {
                            width: Val::Percent(*width),
                            height: Val::Percent(100.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::right(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 1.0)),
                    )).with_children(|parent| {
                        parent.spawn((
                            Text::new(*header),
                            TextFont {
                                font: font_handle.clone().into(),
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });

            // 滚动区域
            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(320.0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip_y(),
                    ..default()
                },
            )).with_children(|parent| {
                // 显示存档文件
                if save_file_manager.save_files.is_empty() {
                    parent.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(60.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    )).with_children(|parent| {
                        parent.spawn((
                            Text::new(crate::systems::text_constants::SaveLoadText::NO_SAVES_FOUND),
                            TextFont {
                                font: font_handle.clone().into(),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
                        ));
                    });
                } else {
                    for (index, save_file) in save_file_manager.save_files.iter().enumerate() {
                        parent.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(45.0),
                                flex_direction: FlexDirection::Row,
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(if index % 2 == 0 {
                                Color::srgba(0.25, 0.25, 0.25, 0.8)
                            } else {
                                Color::srgba(0.2, 0.2, 0.2, 0.8)
                            }),
                            BorderColor::all(Color::srgba(0.4, 0.4, 0.4, 1.0)),
                        )).with_children(|parent| {
                            let widths = [18.0, 8.0, 12.0, 12.0, 12.0, 18.0, 20.0];
                            let values = [
                                save_file.name.clone(),
                                save_player_label(&save_file.selected_character).to_string(), // 显示存档角色对应的玩家编号
                                save_file.score.to_string(),
                                format!("{:.1}m", save_file.distance),
                                format!("{:.1}s", save_file.play_time),
                                save_file.save_timestamp.format("%m/%d %H:%M").to_string(),
                            ];

                            // 显示存档信息
                            for (i, (value, width)) in values.iter().zip(widths.iter()).enumerate() {
                                if i < 6 {
                                    // 前 6 列显示存档数据
                                    parent.spawn((
                                        Button,
                                        Node {
                                            width: Val::Percent(*width),
                                            height: Val::Percent(100.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::right(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::NONE),
                                        BorderColor::all(Color::srgba(0.4, 0.4, 0.4, 1.0)),
                                        SaveFileRow { save_index: index },
                                    )).with_children(|parent| {
                                        parent.spawn((
                                            Text::new(value.clone()),
                                            TextFont {
                                                font: font_handle.clone().into(),
                                                font_size: FontSize::Px(13.0),
                                                ..default()
                                            },
                                            TextColor(if i == 1 {
                                                // 用不同颜色突出玩家编号
                                                Color::srgba(0.7, 0.9, 1.0, 1.0)
                                            } else {
                                                Color::WHITE
                                            }),
                                        ));
                                    });
                                }
                            }

                            // 操作按钮列
                            parent.spawn((
                                Node {
                                    width: Val::Percent(20.0),
                                    height: Val::Percent(100.0),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::SpaceEvenly,
                                    align_items: AlignItems::Center,
                                    padding: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                            )).with_children(|parent| {
                                // 重命名按钮
                                parent.spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(45.0),
                                        height: Val::Px(25.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.2, 0.3, 0.4, 0.8)),
                                    BorderColor::all(Color::srgba(0.4, 0.6, 0.8, 1.0)),
                                    RenameButton,
                                    SaveFileRow { save_index: index },
                                )).with_children(|parent| {
                                    parent.spawn((
                                        Text::new(crate::systems::text_constants::SaveLoadText::RENAME_BUTTON),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(10.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });

                                // 删除按钮
                                parent.spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(45.0),
                                        height: Val::Px(25.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.4, 0.2, 0.2, 0.8)),
                                    BorderColor::all(Color::srgba(0.8, 0.4, 0.4, 1.0)),
                                    DeleteButton,
                                    SaveFileRow { save_index: index },
                                )).with_children(|parent| {
                                    parent.spawn((
                                        Text::new(crate::systems::text_constants::SaveLoadText::DELETE_BUTTON),
                                        TextFont {
                                            font: font_handle.clone().into(),
                                            font_size: FontSize::Px(10.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });
                            });
                        });
                    }
                }
            });

            // 底部按钮
            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(60.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceEvenly,
                    align_items: AlignItems::Center,
                    margin: UiRect::top(Val::Px(20.0)),
                    ..default()
                },
            )).with_children(|parent| {
                // 刷新按钮
                parent.spawn((
                    Button,
                    Node {
                        width: Val::Px(100.0),
                        height: Val::Px(40.0),
                        border: UiRect::all(Val::Px(2.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.15, 0.25, 0.35, 0.8)),
                    BorderColor::all(Color::srgba(0.3, 0.5, 0.7, 1.0)),
                    LoadButton, // 重用加载按钮组件作为刷新
                )).with_children(|parent| {
                    parent.spawn((
                        Text::new(crate::systems::text_constants::SaveLoadText::REFRESH_BUTTON),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });

                // 返回按钮
                parent.spawn((
                    Button,
                    Node {
                        width: Val::Px(100.0),
                        height: Val::Px(40.0),
                        border: UiRect::all(Val::Px(2.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8)),
                    BorderColor::all(Color::srgba(0.6, 0.3, 0.3, 1.0)),
                    CancelSaveButton, // 重用取消按钮组件
                )).with_children(|parent| {
                    parent.spawn((
                        Text::new(crate::systems::text_constants::SaveLoadText::BACK_BUTTON),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                });
            });
        });
    });
}

/// 清理加载表格
pub fn cleanup_load_table(mut commands: Commands, table_query: Query<Entity, With<LoadTableRoot>>) {
    for entity in table_query.iter() {
        commands.entity(entity).despawn();
    }
}

/// 设置重命名对话框
pub fn setup_rename_dialog(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    mut rename_input: ResMut<RenameInput>,
    mut text_input_state: ResMut<crate::systems::text_input::TextInputState>,
) {
    // 重置输入状态，使用原始名称作为默认值
    rename_input.current_name = rename_input.original_name.clone();
    rename_input.is_editing = true;

    // 激活文本输入系统并设置初始值
    text_input_state.activate();
    text_input_state.current_text = rename_input.original_name.clone();

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
            RenameDialog,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(450.0),
                        height: Val::Px(280.0),
                        border: UiRect::all(Val::Px(2.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceEvenly,
                        padding: UiRect::all(Val::Px(20.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.2, 0.2, 0.2, 0.95)),
                    BorderColor::all(Color::WHITE),
                ))
                .with_children(|parent| {
                    let font_handle = game_assets
                        .as_ref()
                        .map(|a| a.font.clone())
                        .unwrap_or_default();

                    // 标题
                    parent.spawn((
                        Text::new(
                            crate::systems::text_constants::SaveLoadText::RENAME_DIALOG_TITLE,
                        ),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(24.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));

                    // 原始名称显示
                    parent.spawn((
                        Text::new(format!("Current name: {}", rename_input.original_name)),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
                    ));

                    // 输入提示
                    parent.spawn((
                        Text::new(crate::systems::text_constants::SaveLoadText::ENTER_NEW_NAME),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
                    ));

                    // 输入框
                    parent
                        .spawn((
                            Node {
                                width: Val::Px(350.0),
                                height: Val::Px(40.0),
                                border: UiRect::all(Val::Px(2.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                padding: UiRect::all(Val::Px(10.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.1, 0.1, 0.1, 0.9)),
                            BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 1.0)),
                            RenameInputBox,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text::new(rename_input.current_name.clone()),
                                TextFont {
                                    font: font_handle.clone().into(),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });

                    // 按钮容器
                    parent
                        .spawn((Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(60.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        },))
                        .with_children(|parent| {
                            // 确认按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(40.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8)),
                                    BorderColor::all(Color::srgba(0.3, 0.6, 0.3, 1.0)),
                                    ConfirmRenameButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                        Text::new(crate::systems::text_constants::SaveLoadText::CONFIRM_BUTTON),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                                });

                            // 取消按钮
                            parent
                                .spawn((
                                    Button,
                                    Node {
                                        width: Val::Px(120.0),
                                        height: Val::Px(40.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8)),
                                    BorderColor::all(Color::srgba(0.6, 0.3, 0.3, 1.0)),
                                    CancelRenameButton,
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                        Text::new(crate::systems::text_constants::SaveLoadText::CANCEL_BUTTON),
                        TextFont {
                            font: font_handle.clone().into(),
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                                });
                        });
                });
        });
}

/// 清理重命名对话框
pub fn cleanup_rename_dialog(
    mut commands: Commands,
    dialog_query: Query<Entity, With<RenameDialog>>,
    mut text_input_state: ResMut<crate::systems::text_input::TextInputState>,
) {
    for entity in dialog_query.iter() {
        commands.entity(entity).despawn();
    }

    // 停用文本输入系统
    text_input_state.deactivate();
}

/// 处理存档列表交互
pub fn handle_load_table_interactions(
    mut interaction_query: LoadTableInteractionQuery,
    mut next_state: ResMut<NextState<GameState>>,
    mut save_file_manager: ResMut<SaveFileManager>,
    mut ev_load: MessageWriter<StartLoadGame>,
    mut loaded_game_state: ResMut<LoadedGameState>,
    mut rename_input: ResMut<RenameInput>,
    mut save_load_ui_state: ResMut<SaveLoadUiState>,
) {
    let mut selected_save_index: Option<usize> = None;
    let mut should_cancel = false;
    let mut should_refresh = false;
    let mut rename_index: Option<usize> = None;
    let mut delete_index: Option<usize> = None;

    for (interaction, mut color, save_row, cancel_btn, load_btn, rename_btn, delete_btn) in
        &mut interaction_query
    {
        match *interaction {
            Interaction::Pressed => {
                if let Some(&SaveFileRow { save_index }) = save_row {
                    if rename_btn.is_some() {
                        rename_index = Some(save_index);
                    } else if delete_btn.is_some() {
                        delete_index = Some(save_index);
                    } else {
                        selected_save_index = Some(save_index);
                    }
                } else if cancel_btn.is_some() {
                    should_cancel = true;
                } else if load_btn.is_some() {
                    should_refresh = true;
                }
                *color = BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.9));
            }
            Interaction::Hovered => {
                if save_row.is_some() {
                    if rename_btn.is_some() {
                        *color = BackgroundColor(Color::srgba(0.3, 0.45, 0.6, 0.9));
                    } else if delete_btn.is_some() {
                        *color = BackgroundColor(Color::srgba(0.6, 0.3, 0.3, 0.9));
                    } else {
                        *color = BackgroundColor(Color::srgba(0.4, 0.4, 0.4, 0.9));
                    }
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.5, 0.25, 0.25, 0.9));
                } else if load_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.4, 0.55, 0.9));
                }
            }
            Interaction::None => {
                if let Some(_row) = save_row {
                    if rename_btn.is_some() {
                        *color = BackgroundColor(Color::srgba(0.2, 0.3, 0.4, 0.8));
                    } else if delete_btn.is_some() {
                        *color = BackgroundColor(Color::srgba(0.4, 0.2, 0.2, 0.8));
                    } else {
                        *color = BackgroundColor(Color::NONE);
                    }
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8));
                } else if load_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.25, 0.35, 0.8));
                }
            }
        }
    }

    // 处理加载存档
    if let Some(index) = selected_save_index {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message = "Load operation is already running...".to_string();
            return;
        }

        if index < save_file_manager.save_files.len() {
            let save_file = &save_file_manager.save_files[index];

            if save_load_ui_state.pending_load_index != Some(index) {
                save_load_ui_state.pending_load_index = Some(index);
                save_load_ui_state.error_message.clear();
                save_load_ui_state.status_message =
                    format!("Click '{}' again to confirm load", save_file.name);
                return;
            }

            save_load_ui_state.pending_load_index = None;
            save_load_ui_state.is_busy = true;
            save_load_ui_state.error_message.clear();
            save_load_ui_state.status_message = format!("Loading save '{}'...", save_file.name);

            crate::debug_log!(
                "Firing StartLoadGame event for path: '{}'",
                &save_file.file_path
            );
            ev_load.write(StartLoadGame {
                file_path: save_file.file_path.clone(),
            });
        }
    }
    // 处理重命名
    else if let Some(index) = rename_index {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message =
                "Operation in progress, rename is temporarily disabled".to_string();
            return;
        }

        if index < save_file_manager.save_files.len() {
            let save_file = &save_file_manager.save_files[index];
            save_load_ui_state.pending_load_index = None;
            rename_input.original_name = save_file.name.clone();
            rename_input.save_index = index;
            NextState::set_if_neq(&mut next_state, GameState::RenameDialog);
            crate::debug_log!("Renaming save: {}", save_file.name);
        }
    }
    // 处理删除
    else if let Some(index) = delete_index {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message =
                "Operation in progress, delete is temporarily disabled".to_string();
            return;
        }

        if index < save_file_manager.save_files.len() {
            let save_name = save_file_manager.save_files[index].name.clone();
            match crate::systems::save::delete_save_file(&save_name, &mut save_file_manager) {
                Ok(_) => {
                    save_load_ui_state.pending_load_index = None;
                    save_load_ui_state.error_message.clear();
                    save_load_ui_state.status_message = format!("Deleted save '{}'", save_name);
                    crate::debug_log!(
                        "{}: {}",
                        crate::systems::text_constants::SaveLoadText::DELETE_SUCCESS,
                        save_name
                    );
                    // 刷新存档列表
                    should_refresh = true;
                }
                Err(e) => {
                    save_load_ui_state.error_message = e.to_string();
                    save_load_ui_state.status_message.clear();
                    crate::debug_log!(
                        "{}: {}",
                        crate::systems::text_constants::SaveLoadText::DELETE_ERROR,
                        e
                    );
                }
            }
        }
    }
    // 处理刷新
    else if should_refresh {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message =
                "Operation in progress, refresh is temporarily disabled".to_string();
            return;
        }

        save_load_ui_state.pending_load_index = None;
        save_load_ui_state.error_message.clear();
        save_load_ui_state.status_message = "Save list refreshed".to_string();

        // 重新扫描存档文件并刷新界面
        crate::systems::save::scan_save_files(save_file_manager);
        NextState::set_if_neq(&mut next_state, GameState::LoadTable);
        crate::debug_log!("Refreshing save list and reloading UI");
    }
    // 处理返回
    else if should_cancel {
        if save_load_ui_state.is_busy {
            save_load_ui_state.status_message = "Load is in progress, please wait...".to_string();
            return;
        }

        save_load_ui_state.pending_load_index = None;
        if !save_load_ui_state.is_busy {
            save_load_ui_state.status_message.clear();
            save_load_ui_state.error_message.clear();
        }

        // 返回打开存档列表前的界面
        let target_state = loaded_game_state
            .previous_state
            .clone()
            .unwrap_or(GameState::Menu);
        NextState::set_if_neq(&mut next_state, target_state.clone());
        loaded_game_state.previous_state = None; // 清理状态
        match target_state {
            GameState::Menu => crate::debug_log!("Back to main menu"),
            GameState::Paused => crate::debug_log!("Back to pause menu"),
            _ => crate::debug_log!("Back to previous state"),
        }
    }

    // Explicitly use should_refresh to silence the warning, as the compiler seems to miss its usage.
    let _ = should_refresh;
}

/// Enhanced text input handler for rename operations
pub fn handle_rename_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut rename_input: ResMut<RenameInput>,
    mut text_query: Query<&mut Text, With<RenameInputBox>>,
    text_input_state: ResMut<crate::systems::text_input::TextInputState>,
) {
    if !rename_input.is_editing {
        return;
    }

    // 将输入框内容同步到新名称
    if text_input_state.is_active {
        rename_input.current_name = text_input_state.current_text.clone();

        // 更新显示文本
        for mut text in text_query.iter_mut() {
            text.0 = if text_input_state.current_text.is_empty() {
                crate::systems::text_constants::SaveLoadText::NAME_PLACEHOLDER.to_string()
            } else {
                format!("{}|", text_input_state.current_text)
            };
        }
    }

    // 处理键盘快捷键
    if keyboard_input.just_pressed(KeyCode::Enter) && text_input_state.is_active {
        crate::debug_log!("Enter key pressed - confirming rename");
    } else if keyboard_input.just_pressed(KeyCode::Escape) && text_input_state.is_active {
        crate::debug_log!("Escape key pressed - canceling rename");
    }
}

/// 处理重命名对话框交互
pub fn handle_rename_dialog_interactions(
    mut interaction_query: RenameDialogInteractionQuery,
    mut next_state: ResMut<NextState<GameState>>,
    mut save_file_manager: ResMut<SaveFileManager>,
    mut rename_input: ResMut<RenameInput>,
    text_input_state: Res<crate::systems::text_input::TextInputState>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    let mut should_confirm = false;
    let mut should_cancel = false;

    // 处理键盘快捷键
    if keyboard_input.just_pressed(KeyCode::Enter) && text_input_state.is_active {
        should_confirm = true;
        crate::debug_log!("Enter key pressed - confirming rename");
    } else if keyboard_input.just_pressed(KeyCode::Escape) && text_input_state.is_active {
        should_cancel = true;
        crate::debug_log!("Escape key pressed - canceling rename");
    }

    // 处理按钮交互
    for (interaction, mut color, confirm_btn, cancel_btn) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                if confirm_btn.is_some() {
                    should_confirm = true;
                } else if cancel_btn.is_some() {
                    should_cancel = true;
                }
                *color = BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.9));
            }
            Interaction::Hovered => {
                if confirm_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.5, 0.25, 0.9));
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.5, 0.25, 0.25, 0.9));
                }
            }
            Interaction::None => {
                if confirm_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8));
                } else if cancel_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8));
                }
            }
        }
    }

    if should_confirm {
        // 执行重命名操作
        let new_name = if text_input_state.current_text.is_empty() {
            rename_input.original_name.clone()
        } else {
            text_input_state.current_text.clone()
        };

        if rename_input.save_index < save_file_manager.save_files.len() {
            match crate::systems::save::rename_save_file(
                &rename_input.original_name,
                &new_name,
                save_file_manager.as_mut(),
            ) {
                Ok(_) => {
                    crate::debug_log!(
                        "{}: {} -> {}",
                        crate::systems::text_constants::SaveLoadText::RENAME_SUCCESS,
                        rename_input.original_name,
                        new_name
                    );
                    rename_input.is_editing = false;
                    NextState::set_if_neq(&mut next_state, GameState::LoadTable);
                }
                Err(e) => {
                    crate::debug_log!(
                        "{}: {}",
                        crate::systems::text_constants::SaveLoadText::RENAME_ERROR,
                        e
                    );
                    NextState::set_if_neq(&mut next_state, GameState::LoadTable);
                }
            }
        }
    } else if should_cancel {
        // 取消重命名，返回加载表格
        rename_input.is_editing = false;
        NextState::set_if_neq(&mut next_state, GameState::LoadTable);
        crate::debug_log!("Rename cancelled");
    }
}

/// 处理暂停菜单按钮交互
pub fn handle_pause_menu_interactions(
    mut commands: Commands,
    mut interaction_query: PauseMenuInteractionQuery,
    mut next_state: ResMut<NextState<GameState>>,
    mut pause_manager: ResMut<PauseManager>,
    mut loaded_game_state: ResMut<LoadedGameState>,
    mut save_load_ui_state: ResMut<SaveLoadUiState>,
    settings_overlay: SettingsOverlayResourceParams,
) {
    for (
        interaction,
        mut color,
        resume_btn,
        save_btn,
        load_btn,
        settings_btn,
        menu_btn,
        esc_btn,
        q_btn,
    ) in &mut interaction_query
    {
        match *interaction {
            Interaction::Pressed => {
                if resume_btn.is_some() || esc_btn.is_some() {
                    // 继续游戏
                    NextState::set_if_neq(&mut next_state, GameState::Playing);
                    crate::debug_log!("Resume game");
                } else if save_btn.is_some() {
                    // 进入保存对话框
                    NextState::set_if_neq(&mut next_state, GameState::SaveDialog);
                    crate::debug_log!("Open save dialog");
                } else if load_btn.is_some() {
                    // 进入加载表格，记录来源状态
                    loaded_game_state.previous_state = Some(GameState::Paused);
                    save_load_ui_state.pending_load_index = None;
                    save_load_ui_state.error_message.clear();
                    if !save_load_ui_state.is_busy {
                        save_load_ui_state.status_message.clear();
                    }
                    NextState::set_if_neq(&mut next_state, GameState::LoadTable);
                    crate::debug_log!("Open load table from pause menu");
                } else if settings_btn.is_some() {
                    crate::systems::settings_ui::open_settings_overlay_from_resources(
                        &mut commands,
                        settings_overlay.game_assets.as_deref(),
                        settings_overlay.audio_settings.as_deref(),
                        &settings_overlay.existing_settings,
                    );
                    crate::debug_log!("Open settings from pause menu");
                } else if menu_btn.is_some() || q_btn.is_some() {
                    // 返回主菜单
                    pause_manager.resume_game(); // Clear paused snapshot state
                    save_load_ui_state.pending_load_index = None;
                    save_load_ui_state.is_busy = false;
                    NextState::set_if_neq(&mut next_state, GameState::Menu);
                    crate::debug_log!("Return to main menu");
                }
                *color = BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.9));
            }
            Interaction::Hovered => {
                if resume_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.5, 0.25, 0.9));
                } else if save_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.25, 0.5, 0.9));
                } else if load_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.25, 0.5, 0.25, 0.9));
                } else if settings_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.28, 0.22, 0.16, 0.95));
                } else if menu_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.5, 0.25, 0.25, 0.9));
                } else if esc_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.3, 0.6, 0.3, 0.9));
                } else if q_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.6, 0.3, 0.3, 0.9));
                }
            }
            Interaction::None => {
                if resume_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8));
                } else if save_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.15, 0.3, 0.8));
                } else if load_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.15, 0.3, 0.15, 0.8));
                } else if settings_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.18, 0.15, 0.12, 0.85));
                } else if menu_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.3, 0.15, 0.15, 0.8));
                } else if esc_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.2, 0.4, 0.2, 0.8));
                } else if q_btn.is_some() {
                    *color = BackgroundColor(Color::srgba(0.4, 0.2, 0.2, 0.8));
                }
            }
        }
    }
}

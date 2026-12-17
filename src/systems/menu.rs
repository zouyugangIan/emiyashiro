//! 主菜单系统
//!
//! 包含主菜单界面的创建、交互处理和动画效果。

use crate::systems::{
    save::{Autosaves, resume_snapshot},
    sky_level::StageSelection,
};
use crate::{
    components::*, resources::*, states::*, systems::settings_ui::MenuSettingsButton,
    systems::text_constants::MainMenuText, systems::ui::LoadButton,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::widget::NodeImageMode;

const MENU_WIDTH: f32 = 34.0;
const GOLD: Color = Color::srgb_u8(230, 192, 129);
const EDGE: Color = Color::srgb_u8(80, 110, 127);
const SURFACE: Color = Color::srgb_u8(19, 35, 51);
const ACTIVE: Color = Color::srgb_u8(37, 66, 81);

type StartButtonInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Has<PracticeButton>,
        Has<OnlineButton>,
    ),
    (
        Changed<Interaction>,
        Or<(With<StartButton>, With<PracticeButton>, With<OnlineButton>)>,
    ),
>;

type LoadButtonInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static mut BackgroundColor),
    (Changed<Interaction>, With<LoadButton>),
>;

type MenuSettingsButtonInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static mut BackgroundColor),
    (Changed<Interaction>, With<MenuSettingsButton>),
>;

fn fullscreen_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        top: Val::Px(0.0),
        left: Val::Px(0.0),
        ..default()
    }
}

fn cover_layer(z: i32, alpha: f32) -> impl Bundle {
    (
        MenuUI,
        Node {
            // Auto 在内容区内等比缩放。为左侧菜单留出空间，不裁切原图。
            padding: UiRect::left(Val::Percent(MENU_WIDTH)),
            ..fullscreen_node()
        },
        ZIndex(z),
        ImageNode {
            image_mode: NodeImageMode::Auto,
            color: Color::WHITE.with_alpha(alpha),
            ..default()
        },
    )
}

fn menu_button_node(width: f32, height: f32) -> Node {
    Node {
        width: Val::Px(width),
        height: Val::Px(height),
        border: UiRect::all(Val::Px(1.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        margin: UiRect::all(Val::Px(5.0)),
        ..default()
    }
}

#[derive(Component)]
pub struct StageLabel;

#[derive(Component)]
pub struct StageStep(i32);

#[derive(Component)]
pub struct ContinueRun;

#[derive(Component)]
pub struct PracticeButton;

#[derive(Component)]
pub struct OnlineButton;

pub fn select_stage(
    mut choice: ResMut<StageSelection>,
    mut labels: Query<&mut Text, With<StageLabel>>,
    steps: Query<(&Interaction, &StageStep), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Query<(), With<crate::systems::settings_ui::SettingsOverlayRoot>>,
) {
    if settings.is_empty() {
        let step = steps
            .iter()
            .find(|(i, _)| **i == Interaction::Pressed)
            .map(|(_, step)| step.0)
            .unwrap_or_else(|| {
                i32::from(keys.just_pressed(KeyCode::ArrowRight))
                    - i32::from(keys.just_pressed(KeyCode::ArrowLeft))
            });
        if step != 0 {
            let index = (choice.0.number() as i32 - 1 + step).rem_euclid(Stage::ALL.len() as i32);
            choice.0 = Stage::ALL[index as usize];
        }
    }
    for mut label in &mut labels {
        if choice.is_changed() || label.is_added() {
            **label = format!("{:02}  /  {}", choice.0.number(), choice.0.spec().title);
        }
    }
}

pub fn continue_run(
    buttons: Query<&Interaction, (With<ContinueRun>, Changed<Interaction>)>,
    saves: Res<SaveManager>,
    queue: Res<Autosaves>,
    mut loaded: ResMut<crate::systems::ui::LoadedGameState>,
    mut pause: ResMut<PauseManager>,
    mut next: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed)
        && let Some(snapshot) = resume_snapshot(&saves, Some(&queue))
    {
        loaded.state = Some(snapshot.clone());
        loaded.should_restore = true;
        pause.clear_pause_state();
        next.set(GameState::Playing);
    }
}

/// 创建主菜单，封面与前景共用全窗口布局。
pub fn setup_menu(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    camera_query: Query<Entity, With<Camera2d>>,
    saves: Option<Res<SaveManager>>,
    queue: Option<Res<Autosaves>>,
    server: Option<Res<AssetServer>>,
) {
    if camera_query.is_empty() {
        commands.spawn(Camera2d);
    }

    commands.spawn((
        MenuUI,
        fullscreen_node(),
        ZIndex(-1),
        BackgroundGradient::from(LinearGradient::to_right(vec![
            Color::srgb_u8(9, 15, 28).into(),
            Color::srgb_u8(27, 42, 59).into(),
            Color::srgb_u8(11, 16, 29).into(),
        ])),
    ));
    commands.spawn((
        MenuUI,
        ZIndex(3),
        crate::systems::ui::autosave_notice(game_assets.as_deref(), true),
    ));
    commands.spawn((cover_layer(0, 1.0), CoverImage1));
    commands.spawn((cover_layer(1, 0.0), CoverImage2, CoverFadeState::default()));

    let label = |text: &'static str, size, color| {
        let mut font = TextFont {
            font_size: FontSize::Px(size),
            ..default()
        };
        if let Some(assets) = &game_assets {
            font.font = assets.font.clone().into();
        } else if let Some(server) = &server {
            font.font = server
                .load::<Font>(crate::asset_paths::FONT_FIRA_SANS)
                .into();
        }
        (Text::new(text), font, TextColor(color))
    };

    commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                padding: UiRect::right(Val::Percent(100.0 - MENU_WIDTH)),
                ..fullscreen_node()
            },
            ZIndex(2),
            MenuUI,
        ))
        .with_children(|parent| {
            parent.spawn((
                label(MainMenuText::TITLE, 30.0, Color::srgb_u8(242, 236, 218)),
                TextLayout::justify(Justify::Center),
            ));
            parent.spawn((
                label(MainMenuText::SUBTITLE, 16.0, GOLD),
                Node {
                    margin: UiRect::vertical(Val::Px(10.0)),
                    ..default()
                },
            ));

            parent
                .spawn(Node {
                    width: Val::Px(260.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|row| {
                    let arrow = |step, glyph| {
                        (
                            Button,
                            StageStep(step),
                            menu_button_node(32., 32.),
                            BorderColor::all(EDGE),
                            BackgroundColor(SURFACE),
                            children![label(glyph, 18., GOLD)],
                        )
                    };
                    row.spawn(arrow(-1, "<"));
                    row.spawn((StageLabel, label("", 16., Color::WHITE)));
                    row.spawn(arrow(1, ">"));
                });
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    margin: UiRect::vertical(Val::Px(6.0)),
                    ..default()
                })
                .with_children(|buttons| {
                    let action = |name, primary| {
                        (
                            Button,
                            menu_button_node(250., if primary { 46. } else { 38. }),
                            BorderColor::all(if primary { GOLD } else { EDGE }),
                            BackgroundColor(if primary { ACTIVE } else { SURFACE }),
                            children![label(
                                name,
                                if primary { 21. } else { 18. },
                                if primary { GOLD } else { Color::WHITE }
                            )],
                        )
                    };
                    buttons.spawn((StartButton, action(MainMenuText::START_GAME, true)));
                    buttons.spawn((PracticeButton, action("B   /   Boss Practice", false)));
                    if let Some(progress) = saves
                        .as_ref()
                        .and_then(|s| resume_snapshot(s, queue.as_deref()))
                        .and_then(|s| s.campaign.as_ref())
                    {
                        let mut caption = label("Continue", 17., GOLD);
                        caption.0 = Text::new(format!(
                            "Continue  /  {} · {}",
                            progress.stage.spec().title,
                            progress.checkpoint_id + 1
                        ));
                        buttons.spawn((
                            Button,
                            ContinueRun,
                            menu_button_node(250., 38.),
                            BorderColor::all(EDGE),
                            BackgroundColor(SURFACE),
                            children![caption],
                        ));
                    }
                    buttons.spawn((LoadButton, action(MainMenuText::LOAD_GAME, false)));
                    buttons.spawn((OnlineButton, action("Online Preview", false)));
                    buttons.spawn((MenuSettingsButton, action(MainMenuText::SETTINGS, false)));
                });

            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    margin: UiRect::vertical(Val::Px(5.0)),
                    ..default()
                })
                .with_children(|buttons| {
                    for (character, name) in [
                        (CharacterType::Shirou, "Shirou"),
                        (CharacterType::Sakura, "Sakura"),
                    ] {
                        buttons.spawn((
                            Button,
                            CharacterSelectButton::new(character),
                            menu_button_node(120.0, 40.0),
                            BorderColor::all(EDGE),
                            BackgroundColor(SURFACE),
                            children![label(name, 18.0, Color::WHITE)],
                        ));
                    }
                });
        });
}

#[derive(SystemParam)]
pub struct NewRun<'w> {
    loaded: ResMut<'w, crate::systems::ui::LoadedGameState>,
    save_ui: Option<ResMut<'w, crate::systems::ui::SaveLoadUiState>>,
    stats: ResMut<'w, GameStats>,
    pause: ResMut<'w, PauseManager>,
    level: Option<ResMut<'w, SkyLevelRuntime>>,
}

/// A practice run starts with the same clean slate as a new campaign.
/// Keep Continue independent of both and ignore shortcuts under a modal.
pub fn handle_start_button(
    mut commands: Commands,
    mut buttons: StartButtonInteractionQuery,
    mut next: ResMut<NextState<GameState>>,
    mut run: NewRun,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    settings: Query<(), With<crate::systems::settings_ui::SettingsOverlayRoot>>,
) {
    if !settings.is_empty() || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let mut online = false;
    let mut choice = keys.as_ref().and_then(|keys| {
        if keys.just_pressed(KeyCode::KeyB) {
            Some(true)
        } else {
            keys.just_pressed(KeyCode::Enter).then_some(false)
        }
    });
    for (interaction, mut color, practice, is_online) in &mut buttons {
        color.0 = match *interaction {
            Interaction::Pressed => {
                choice = Some(practice);
                online = is_online;
                Color::srgba(0.1, 0.1, 0.1, 0.8)
            }
            Interaction::Hovered => Color::srgba(0.3, 0.3, 0.3, 0.8),
            Interaction::None if practice || is_online => SURFACE,
            Interaction::None => ACTIVE,
        };
    }
    let Some(practice) = choice else { return };
    if let Some(level) = run.level.as_deref_mut() {
        level.boss_practice = practice;
    } else if practice {
        return;
    }
    if online {
        commands.insert_resource(crate::systems::network::OnlineRun);
    }
    *run.loaded = default();
    *run.stats = default();
    run.pause.clear_pause_state();
    if let Some(ui) = run.save_ui.as_deref_mut() {
        *ui = default();
    }
    NextState::set_if_neq(&mut next, GameState::Playing);
}

/// 打开设置浮层（主菜单）
pub fn handle_menu_settings_button(
    mut commands: Commands,
    mut interaction_query: MenuSettingsButtonInteractionQuery,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Option<Res<AudioSettings>>,
    existing_settings: Query<(), With<crate::systems::settings_ui::SettingsOverlayRoot>>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                crate::systems::settings_ui::open_settings_overlay_from_resources(
                    &mut commands,
                    game_assets.as_deref(),
                    audio_settings.as_deref(),
                    &existing_settings,
                );
                *color = BackgroundColor(Color::srgba(0.22, 0.18, 0.14, 0.95));
            }
            Interaction::Hovered => {
                *color = BackgroundColor(ACTIVE);
            }
            Interaction::None => {
                *color = BackgroundColor(SURFACE);
            }
        }
    }
}

/// 处理加载按钮点击
pub fn handle_load_button(
    mut interaction_query: LoadButtonInteractionQuery,
    mut next_state: ResMut<NextState<GameState>>,
    save_file_manager: Res<SaveFileManager>,
    mut loaded_game_state: ResMut<crate::systems::ui::LoadedGameState>,
    mut save_load_ui_state: Option<ResMut<crate::systems::ui::SaveLoadUiState>>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgba(0.05, 0.1, 0.05, 0.8));

                crate::debug_log!("📂 Opening load interface from main menu");
                crate::debug_log!("   Available saves: {}", save_file_manager.save_files.len());

                // 记录来源状态
                loaded_game_state.previous_state = Some(GameState::Menu);
                if let Some(ref mut save_ui) = save_load_ui_state {
                    save_ui.error_message.clear();
                    if !save_ui.is_busy {
                        save_ui.status_message.clear();
                    }
                }
                NextState::set_if_neq(&mut next_state, GameState::LoadTable);
            }
            Interaction::Hovered => {
                *color = BackgroundColor(ACTIVE);
            }
            Interaction::None => {
                *color = BackgroundColor(SURFACE);
            }
        }
    }
}

/// 处理角色选择按钮
pub fn handle_character_select(
    changed: Query<(&Interaction, &CharacterSelectButton), Changed<Interaction>>,
    mut buttons: Query<(
        &Interaction,
        &CharacterSelectButton,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut selection: ResMut<CharacterSelection>,
) {
    for (interaction, button) in &changed {
        if *interaction == Interaction::Pressed
            && selection.selected_character != button.character_type
        {
            selection.selected_character = button.character_type.clone();
        }
    }
    if changed.is_empty() && !selection.is_changed() {
        return;
    }
    for (interaction, button, mut color, mut border) in &mut buttons {
        let selected = selection.selected_character == button.character_type;
        color.set_if_neq(BackgroundColor(
            if selected || *interaction == Interaction::Hovered {
                ACTIVE
            } else {
                SURFACE
            },
        ));
        border.set_if_neq(BorderColor::all(if selected { GOLD } else { EDGE }));
    }
}

fn show_cover(mut node: Mut<ImageNode>, handle: &Handle<Image>, alpha: f32) {
    if node.image != *handle {
        node.image = handle.clone();
    }
    if node.color.alpha() != alpha {
        node.color.set_alpha(alpha);
    }
}

/// 两张图的可见范围可能不同，淡入时也要淡出底层，避免切换时边缘突然消失。
pub fn cover_fade_animation(
    game_assets: Option<ResMut<GameAssets>>,
    images: Res<Assets<Image>>,
    server: Option<Res<AssetServer>>,
    base: Single<&mut ImageNode, (With<CoverImage1>, Without<CoverImage2>)>,
    overlay: Single<(&mut ImageNode, &mut CoverFadeState), With<CoverImage2>>,
    time: Res<Time>,
) {
    let Some(mut assets) = game_assets else {
        return;
    };
    let (mut top, mut fade) = overlay.into_inner();
    let Some(current) =
        assets.loaded_cover_from(assets.current_cover_index, &images, server.as_deref())
    else {
        return;
    };

    if current != assets.current_cover_index {
        assets.current_cover_index = current;
        *fade = CoverFadeState::default();
    }

    // 淡入开始后锁定目标，避免其他图片加载完成时突然跳图。
    let start = fade.next_index.unwrap_or(current + 1);
    let next = assets
        .loaded_cover_from(start, &images, server.as_deref())
        .filter(|&i| i != current);
    if fade.next_index.is_some() && fade.next_index != next {
        *fade = CoverFadeState::default();
    }

    let mut alpha = 0.0;
    if let Some(next) = next {
        alpha = fade.advance(time.delta_secs());
        if alpha >= 1.0 {
            assets.current_cover_index = next;
            *fade = CoverFadeState::default();
            alpha = 0.0;
        } else if alpha > 0.0 {
            fade.next_index = Some(next);
        }
        show_cover(top, &assets.cover_textures[next], alpha);
    } else if top.color.alpha() != 0.0 {
        top.color.set_alpha(0.0);
    }
    show_cover(
        base.into_inner(),
        &assets.cover_textures[assets.current_cover_index],
        1.0 - alpha * alpha,
    );
}

/// 清理菜单界面
pub fn cleanup_menu(mut commands: Commands, menu_query: Query<Entity, With<MenuUI>>) {
    for entity in &menu_query {
        commands.entity(entity).despawn();
    }
}

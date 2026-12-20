//! 设置界面（主菜单 / 暂停菜单共用的音频等选项）

use super::input::controls::{CombatSettings, Layout, Shake};
use crate::resources::{AudioSettings, GameAssets};
use crate::systems::text_constants::SettingsMenuText;
use bevy::prelude::*;

pub mod keyboard;
pub mod mixer;
pub use mixer::{
    VolumeBarFill, VolumeControlState, VolumeDownButton, VolumeIconButton, VolumeIconImage,
    VolumePercentText, VolumeUpButton, handle_volume_control_interactions,
    update_volume_control_display,
};

/// 设置浮层根节点（覆盖在当前界面上方）
#[derive(Component)]
pub struct SettingsOverlayRoot;

#[derive(Component)]
pub struct SettingsBackButton;

#[derive(Component)]
pub struct MenuSettingsButton;

#[derive(Component)]
pub struct SettingsPanelTitle;

mod palette {
    use bevy::prelude::Color;

    pub const OVERLAY: Color = Color::srgba(0.02, 0.02, 0.04, 0.72);
    pub const PANEL: Color = Color::srgba(0.07, 0.075, 0.09, 0.97);
    pub const PANEL_BORDER: Color = Color::srgba(0.95, 0.74, 0.42, 0.36);
    pub const SECTION: Color = Color::srgba(0.10, 0.105, 0.13, 0.86);
    pub const SECTION_BORDER: Color = Color::srgba(0.50, 0.54, 0.62, 0.28);
    pub const TITLE: Color = Color::srgba(0.95, 0.92, 0.86, 1.0);
    pub const LABEL: Color = Color::srgba(0.78, 0.78, 0.84, 0.96);
    pub const MUTED_LABEL: Color = Color::srgba(0.58, 0.60, 0.67, 0.92);
    pub const BTN_IDLE: Color = Color::srgba(0.13, 0.14, 0.18, 0.94);
    pub const BTN_PRESS: Color = Color::srgba(0.35, 0.24, 0.16, 0.98);
    pub const BTN_BORDER_IDLE: Color = Color::srgba(0.72, 0.58, 0.36, 0.32);
    pub const TRACK: Color = Color::srgba(0.08, 0.09, 0.12, 0.95);
    pub const FILL: Color = Color::srgba(0.95, 0.63, 0.24, 0.96);
    pub const PERCENT: Color = Color::srgba(0.91, 0.90, 0.94, 0.96);
    pub const BACK_IDLE: Color = Color::srgba(0.11, 0.12, 0.15, 0.92);
    pub const BACK_HOVER: Color = Color::srgba(0.22, 0.18, 0.13, 0.96);
}

pub fn open_settings_overlay_from_resources(
    commands: &mut Commands,
    game_assets: Option<&GameAssets>,
    audio_settings: Option<&AudioSettings>,
    existing: &Query<(), With<SettingsOverlayRoot>>,
) {
    let font = game_assets
        .map(|assets| assets.font.clone())
        .unwrap_or_default();
    let volume_icon = game_assets
        .map(|assets| assets.volume_icon.clone())
        .unwrap_or_default();
    let volume_muted_icon = game_assets
        .map(|assets| assets.volume_muted_icon.clone())
        .unwrap_or_default();
    let defaults = AudioSettings::default();
    let mix = audio_settings.unwrap_or(&defaults);

    open_settings_overlay(
        commands,
        font,
        volume_icon,
        volume_muted_icon,
        mix,
        existing,
    );
}

pub fn open_settings_overlay(
    commands: &mut Commands,
    font: Handle<Font>,
    volume_icon: Handle<Image>,
    volume_muted_icon: Handle<Image>,
    mix: &AudioSettings,
    existing: &Query<(), With<SettingsOverlayRoot>>,
) {
    if !existing.is_empty() {
        return;
    }

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(palette::OVERLAY),
            ZIndex(20),
            SettingsOverlayRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(460.0),
                    min_width: Val::Px(320.0),
                    max_width: Val::Px(460.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    padding: UiRect::axes(Val::Px(30.0), Val::Px(26.0)),
                    row_gap: Val::Px(20.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(palette::PANEL),
                BorderColor::all(palette::PANEL_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(SettingsMenuText::TITLE),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(30.0),
                        ..default()
                    },
                    TextColor(palette::TITLE),
                    SettingsPanelTitle,
                ));

                panel.spawn((
                    Text::new(SettingsMenuText::AUDIO_SECTION),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(palette::MUTED_LABEL),
                ));

                mixer::panel(panel, font.clone(), volume_icon, volume_muted_icon, mix);

                for option in [CombatOption::Keys, CombatOption::Shake] {
                    panel.spawn((
                        Button,
                        option,
                        Node {
                            height: Val::Px(40.),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BorderColor::all(palette::BTN_BORDER_IDLE),
                        BackgroundColor(palette::BTN_IDLE),
                        children![(
                            Text::default(),
                            TextFont {
                                font: font.clone().into(),
                                font_size: FontSize::Px(16.),
                                ..default()
                            },
                            TextColor(palette::TITLE),
                        )],
                    ));
                }
                panel.spawn((
                    CombatHelp,
                    Text::default(),
                    TextFont {
                        font: font.clone().into(),
                        font_size: FontSize::Px(15.),
                        ..default()
                    },
                    TextColor(palette::LABEL),
                ));

                panel
                    .spawn((
                        Button,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(44.0),
                            margin: UiRect::top(Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(palette::BACK_IDLE),
                        BorderColor::all(palette::BTN_BORDER_IDLE),
                        SettingsBackButton,
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(SettingsMenuText::BACK),
                            TextFont {
                                font: font.clone().into(),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(palette::TITLE),
                        ));
                    });
            });
            keyboard::panel(root, font);
        });
}

fn despawn_settings_overlays(commands: &mut Commands, overlays: impl IntoIterator<Item = Entity>) {
    for entity in overlays {
        commands.entity(entity).despawn();
    }
}

pub fn cleanup_settings_overlay(
    mut commands: Commands,
    overlay_query: Query<Entity, With<SettingsOverlayRoot>>,
) {
    despawn_settings_overlays(&mut commands, overlay_query.iter());
}

pub fn close_settings_overlay_on_escape(
    editors: Query<&keyboard::Editor>,
    pads: Query<&Gamepad>,
    mut keyboard_input: ResMut<ButtonInput<KeyCode>>,
    mut commands: Commands,
    overlay_query: Query<Entity, With<SettingsOverlayRoot>>,
) {
    if (keyboard_input.just_pressed(KeyCode::Escape)
        || pads
            .iter()
            .next()
            .is_some_and(|p| p.just_pressed(GamepadButton::East)))
        && !overlay_query.is_empty()
        && !editors.iter().any(|e| e.listening.is_some())
    {
        // Pause input runs later in the same frame. Close only this layer.
        keyboard_input.clear_just_pressed(KeyCode::Escape);
        despawn_settings_overlays(&mut commands, overlay_query.iter());
    }
}

type SettingsBackInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static mut BackgroundColor),
    (Changed<Interaction>, With<SettingsBackButton>),
>;

pub fn handle_settings_back_button(
    mut interaction_query: SettingsBackInteractionQuery,
    mut commands: Commands,
    overlay_query: Query<Entity, With<SettingsOverlayRoot>>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                despawn_settings_overlays(&mut commands, overlay_query.iter());
            }
            Interaction::Hovered => {
                *color = BackgroundColor(palette::BACK_HOVER);
            }
            Interaction::None => {
                *color = BackgroundColor(palette::BACK_IDLE);
            }
        }
    }
}

#[derive(Component)]
pub enum CombatOption {
    Keys,
    Shake,
}

#[derive(Component)]
pub struct CombatHelp;

pub fn combat_options(
    mut options: Query<(
        &CombatOption,
        Ref<Interaction>,
        &Children,
        &mut BackgroundColor,
    )>,
    mut labels: Query<&mut Text, Without<CombatHelp>>,
    mut help: Query<&mut Text, With<CombatHelp>>,
    mut settings: ResMut<CombatSettings>,
) {
    for (option, interaction, children, mut color) in &mut options {
        if interaction.is_changed() {
            color.0 = match *interaction {
                Interaction::None => palette::BTN_IDLE,
                Interaction::Hovered => palette::BACK_HOVER,
                Interaction::Pressed => palette::BTN_PRESS,
            };
            if *interaction == Interaction::Pressed {
                match option {
                    CombatOption::Keys => {
                        settings.layout = match settings.layout {
                            Layout::Standard => Layout::Mirror,
                            Layout::Mirror => Layout::Classic,
                            Layout::Classic => Layout::Custom,
                            Layout::Custom => Layout::Standard,
                        }
                    }
                    CombatOption::Shake => {
                        settings.shake = match settings.shake {
                            Shake::Full => Shake::Reduced,
                            Shake::Reduced => Shake::Off,
                            Shake::Off => Shake::Full,
                        }
                    }
                }
            }
        }
        let label = match option {
            CombatOption::Keys => match settings.layout {
                Layout::Standard => "Controls     Standard   /   J K L      >",
                Layout::Mirror => "Controls     Mirror   /   Z X C      >",
                Layout::Custom => "Controls     Custom      >",
                Layout::Classic => "Controls     Classic   /   J K X      >",
            },
            CombatOption::Shake => match settings.shake {
                Shake::Full => "Camera shake     Full      >",
                Shake::Reduced => "Camera shake     Reduced      >",
                Shake::Off => "Camera shake     Off      >",
            },
        };
        if let Ok(mut text) = labels.get_mut(children[0])
            && text.as_str() != label
        {
            **text = label.into();
        }
    }
    for mut text in &mut help {
        let hint = match settings.layout {
            Layout::Standard => {
                "J Light    K Heavy    L Ranged    Shift Step\nDown + K Launch / Dive    U Release    I Ultimate"
            }
            Layout::Mirror => {
                "Z Light    X Heavy    C Ranged    Shift Step\nDown + X Launch / Dive    F Release    G Ultimate"
            }
            Layout::Custom => "Down + Heavy   Launch / Dive\nStep + Ranged   Shadow Slash",
            Layout::Classic => {
                "J / Z / L Light    K Heavy    X Ranged    Ctrl + V Release\nDown + K Ultimate    Y U I O P Select move"
            }
        };
        if text.as_str() != hint {
            **text = hint.into();
        }
    }
}

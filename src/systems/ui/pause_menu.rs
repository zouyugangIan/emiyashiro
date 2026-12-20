use super::{LoadedGameState, SaveLoadUiState};
use crate::{
    components::{PracticeStart, SkyLevelRuntime},
    resources::{AudioSettings, GameAssets, PauseManager},
    states::GameState,
    systems::{settings_ui, text_constants::PauseMenuText},
};
use bevy::{ecs::system::SystemParam, prelude::*};

#[derive(Component)]
pub struct PauseMenuRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PauseAction {
    Resume,
    Restart,
    SwitchPracticePhase,
    Save,
    Load,
    Settings,
    Menu,
}

const PANEL: Color = Color::srgb_u8(19, 35, 51);
const GOLD: Color = Color::srgb_u8(240, 202, 139);
const ACTIVE: Color = Color::srgb_u8(37, 66, 81);

pub fn setup_pause_menu(
    mut commands: Commands,
    input: crate::systems::input::MenuInput,
    assets: Option<Res<GameAssets>>,
    level: Option<Res<SkyLevelRuntime>>,
    online: Option<Res<crate::systems::network::OnlineRun>>,
    mut ui: Option<ResMut<SaveLoadUiState>>,
) {
    let pad = input.pad_prompts();
    let ascent = level.as_ref().is_some_and(|l| l.ascent.is_some());
    let practice = level.as_ref().is_some_and(|l| l.boss_practice.is_some());
    let font = |size| TextFont {
        font: assets
            .as_ref()
            .map(|a| a.font.clone().into())
            .unwrap_or_default(),
        font_size: FontSize::Px(size),
        ..default()
    };
    commands
        .spawn((
            PauseMenuRoot,
            Node {
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                position_type: PositionType::Absolute,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.03, 0.07, 0.75)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(10.),
                    padding: UiRect::all(Val::Px(24.)),
                    border: UiRect::top(Val::Px(3.)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(GOLD),
            ))
            .with_children(|panel| {
                panel.spawn((Text::new(PauseMenuText::TITLE), font(30.), TextColor(GOLD)));
                if let Some(ui) = ui.as_deref_mut()
                    && !ui.status_message.is_empty()
                {
                    panel.spawn((
                        Text::new(std::mem::take(&mut ui.status_message)),
                        font(16.),
                        TextColor(GOLD),
                    ));
                }
                if ascent || practice || online.is_some() {
                    panel.spawn((
                        Text::new(if ascent {
                            "Cinder Rise   /   Campaign unchanged"
                        } else if practice {
                            "Practice   /   Campaign unchanged"
                        } else {
                            "Online preview   /   No saves"
                        }),
                        font(16.),
                        TextColor(Color::WHITE),
                    ));
                }
                let mut button = |action, label: &'static str| {
                    panel.spawn((
                        Button,
                        action,
                        Node {
                            width: Val::Px(256.),
                            height: Val::Px(42.),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BorderColor::all(if action == PauseAction::Resume {
                            GOLD
                        } else {
                            Color::srgb_u8(80, 110, 127)
                        }),
                        BackgroundColor(PANEL),
                        children![(Text::new(label), font(18.), TextColor(Color::WHITE))],
                    ));
                };
                button(
                    PauseAction::Resume,
                    if pad {
                        "Start   /   Resume"
                    } else {
                        "Esc   /   Resume"
                    },
                );
                if ascent {
                    if level.as_ref().is_some_and(|l| l.ready()) {
                        button(
                            PauseAction::Restart,
                            if pad {
                                "North   /   Retry section"
                            } else {
                                "R   /   Retry section"
                            },
                        );
                    }
                } else if practice {
                    if let Some(start) = level
                        .as_ref()
                        .filter(|l| l.ready())
                        .and_then(|l| l.boss_practice)
                    {
                        button(
                            PauseAction::Restart,
                            if pad {
                                "North   /   Restart fight"
                            } else {
                                "R   /   Restart fight"
                            },
                        );
                        button(
                            PauseAction::SwitchPracticePhase,
                            match start {
                                PracticeStart::Full if pad => "West   /   Start at Phase II",
                                PracticeStart::PhaseTwo if pad => "West   /   Start full fight",
                                PracticeStart::Full => "P   /   Start at Phase II",
                                PracticeStart::PhaseTwo => "P   /   Start full fight",
                            },
                        );
                    }
                } else if online.is_none() {
                    if level.as_ref().is_none_or(|l| l.can_save()) {
                        button(PauseAction::Save, PauseMenuText::SAVE_GAME);
                    }
                    button(PauseAction::Load, PauseMenuText::LOAD_GAME);
                }
                button(PauseAction::Settings, PauseMenuText::SETTINGS);
                button(
                    PauseAction::Menu,
                    if online.is_some() {
                        if pad {
                            "Select   /   Disconnect"
                        } else {
                            "Q   /   Disconnect to Menu"
                        }
                    } else {
                        if pad {
                            "Select   /   Main Menu"
                        } else {
                            "Q   /   Main Menu"
                        }
                    },
                );
            });
        });
}

pub fn cleanup_pause_menu(mut commands: Commands, roots: Query<Entity, With<PauseMenuRoot>>) {
    for root in &roots {
        commands.entity(root).despawn();
    }
}

#[derive(SystemParam)]
pub struct SettingsOverlayResourceParams<'w, 's> {
    input: crate::systems::input::MenuInput<'w, 's>,
    game_assets: Option<Res<'w, GameAssets>>,
    audio_settings: Option<Res<'w, AudioSettings>>,
    existing_settings: Query<'w, 's, (), With<settings_ui::SettingsOverlayRoot>>,
}

pub fn handle_pause_menu_interactions(
    mut commands: Commands,
    mut buttons: Query<(&Interaction, &PauseAction, &mut BackgroundColor), Changed<Interaction>>,
    mut next: ResMut<NextState<GameState>>,
    mut pause: ResMut<PauseManager>,
    (mut loaded, mut ui): (ResMut<LoadedGameState>, ResMut<SaveLoadUiState>),
    overlay: SettingsOverlayResourceParams,
    mut level: Option<ResMut<SkyLevelRuntime>>,
) {
    if !overlay.existing_settings.is_empty() || !matches!(*next, NextState::Unchanged) {
        return;
    }
    let mut switch = overlay.input.edge(KeyCode::KeyP, GamepadButton::West);
    for (interaction, action, mut color) in &mut buttons {
        color.0 = if *interaction == Interaction::None {
            PANEL
        } else {
            ACTIVE
        };
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            PauseAction::Resume => NextState::set_if_neq(&mut next, GameState::Playing),
            PauseAction::SwitchPracticePhase => switch = true,
            PauseAction::Restart => {
                pause.clear_pause_state();
                NextState::set_if_neq(&mut next, GameState::Reviving);
            }
            PauseAction::Save => NextState::set_if_neq(&mut next, GameState::SaveDialog),
            PauseAction::Load => {
                loaded.previous_state = Some(GameState::Paused);
                ui.error_message.clear();
                if !ui.is_busy {
                    ui.status_message.clear();
                }
                NextState::set_if_neq(&mut next, GameState::LoadTable);
            }
            PauseAction::Settings => settings_ui::open_settings_overlay_from_resources(
                &mut commands,
                overlay.game_assets.as_deref(),
                overlay.audio_settings.as_deref(),
                &overlay.existing_settings,
            ),
            PauseAction::Menu => {
                pause.clear_pause_state();
                NextState::set_if_neq(&mut next, GameState::Menu);
            }
        }
    }
    if switch
        && matches!(*next, NextState::Unchanged)
        && let Some(start) = level
            .as_deref_mut()
            .filter(|l| l.ready())
            .and_then(|l| l.boss_practice.as_mut())
    {
        *start = match start {
            PracticeStart::Full => PracticeStart::PhaseTwo,
            PracticeStart::PhaseTwo => PracticeStart::Full,
        };
        pause.clear_pause_state();
        NextState::set_if_neq(&mut next, GameState::Reviving);
    }
}

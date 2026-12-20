//! Click a row to arm it. The editor belongs to the overlay, so closing or
//! rebuilding the menu can never leave an invisible key capture running.
use super::{CombatSettings, Layout, palette};
use crate::systems::input::bindings::Binding;
use bevy::prelude::*;

#[derive(Component, Default)]
pub struct Editor {
    pub(super) listening: Option<Binding>,
    unsupported: bool,
    save_failed: bool,
}

#[derive(Component)]
pub struct KeyButton(Option<Binding>);
#[derive(Component)]
pub struct KeyLabel(Binding);
#[derive(Component)]
pub struct Prompt;

pub(super) fn panel(root: &mut ChildSpawnerCommands, font: Handle<Font>) {
    let label = |s: &str, size, color| {
        (
            Text::new(s),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )
    };
    root.spawn((
        Editor::default(),
        Node {
            width: px(402),
            padding: UiRect::all(px(24)),
            margin: UiRect::left(px(16)),
            row_gap: px(6),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(palette::PANEL),
        BorderColor::all(palette::PANEL_BORDER),
    ))
    .with_children(|panel| {
        panel.spawn(label("Custom keyboard", 25., palette::TITLE));
        panel.spawn((
            Prompt,
            label("", 15., palette::PERCENT),
            Node {
                min_height: px(42),
                ..default()
            },
        ));
        for action in Binding::ALL.into_iter().map(Some).chain([None]) {
            panel
                .spawn((
                    Button,
                    KeyButton(action),
                    Node {
                        height: px(34),
                        padding: UiRect::horizontal(px(14)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    BackgroundColor(palette::BTN_IDLE),
                ))
                .with_children(|button| {
                    if let Some(action) = action {
                        button.spawn(label(action.label(), 16., palette::LABEL));
                        button.spawn((KeyLabel(action), label("", 16., palette::TITLE)));
                    } else {
                        button.spawn(label(
                            "Reset custom keys to Standard",
                            15.,
                            palette::PERCENT,
                        ));
                    }
                });
        }
    });
}

pub fn edit(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut settings: ResMut<CombatSettings>,
    mut editors: Query<&mut Editor>,
    mut buttons: Query<(&KeyButton, Ref<Interaction>, &mut BackgroundColor)>,
    mut labels: Query<(&KeyLabel, &mut Text), Without<Prompt>>,
    mut prompts: Query<&mut Text, With<Prompt>>,
) {
    let Ok(mut editor) = editors.single_mut() else {
        return;
    };
    for (button, interaction, _) in &buttons {
        if interaction.is_changed() && *interaction == Interaction::Pressed {
            editor.listening = button.0;
            editor.unsupported = false;
            if button.0.is_none() {
                settings.custom = default();
                if settings.layout == Layout::Custom {
                    settings.layout = Layout::Standard;
                }
            }
        }
    }
    if let Some(action) = editor.listening {
        if keys.just_pressed(KeyCode::Escape)
            || pads
                .iter()
                .next()
                .is_some_and(|p| p.just_pressed(GamepadButton::East))
        {
            editor.listening = None;
        } else if let Some(&key) = keys.get_just_pressed().next() {
            let mut map = settings.custom;
            if map.assign(action, key) {
                settings.custom = map;
                settings.layout = Layout::Custom;
                editor.listening = None;
            } else {
                editor.unsupported = true;
            }
        }
    }
    for (button, interaction, mut color) in &mut buttons {
        color.set_if_neq(BackgroundColor(
            if button.0.is_some() && editor.listening == button.0 {
                palette::BTN_PRESS
            } else if *interaction == Interaction::Hovered {
                palette::BACK_HOVER
            } else {
                palette::BTN_IDLE
            },
        ));
    }
    for (action, mut text) in &mut labels {
        let label = if editor.listening == Some(action.0) {
            "..."
        } else {
            settings.custom.label(action.0)
        };
        if text.as_str() != label {
            **text = label.into();
        }
    }
    for mut text in &mut prompts {
        let prompt = match editor.listening {
            Some(_) if editor.unsupported => "Key unavailable. Try a different key or press Esc.",
            Some(_) => "Press a key. Assigned keys swap. Esc cancels.",
            None if editor.save_failed => "Changes active for this session. Save failed.",
            None if settings.layout == Layout::Custom => {
                "Custom active. Click an action to change its key."
            }
            None => "Click an action and press a key to activate Custom.",
        };
        if text.as_str() != prompt {
            **text = prompt.into();
        }
    }
}

pub fn persist(settings: Res<CombatSettings>, mut editors: Query<&mut Editor>) {
    if settings.is_changed() && !settings.is_added() {
        let result = settings.save();
        if let Ok(mut editor) = editors.single_mut() {
            editor.save_failed = result.is_err();
        }
        if let Err(error) = result {
            warn!("Failed to save controls: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::settings_ui::{SettingsOverlayRoot, close_settings_overlay_on_escape};

    #[test]
    fn escape_cancels_capture_before_it_can_close_the_overlay_or_resume_play() {
        let mut app = App::new();
        app.init_resource::<CombatSettings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, (close_settings_overlay_on_escape, edit).chain());
        let overlay = app
            .world_mut()
            .spawn((SettingsOverlayRoot, Editor::default()))
            .id();
        let button = app
            .world_mut()
            .spawn((
                KeyButton(Some(Binding::Jump)),
                Interaction::Pressed,
                BackgroundColor::default(),
            ))
            .id();
        app.update();
        let escape = |app: &mut App| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            app.update();
        };
        assert_eq!(
            app.world().get::<Editor>(overlay).unwrap().listening,
            Some(Binding::Jump)
        );
        escape(&mut app);
        assert!(
            app.world()
                .get::<Editor>(overlay)
                .unwrap()
                .listening
                .is_none()
        );
        assert_eq!(
            app.world().resource::<CombatSettings>().layout,
            Layout::Standard
        );
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::KeyH);
        app.update();
        let settings = app.world().resource::<CombatSettings>();
        assert_eq!(settings.layout, Layout::Custom);
        assert_eq!(settings.custom.key(Binding::Throw), KeyCode::Space);
        escape(&mut app);
        assert!(app.world().get_entity(overlay).is_err());
        assert!(
            !app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape)
        );
    }
}

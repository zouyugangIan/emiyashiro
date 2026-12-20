//! Manual save browser and name dialogs. Buttons carry the exact scanned file
//! identity, so a refreshed or reordered list cannot retarget an action.
use super::{LoadedGameState, SaveLoadUiState};
use crate::{
    GameAssets, GameState, PauseManager, SaveFileManager, SaveId, SavePreview, SaveSlot,
    StartLoadGame, StartSaveGame,
    systems::{
        interfaces::GameSystemSet,
        text_constants::SaveLoadText as Labels,
        text_input::{InputValidator, TextInputState, handle_keyboard_input},
    },
};
use bevy::{ecs::system::SystemParam, prelude::*};

const PAGE_SIZE: usize = 5;
const GOLD: Color = Color::srgb_u8(240, 202, 139);
const MUTED: Color = Color::srgb_u8(175, 201, 215);
const RED: Color = Color::srgb_u8(255, 155, 145);
const PANEL: Color = Color::srgb_u8(19, 35, 51);
const NORMAL: Color = Color::srgb_u8(31, 54, 72);
const HOVER: Color = Color::srgb_u8(53, 84, 102);

pub(crate) fn register(app: &mut App) {
    app.init_resource::<Browser>();
    for state in [
        GameState::LoadTable,
        GameState::SaveDialog,
        GameState::RenameDialog,
    ] {
        app.add_systems(OnEnter(state.clone()), open)
            .add_systems(OnExit(state), |mut input: ResMut<TextInputState>| {
                input.deactivate()
            });
    }
    app.add_systems(
        Update,
        (
            handle_keyboard_input.run_if(|ui: Res<SaveLoadUiState>| !ui.is_busy),
            interact,
            draw,
        )
            .chain()
            .in_set(GameSystemSet::UI)
            .run_if(any_with_component::<SaveScreen>),
    );
}

#[derive(Component)]
struct SaveScreen;

#[derive(Resource, Default)]
struct Browser {
    page: usize,
    trash: bool,
    rename: Option<SaveId>,
    pending: Option<Confirmation>,
}

enum Confirmation {
    Delete(SaveId),
    Load(SaveId),
    Overwrite(Box<StartSaveGame>),
}

#[derive(Component, Clone)]
enum Action {
    Load(SaveId),
    Rename(SaveId),
    Delete(SaveId),
    Restore(SaveId),
    Recover(SaveId),
    Page(usize),
    ToggleTrash,
    Refresh,
    Submit,
    Back,
}

#[derive(SystemParam)]
struct ScreenState<'w> {
    state: Res<'w, State<GameState>>,
    manager: ResMut<'w, SaveFileManager>,
    browser: ResMut<'w, Browser>,
    ui: ResMut<'w, SaveLoadUiState>,
    input: ResMut<'w, TextInputState>,
}

fn open(mut commands: Commands, mut screen: ScreenState) {
    let state = screen.state.get();
    *screen.ui = default();
    if *state != GameState::RenameDialog {
        screen.manager.refresh();
    }
    if *state == GameState::SaveDialog
        || (*state == GameState::LoadTable && screen.browser.rename.is_none())
    {
        *screen.browser = default();
    }
    if *state == GameState::LoadTable {
        screen.input.deactivate();
        screen.browser.rename = None;
    } else {
        screen.input.activate();
        if let Some(id) = &screen.browser.rename
            && let Some(slot) = screen.manager.save_files.iter().find(|s| &s.id == id)
        {
            screen.input.current_text.clone_from(&slot.name);
        }
    }
    commands.spawn((
        SaveScreen,
        DespawnOnExit(state.clone()),
        GlobalZIndex(100),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.03, 0.07, 0.86)),
    ));
}

fn summary(preview: &SavePreview) -> String {
    let checkpoint = preview.checkpoint.map_or_else(
        || "Legacy".into(),
        |n| format!("Lantern {}", n.saturating_add(1)),
    );
    format!(
        "{:02}  {}   /   {}   /   {:?}   /   {}",
        preview.stage.number(),
        preview.stage.spec().title,
        checkpoint,
        preview.character,
        preview
            .timestamp
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M:%S")
    )
}

fn row() -> Node {
    Node {
        width: percent(100),
        align_items: AlignItems::Center,
        column_gap: px(8),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

struct Style(Handle<Font>);

impl Style {
    fn label(&self, text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
        (
            Text::new(text.into()),
            TextFont {
                font: self.0.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )
    }

    fn button(&self, action: Action, caption: &str, color: Color) -> impl Bundle {
        (
            Button,
            action,
            Node {
                height: px(36),
                min_width: px(82),
                padding: UiRect::horizontal(px(13)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(NORMAL),
            children![self.label(caption.to_owned(), 16., color)],
        )
    }

    fn slot(&self, list: &mut ChildSpawnerCommands, slot: &SaveSlot, trash: bool) {
        let id = &slot.id;
        list.spawn((
            Node {
                height: px(58),
                padding: UiRect::horizontal(px(12)),
                border: UiRect::left(px(3)),
                ..row()
            },
            BorderColor::all(if slot.preview.is_some() { GOLD } else { RED }),
            BackgroundColor(Color::srgb_u8(23, 43, 61)),
        ))
        .with_children(|line| {
            let details = slot.preview.as_ref().map(summary).unwrap_or_else(|| {
                if slot.recoverable {
                    "Damaged   /   Backup available"
                } else {
                    "Damaged   /   No valid backup"
                }
                .into()
            });
            line.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|info| {
                info.spawn(self.label(slot.name.clone(), 17., Color::WHITE));
                info.spawn(self.label(details, 14., MUTED));
            });
            if trash {
                line.spawn(self.button(Action::Restore(id.clone()), "Restore", GOLD));
            } else {
                if slot.preview.is_some() {
                    line.spawn(self.button(Action::Load(id.clone()), "Load", GOLD));
                    line.spawn(self.button(Action::Rename(id.clone()), "Rename", Color::WHITE));
                } else if slot.recoverable {
                    line.spawn(self.button(Action::Recover(id.clone()), "Restore backup", GOLD));
                }
                line.spawn(self.button(Action::Delete(id.clone()), "Delete", RED));
            }
        });
    }

    fn list(&self, panel: &mut ChildSpawnerCommands, browser: &Browser, manager: &SaveFileManager) {
        let slots = if browser.trash {
            &manager.deleted
        } else {
            &manager.save_files
        };
        let pages = slots.len().div_ceil(PAGE_SIZE).max(1);
        let page = browser.page.min(pages - 1);
        let title = if browser.trash {
            "Trash"
        } else {
            Labels::LOAD_DIALOG_TITLE
        };
        panel.spawn(self.label(
            format!("{title}     /     {} of {pages}", page + 1),
            24.,
            GOLD,
        ));
        panel
            .spawn(Node {
                width: percent(100),
                height: px(314),
                row_gap: px(6),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|list| {
                if slots.is_empty() {
                    list.spawn(self.label(
                        if browser.trash {
                            "Trash is empty"
                        } else {
                            Labels::NO_SAVES_FOUND
                        },
                        17.,
                        MUTED,
                    ));
                }
                for slot in slots.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
                    self.slot(list, slot, browser.trash);
                }
            });
        panel.spawn(row()).with_children(|line| {
            if page > 0 {
                line.spawn(self.button(Action::Page(page - 1), "< Previous", Color::WHITE));
            }
            if page + 1 < pages {
                line.spawn(self.button(Action::Page(page + 1), "Next >", Color::WHITE));
            }
            line.spawn(self.button(Action::Refresh, "Refresh", MUTED));
            line.spawn(self.button(
                Action::ToggleTrash,
                if browser.trash { "All saves" } else { "Trash" },
                MUTED,
            ));
            if !browser.trash
                && let Some(last) = manager.deleted.first()
            {
                line.spawn(self.button(Action::Restore(last.id.clone()), "Undo delete", GOLD));
            }
            line.spawn(self.button(Action::Back, "Back", Color::WHITE));
        });
    }

    fn confirmation(
        &self,
        panel: &mut ChildSpawnerCommands,
        pending: &Confirmation,
        manager: &SaveFileManager,
    ) {
        let (id, title, accept) = match pending {
            Confirmation::Delete(id) => (id, "Move to Trash?", "Delete"),
            Confirmation::Load(id) => (id, "Replace your current run?", "Load"),
            Confirmation::Overwrite(request) => (
                request.overwrite.as_ref().unwrap(),
                "Overwrite save?",
                "Overwrite",
            ),
        };
        if let Some(slot) = manager.save_files.iter().find(|s| &s.id == id) {
            panel.spawn(self.label(format!("{title}    /    {}", slot.name), 24., GOLD));
            if let Some(preview) = &slot.preview {
                panel.spawn(self.label(format!("Saved    {}", summary(preview)), 16., MUTED));
            }
            if let Confirmation::Overwrite(request) = pending {
                panel.spawn(self.label(
                    format!("New       {}", summary(&SavePreview::from(&request.state))),
                    16.,
                    Color::WHITE,
                ));
            }
        }
        panel.spawn(row()).with_children(|line| {
            line.spawn(self.button(Action::Back, "Cancel", Color::WHITE));
            line.spawn(self.button(Action::Submit, accept, RED));
        });
    }
}

fn draw(
    mut commands: Commands,
    root: Single<Entity, With<SaveScreen>>,
    assets: Option<Res<GameAssets>>,
    screen: ScreenState,
) {
    let ScreenState {
        state,
        manager,
        browser,
        ui,
        input,
    } = screen;
    if !(browser.is_changed()
        || manager.is_changed()
        || ui.is_changed()
        || input.is_changed()
        || state.is_changed())
    {
        return;
    }
    let style = Style(assets.as_ref().map(|a| a.font.clone()).unwrap_or_default());
    let list = *state.get() == GameState::LoadTable;
    let rename = *state.get() == GameState::RenameDialog;
    commands
        .entity(*root)
        .despawn_children()
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(if list { 890 } else { 660 }),
                    padding: UiRect::all(px(20)),
                    row_gap: px(12),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    border: UiRect::top(px(3)),
                    ..default()
                },
                BorderColor::all(GOLD),
                BackgroundColor(PANEL),
            ))
            .with_children(|panel| {
                if let Some(pending) = &browser.pending {
                    style.confirmation(panel, pending, &manager);
                } else if list {
                    style.list(panel, &browser, &manager);
                } else {
                    let title = if rename {
                        Labels::RENAME_DIALOG_TITLE
                    } else {
                        Labels::SAVE_DIALOG_TITLE
                    };
                    panel.spawn(style.label(title, 26., GOLD));
                    panel.spawn((
                        Node {
                            width: px(500),
                            height: px(48),
                            padding: UiRect::horizontal(px(14)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb_u8(10, 22, 34)),
                        children![style.label(
                            format!("{}|", input.current_text),
                            18.,
                            Color::WHITE
                        )],
                    ));
                    panel.spawn(row()).with_children(|line| {
                        line.spawn(style.button(
                            Action::Submit,
                            if rename { "Rename" } else { "Save" },
                            GOLD,
                        ));
                        line.spawn(style.button(Action::Back, "Cancel", Color::WHITE));
                    });
                }
                let (message, color) = if !ui.error_message.is_empty() {
                    (ui.error_message.as_str(), RED)
                } else if !ui.status_message.is_empty() {
                    (ui.status_message.as_str(), GOLD)
                } else if let Some(error) = manager.scan_error.as_deref() {
                    (error, RED)
                } else if browser.pending.is_some() {
                    ("Esc to cancel", MUTED)
                } else if browser.trash {
                    ("Restore a deleted save to its original location.", MUTED)
                } else if list {
                    (Labels::CLICK_TO_LOAD, MUTED)
                } else if rename {
                    (Labels::ENTER_NEW_NAME, MUTED)
                } else {
                    (Labels::INPUT_HINT, MUTED)
                };
                panel.spawn(style.label(message.to_owned(), 15., color));
            });
        });
}

#[derive(SystemParam)]
struct Navigation<'w> {
    next: ResMut<'w, NextState<GameState>>,
    loaded: ResMut<'w, LoadedGameState>,
    pause: Res<'w, PauseManager>,
    save: MessageWriter<'w, StartSaveGame>,
    load: MessageWriter<'w, StartLoadGame>,
}

fn interact(
    mut buttons: Query<(&Interaction, &Action, &mut BackgroundColor), Changed<Interaction>>,
    input: crate::systems::input::MenuInput,
    mut screen: ScreenState,
    mut nav: Navigation,
) {
    if screen.ui.is_busy {
        return;
    }
    let mut pressed = None;
    for (interaction, action, mut color) in &mut buttons {
        color.0 = if *interaction == Interaction::None {
            NORMAL
        } else {
            HOVER
        };
        if *interaction == Interaction::Pressed {
            pressed = Some(action.clone());
        }
    }
    if input.edge(KeyCode::Escape, GamepadButton::East) {
        pressed = Some(Action::Back);
    } else if input.key(KeyCode::Enter)
        && (screen.input.is_active || screen.browser.pending.is_some())
    {
        pressed = Some(Action::Submit);
    }
    let Some(action) = pressed else { return };
    *screen.ui = default();
    if let Err(error) = screen.perform(action, &mut nav) {
        screen.ui.error_message = error.to_string();
        screen.manager.refresh();
    }
}

impl ScreenState<'_> {
    fn perform(
        &mut self,
        action: Action,
        nav: &mut Navigation,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut confirmed = false;
        let action = if let Some(pending) = self.browser.pending.take() {
            if self.state.get() == &GameState::SaveDialog {
                self.input.is_active = true;
            }
            if !matches!(action, Action::Submit) {
                return Ok(());
            }
            confirmed = true;
            match pending {
                Confirmation::Load(id) => Action::Load(id),
                Confirmation::Delete(id) => Action::Delete(id),
                Confirmation::Overwrite(request) => {
                    self.ui.is_busy = true;
                    nav.save.write(*request);
                    return Ok(());
                }
            }
        } else {
            action
        };
        match action {
            Action::Back => match self.state.get() {
                GameState::SaveDialog => nav.next.set(GameState::Paused),
                GameState::RenameDialog => nav.next.set(GameState::LoadTable),
                _ if self.browser.trash => *self.browser = default(),
                _ => nav
                    .next
                    .set(nav.loaded.previous_state.take().unwrap_or(GameState::Menu)),
            },
            Action::Submit => {
                let name = InputValidator::new().validate_save_name(&self.input.current_text)?;
                if let Some(id) = &self.browser.rename {
                    if self.input.current_text.is_empty() {
                        return Err("Enter a new name".into());
                    }
                    self.manager.rename(id, &name)?;
                    nav.next.set(GameState::LoadTable);
                } else {
                    let mut state = nav
                        .pause
                        .preserved_state
                        .clone()
                        .ok_or("No paused game to save")?;
                    state.save_timestamp = chrono::Utc::now();
                    let overwrite = self.manager.existing(&name)?.map(|s| s.id.clone());
                    let request = StartSaveGame {
                        save_name: name,
                        overwrite,
                        state,
                    };
                    if request.overwrite.is_some() {
                        self.input.deactivate();
                        self.browser.pending = Some(Confirmation::Overwrite(Box::new(request)));
                    } else {
                        self.ui.is_busy = true;
                        nav.save.write(request);
                    }
                }
            }
            Action::Load(id) => {
                if !confirmed && nav.loaded.previous_state == Some(GameState::Paused) {
                    self.browser.pending = Some(Confirmation::Load(id));
                } else {
                    self.ui.is_busy = true;
                    nav.load.write(StartLoadGame { slot: id });
                }
            }
            Action::Rename(id) => {
                self.browser.rename = Some(id);
                nav.next.set(GameState::RenameDialog);
            }
            Action::Delete(id) if !confirmed => {
                self.browser.pending = Some(Confirmation::Delete(id))
            }
            Action::Delete(id) => {
                self.manager.delete(&id)?;
                self.ui.status_message = "Moved to Trash. Select Undo delete to restore.".into();
            }
            Action::Restore(id) => {
                self.manager.restore(&id)?;
                self.ui.status_message = "Save restored.".into();
            }
            Action::Recover(id) => {
                self.manager.recover(&id)?;
                self.ui.status_message = "Backup restored. The damaged file was preserved.".into();
            }
            Action::Page(page) => self.browser.page = page,
            Action::ToggleTrash => {
                self.browser.trash = !self.browser.trash;
                self.browser.page = 0;
            }
            Action::Refresh => self.manager.refresh(),
        }
        Ok(())
    }
}

#[test]
fn browse_twelve_saves_undo_delete_and_cancel_overwrite() {
    use crate::{
        CompleteGameState, SaveFileData, SaveFileMetadata,
        systems::text_input::KeyboardInputHandler,
    };
    use std::fs;
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&dir).unwrap();
    let state = CompleteGameState::default();
    for i in 0..12 {
        let data = SaveFileData::new(
            SaveFileMetadata {
                name: format!("S{i:02}"),
                score: i,
                distance: 0.,
                play_time: 0.,
                save_timestamp: state.save_timestamp,
                file_path: "ignored.json".into(),
                selected_character: default(),
            },
            state.clone(),
        );
        fs::write(
            dir.join(format!("S{i:02}.json")),
            serde_json::to_vec_pretty(&data).unwrap(),
        )
        .unwrap();
    }
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
        .insert_state(GameState::LoadTable)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<KeyboardInputHandler>()
        .insert_resource(TextInputState::new(25))
        .init_resource::<LoadedGameState>()
        .init_resource::<SaveLoadUiState>()
        .insert_resource(PauseManager {
            preserved_state: Some(state),
            ..default()
        })
        .insert_resource(SaveFileManager {
            save_directory: dir.to_string_lossy().into_owned(),
            ..default()
        })
        .add_message::<StartSaveGame>()
        .add_message::<StartLoadGame>();
    register(&mut app);
    app.update();
    let click = |app: &mut App, test: fn(&Action) -> bool| {
        let w = app.world_mut();
        let (e, _) = w
            .query::<(Entity, &Action)>()
            .iter(w)
            .find(|(_, a)| test(a))
            .unwrap();
        w.entity_mut(e).insert(Interaction::Pressed);
        app.update();
    };
    click(&mut app, |a| matches!(a, Action::Page(1)));
    click(
        &mut app,
        |a| matches!(a, Action::Delete(id) if id.path.ends_with("S07.json")),
    );
    let target = dir.join("S07.json");
    let bytes = fs::read(&target).unwrap();
    click(&mut app, |a| matches!(a, Action::Submit));
    assert!(!target.exists());
    assert!(dir.join("S06.json").exists() && dir.join("S08.json").exists());
    click(&mut app, |a| matches!(a, Action::Restore(_)));
    click(&mut app, |a| matches!(a, Action::Page(2)));
    click(
        &mut app,
        |a| matches!(a, Action::Load(id) if id.path.ends_with("S11.json")),
    );
    assert_eq!(app.world().resource::<Messages<StartLoadGame>>().len(), 1);
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::SaveDialog);
    app.update();
    app.world_mut()
        .resource_mut::<TextInputState>()
        .current_text = "S07".into();
    click(&mut app, |a| matches!(a, Action::Submit));
    assert!(matches!(
        app.world().resource::<Browser>().pending,
        Some(Confirmation::Overwrite(_))
    ));
    click(&mut app, |a| matches!(a, Action::Back));
    assert!(app.world().resource::<Messages<StartSaveGame>>().is_empty());
    assert_eq!(fs::read(target).unwrap(), bytes);
    fs::remove_dir_all(dir).unwrap();
}

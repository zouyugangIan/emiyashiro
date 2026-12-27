//! Full-bleed chapter selection. The poster carousel is available in Gallery.
use crate::systems::{
    save::{Autosaves, resume_snapshot},
    settings_ui::{MenuSettingsButton, SettingsOverlayRoot},
    sky_level::StageSelection,
    ui::theme::*,
};
use crate::{
    components::*, resources::*, states::*, systems::text_constants::MainMenuText,
    systems::ui::LoadButton,
};
use bevy::{ecs::system::SystemParam, prelude::*, ui::widget::NodeImageMode};

const SURFACE: Color = Color::srgba(0.04, 0.05, 0.12, 0.04);
const ACTIVE: Color = Color::srgba(0.92, 0.75, 0.47, 0.12);
const EDGE: Color = Color::srgba(0.9, 0.8, 0.65, 0.23);

type StartButtonInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Has<PracticeButton>,
        Has<OnlineButton>,
        Has<AscentButton>,
    ),
    (
        Changed<Interaction>,
        Or<(
            With<StartButton>,
            With<PracticeButton>,
            With<OnlineButton>,
            With<AscentButton>,
        )>,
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

#[derive(Component)]
pub struct ContinueRun;
#[derive(Component)]
pub struct PracticeButton;
#[derive(Component)]
pub struct AscentButton;
#[derive(Component)]
pub struct OnlineButton;
#[derive(Component)]
pub enum ChapterText {
    Number,
    Title,
    Line,
    Records,
    Pad,
}
#[derive(Component)]
pub enum SelectStage {
    Step(i32),
    Pick(Stage),
}
#[derive(Component)]
pub struct StageMark(Stage);
#[derive(Component)]
pub struct Vista {
    pending: Handle<Image>,
    blend: f32,
}
#[derive(Component)]
pub struct LastVista;
#[derive(Component)]
pub struct Spark(f32);
#[derive(Component)]
pub struct GalleryPanel;
#[derive(Component)]
pub struct GalleryButton;
#[derive(Resource)]
pub struct GalleryOpen;

fn chapter_title(stage: Stage) -> String {
    format!("C H A P T E R    {:02}     /     06", stage.number())
}

pub fn select_stage(
    mut choice: ResMut<StageSelection>,
    mut labels: Query<(&ChapterText, &mut Text)>,
    steps: Query<(&Interaction, &SelectStage), Changed<Interaction>>,
    (character, records): (
        Option<Res<CharacterSelection>>,
        Option<Res<super::boss::practice::Records>>,
    ),
    mut marks: Query<(&StageMark, &mut ImageNode, &mut UiTransform)>,
    input: crate::systems::input::MenuInput,
    settings: Query<(), With<SettingsOverlayRoot>>,
) {
    if settings.is_empty() {
        let step = input.horizontal();
        let key_action = SelectStage::Step(step);
        let action = steps
            .iter()
            .find(|(i, _)| **i == Interaction::Pressed)
            .map(|(_, s)| s)
            .unwrap_or(&key_action);
        let new = match *action {
            SelectStage::Pick(stage) => stage,
            SelectStage::Step(step) => {
                Stage::ALL[(choice.0.number() as i32 - 1 + step).rem_euclid(Stage::ALL.len() as i32)
                    as usize]
            }
        };
        if choice.0 != new {
            choice.0 = new;
        }
    }
    for (kind, mut label) in &mut labels {
        if choice.is_changed()
            || label.is_added()
            || (matches!(kind, ChapterText::Pad) && label.is_empty() == input.pad_prompts())
            || character.as_ref().is_some_and(|c| c.is_changed())
        {
            **label = match kind {
                ChapterText::Pad if input.pad_prompts() => {
                    "D-pad   Choose     South   Confirm     North   Character".into()
                }
                ChapterText::Pad => String::new(),
                ChapterText::Number => chapter_title(choice.0),
                ChapterText::Title => choice.0.spec().title.into(),
                ChapterText::Line => choice.0.opening().into(),
                ChapterText::Records => records
                    .as_ref()
                    .zip(character.as_ref())
                    .map(|(r, c)| r.caption(choice.0, &c.selected_character))
                    .unwrap_or_default(),
            };
        }
    }
    for (mark, mut image, mut transform) in &mut marks {
        if choice.is_changed() || image.is_added() {
            let chosen = mark.0 == choice.0;
            image.color = if chosen {
                mark.0.spec().accent
            } else {
                PAPER.with_alpha(0.65)
            };
            transform.scale = Vec2::splat(if chosen { 1.2 } else { 0.78 });
        }
    }
}

/// Preserve the original aspect ratio in wide, narrow and resized windows.
fn crop(image: &Image, viewport: Vec2) -> Rect {
    let size = image.size_f32();
    let visible = viewport / (viewport / size).max_element();
    Rect::from_center_size(size * 0.5, visible)
}

pub fn panorama(
    stage: Res<StageSelection>,
    server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    camera: Single<&Camera, With<Camera2d>>,
    time: Res<Time<Real>>,
    mut current: Single<(&mut Vista, &mut ImageNode), Without<LastVista>>,
    mut previous: Single<&mut ImageNode, With<LastVista>>,
) {
    let Some(view) = camera
        .logical_viewport_size()
        .filter(|size| size.min_element() > 0.)
    else {
        return;
    };
    let (vista, image) = &mut *current;
    if stage.is_changed() {
        vista.pending = server.load(stage.0.spec().vista);
    }
    if image.image != vista.pending && images.contains(&vista.pending) {
        **previous = (**image).clone();
        previous.color = Color::WHITE;
        vista.blend = if images.contains(&previous.image) {
            0.
        } else {
            1.
        };
        image.image = vista.pending.clone();
    }
    if vista.blend < 1. {
        vista.blend = (vista.blend + time.delta_secs() * 2.6).min(1.);
        if vista.blend >= 1. {
            **previous = ImageNode::default();
        }
    }
    let t = vista.blend;
    let opacity = t * t * (3. - 2. * t);
    if image.color.alpha() != opacity {
        image.color.set_alpha(opacity);
    }
    for layer in [&mut **image, &mut **previous] {
        if let Some(source) = images.get(&layer.image) {
            let rect = Some(crop(source, view));
            if layer.rect != rect {
                layer.rect = rect;
            }
        }
    }
}

pub fn sparks(time: Res<Time<Real>>, mut motes: Query<(&Spark, &mut UiTransform, &mut ImageNode)>) {
    for (spark, mut pose, mut image) in &mut motes {
        let t = time.elapsed_secs() * (0.08 + 0.025 * (spark.0 % 3.)) + spark.0;
        let phase = t.fract();
        pose.translation = Val2::new(px((t * 4.).sin() * 16.), px(-phase * 82.));
        image
            .color
            .set_alpha((phase * std::f32::consts::PI).sin().powi(2) * 0.83);
    }
}

pub fn gallery(
    mut commands: Commands,
    input: crate::systems::input::MenuInput,
    settings: Query<(), With<SettingsOverlayRoot>>,
    buttons: Query<&Interaction, (With<GalleryButton>, Changed<Interaction>)>,
    mut panel: Single<&mut Node, With<GalleryPanel>>,
    opened: Option<Res<GalleryOpen>>,
    (server, mut assets): (Res<AssetServer>, ResMut<GameAssets>),
) {
    if !settings.is_empty() {
        return;
    }
    if input.key(KeyCode::KeyG)
        || (opened.is_some() && input.edge(KeyCode::Escape, GamepadButton::East))
        || buttons.iter().any(|i| *i == Interaction::Pressed)
    {
        if opened.is_some() {
            panel.display = Display::None;
            commands.remove_resource::<GalleryOpen>();
        } else {
            if assets.cover_textures.is_empty() {
                assets.cover_textures = crate::asset_paths::UI_COVER_IMAGES
                    .iter()
                    .map(|path| server.load(*path))
                    .collect();
            }
            panel.display = Display::Flex;
            commands.insert_resource(GalleryOpen);
        }
    }
}

fn gallery_panel(commands: &mut Commands, kit: &Kit) {
    commands
        .spawn((
            MenuUI,
            GalleryPanel,
            Node {
                display: Display::None,
                ..screen()
            },
            GlobalZIndex(15),
            BackgroundColor(INK.with_alpha(0.96)),
        ))
        .with_children(|gallery| {
            let layer = |z, a| {
                (
                    Node {
                        padding: UiRect::axes(percent(8), px(26)),
                        ..screen()
                    },
                    ZIndex(z),
                    ImageNode {
                        image_mode: NodeImageMode::Auto,
                        color: Color::WHITE.with_alpha(a),
                        ..default()
                    },
                )
            };
            gallery.spawn((layer(0, 1.), CoverImage1));
            gallery.spawn((layer(1, 0.), CoverImage2, CoverFadeState::default()));
            gallery.spawn((
                Button,
                GalleryButton,
                ZIndex(2),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(28),
                    top: px(26),
                    padding: UiRect::all(px(10)),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    kit.icon(Glyph::Return, 23., GOLD),
                    label(&kit.body, "Back    Esc", 18., PAPER)
                ],
            ));
        });
}

fn chapter(root: &mut ChildSpawnerCommands, kit: &Kit) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        right: percent(6),
        bottom: percent(9),
        width: px(414),
        align_items: AlignItems::Center,
        flex_direction: FlexDirection::Column,
        ..default()
    })
    .with_children(|chapter| {
        chapter
            .spawn(Node {
                column_gap: px(14),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(rule(60., false));
                row.spawn((ChapterText::Number, label(&kit.body, "", 14., GOLD)));
                row.spawn(rule(60., true));
            });
        chapter.spawn((
            ChapterText::Title,
            label(&kit.serif, "", 50., PAPER),
            TextShadow {
                offset: Vec2::Y * 2.,
                color: INK.with_alpha(0.6),
            },
        ));
        chapter.spawn((ChapterText::Line, label(&kit.italic, "", 20., PAPER)));
        chapter
            .spawn(Node {
                margin: UiRect::top(px(12)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|track| {
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(244),
                        height: px(1),
                        ..default()
                    },
                    BackgroundColor(BRASS.with_alpha(0.7)),
                ));
                let arrow = |step| {
                    (
                        Button,
                        SelectStage::Step(step),
                        Node {
                            width: px(50),
                            height: px(42),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            kit.icon(Glyph::Arrow, 26., PAPER),
                            UiTransform::from_scale(Vec2::new(step as f32, 1.))
                        )],
                    )
                };
                track.spawn(arrow(-1));
                for stage in Stage::ALL {
                    track.spawn((
                        Button,
                        SelectStage::Pick(stage),
                        Node {
                            width: px(48),
                            height: px(42),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            StageMark(stage),
                            kit.emblem(Emblem::Chapter(stage), 28., GOLD)
                        )],
                    ));
                }
                track.spawn(arrow(1));
            });
        chapter.spawn((ChapterText::Records, label(&kit.body, "", 16., GOLD)));
        chapter.spawn((ChapterText::Pad, label(&kit.body, "", 15., PAPER)));
    });
}

fn title(parent: &mut ChildSpawnerCommands, kit: &Kit) {
    parent
        .spawn(Node {
            height: px(142),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|title| {
            title.spawn(kit.astrolabe(378., 0.115));
            title.spawn(label(
                &kit.serif,
                "F A T E   /   S T A Y   N I G H T",
                18.,
                GOLD,
            ));
            title
                .spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(13),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(label(&kit.serif, "Heaven’s", 68., PAPER));
                    row.spawn(label(&kit.italic, "Feel", 68., PAPER));
                });
            title
                .spawn(Node {
                    column_gap: px(9),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(rule(62., false));
                    row.spawn(kit.icon(Glyph::Star, 14., GOLD));
                    row.spawn(label(&kit.body, "S H I R O U    R U N N E R", 12., GOLD));
                    row.spawn(kit.icon(Glyph::Star, 14., GOLD));
                    row.spawn(rule(62., true));
                });
        });
}

fn characters(parent: &mut ChildSpawnerCommands, kit: &Kit) {
    parent
        .spawn(Node {
            width: percent(100),
            align_items: AlignItems::Center,
            column_gap: px(12),
            margin: UiRect::top(px(21)),
            ..default()
        })
        .with_children(|row| {
            row.spawn(label(&kit.body, "C H A R A C T E R", 12., GOLD));
            row.spawn((
                Node {
                    height: px(1),
                    flex_grow: 1.,
                    ..default()
                },
                BackgroundColor(EDGE),
            ));
            row.spawn(label(&kit.body, "Tab", 14., MIST));
        });
    parent
        .spawn(Node {
            column_gap: px(12),
            margin: UiRect::top(px(9)),
            ..default()
        })
        .with_children(|row| {
            for (character, name, glyph, tint) in [
                (CharacterType::Shirou, "Shirou", Glyph::Duel, GOLD),
                (
                    CharacterType::Sakura,
                    "Sakura",
                    Glyph::Flower,
                    Color::srgb_u8(253, 183, 212),
                ),
            ] {
                row.spawn((
                    Button,
                    CharacterSelectButton::new(character),
                    Node {
                        width: px(172),
                        height: px(42),
                        border: UiRect::bottom(px(2)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        column_gap: px(12),
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(EDGE),
                    children![
                        kit.icon(glyph, 21., tint),
                        label(&kit.body, name, 18., PAPER)
                    ],
                ));
            }
        });
}

pub fn setup_menu(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    camera: Query<Entity, With<Camera2d>>,
    saves: Option<Res<SaveManager>>,
    queue: Option<Res<Autosaves>>,
    server: Option<Res<AssetServer>>,
    selection: Option<Res<StageSelection>>,
) {
    if camera.is_empty() {
        commands.spawn(super::camera::campaign_camera());
    }
    let kit = Kit::new(server.as_deref());
    let stage = selection.map(|s| s.0).unwrap_or_default();
    let pending = server
        .as_ref()
        .map(|s| s.load(stage.spec().vista))
        .unwrap_or_default();
    let progress = saves
        .as_ref()
        .and_then(|s| resume_snapshot(s, queue.as_deref()))
        .and_then(|s| s.campaign.as_ref());
    commands
        .spawn((MenuUI, screen(), BackgroundColor(INK)))
        .with_children(|root| {
            root.spawn((LastVista, screen(), ImageNode::default()));
            root.spawn((
                Vista { pending, blend: 1. },
                screen(),
                ImageNode {
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
            ));
            root.spawn((screen(), shade(false)));
            root.spawn((
                screen(),
                BackgroundGradient::from(LinearGradient::to_bottom(vec![
                    ColorStop::percent(INK.with_alpha(0.48), 0),
                    ColorStop::percent(INK.with_alpha(0.), 26),
                    ColorStop::percent(INK.with_alpha(0.), 52),
                    ColorStop::percent(INK.with_alpha(0.76), 81),
                    ColorStop::percent(INK.with_alpha(0.97), 100),
                ])),
            ));
            for i in 0..56 {
                let size = if i % 7 == 0 { 12 } else { 4 + i % 4 };
                root.spawn((
                    Spark(i as f32 * 1.618),
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(3 + (i * 37) % 94),
                        top: percent(9 + (i * 53) % 96),
                        width: px(size),
                        height: px(size),
                        ..default()
                    },
                    kit.glyph(Glyph::Star, GOLD),
                ));
            }
            kit.frame(root);
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: percent(7),
                width: px(356),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|panel| {
                title(panel, &kit);
                panel.spawn(Node {
                    height: px(26),
                    ..default()
                });
                panel.spawn((
                    StartButton,
                    kit.item(0, Glyph::Sword, MainMenuText::START_GAME, "Enter"),
                ));
                if let Some(p) = progress {
                    panel.spawn((
                        ContinueRun,
                        kit.item(
                            1,
                            Glyph::Lantern,
                            "Continue",
                            &format!("{}   ·   {:02}", p.stage.spec().title, p.checkpoint_id + 1),
                        ),
                    ));
                }
                let n = 1 + usize::from(progress.is_some());
                panel.spawn((
                    LoadButton,
                    kit.item(n, Glyph::Book, MainMenuText::LOAD_GAME, ""),
                ));
                panel.spawn((
                    PracticeButton,
                    kit.item(n + 1, Glyph::Duel, "Boss Practice", "B"),
                ));
                panel.spawn((
                    AscentButton,
                    kit.item(n + 2, Glyph::Beacon, "Cinder Rise", "C"),
                ));
                panel.spawn((
                    OnlineButton,
                    kit.item(n + 3, Glyph::Orbit, "Online Preview", ""),
                ));
                panel.spawn((
                    MenuSettingsButton,
                    kit.item(n + 4, Glyph::Settings, MainMenuText::SETTINGS, ""),
                ));
                characters(panel, &kit);
            });
            chapter(root, &kit);
            if let Some(v) = saves
                .as_ref()
                .and_then(|s| resume_snapshot(s, queue.as_deref()))
                .and_then(|s| s.voyage.as_ref())
                .filter(|v| !v.found.is_empty())
            {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(54),
                        top: px(94),
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(px(14), px(8)),
                        ..default()
                    },
                    BackgroundColor(INK.with_alpha(0.72)),
                ))
                .with_children(|row| {
                    if v.found.len() == 6 {
                        row.spawn(label(&kit.body, "Mirror run unlocked", 14., GOLD));
                    }
                    for (index, r) in Relic::ALL.iter().enumerate() {
                        let lit = v.found.contains(r);
                        let color = if v.seals.contains(r) {
                            GOLD
                        } else if lit {
                            Stage::ALL[index].spec().accent
                        } else {
                            MIST.with_alpha(0.27)
                        };
                        row.spawn(kit.icon(
                            if lit { Glyph::Lantern } else { Glyph::Star },
                            19.,
                            color,
                        ));
                    }
                });
            }
            root.spawn((
                Button,
                GalleryButton,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(40),
                    right: px(54),
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    padding: UiRect::axes(px(16), px(9)),
                    ..default()
                },
                BackgroundColor(INK.with_alpha(0.45)),
                children![
                    kit.icon(Glyph::Gallery, 20., GOLD),
                    label(&kit.body, "Gallery", 16., PAPER),
                    label(&kit.body, "G", 13., GOLD)
                ],
            ));
        });
    gallery_panel(&mut commands, &kit);
    commands.spawn((
        MenuUI,
        GlobalZIndex(4),
        crate::systems::ui::autosave_notice(game_assets.as_deref(), true),
    ));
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
    let mut ascent = keys
        .as_ref()
        .is_some_and(|keys| keys.just_pressed(KeyCode::KeyC));
    let mut online = false;
    let mut choice = keys.as_ref().and_then(|keys| {
        if ascent {
            Some(false)
        } else if keys.just_pressed(KeyCode::KeyB) {
            Some(true)
        } else {
            None
        }
    });
    for (interaction, mut color, practice, is_online, is_ascent) in &mut buttons {
        color.0 = match *interaction {
            Interaction::Pressed => {
                choice = Some(practice);
                online = is_online;
                ascent = is_ascent;
                Color::srgba(0.1, 0.1, 0.1, 0.8)
            }
            Interaction::Hovered => Color::srgba(0.3, 0.3, 0.3, 0.8),
            Interaction::None if practice || is_online => SURFACE,
            Interaction::None => SURFACE,
        };
    }
    let Some(practice) = choice else { return };
    if let Some(level) = run.level.as_deref_mut() {
        level.boss_practice = practice.then_some(PracticeStart::Full);
        level.ascent = ascent.then(Ascent::default);
    } else if practice || ascent {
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
    input: crate::systems::input::MenuInput,
    settings: Query<(), With<SettingsOverlayRoot>>,
    changed: Query<(&Interaction, &CharacterSelectButton), Changed<Interaction>>,
    mut buttons: Query<(
        &Interaction,
        &CharacterSelectButton,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut selection: ResMut<CharacterSelection>,
) {
    if !settings.is_empty() {
        return;
    }
    if input.edge(KeyCode::Tab, GamepadButton::North) {
        selection.selected_character = match selection.selected_character {
            CharacterType::Shirou => CharacterType::Sakura,
            CharacterType::Sakura => CharacterType::Shirou,
        };
    }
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
    commands.remove_resource::<GalleryOpen>();
    for entity in &menu_query {
        commands.entity(entity).despawn();
    }
}

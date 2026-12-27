//! Shared typography, line art and input for the title and pause screens.
use crate::{
    components::{Skill, Stage},
    systems::settings_ui::SettingsOverlayRoot,
};
use bevy::prelude::*;
use bevy::ui::widget::NodeImageMode;

pub const GOLD: Color = Color::srgb_u8(250, 211, 145);
pub const PAPER: Color = Color::srgb_u8(255, 247, 229);
pub const INK: Color = Color::srgb_u8(10, 14, 31);
pub const MIST: Color = Color::srgb_u8(199, 209, 226);
pub const BRASS: Color = Color::srgb_u8(178, 149, 107);

pub fn viewport(camera: Query<&Camera, With<Camera2d>>, mut scale: ResMut<UiScale>) {
    if let Ok(camera) = camera.single()
        && let Some(size) = camera.logical_viewport_size()
    {
        // Snap to small increments to avoid rebuilding font atlases on every resize pixel.
        let unit = (size.x / 1280.).min(size.y / 720.).clamp(0.5, 2.5);
        let snapped = (unit * 16.).round() / 16.;
        if scale.0 != snapped {
            scale.0 = snapped;
        }
    }
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Sword,
    Lantern,
    Book,
    Duel,
    Orbit,
    Settings,
    Gallery,
    Flower,
    Arrow,
    Star,
    Beacon,
    Corner,
    Return = 15,
}

pub const EMBLEMS: &str = "images/ui/voyage.png";

/// art/ui/voyage.svg uses the same four-column grid as the menu sheet.
pub enum Emblem {
    Chapter(Stage),
    Technique(Skill),
}

impl Emblem {
    pub fn rect(self) -> Rect {
        let index = match self {
            Self::Chapter(stage) => stage.number() - 1,
            Self::Technique(skill) => Stage::ALL.len() + skill as usize,
        };
        cell(index)
    }
}

fn cell(index: usize) -> Rect {
    let origin = Vec2::new((index % 4) as f32, (index / 4) as f32) * 128.;
    Rect::from_corners(origin, origin + Vec2::splat(128.))
}

pub struct Kit {
    pub body: Handle<Font>,
    pub serif: Handle<Font>,
    pub italic: Handle<Font>,
    sheet: Handle<Image>,
    emblems: Handle<Image>,
    dial: Handle<Image>,
}

impl Kit {
    pub fn new(server: Option<&AssetServer>) -> Self {
        let font = |path: &'static str| server.map(|s| s.load(path)).unwrap_or_default();
        let image = |path: &'static str| server.map(|s| s.load(path)).unwrap_or_default();
        Self {
            body: font("fonts/Lato-Semibold.ttf"),
            serif: font("fonts/LiberationSerif-Regular.ttf"),
            italic: font("fonts/LiberationSerif-Italic.ttf"),
            sheet: image("images/ui/glyphs.png"),
            emblems: image(EMBLEMS),
            dial: image("images/ui/astrolabe.png"),
        }
    }

    pub fn glyph(&self, glyph: Glyph, tint: Color) -> ImageNode {
        ImageNode {
            image: self.sheet.clone(),
            color: tint,
            image_mode: NodeImageMode::Stretch,
            rect: Some(cell(glyph as usize)),
            ..default()
        }
    }

    pub fn icon(&self, glyph: Glyph, size: f32, tint: Color) -> impl Bundle {
        Self::square(self.glyph(glyph, tint), size)
    }

    pub fn emblem(&self, emblem: Emblem, size: f32, tint: Color) -> impl Bundle {
        Self::square(
            ImageNode {
                image: self.emblems.clone(),
                rect: Some(emblem.rect()),
                color: tint,
                ..default()
            },
            size,
        )
    }

    fn square(image: ImageNode, size: f32) -> impl Bundle {
        (
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
            image,
        )
    }

    pub fn frame(&self, root: &mut ChildSpawnerCommands) {
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(22),
                right: px(22),
                top: px(22),
                bottom: px(22),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(GOLD.with_alpha(0.34)),
        ));
        for (i, (x, y)) in [(false, false), (true, false), (true, true), (false, true)]
            .into_iter()
            .enumerate()
        {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(54),
                    height: px(54),
                    left: if x { Val::Auto } else { px(21) },
                    right: if x { px(21) } else { Val::Auto },
                    top: if y { Val::Auto } else { px(21) },
                    bottom: if y { px(21) } else { Val::Auto },
                    ..default()
                },
                self.glyph(Glyph::Corner, GOLD.with_alpha(0.92)),
                UiTransform::from_rotation(Rot2::degrees(i as f32 * 90.)),
            ));
        }
    }

    pub fn astrolabe(&self, size: f32, alpha: f32) -> impl Bundle {
        (
            Node {
                position_type: PositionType::Absolute,
                width: px(size),
                height: px(size),
                ..default()
            },
            ImageNode {
                image: self.dial.clone(),
                color: GOLD.with_alpha(alpha),
                ..default()
            },
            Dial,
        )
    }

    pub fn divider(&self, parent: &mut ChildSpawnerCommands, width: f32) {
        parent
            .spawn(Node {
                column_gap: px(9),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(rule(width, false));
                row.spawn(self.icon(Glyph::Star, 16., GOLD));
                row.spawn(rule(width, true));
            });
    }

    pub fn item(&self, index: usize, glyph: Glyph, caption: &str, hint: &str) -> impl Bundle {
        let selected = index == 0;
        (
            Button,
            NavItem { index, selected },
            Node {
                width: px(356),
                height: px(46),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(18)),
                column_gap: px(16),
                border: UiRect::vertical(px(1)),
                ..default()
            },
            BorderColor::all(Color::NONE),
            BackgroundColor(INK.with_alpha(0.04)),
            BackgroundGradient::default(),
            children![
                self.icon(glyph, 23., GOLD),
                label(&self.body, caption, 20., PAPER),
                (
                    label(&self.body, hint, 14., MIST),
                    Node {
                        margin: UiRect::left(Val::Auto),
                        ..default()
                    }
                ),
            ],
        )
    }
}

pub fn label(font: &Handle<Font>, text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text.into()),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextLayout::no_wrap(),
    )
}

pub fn screen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

pub fn rule(width: f32, fade_right: bool) -> impl Bundle {
    let mut stops = vec![GOLD.with_alpha(0.).into(), GOLD.with_alpha(0.85).into()];
    if fade_right {
        stops.reverse();
    }
    (
        Node {
            width: px(width),
            height: px(1),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_right(stops)),
    )
}

pub fn shade(heavy: bool) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_right(vec![
        ColorStop::percent(INK.with_alpha(0.99), 0),
        ColorStop::percent(INK.with_alpha(0.89), 21),
        ColorStop::percent(INK.with_alpha(0.70), 34),
        ColorStop::percent(INK.with_alpha(if heavy { 0.31 } else { 0.06 }), 62),
        ColorStop::percent(INK.with_alpha(if heavy { 0.25 } else { 0.00 }), 100),
    ]))
}

#[derive(Component)]
pub(crate) struct Dial;

pub(crate) fn turn_dial(time: Res<Time<Real>>, mut dials: Query<&mut UiTransform, With<Dial>>) {
    for mut transform in &mut dials {
        transform.rotation = Rot2::radians(time.elapsed_secs() * 0.017);
    }
}

#[derive(Component)]
pub(crate) struct NavItem {
    index: usize,
    selected: bool,
}

/// One focus ring for mouse, keyboard and D-pad. Route Return through the same
/// Interaction as a click so the state transitions have a single owner.
pub(crate) fn navigate(
    input: crate::systems::input::MenuInput,
    mut items: Query<(&mut NavItem, &mut Interaction)>,
    overlay: Query<(), With<SettingsOverlayRoot>>,
) {
    if !overlay.is_empty() || items.is_empty() {
        return;
    }
    let mut selected = 0;
    let mut pointer = None;
    for (item, interaction) in &mut items {
        if item.selected {
            selected = item.index;
        }
        if interaction.is_changed() && *interaction != Interaction::None {
            pointer = Some(item.index);
        }
    }
    let step = -input.vertical();
    let confirm = input.edge(KeyCode::Enter, GamepadButton::South);
    if step == 0 && pointer.is_none() && !confirm {
        return;
    }
    let index =
        (pointer.unwrap_or(selected) as i32 + step).rem_euclid(items.iter().len() as i32) as usize;
    for (mut item, mut interaction) in &mut items {
        let active = item.index == index;
        if item.selected != active {
            item.selected = active;
        }
        if active && confirm {
            *interaction = Interaction::Pressed;
        }
    }
}

type Highlight<'w, 's> = Query<
    'w,
    's,
    (
        &'static NavItem,
        &'static Children,
        &'static mut BorderColor,
        &'static mut BackgroundGradient,
    ),
    Changed<NavItem>,
>;

pub(crate) fn highlight(
    mut buttons: Highlight,
    mut icons: Query<&mut ImageNode>,
    mut texts: Query<&mut TextColor>,
) {
    for (item, children, mut edge, mut fill) in &mut buttons {
        let active = item.selected;
        *edge = BorderColor::all(if active {
            GOLD.with_alpha(0.65)
        } else {
            Color::NONE
        });
        *fill = if active {
            BackgroundGradient::from(LinearGradient::to_right(vec![
                Color::srgb_u8(240, 196, 127).into(),
                Color::srgb_u8(255, 229, 182).into(),
                Color::srgb_u8(213, 165, 104).into(),
            ]))
        } else {
            default()
        };
        for (i, child) in children.iter().enumerate() {
            if let Ok(mut image) = icons.get_mut(child) {
                image.color = if active { INK } else { GOLD };
            }
            if let Ok(mut color) = texts.get_mut(child) {
                color.0 = if active {
                    INK
                } else if i == 1 {
                    PAPER
                } else {
                    MIST
                };
            }
        }
    }
}

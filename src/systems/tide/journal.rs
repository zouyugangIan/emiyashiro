//! The pause snapshot is the single handoff for manual saves and return trips.
use super::*;
use crate::{
    PauseManager,
    systems::{
        settings_ui::SettingsOverlayRoot,
        ui::{LoadedGameState, PauseMenuRoot, theme::*},
    },
};
use bevy_ecs_ldtk::prelude::GridCoords;

const CLUES: [&str; 6] = [
    "Above the first diver",
    "On the catwalk past the second vent",
    "On the high shelf",
    "High above the wind shaft at tile 192",
    "At the end of the sign",
    "Under the long gap",
];
const COLS: [u32; 6] = [106, 77, 95, 189, 201, 60];
const EFFECTS: [&str; 6] = [
    "Keep a mark 0.6s longer. Recover 4 ticks later.",
    "Recall within 0.5s of dropping through a deck to clear one extra bolt.",
    "After a wall kick, tap Light without steering to face the closest foe.",
    "Hold Jump after a rebound to glide briefly. Release to throw.",
    "Steer back to brake a chase early. Forfeit its closing strike.",
    "Your Overedge echo repeats after 24 ticks instead of 42.",
];
const GOALS: [&str; 6] = [
    "Recall through two enemies or a ring and an enemy.",
    "Clear a bolt after a drop, then land safely.",
    "Kick off a wall, kill and rebound before landing.",
    "Ride wind, chase and rebound in one flight.",
    "Brake a chase, then land a heavy blow.",
    "Step away and hit an enemy with the delayed echo.",
];
const MEMORIES: [&str; 6] = [
    "A second light answered from below the waves.",
    "Someone is still turning the old wheel by hand.",
    "The sun vanished. The stones kept their warmth.",
    "We heard the bell a breath before the wind arrived.",
    "Two seats. One ticket. No return address.",
    "The sand rises. Somewhere the tide is going out.",
];
const TECH: [&str; 4] = [
    "Straight pin",
    "Pierce two",
    "Rise diagonally",
    "Plunge from above",
];
#[derive(Component)]
pub struct Page;
#[derive(Component, Clone, Copy)]
pub enum Item {
    Gear(Tool),
    Find(usize),
    SelectLamp(i32),
    Travel,
    CycleTide,
}

fn tile(
    parent: &mut ChildSpawnerCommands,
    texture: Handle<Image>,
    frame: Rect,
    item: Item,
    caption: String,
    (lit, selected): (bool, bool),
    kit: &Kit,
) {
    let size = frame.size() * 55. / frame.size().max_element();
    let tint = if lit {
        Color::WHITE
    } else {
        Color::srgb(0.26, 0.35, 0.45)
    };
    parent
        .spawn((
            Button,
            item,
            Node {
                width: px(95),
                height: px(92),
                justify_content: JustifyContent::SpaceBetween,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::vertical(px(7)),
                border: UiRect::bottom(px(2)),
                ..default()
            },
            BackgroundColor(if selected {
                GOLD.with_alpha(0.15)
            } else {
                MIST.with_alpha(0.05)
            }),
            BorderColor::all(if selected {
                GOLD
            } else {
                BRASS.with_alpha(0.4)
            }),
        ))
        .with_children(|cell| {
            cell.spawn((
                Node {
                    width: px(size.x),
                    height: px(size.y),
                    ..default()
                },
                ImageNode {
                    image: texture,
                    rect: Some(frame),
                    color: tint,
                    ..default()
                },
            ));
            cell.spawn(label(
                &kit.body,
                caption,
                13.,
                if lit { GOLD } else { MIST },
            ));
        });
}

/// Lamps are numbered along a linear route. Old saves already remember the
/// furthest one. Never infer a visit from the stage selection or gear unlocks.
fn last_lamp(level: &SkyLevelRuntime, index: usize) -> Option<i32> {
    if level.boss_practice.is_some() || level.visiting.is_some() {
        return None;
    }
    level.voyage.lamps[index].filter(|id| (0..8).contains(id))
}

fn lamps(parent: &mut ChildSpawnerCommands, kit: &Kit, selected: i32, last: i32) {
    parent
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            row.spawn(label(&kit.body, "Up / Down    Lantern", 15., MIST));
            for id in 0..8 {
                let active = id == selected;
                let color = if active {
                    INK
                } else if id <= last {
                    GOLD
                } else {
                    MIST.with_alpha(0.4)
                };
                let mut tile = row.spawn((
                    Node {
                        width: px(44),
                        height: px(32),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(if active { GOLD } else { MIST.with_alpha(0.08) }),
                    children![label(&kit.body, (id + 1).to_string(), 16., color)],
                ));
                if id <= last {
                    tile.insert((Button, Item::SelectLamp(id)));
                }
            }
        });
}

fn panel(
    parent: &mut ChildSpawnerCommands,
    kit: &Kit,
    art: &Art,
    level: &SkyLevelRuntime,
    tide: &Tide,
    near: bool,
    pad: bool,
) {
    let index = tide.cursor;
    let v = &level.voyage;
    let picked = Relic::ALL[index];
    let found = v.found.contains(&picked);
    parent
        .spawn((
            Page,
            Node {
                width: px(668),
                padding: UiRect::all(px(24)),
                margin: UiRect::left(px(24)),
                row_gap: px(12),
                flex_direction: FlexDirection::Column,
                border: UiRect::vertical(px(1)),
                ..default()
            },
            BackgroundColor(INK.with_alpha(0.96)),
            BorderColor::all(BRASS),
        ))
        .with_children(|p| {
            p.spawn(Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|header| {
                let (title, summary) = if level.boss_practice.is_some() {
                    (
                        "Practice gear",
                        format!("Stage {}   /   Kept on retry", level.stage.number()),
                    )
                } else {
                    (
                        "The Lighthouse",
                        format!("{} / 6 relics     {} seals", v.found.len(), v.seals.len()),
                    )
                };
                header.spawn(label(&kit.serif, title, 34., PAPER));
                kit.divider(header, 48.);
                header.spawn(label(&kit.body, summary, 16., GOLD));
            });
            if let Some(book) = &v.learned {
                let next = v.next_skill(level.stage).map_or_else(
                    || "All local scrolls found".to_owned(),
                    |s| format!("Next   /   {}    ·    Tile {}", s.name(), s.site().1),
                );
                p.spawn(label(
                    &kit.body,
                    format!(
                        "Techniques   {} / {}      {next}",
                        book.len(),
                        Skill::ALL.len()
                    ),
                    15.,
                    GOLD,
                ));
            }
            let mode = if near && pad {
                "At lantern   /   LB   Cycle primary      RB   Cycle reserve"
            } else if near {
                "At lantern   /   1-4 primary     Shift + 1-4 reserve"
            } else {
                "Inspect only   /   Return to a lantern to change gear"
            };
            p.spawn(label(&kit.body, mode, 15., MIST));
            p.spawn(Node {
                column_gap: px(9),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                for (i, t) in Tool::ALL.into_iter().enumerate() {
                    let tag = if v.main == t {
                        "I"
                    } else if v.spare == Some(t) {
                        "II"
                    } else {
                        ""
                    };
                    let unlocked = t.stage() <= v.furthest && v.knows(Skill::Dart);
                    tile(
                        row,
                        art.weapons.clone(),
                        rect(WEAPONS[i]),
                        Item::Gear(t),
                        if unlocked {
                            format!("{tag}  {}", t.name())
                        } else {
                            format!("Stage {}", t.stage())
                        },
                        (unlocked, unlocked && !tag.is_empty()),
                        kit,
                    );
                }
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|list| {
                    list.spawn(label(
                        &kit.body,
                        if v.knows(Skill::Dart) {
                            TECH[v.main as usize]
                        } else {
                            "Find a gold scroll"
                        },
                        15.,
                        PAPER,
                    ));
                    if let Some(w) = v.spare {
                        list.spawn(label(&kit.body, TECH[w as usize], 15., MIST));
                    }
                    list.spawn(label(
                        &kit.body,
                        match v.boon {
                            None => "No tide chosen",
                            Some(Blessing::Low) => "Low tide  /  Guard",
                            Some(Blessing::High) => "High tide  /  Quick draw",
                        },
                        14.,
                        GOLD,
                    ));
                });
            });
            p.spawn(Node {
                column_gap: px(9),
                ..default()
            })
            .with_children(|row| {
                for (i, r) in Relic::ALL.into_iter().enumerate() {
                    let caption = format!(
                        "{}  {:02}  {}",
                        if v.worn.contains(&r) { "ON" } else { "" },
                        i + 1,
                        if v.seals.contains(&r) { "*" } else { "" }
                    );
                    tile(
                        row,
                        art.relics.clone(),
                        rect(RELICS[i]),
                        Item::Find(i),
                        caption,
                        (v.found.contains(&r), i == index),
                        kit,
                    );
                }
            });
            let title = if found { picked.name() } else { "Lost relic" };
            p.spawn(label(
                &kit.serif,
                format!(
                    "{}   /   {}   ·   {}",
                    title,
                    Stage::ALL[index].spec().title,
                    COLS[index]
                ),
                22.,
                GOLD,
            ));
            p.spawn(label(
                &kit.body,
                if found { EFFECTS[index] } else { CLUES[index] },
                15.,
                PAPER,
            ));
            p.spawn(label(
                &kit.body,
                if level.boss_practice.is_some() {
                    "Practice only   /   Relics and seals in your campaign stay unchanged"
                } else if v.seals.contains(&picked) {
                    MEMORIES[index]
                } else {
                    GOALS[index]
                },
                15.,
                MIST,
            ));
            p.spawn(label(
                &kit.body,
                format!(
                    "{}   Inspect       {}   Equip or remove     {} / {} worn",
                    if pad {
                        "D-pad Left / Right"
                    } else {
                        "Left / Right"
                    },
                    if pad { "South" } else { "E" },
                    v.worn.len(),
                    v.slots()
                ),
                14.,
                MIST,
            ));
            let destination = last_lamp(level, index).filter(|_| near);
            if let Some(last) = destination {
                lamps(p, kit, tide.destination, last);
            }
            let travel_key = if pad { "North" } else { "R" };
            let travel = if level.boss_practice.is_some() {
                if near {
                    let next = match v.boon {
                        None => blessing_hint(Blessing::High, level.stage),
                        Some(Blessing::High) => blessing_hint(Blessing::Low, level.stage),
                        Some(Blessing::Low) => "No tide",
                    };
                    format!(
                        "{}    Switch to    /    {next}",
                        if pad { "East" } else { "T" }
                    )
                } else {
                    "Return to the lantern to switch tides".to_string()
                }
            } else if level.visiting.is_some() {
                format!("{travel_key}    Return to campaign")
            } else if destination.is_some()
                && tide.destination == 0
                && index == 0
                && v.found.len() == 6
            {
                format!(
                    "{travel_key}    Mirror run   /   Best  {}",
                    v.best_ticks
                        .map_or("--".to_string(), |t| format!("{:.2} s", t as f32 / 60.))
                )
            } else if destination.is_some() {
                format!(
                    "{travel_key}    Revisit {}    /    Lantern {}",
                    Stage::ALL[index].spec().title,
                    tide.destination + 1
                )
            } else {
                "Revisit discovered areas from a lantern".to_string()
            };
            p.spawn((
                Button,
                if level.boss_practice.is_some() {
                    Item::CycleTide
                } else {
                    Item::Travel
                },
                Node {
                    padding: UiRect::all(px(9)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(BRASS.with_alpha(0.18)),
                children![label(&kit.body, travel, 15., GOLD)],
            ));
        });
}

type Clicks<'w, 's> = Query<'w, 's, (&'static Item, &'static Interaction), Changed<Interaction>>;
type Panels<'w, 's> = (
    Query<'w, 's, Entity, With<PauseMenuRoot>>,
    Query<'w, 's, Entity, With<Page>>,
    Query<'w, 's, (), With<SettingsOverlayRoot>>,
);
type Camp<'w, 's> = (
    Query<'w, 's, &'static Transform, With<Player>>,
    Query<'w, 's, &'static GridCoords, With<SkyCheckpoint>>,
);
pub fn journal(
    mut commands: Commands,
    (mut level, mut tide, art, server): (
        ResMut<SkyLevelRuntime>,
        ResMut<Tide>,
        Res<Art>,
        Res<AssetServer>,
    ),
    (mut pause, mut loaded, mut next): (
        ResMut<PauseManager>,
        ResMut<LoadedGameState>,
        ResMut<NextState<GameState>>,
    ),
    (root, old, overlay): Panels,
    (buttons, input): (Clicks, crate::systems::input::MenuInput),
    (player, lamps): Camp,
    mut was_pad: Local<bool>,
) {
    if level.ascent.is_some()
        || !enabled(&level)
        || !overlay.is_empty()
        || !matches!(*next, NextState::Unchanged)
    {
        return;
    }
    let (Ok(parent), Ok(p), Some(snapshot)) = (
        root.single(),
        player.single(),
        pause.preserved_state.as_mut(),
    ) else {
        return;
    };
    let near = lamps
        .iter()
        .any(|c| point(*c).distance(p.translation.truncate()) <= 104.);
    let mut refresh = old.is_empty() || *was_pad != input.pad_prompts();
    *was_pad = input.pad_prompts();
    let old_index = tide.cursor;
    let mut selected = None;
    let mut travel = input.edge(KeyCode::KeyR, GamepadButton::North);
    let mut cycle = input.edge(KeyCode::KeyT, GamepadButton::East);
    let mut equip = input.edge(KeyCode::KeyE, GamepadButton::South);
    let mut clicked = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .iter()
    .position(|k| input.key(*k))
    .map(|i| Tool::ALL[i]);
    for (item, action) in &buttons {
        if *action != Interaction::Pressed {
            continue;
        }
        match *item {
            Item::Gear(w) => clicked = Some(w),
            Item::Find(i) => {
                equip = tide.cursor == i;
                tide.cursor = i;
                refresh = true;
            }
            Item::SelectLamp(id) => selected = Some(id),
            Item::Travel => travel = true,
            Item::CycleTide => cycle = true,
        }
    }
    if input.horizontal() > 0 {
        tide.cursor = (tide.cursor + 1) % 6;
        refresh = true;
    }
    if input.horizontal() < 0 {
        tide.cursor = (tide.cursor + 5) % 6;
        refresh = true;
    }
    let i = tide.cursor;
    let destination = last_lamp(&level, i).filter(|_| near);
    if old_index != i {
        tide.destination = 0;
    } else if let Some(last) = destination {
        let delta = input.vertical();
        let lamp = selected
            .unwrap_or(tide.destination + delta)
            .rem_euclid(last + 1);
        refresh |= lamp != tide.destination;
        tide.destination = lamp;
    }
    let reserve = input.button(GamepadButton::RightTrigger);
    if near && (reserve || input.button(GamepadButton::LeftTrigger)) {
        let voyage = &level.voyage;
        let current = if reserve {
            voyage.spare.unwrap_or(voyage.main)
        } else {
            voyage.main
        };
        let count = Tool::ALL
            .iter()
            .filter(|tool| tool.stage() <= voyage.furthest)
            .count();
        if count > 1 {
            clicked = Some(Tool::ALL[(current as usize + 1) % count]);
        }
    }
    if near && let Some(w) = clicked {
        level.voyage.equip(w, reserve || input.shift());
        refresh = true;
    }
    if near && equip {
        level.voyage.wear(Relic::ALL[i]);
        refresh = true;
    }
    if near && cycle && level.boss_practice.is_some() {
        level.voyage.boon = match level.voyage.boon {
            None => Some(Blessing::High),
            Some(Blessing::High) => Some(Blessing::Low),
            Some(Blessing::Low) => None,
        };
        refresh = true;
    }
    if refresh {
        snapshot.voyage = Some(level.voyage.clone());
        for id in &old {
            commands.entity(id).despawn();
        }
        commands.entity(parent).with_children(|root| {
            panel(
                root,
                &Kit::new(Some(&server)),
                &art,
                &level,
                &tide,
                near,
                input.pad_prompts(),
            )
        });
    }
    if travel
        && level.boss_practice.is_none()
        && (level.visiting.is_some() || destination.is_some())
    {
        let mut state = snapshot.clone();
        if let Some(home) = &level.visiting {
            state.campaign = Some(home.clone());
            loaded.visit = None;
        } else {
            let Some(home) = state.campaign.take() else {
                return;
            };
            loaded.visit = Some(home);
            state.campaign = Some(CampaignProgress {
                stage: Stage::ALL[i],
                checkpoint_id: tide.destination,
                completed_arenas: default(),
            });
        }
        loaded.state = Some(state);
        loaded.should_restore = true;
        pause.clear_pause_state();
        next.set(GameState::Playing);
    }
}

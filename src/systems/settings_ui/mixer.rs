//! The mix is a device preference. Loading an older campaign cannot undo it.
use super::{AudioSettings, GameAssets, SettingsMenuText, palette};
use crate::systems::save;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    #[default]
    Master,
    Music,
    Effects,
}

impl Channel {
    const ALL: [Self; 3] = [Self::Master, Self::Music, Self::Effects];

    fn volume(self, mix: &AudioSettings) -> f32 {
        match self {
            Self::Master => mix.master_volume,
            Self::Music => mix.music_volume,
            Self::Effects => mix.sfx_volume,
        }
    }

    fn set(self, mix: &mut AudioSettings, value: f32) {
        match self {
            Self::Master => mix.master_volume = value,
            Self::Music => mix.music_volume = value,
            Self::Effects => mix.sfx_volume = value,
        }
    }
}

#[derive(Resource)]
pub struct VolumeControlState {
    previous: [f32; 3],
    dirty: bool,
    failed: bool,
}

impl Default for VolumeControlState {
    fn default() -> Self {
        Self {
            previous: [0.5, 0.5, 0.7],
            dirty: false,
            failed: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Levels {
    tenths: [u8; 3],
    restore: [u8; 3],
}

fn file() -> PathBuf {
    #[cfg(not(target_arch = "wasm32"))]
    let base = save::desktop::root();
    #[cfg(target_arch = "wasm32")]
    let base = PathBuf::new();
    base.join("saves/audio.ron")
}

fn read(path: &Path) -> io::Result<(AudioSettings, VolumeControlState)> {
    #[cfg(target_arch = "wasm32")]
    let input = save::web_storage::read_to_string(path)?;
    #[cfg(not(target_arch = "wasm32"))]
    let input = std::fs::read_to_string(path)?;
    let levels: Levels = ron::from_str(&input).map_err(io::Error::other)?;
    let mut mix = AudioSettings::default();
    let mut controls = VolumeControlState::default();
    for channel in Channel::ALL {
        let i = channel as usize;
        channel.set(&mut mix, f32::from(levels.tenths[i].min(10)) / 10.);
        controls.previous[i] = f32::from(levels.restore[i].clamp(1, 10)) / 10.;
    }
    Ok((mix, controls))
}

pub(crate) fn install(app: &mut App) {
    if !app.world().contains_resource::<AudioSettings>() {
        match read(&file()) {
            Ok((mix, controls)) => {
                app.insert_resource(mix).insert_resource(controls);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => warn!("Audio settings unavailable: {e}"),
        }
    }
    app.init_resource::<AudioSettings>()
        .init_resource::<VolumeControlState>();
}

fn write(path: &Path, mix: &AudioSettings, controls: &VolumeControlState) -> io::Result<()> {
    let step = |v: f32| (v.clamp(0., 1.) * 10.).round() as u8;
    let levels = Levels {
        tenths: Channel::ALL.map(|channel| step(channel.volume(mix))),
        restore: controls.previous.map(step),
    };
    let data = ron::to_string(&levels).map_err(io::Error::other)?;
    save::atomic_write_file(path, data.as_bytes())
}

#[derive(Component)]
pub struct MixHint;

pub fn persist(
    mix: Res<AudioSettings>,
    mut controls: ResMut<VolumeControlState>,
    mut hints: Query<&mut Text, With<MixHint>>,
) {
    if controls.dirty {
        controls.dirty = false;
        let result = write(&file(), &mix, &controls);
        controls.failed = result.is_err();
        if let Err(e) = result {
            warn!("Failed to save audio settings: {e}");
        }
    }
    for mut hint in &mut hints {
        let message = if controls.failed {
            "Volume changed for this session. Save failed."
        } else {
            SettingsMenuText::VOLUME_HINT
        };
        if hint.as_str() != message {
            **hint = message.into();
        }
    }
}

#[derive(Component)]
pub struct VolumeIconButton;
#[derive(Component)]
pub struct VolumeIconImage;
#[derive(Component)]
pub struct VolumeDownButton;
#[derive(Component)]
pub struct VolumeUpButton;
#[derive(Component)]
pub struct VolumeBarFill;
#[derive(Component)]
pub struct VolumePercentText;

type Interactions<'w, 's> = Query<
    'w,
    's,
    (
        &'static Interaction,
        &'static mut BackgroundColor,
        Option<&'static Channel>,
        Has<VolumeIconButton>,
        Has<VolumeDownButton>,
    ),
    (
        Changed<Interaction>,
        With<Button>,
        Or<(
            With<VolumeIconButton>,
            With<VolumeDownButton>,
            With<VolumeUpButton>,
        )>,
    ),
>;

pub fn handle_volume_control_interactions(
    mut buttons: Interactions,
    mut mix: ResMut<AudioSettings>,
    mut controls: ResMut<VolumeControlState>,
) {
    for (interaction, mut color, channel, mute, down) in &mut buttons {
        color.0 = match *interaction {
            Interaction::Pressed => {
                let channel = channel.copied().unwrap_or_default();
                let at = channel as usize;
                let old = channel.volume(&mix);
                if old > 0. {
                    controls.previous[at] = old.clamp(0.1, 1.);
                }
                let next = if mute {
                    if old > 0. { 0. } else { controls.previous[at] }
                } else {
                    old + if down { -0.1 } else { 0.1 }
                };
                let value = (next.clamp(0., 1.) * 10.).round() / 10.;
                if value > 0. {
                    controls.previous[at] = value;
                }
                if old != value {
                    channel.set(&mut mix, value);
                    controls.dirty = true;
                }
                palette::BTN_PRESS
            }
            Interaction::Hovered => palette::BACK_HOVER,
            Interaction::None => palette::BTN_IDLE,
        };
    }
}

pub fn update_volume_control_display(
    mix: Res<AudioSettings>,
    assets: Option<Res<GameAssets>>,
    mut bars: Query<(&mut Node, Option<&Channel>), With<VolumeBarFill>>,
    mut labels: Query<(&mut Text, Option<&Channel>), With<VolumePercentText>>,
    mut icons: Query<(&mut ImageNode, Option<&Channel>), With<VolumeIconImage>>,
) {
    if !mix.is_changed() {
        return;
    }
    let volume = |channel: Option<&Channel>| channel.copied().unwrap_or_default().volume(&mix);
    for (mut bar, c) in &mut bars {
        bar.width = percent(volume(c) * 100.);
    }
    for (mut label, c) in &mut labels {
        **label = format!("{:.0}%", volume(c) * 100.);
    }
    if let Some(assets) = assets {
        for (mut icon, c) in &mut icons {
            icon.image = if volume(c) > 0. {
                assets.volume_icon.clone()
            } else {
                assets.volume_muted_icon.clone()
            };
        }
    }
}

pub(super) fn panel(
    parent: &mut ChildSpawnerCommands,
    font: Handle<Font>,
    icon: Handle<Image>,
    muted: Handle<Image>,
    mix: &AudioSettings,
) {
    let text = |s: &str, size, color| {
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
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(14)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(palette::SECTION),
            BorderColor::all(palette::SECTION_BORDER),
        ))
        .with_children(|section| {
            for channel in Channel::ALL {
                let value = channel.volume(mix);
                let title = match channel {
                    Channel::Master => "Master",
                    Channel::Music => "Music",
                    Channel::Effects => "Effects",
                };
                section
                    .spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(9),
                        ..default()
                    })
                    .with_children(|row| {
                        let button = || {
                            (
                                Button,
                                channel,
                                Node {
                                    width: px(38),
                                    height: px(36),
                                    border: UiRect::all(px(1)),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BackgroundColor(palette::BTN_IDLE),
                                BorderColor::all(palette::BTN_BORDER_IDLE),
                            )
                        };
                        let image = if value > 0. {
                            icon.clone()
                        } else {
                            muted.clone()
                        };
                        row.spawn((
                            button(),
                            VolumeIconButton,
                            children![(
                                ImageNode::new(image),
                                Node {
                                    width: px(22),
                                    height: px(22),
                                    ..default()
                                },
                                VolumeIconImage,
                                channel,
                            )],
                        ));
                        row.spawn((
                            text(title, 16., palette::LABEL),
                            Node {
                                width: px(62),
                                ..default()
                            },
                        ));
                        row.spawn((
                            Node {
                                flex_grow: 1.,
                                height: px(10),
                                ..default()
                            },
                            BackgroundColor(palette::TRACK),
                            children![(
                                Node {
                                    width: percent(value * 100.),
                                    height: percent(100),
                                    ..default()
                                },
                                BackgroundColor(palette::FILL),
                                VolumeBarFill,
                                channel
                            )],
                        ));
                        row.spawn((
                            text(&format!("{:.0}%", value * 100.), 15., palette::PERCENT),
                            Node {
                                width: px(44),
                                ..default()
                            },
                            VolumePercentText,
                            channel,
                        ));
                        row.spawn((
                            button(),
                            VolumeDownButton,
                            children![text(SettingsMenuText::VOLUME_DOWN, 22., palette::TITLE)],
                        ));
                        row.spawn((
                            button(),
                            VolumeUpButton,
                            children![text(SettingsMenuText::VOLUME_UP, 22., palette::TITLE)],
                        ));
                    });
            }
            section.spawn((
                MixHint,
                text(SettingsMenuText::VOLUME_HINT, 14., palette::LABEL),
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn a_muted_track_round_trips_without_resetting_other_channels() {
        let path = std::env::temp_dir().join(format!("audio-{}.ron", uuid::Uuid::new_v4()));
        let mut app = App::new();
        let w = app.world_mut();
        w.init_resource::<AudioSettings>();
        w.init_resource::<VolumeControlState>();
        let click = |w: &mut World, channel: Channel, button: bool| {
            let mut row = w.spawn((
                Button,
                Interaction::Pressed,
                BackgroundColor::default(),
                channel,
            ));
            if button {
                row.insert(VolumeIconButton);
            } else {
                row.insert(VolumeUpButton);
            }
            let id = row.id();
            w.run_system_once(handle_volume_control_interactions)
                .unwrap();
            w.despawn(id);
        };
        click(w, Channel::Music, false);
        click(w, Channel::Music, true);
        click(w, Channel::Effects, false);
        write(
            &path,
            w.resource::<AudioSettings>(),
            w.resource::<VolumeControlState>(),
        )
        .unwrap();
        let (mix, controls) = read(&path).unwrap();
        assert_eq!(
            (mix.master_volume, mix.music_volume, mix.sfx_volume),
            (1., 0., 0.8)
        );
        w.insert_resource(mix);
        w.insert_resource(controls);
        click(w, Channel::Music, true);
        click(w, Channel::Master, true);
        let mix = w.resource::<AudioSettings>();
        assert_eq!(
            (mix.master_volume, mix.music_volume, mix.sfx_volume),
            (0., 0.6, 0.8)
        );
        click(w, Channel::Master, true);
        assert_eq!(w.resource::<AudioSettings>().master_volume, 1.);
    }
}

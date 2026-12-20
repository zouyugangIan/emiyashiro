//! Physical controls end here. A press retains its modifiers until a simulation
//! step consumes it, even if the player releases the keys between renders.
use super::bindings::{Binding, KeyMap};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Standard,
    Mirror,
    Classic,
    Custom,
}

impl Layout {
    pub fn hint(self) -> &'static str {
        match self {
            Self::Standard => {
                "A/D Move   Space Jump   J Light   K Heavy   L Ranged   Shift Step   U Release   I Ultimate"
            }
            Self::Mirror => {
                "Arrows Move   Space Jump   Z Light   X Heavy   C Ranged   Shift Step   F Release   G Ultimate"
            }
            Self::Custom => "Custom keyboard",
            Self::Classic => {
                "A/D Move   Space Jump   J/Z/L Light   K Heavy   X Ranged   Down + K Ultimate   Ctrl + V Release"
            }
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shake {
    #[default]
    Full,
    Reduced,
    Off,
}

#[derive(Resource, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatSettings {
    pub layout: Layout,
    pub shake: Shake,
    pub custom: KeyMap,
}

impl CombatSettings {
    const FILE: &str = "saves/controls.ron";

    pub fn load() -> Self {
        #[cfg(target_arch = "wasm32")]
        let data = crate::systems::save::web_storage::read_to_string(Self::FILE);
        #[cfg(not(target_arch = "wasm32"))]
        let data = std::fs::read_to_string(crate::systems::save::desktop::root().join(Self::FILE));
        data.ok()
            .and_then(|s| ron::from_str(&s).ok())
            .unwrap_or_default()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn save(&self) -> std::io::Result<()> {
        let data = ron::to_string(self).map_err(std::io::Error::other)?;
        crate::systems::save::web_storage::atomic_write_file(Self::FILE.as_ref(), data.as_bytes())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self) -> std::io::Result<()> {
        use std::io::Write;
        let root = crate::systems::save::desktop::root();
        std::fs::create_dir_all(root.join("saves"))?;
        let data = ron::to_string(self).map_err(std::io::Error::other)?;
        atomicwrites::AtomicFile::new(root.join(Self::FILE), atomicwrites::AllowOverwrite)
            .write(|f| f.write_all(data.as_bytes()))
            .map_err(std::io::Error::other)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Light,
    Heavy,
    Ranged,
    Step,
    Release,
    Ultimate,
    Direct(u8),
}

#[derive(Debug, Clone, Copy)]
pub struct Press {
    pub intent: Intent,
    pub horizontal: i8,
    pub down: bool,
    pub shift: bool,
    pub classic: bool,
}

/// A single follow-up slot shared by melee, spells and new Tide throws.
/// The first accepted edge owns it until execution or cancellation.
#[derive(Debug, Clone, Copy)]
pub enum BufferedAction {
    Attack(Press),
    /// An early cancel request is valid only for the attack about to hit.
    OnHit {
        press: Press,
        serial: u32,
    },
    Throw {
        direction: i8,
        reserve: bool,
        ticks: u8,
    },
}

#[derive(Default)]
pub struct CombatInput {
    pub pressed: Option<Press>,
    pub queued: Option<BufferedAction>,
    pub notice: Option<(&'static str, f32)>,
}

impl CombatInput {
    pub fn notify(&mut self, message: &'static str) {
        self.notice = Some((message, 1.3));
    }
}

pub struct Controls<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub pad: Option<&'a Gamepad>,
    pub map: KeyMap,
    pub layout: Layout,
}

impl Controls<'_> {
    pub fn held(&self, button: GamepadButton) -> bool {
        self.pad.is_some_and(|p| p.pressed(button))
    }

    pub fn edge(&self, button: GamepadButton) -> bool {
        self.pad.is_some_and(|p| p.just_pressed(button))
    }

    pub fn light(&self) -> bool {
        self.keys.pressed(self.map.key(Binding::Light))
            || (self.layout == Layout::Classic
                && self.keys.any_pressed([KeyCode::KeyZ, KeyCode::KeyL]))
            || self.held(GamepadButton::West)
    }

    pub fn ranged(&self) -> bool {
        self.keys.pressed(self.map.key(Binding::Ranged)) || self.held(GamepadButton::East)
    }

    pub fn attack(&self, horizontal: i8, down: bool) -> Option<Press> {
        use GamepadButton as Pad;
        use KeyCode::*;
        let [light, heavy, ranged, release, ultimate] = [
            Binding::Light,
            Binding::Heavy,
            Binding::Ranged,
            Binding::Release,
            Binding::Ultimate,
        ]
        .map(|b| self.map.key(b));
        let keys = self.keys;
        let step = self.map.key(Binding::Step);
        let shift =
            keys.pressed(step) || (self.layout != Layout::Custom && keys.pressed(ShiftRight));
        let classic = self.layout == Layout::Classic;
        let row = [KeyY, KeyU, KeyI, KeyO, KeyP]
            .into_iter()
            .position(|k| keys.just_pressed(k));
        let pad = [
            (Pad::LeftTrigger, Intent::Release),
            (Pad::RightTrigger2, Intent::Ultimate),
            (Pad::North, Intent::Heavy),
            (Pad::East, Intent::Ranged),
            (Pad::West, Intent::Light),
            (Pad::RightTrigger, Intent::Step),
        ]
        .into_iter()
        .find(|(button, _)| self.edge(*button));
        if let Some((_, intent)) = pad {
            return Some(Press {
                intent,
                horizontal,
                down,
                shift: self.held(Pad::RightTrigger),
                classic: false,
            });
        }
        let intent = if keys.just_pressed(release)
            && (!classic || shift || keys.any_pressed([ControlLeft, ControlRight]))
        {
            Intent::Release
        } else if classic && let Some(index) = row {
            Intent::Direct(index as u8 + 1)
        } else if !classic && keys.just_pressed(ultimate) {
            Intent::Ultimate
        } else if keys.just_pressed(heavy) {
            Intent::Heavy
        } else if keys.just_pressed(ranged) {
            Intent::Ranged
        } else if keys.just_pressed(light) || (classic && keys.any_just_pressed([KeyZ, KeyL])) {
            Intent::Light
        } else if !classic
            && (keys.just_pressed(step)
                || (self.layout != Layout::Custom && keys.just_pressed(ShiftRight)))
        {
            Intent::Step
        } else {
            return None;
        };
        Some(Press {
            intent,
            horizontal,
            down,
            shift,
            classic,
        })
    }
}

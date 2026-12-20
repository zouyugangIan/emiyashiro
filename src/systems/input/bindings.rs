//! The custom layout has exactly one key per action. Preset aliases stay
//! outside the map so rebinding an arrow or Shift cannot trigger two moves.
use super::controls::{CombatSettings, Layout};
use bevy::prelude::KeyCode::{self, *};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Left,
    Right,
    Down,
    Jump,
    Light,
    Heavy,
    Ranged,
    Step,
    Throw,
    Release,
    Ultimate,
}

impl Binding {
    pub const ALL: [Self; 11] = [
        Self::Left,
        Self::Right,
        Self::Down,
        Self::Jump,
        Self::Light,
        Self::Heavy,
        Self::Ranged,
        Self::Step,
        Self::Throw,
        Self::Release,
        Self::Ultimate,
    ];

    pub fn label(self) -> &'static str {
        [
            "Left",
            "Right",
            "Down",
            "Jump",
            "Light",
            "Heavy",
            "Ranged",
            "Step",
            "Throw / Recall",
            "Release",
            "Ultimate",
        ][self as usize]
    }
}

// Stable display names also keep controls.ron readable without depending on
// the engine's debug format. Escape remains the route back to settings.
const KEYS: &[(KeyCode, &str)] = &[
    (KeyA, "A"),
    (KeyB, "B"),
    (KeyC, "C"),
    (KeyD, "D"),
    (KeyE, "E"),
    (KeyF, "F"),
    (KeyG, "G"),
    (KeyH, "H"),
    (KeyI, "I"),
    (KeyJ, "J"),
    (KeyK, "K"),
    (KeyL, "L"),
    (KeyM, "M"),
    (KeyN, "N"),
    (KeyO, "O"),
    (KeyP, "P"),
    (KeyQ, "Q"),
    (KeyR, "R"),
    (KeyS, "S"),
    (KeyT, "T"),
    (KeyU, "U"),
    (KeyV, "V"),
    (KeyW, "W"),
    (KeyX, "X"),
    (KeyY, "Y"),
    (KeyZ, "Z"),
    (Digit0, "0"),
    (Digit1, "1"),
    (Digit2, "2"),
    (Digit3, "3"),
    (Digit4, "4"),
    (Digit5, "5"),
    (Digit6, "6"),
    (Digit7, "7"),
    (Digit8, "8"),
    (Digit9, "9"),
    (Numpad0, "Num 0"),
    (Numpad1, "Num 1"),
    (Numpad2, "Num 2"),
    (Numpad3, "Num 3"),
    (Numpad4, "Num 4"),
    (Numpad5, "Num 5"),
    (Numpad6, "Num 6"),
    (Numpad7, "Num 7"),
    (Numpad8, "Num 8"),
    (Numpad9, "Num 9"),
    (ArrowLeft, "Left"),
    (ArrowRight, "Right"),
    (ArrowUp, "Up"),
    (ArrowDown, "Down"),
    (Space, "Space"),
    (ShiftLeft, "L Shift"),
    (ShiftRight, "R Shift"),
    (ControlLeft, "L Ctrl"),
    (ControlRight, "R Ctrl"),
    (Comma, ","),
    (Period, "."),
    (Slash, "/"),
    (Semicolon, ";"),
    (Quote, "'"),
    (BracketLeft, "["),
    (BracketRight, "]"),
    (Minus, "-"),
    (Equal, "="),
    (Enter, "Enter"),
    (Backspace, "Backspace"),
    (NumpadEnter, "Num Enter"),
    (PageUp, "PgUp"),
    (PageDown, "PgDn"),
    (Home, "Home"),
    (End, "End"),
];

fn name(key: KeyCode) -> Option<&'static str> {
    KEYS.iter()
        .find(|entry| entry.0 == key)
        .map(|entry| entry.1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[String; 11]", into = "[String; 11]")]
pub struct KeyMap([KeyCode; 11]);

impl Default for KeyMap {
    fn default() -> Self {
        Self([
            KeyA, KeyD, KeyS, Space, KeyJ, KeyK, KeyL, ShiftLeft, KeyH, KeyU, KeyI,
        ])
    }
}

impl From<KeyMap> for [String; 11] {
    fn from(map: KeyMap) -> Self {
        map.0.map(|key| name(key).unwrap().into())
    }
}

impl TryFrom<[String; 11]> for KeyMap {
    type Error = &'static str;

    fn try_from(names: [String; 11]) -> Result<Self, Self::Error> {
        let mut map = Self::default();
        for (i, label) in names.into_iter().enumerate() {
            let key = KEYS
                .iter()
                .find(|entry| entry.1 == label)
                .ok_or("Unknown key")?
                .0;
            if map.0[..i].contains(&key) {
                return Err("Duplicate key");
            }
            map.0[i] = key;
        }
        Ok(map)
    }
}

impl KeyMap {
    pub fn key(self, action: Binding) -> KeyCode {
        self.0[action as usize]
    }

    pub fn label(self, action: Binding) -> &'static str {
        name(self.key(action)).unwrap()
    }

    pub fn assign(&mut self, action: Binding, key: KeyCode) -> bool {
        if name(key).is_none() {
            return false;
        }
        if let Some(other) = self.0.iter().position(|&k| k == key) {
            self.0.swap(action as usize, other);
        } else {
            self.0[action as usize] = key;
        }
        true
    }

    pub fn hint(self) -> String {
        use Binding::*;
        let [
            left,
            right,
            jump,
            light,
            heavy,
            ranged,
            step,
            release,
            ultimate,
        ] = [
            Left, Right, Jump, Light, Heavy, Ranged, Step, Release, Ultimate,
        ]
        .map(|a| self.label(a));
        format!(
            "{left}/{right} Move   {jump} Jump   {light} Light   {heavy} Heavy   {ranged} Ranged   {step} Step   {release} Release   {ultimate} Ultimate"
        )
    }
}

impl CombatSettings {
    pub fn keymap(&self) -> KeyMap {
        match self.layout {
            Layout::Standard => KeyMap::default(),
            Layout::Mirror => KeyMap([
                ArrowLeft, ArrowRight, ArrowDown, ArrowUp, KeyZ, KeyX, KeyC, ShiftLeft, KeyV, KeyF,
                KeyG,
            ]),
            Layout::Classic => KeyMap([
                KeyA, KeyD, KeyS, Space, KeyJ, KeyK, KeyX, ShiftLeft, KeyH, KeyV, KeyI,
            ]),
            Layout::Custom => self.custom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::{input::*, network::NetworkResource};
    use bevy::prelude::{App, ButtonInput, Time, Update, default};

    #[test]
    fn old_controls_load_and_custom_swaps_survive_a_round_trip() {
        let mut settings: CombatSettings = ron::from_str("(layout: Mirror, shake: Off)").unwrap();
        assert_eq!(settings.layout, Layout::Mirror);
        let map = &mut settings.custom;
        assert!(!map.assign(Binding::Light, Escape));
        assert!(map.assign(Binding::Light, Space));
        assert_eq!(map.key(Binding::Jump), KeyJ);
        assert!(map.assign(Binding::Throw, Numpad2));
        settings.layout = Layout::Custom;
        let saved = ron::to_string(&settings).unwrap();
        let loaded: CombatSettings = ron::from_str(&saved).unwrap();
        assert_eq!(loaded.keymap(), settings.custom);
        assert!(loaded.keymap().hint().contains("J Jump   Space Light"));
        assert_eq!(loaded.keymap().label(Binding::Throw), "Num 2");
        let mut keys: [String; 11] = settings.custom.into();
        keys[0] = keys[1].clone();
        assert!(KeyMap::try_from(keys).is_err());
    }

    #[test]
    fn custom_keys_drive_the_real_input_edges_without_hidden_aliases() {
        let mut app = App::new();
        let mut settings = CombatSettings {
            layout: Layout::Custom,
            ..default()
        };
        for (binding, key) in Binding::ALL.into_iter().zip([
            KeyF, KeyG, KeyT, KeyY, ArrowLeft, ArrowUp, ArrowDown, KeyZ, Space, KeyW, ShiftRight,
        ]) {
            assert!(settings.custom.assign(binding, key));
        }
        app.insert_resource(settings)
            .init_resource::<GameInput>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NetworkInputSyncState>()
            .init_resource::<NetworkResource>()
            .init_resource::<Time>()
            .add_systems(Update, update_game_input);
        use controls::Intent;
        for (key, intent) in [
            (ArrowLeft, Intent::Light),
            (ArrowUp, Intent::Heavy),
            (ArrowDown, Intent::Ranged),
            (KeyZ, Intent::Step),
            (KeyW, Intent::Release),
            (ShiftRight, Intent::Ultimate),
        ] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            let input = app.world().resource::<GameInput>();
            let press = input.combat.pressed.unwrap();
            assert_eq!(press.intent, intent);
            assert_eq!(press.shift, key == KeyZ);
            assert!(!input.move_left && !input.jump && !input.crouch);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.world_mut().resource_mut::<GameInput>().reset();
        }
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        for key in [KeyF, KeyT, Space, KeyZ, ArrowDown] {
            keys.press(key);
        }
        app.update();
        let input = app.world().resource::<GameInput>();
        assert_eq!(input.tide, Some((-1, true)));
        assert!(!input.jump);
        let press = input.combat.pressed.unwrap();
        assert!(
            press.shift && press.down && press.horizontal == -1 && press.intent == Intent::Ranged
        );
        app.world_mut().resource_mut::<GameInput>().reset();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        for key in [KeyG, KeyY, KeyA, KeyD, KeyS, KeyJ, KeyH, ShiftLeft] {
            keys.press(key);
        }
        app.update();
        let input = app.world().resource::<GameInput>();
        assert!(
            input.move_right && !input.move_left && !input.crouch && input.jump_pressed_this_frame
        );
        assert!(input.combat.pressed.is_none() && input.tide.is_none());
    }
}

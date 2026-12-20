//! 输入处理系统
//!
//! 包含游戏输入的捕获、状态管理与网络同步。

pub mod bindings;
pub mod controls;
use bevy::prelude::*;
use controls::{CombatInput, CombatSettings, Controls, Intent};

#[derive(Resource, Debug, Clone)]
pub struct NetworkInputSyncState {
    pub next_sequence: u32,
    pub last_sent_move_x: f32,
    pub last_sent_move_y: f32,
    pub last_state_send_time: f32,
    pub state_send_interval_secs: f32,
    pub sent_state_count: u64,
    pub sent_event_count: u64,
}

impl Default for NetworkInputSyncState {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            last_sent_move_x: 0.0,
            last_sent_move_y: 0.0,
            last_state_send_time: f32::NEG_INFINITY,
            state_send_interval_secs: 0.1,
            sent_state_count: 0,
            sent_event_count: 0,
        }
    }
}

/// 游戏输入资源
///
/// 存储当前持续输入、本帧边沿输入和跳跃缓冲。
#[derive(Resource, Default)]
pub struct GameInput {
    // 移动输入
    pub move_left: bool,
    pub move_right: bool,
    pub jump: bool,
    pub crouch: bool,

    // 菜单输入
    pub confirm: bool,
    pub cancel: bool,
    pub pause: bool,

    pub combat: CombatInput,
    pub tide: Option<(i8, bool)>,

    // 特殊输入
    pub action1: bool, // 默认平A / 近战挥刀
    pub action2: bool, // 投影魔术（远程）
    pub action1_pressed_this_frame: bool,
    pub action2_pressed_this_frame: bool,
    pub jump_pressed_this_frame: bool,
    pub jump_buffer_seconds: f32,
}

/// 更新游戏输入系统
///
/// 从键盘输入更新 [`GameInput`]，并将边沿事件与持续状态发送到服务器。
pub fn update_game_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut game_input: ResMut<GameInput>,
    time: Res<Time>,
    net: Res<crate::systems::network::NetworkResource>,
    online: Option<Res<crate::systems::network::OnlineRun>>,
    mut net_sync: ResMut<NetworkInputSyncState>,
    (settings, pads): (Option<Res<CombatSettings>>, Query<&Gamepad>),
) {
    const JUMP_BUFFER_DURATION: f32 = 0.15;

    let current_time = time.elapsed_secs();
    use bindings::Binding;
    let defaults = CombatSettings::default();
    let settings = settings.as_deref().unwrap_or(&defaults);
    let map = settings.keymap();
    let custom = settings.layout == controls::Layout::Custom;
    let controls = Controls {
        map,
        keys: &keyboard_input,
        pad: pads.iter().next(),
        layout: settings.layout,
    };
    let stick = controls.pad.map(Gamepad::left_stick).unwrap_or_default();
    let new_move_left = keyboard_input.pressed(map.key(Binding::Left))
        || (!custom && keyboard_input.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]))
        || controls.held(GamepadButton::DPadLeft)
        || stick.x < -0.4;
    let new_move_right = keyboard_input.pressed(map.key(Binding::Right))
        || (!custom && keyboard_input.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]))
        || controls.held(GamepadButton::DPadRight)
        || stick.x > 0.4;
    let jumps = [
        KeyCode::KeyW,
        KeyCode::ArrowUp,
        KeyCode::Space,
        KeyCode::Numpad8,
    ];
    let new_jump = keyboard_input.pressed(map.key(Binding::Jump))
        || (!custom && keyboard_input.any_pressed(jumps))
        || controls.held(GamepadButton::South);
    let new_jump_just_pressed = keyboard_input.just_pressed(map.key(Binding::Jump))
        || (!custom && keyboard_input.any_just_pressed(jumps))
        || controls.edge(GamepadButton::South);
    let new_crouch = keyboard_input.pressed(map.key(Binding::Down))
        || (!custom && keyboard_input.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]))
        || controls.held(GamepadButton::DPadDown)
        || stick.y < -0.5;

    // 同时按下左右时仅清空水平移动，不中断本帧其它输入更新（避免丢失跳跃/起身）。
    let (resolved_move_left, resolved_move_right) = if new_move_left && new_move_right {
        (false, false)
    } else {
        (new_move_left, new_move_right)
    };

    let new_action1 = controls.light();
    let new_action2 = controls.ranged();
    let horizontal = resolved_move_right as i8 - resolved_move_left as i8;
    let press = controls.attack(horizontal, new_crouch);

    // 更新菜单输入
    let new_confirm =
        keyboard_input.pressed(KeyCode::Enter) || keyboard_input.pressed(KeyCode::Space);
    let new_cancel =
        keyboard_input.pressed(KeyCode::KeyQ) || keyboard_input.pressed(KeyCode::Backspace);
    let new_pause =
        keyboard_input.just_pressed(KeyCode::Escape) || controls.edge(GamepadButton::Start);
    if new_pause {
        game_input.reset();
        game_input.pause = true;
        return;
    }

    // Keep one edge across renders without a fixed step. Holding a key across
    // pause/resume never synthesizes a new attack.
    if game_input.combat.pressed.is_none() {
        game_input.combat.pressed = press;
    }
    game_input.action1_pressed_this_frame = press.is_some_and(|p| p.intent == Intent::Light);
    game_input.action2_pressed_this_frame = press.is_some_and(|p| p.intent == Intent::Ranged);
    let jump_event = new_jump && !game_input.jump;
    if new_jump_just_pressed {
        game_input.jump_pressed_this_frame = true;
        game_input.jump_buffer_seconds = JUMP_BUFFER_DURATION;
    }

    // 更新输入状态
    game_input.move_left = resolved_move_left;
    game_input.move_right = resolved_move_right;
    game_input.jump = new_jump;
    game_input.crouch = new_crouch;
    game_input.action1 = new_action1;
    game_input.action2 = new_action2;
    game_input.confirm = new_confirm;
    game_input.cancel = new_cancel;
    game_input.pause = new_pause;

    let tool = map.key(Binding::Throw);
    if online.is_none()
        && game_input.tide.is_none()
        && (keyboard_input.just_pressed(tool) || controls.edge(GamepadButton::LeftTrigger2))
    {
        game_input.tide = Some((horizontal, new_crouch));
    }
    // Send actions to server
    if online.is_some()
        && net.status == crate::systems::network::NetworkStatus::Connected
        && let Some(tx) = &net.action_tx
    {
        // Instant events use edge-triggered stream.
        if jump_event {
            let sequence = net_sync.next_sequence;
            net_sync.next_sequence = net_sync.next_sequence.wrapping_add(1);
            let _ = tx.send(crate::protocol::PlayerAction::InputEvent {
                sequence,
                kind: crate::protocol::InputEventKind::Jump,
            });
            net_sync.sent_event_count = net_sync.sent_event_count.wrapping_add(1);
        }

        if game_input.action1_pressed_this_frame {
            let sequence = net_sync.next_sequence;
            net_sync.next_sequence = net_sync.next_sequence.wrapping_add(1);
            let _ = tx.send(crate::protocol::PlayerAction::InputEvent {
                sequence,
                kind: crate::protocol::InputEventKind::Attack,
            });
            net_sync.sent_event_count = net_sync.sent_event_count.wrapping_add(1);
        }

        // Continuous movement uses state stream with delta + throttle.
        let x = if resolved_move_right {
            1.0
        } else if resolved_move_left {
            -1.0
        } else {
            0.0
        };
        let y = if new_crouch { -1.0 } else { 0.0 };

        let state_changed = (x - net_sync.last_sent_move_x).abs() > f32::EPSILON
            || (y - net_sync.last_sent_move_y).abs() > f32::EPSILON;
        let throttle_expired =
            current_time - net_sync.last_state_send_time >= net_sync.state_send_interval_secs;
        if state_changed || throttle_expired {
            let sequence = net_sync.next_sequence;
            net_sync.next_sequence = net_sync.next_sequence.wrapping_add(1);
            let _ = tx.send(crate::protocol::PlayerAction::InputState { sequence, x, y });
            net_sync.last_sent_move_x = x;
            net_sync.last_sent_move_y = y;
            net_sync.last_state_send_time = current_time;
            net_sync.sent_state_count = net_sync.sent_state_count.wrapping_add(1);
        }
    }
}

/// 输入辅助函数
impl GameInput {
    /// 获取水平移动输入
    pub fn get_horizontal_input(&self) -> f32 {
        let mut input = 0.0;
        if self.move_left {
            input -= 1.0;
        }
        if self.move_right {
            input += 1.0;
        }
        input
    }

    /// 重置所有输入状态
    ///
    /// 用于状态切换时清理输入状态。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub fn clear_input(mut input: ResMut<GameInput>, tide: Option<ResMut<super::tide::Tide>>) {
    input.reset();
    if let Some(mut tide) = tide {
        tide.clear_followups();
    }
}

/// Keep the player's last active input device across pauses. Connecting an
/// idle gamepad must not hide a custom keyboard layout during play.
#[derive(Resource, Default, PartialEq)]
pub struct PadPrompts(pub bool);

pub fn choose_prompts(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut prompts: ResMut<PadPrompts>,
) {
    if keys.get_just_pressed().next().is_some() || pads.is_empty() {
        prompts.set_if_neq(PadPrompts(false));
    } else if pads.iter().next().is_some_and(|p| {
        p.get_just_pressed().next().is_some() || p.left_stick().length_squared() > 0.25
    }) {
        prompts.set_if_neq(PadPrompts(true));
    }
}

/// Menu input is edge-only and scoped to the current screen. Never synthesize
/// keyboard events, which could leak into name entry or the next combat step.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MenuInput<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    pads: Query<'w, 's, &'static Gamepad>,
    prompts: Option<Res<'w, PadPrompts>>,
}

impl MenuInput<'_, '_> {
    pub fn pad_prompts(&self) -> bool {
        self.prompts
            .as_ref()
            .map_or_else(|| !self.pads.is_empty(), |p| p.0)
    }

    pub fn button(&self, button: GamepadButton) -> bool {
        self.pads
            .iter()
            .next()
            .is_some_and(|pad| pad.just_pressed(button))
    }

    pub fn key(&self, key: KeyCode) -> bool {
        self.keys
            .as_ref()
            .is_some_and(|keys| keys.just_pressed(key))
    }

    pub fn edge(&self, key: KeyCode, button: GamepadButton) -> bool {
        self.key(key) || self.button(button)
    }

    pub fn shift(&self) -> bool {
        self.keys
            .as_ref()
            .is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]))
    }

    pub fn horizontal(&self) -> i32 {
        i32::from(self.edge(KeyCode::ArrowRight, GamepadButton::DPadRight))
            - i32::from(self.edge(KeyCode::ArrowLeft, GamepadButton::DPadLeft))
    }

    pub fn vertical(&self) -> i32 {
        i32::from(self.edge(KeyCode::ArrowUp, GamepadButton::DPadUp))
            - i32::from(self.edge(KeyCode::ArrowDown, GamepadButton::DPadDown))
    }
}

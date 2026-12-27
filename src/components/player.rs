//! 玩家相关组件
//!
//! 包含玩家实体的标记组件和状态组件。

use bevy::prelude::*;

/// 玩家组件标记
///
/// 用于标识玩家实体，使系统能够查询和操作玩家相关的实体。
/// 这是一个标记组件，不包含数据，仅用于实体识别。
///
/// # 示例
///
/// ```rust
/// use bevy::prelude::*;
/// use emiyashiro::components::Player;
///
/// fn spawn_player(mut commands: Commands) {
///     commands.spawn((
///         Player,
///         // 其他组件...
///     ));
/// }
/// ```
#[derive(Component, Debug)]
pub struct Player;

/// High-speed ledge traversal state used by authored recovery routes.
///
/// During a hang or climb the traversal controller temporarily owns the body
/// position; normal collision takes over again as soon as the climb finishes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LedgeTraversalPhase {
    #[default]
    Inactive,
    Hanging {
        anchor: Vec2,
        direction: f32,
        elapsed_secs: f32,
    },
    Climbing {
        start: Vec2,
        target: Vec2,
        direction: f32,
        elapsed_secs: f32,
        duration_secs: f32,
    },
}

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct LedgeTraversal {
    pub phase: LedgeTraversalPhase,
    pub regrab_cooldown_secs: f32,
}

impl LedgeTraversal {
    pub fn is_active(&self) -> bool {
        !matches!(self.phase, LedgeTraversalPhase::Inactive)
    }

    pub fn is_hanging(&self) -> bool {
        matches!(self.phase, LedgeTraversalPhase::Hanging { .. })
    }

    pub fn climb_progress(&self) -> Option<f32> {
        let LedgeTraversalPhase::Climbing {
            elapsed_secs,
            duration_secs,
            ..
        } = self.phase
        else {
            return None;
        };
        Some((elapsed_secs / duration_secs.max(f32::EPSILON)).clamp(0.0, 1.0))
    }

    pub fn reset(&mut self) {
        self.phase = LedgeTraversalPhase::Inactive;
        self.regrab_cooldown_secs = 0.0;
    }
}

/// 玩家状态组件
///
/// 跟踪玩家的当前状态，用于控制动画和物理行为。
///
/// # 字段
/// * `is_grounded` - 玩家是否在地面上
/// * `is_crouching` - 玩家是否在蹲下
///
/// # 示例
///
/// ```rust
/// use emiyashiro::components::PlayerState;
///
/// let mut player_state = PlayerState::default();
/// if player_state.can_jump() {
///     println!("玩家可以跳跃");
/// }
/// ```
#[derive(Component, Debug, Clone)]
pub struct PlayerState {
    pub is_grounded: bool,
    pub is_crouching: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            is_grounded: true,
            is_crouching: false,
        }
    }
}

/// 玩家朝向状态
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FacingDirection {
    Left,
    #[default]
    Right,
}

impl FacingDirection {
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    pub fn from_horizontal_input(move_left: bool, move_right: bool, fallback: Self) -> Self {
        if move_left && !move_right {
            Self::Left
        } else if move_right && !move_left {
            Self::Right
        } else {
            fallback
        }
    }
}

impl PlayerState {
    /// 创建新的玩家状态
    ///
    /// # 参数
    /// * `is_grounded` - 是否在地面上
    /// * `is_crouching` - 是否在蹲下
    ///
    /// # 返回
    /// 新的 PlayerState 实例
    pub fn new(is_grounded: bool, is_crouching: bool) -> Self {
        Self {
            is_grounded,
            is_crouching,
        }
    }

    /// 检查玩家是否可以跳跃
    ///
    /// 玩家只有在地面上且不在蹲下状态时才能跳跃。
    ///
    /// # 返回
    /// 如果玩家可以跳跃返回 true，否则返回 false
    pub fn can_jump(&self) -> bool {
        self.is_grounded && !self.is_crouching
    }

    /// 设置玩家为地面状态
    pub fn set_grounded(&mut self, grounded: bool) {
        self.is_grounded = grounded;
    }

    /// 设置玩家蹲下状态
    pub fn set_crouching(&mut self, crouching: bool) {
        self.is_crouching = crouching;
    }
}

/// The fixed-step damage gate and its visible arc share one countdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Protection {
    #[default]
    Hit,
    Revival,
    Step,
}

impl Protection {
    fn ticks(self) -> u8 {
        match self {
            Self::Hit => 27,     // 0.45 s at 60 Hz
            Self::Revival => 75, // 1.25 s
            Self::Step => 8,
        }
    }
}

#[derive(Component, Debug, Clone, Default)]
pub struct DamageInvulnerability {
    remaining: u8,
    kind: Protection,
}

impl DamageInvulnerability {
    pub fn new(kind: Protection) -> Self {
        Self {
            remaining: kind.ticks(),
            kind,
        }
    }

    pub fn tick(&mut self) {
        self.remaining = self.remaining.saturating_sub(1);
    }

    pub(crate) fn begin_step(&mut self) {
        if self.remaining < Protection::Step.ticks() {
            *self = Self::new(Protection::Step);
        }
    }

    pub(crate) fn dodging(&self) -> bool {
        self.is_active() && self.kind == Protection::Step
    }

    pub fn is_active(&self) -> bool {
        self.remaining > 0
    }

    pub(crate) fn just_hit(&self) -> bool {
        self.kind == Protection::Hit && self.remaining == Protection::Hit.ticks()
    }

    pub fn visible_window(&self) -> Option<(Protection, f32)> {
        self.is_active().then(|| {
            (
                self.kind,
                f32::from(self.remaining) / f32::from(self.kind.ticks()),
            )
        })
    }
}

/// 攻击动作短时动量保护。
///
/// 用于让 dash、替身、墙面上冲等动作的位移承诺保留几个关键帧，
/// 避免下一次基础移动/重力更新立即吞掉攻击冲量。
#[derive(Component, Debug, Clone, Copy)]
pub struct AttackMomentum {
    pub remaining_secs: f32,
    pub direction: f32,
    pub min_horizontal_speed: f32,
    pub horizontal_drag: f32,
    pub vertical_lock_secs: f32,
    pub min_vertical_speed: f32,
}

impl AttackMomentum {
    pub fn new(
        direction: f32,
        min_horizontal_speed: f32,
        remaining_secs: f32,
        horizontal_drag: f32,
        min_vertical_speed: f32,
        vertical_lock_secs: f32,
    ) -> Self {
        Self {
            remaining_secs: remaining_secs.max(0.0),
            direction: if direction < 0.0 { -1.0 } else { 1.0 },
            min_horizontal_speed: min_horizontal_speed.max(0.0),
            horizontal_drag: horizontal_drag.max(0.0),
            vertical_lock_secs: vertical_lock_secs.max(0.0),
            min_vertical_speed: min_vertical_speed.max(0.0),
        }
    }

    pub fn tick(&mut self, delta_secs: f32) {
        self.remaining_secs = (self.remaining_secs - delta_secs).max(0.0);
        self.vertical_lock_secs = (self.vertical_lock_secs - delta_secs).max(0.0);
    }

    pub fn is_active(&self) -> bool {
        self.remaining_secs > 0.0
    }

    pub fn has_vertical_lock(&self) -> bool {
        self.vertical_lock_secs > 0.0 && self.min_vertical_speed > 0.0
    }
}

/// 玩家输入状态（服务端使用）
#[derive(Component, Default, Debug, Clone)]
pub struct PlayerInputState {
    pub move_x: f32,
    pub move_y: f32,
    pub jump_pressed: bool,
}

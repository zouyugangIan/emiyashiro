//! UI相关组件
//!
//! 包含用户界面元素的组件定义。

use crate::states::CharacterType;
use bevy::prelude::*;

/// UI组件标记
///
/// 用于标识菜单UI实体。
#[derive(Component, Debug)]
pub struct MenuUI;

/// 开始按钮组件
///
/// 标识主菜单中的开始游戏按钮。
#[derive(Component, Debug)]
pub struct StartButton;

/// 角色选择按钮组件
///
/// 包含角色类型信息的按钮组件。
///
/// # 字段
/// * `character_type` - 按钮对应的角色类型
#[derive(Component, Debug)]
pub struct CharacterSelectButton {
    pub character_type: CharacterType,
}

impl CharacterSelectButton {
    /// 创建新的角色选择按钮
    ///
    /// # 参数
    /// * `character_type` - 角色类型
    ///
    /// # 返回
    /// 新的 CharacterSelectButton 实例
    pub fn new(character_type: CharacterType) -> Self {
        Self { character_type }
    }
}

/// 当前封面。
#[derive(Component, Debug)]
pub struct CoverImage1;

/// 叠在当前封面上方、逐渐显现的下一张封面。
#[derive(Component, Debug)]
pub struct CoverImage2;

/// 只挂在上层，退出菜单时随节点销毁。
#[derive(Component, Debug, Default)]
pub struct CoverFadeState {
    pub next_index: Option<usize>,
    elapsed: f32,
}

impl CoverFadeState {
    /// 每张图停留 4 秒，最后 1 秒平滑淡入下一张。
    pub fn advance(&mut self, delta_secs: f32) -> f32 {
        const HOLD: f32 = 4.0;
        const FADE: f32 = 1.0;
        self.elapsed += delta_secs;
        let t = ((self.elapsed - HOLD) / FADE).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

//! 客户端每帧的系统执行顺序。

use bevy::prelude::*;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub enum GameSystemSet {
    Input,
    GameLogic,
    Animation,
    Camera,
    UI,
    Audio,
    Persistence,
}

pub fn configure_system_sets(app: &mut App) {
    use GameSystemSet::*;
    app.configure_sets(
        Update,
        (Input, GameLogic, Animation, Camera, UI, Audio, Persistence).chain(),
    );
}

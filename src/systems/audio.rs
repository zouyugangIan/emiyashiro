//! 音频系统
//!
//! 包含背景音乐、音效播放和音频状态管理。

use crate::{components::*, resources::*};
use bevy::audio::{AudioSink, AudioSinkPlayback, Volume};
use bevy::prelude::*;

/// 音频管理资源
///
/// 跟踪当前播放的音乐状态，防止重复播放。
#[derive(Resource, Default)]
pub struct AudioManager {
    pub menu_music_playing: bool,
    pub game_music_playing: bool,
    pub current_game_track: GameMusicTrack,
    pub music_entity: Option<Entity>,
}

/// 游戏音乐轨道枚举
#[derive(Default, Debug, Clone, PartialEq)]
pub enum GameMusicTrack {
    #[default]
    WhyIFight, // why_i_fight.ogg - 第一首歌
    Game, // game.ogg - 第二首歌
}

fn music_volume(audio_settings: &AudioSettings) -> Volume {
    Volume::Linear(audio_settings.music_volume * audio_settings.master_volume)
}

fn sfx_volume(audio_settings: &AudioSettings) -> Volume {
    Volume::Linear(audio_settings.sfx_volume * audio_settings.master_volume)
}

/// Hold strong handles between attacks so the first transient plays on contact.
#[derive(Resource)]
pub struct CombatSounds {
    swing: Handle<AudioSource>,
    hit: Handle<AudioSource>,
    smash: Handle<AudioSource>,
    guard: Handle<AudioSource>,
}

impl CombatSounds {
    pub fn load(assets: &AssetServer) -> Self {
        Self {
            swing: assets.load(crate::asset_paths::SOUND_SWING),
            hit: assets.load(crate::asset_paths::SOUND_HIT),
            smash: assets.load(crate::asset_paths::SOUND_SMASH),
            guard: assets.load(crate::asset_paths::SOUND_GUARD),
        }
    }
}

/// 消费角色音效请求并生成一次性音频实体。
pub fn trigger_audio_effects(
    mut commands: Commands,
    audio_query: Query<(Entity, &AudioTrigger)>,
    audio_settings: Res<AudioSettings>,
    game_assets: Res<GameAssets>,
    combat: Res<CombatSounds>,
) {
    for (entity, trigger) in audio_query.iter() {
        if !trigger.should_play || audio_settings.sfx_volume <= 0. {
            commands.entity(entity).despawn();
            continue;
        }

        let audio_source = match trigger.sound_type {
            SoundType::Jump => game_assets.jump_sound.clone(),
            SoundType::Land => game_assets.land_sound.clone(),
            SoundType::Footstep => game_assets.footstep_sound.clone(),
            SoundType::Swing => combat.swing.clone(),
            SoundType::Hit => combat.hit.clone(),
            SoundType::Smash => combat.smash.clone(),
            SoundType::Guard => combat.guard.clone(),
        };
        let mut playback = PlaybackSettings::DESPAWN.with_volume(sfx_volume(&audio_settings));
        if trigger.sound_type == SoundType::Footstep {
            // A boss telegraph needs one step from the nine-second recording.
            playback = playback
                .with_start_position(std::time::Duration::from_millis(110))
                .with_duration(std::time::Duration::from_millis(380));
        }
        commands.spawn((AudioPlayer::new(audio_source), playback));
        commands.entity(entity).despawn();
    }
}

/// 播放菜单音乐
pub fn play_menu_music(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Res<AudioSettings>,
    mut audio_manager: ResMut<AudioManager>,
) {
    // 只有在资源存在且音乐未播放时才播放
    if let Some(assets) = game_assets
        && !audio_manager.menu_music_playing
        && audio_settings.music_enabled
    {
        commands.spawn((
            AudioPlayer(assets.menu_music.clone()),
            PlaybackSettings::LOOP.with_volume(music_volume(&audio_settings)),
            GameMusicMarker,
        ));
        audio_manager.menu_music_playing = true;
        crate::debug_log!("🎵 开始播放菜单音乐");
    }
}

/// 播放游戏音乐
pub fn play_game_music(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Res<AudioSettings>,
    mut audio_manager: ResMut<AudioManager>,
) {
    // 只有在资源存在且音乐未播放时才播放
    if let Some(assets) = game_assets
        && !audio_manager.game_music_playing
        && audio_settings.music_enabled
    {
        commands.spawn((
            AudioPlayer(assets.game_music.clone()),
            PlaybackSettings::LOOP.with_volume(music_volume(&audio_settings)),
            GameMusicMarker,
        ));
        audio_manager.game_music_playing = true;
        crate::debug_log!("🎵 开始播放游戏音乐");
    }
}

/// 停止所有音乐
pub fn stop_all_music(
    mut commands: Commands,
    audio_query: Query<Entity, With<AudioPlayer>>,
    mut audio_manager: ResMut<AudioManager>,
) {
    for entity in audio_query.iter() {
        commands.entity(entity).despawn();
    }
    audio_manager.menu_music_playing = false;
    audio_manager.game_music_playing = false;
    crate::debug_log!("🔇 停止所有音乐");
}

/// 停止菜单音乐
pub fn stop_menu_music(
    mut commands: Commands,
    audio_query: Query<Entity, With<AudioPlayer>>,
    mut audio_manager: ResMut<AudioManager>,
) {
    if audio_manager.menu_music_playing {
        // 停止所有音频实体
        for entity in audio_query.iter() {
            commands.entity(entity).despawn();
        }
        audio_manager.menu_music_playing = false;
        crate::debug_log!("🔇 停止菜单音乐");
    }
}

/// 停止游戏音乐
pub fn stop_game_music(
    mut commands: Commands,
    audio_query: Query<Entity, With<AudioPlayer>>,
    mut audio_manager: ResMut<AudioManager>,
) {
    if audio_manager.game_music_playing {
        // 停止所有音频实体
        for entity in audio_query.iter() {
            commands.entity(entity).despawn();
        }
        audio_manager.game_music_playing = false;
        crate::debug_log!("🔇 停止游戏音乐");
    }
}

/// 播放游戏音乐（带停止菜单音乐）
pub fn play_game_music_and_stop_menu(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Res<AudioSettings>,
    mut audio_manager: ResMut<AudioManager>,
    _audio_state_manager: ResMut<AudioStateManager>,
    audio_query: Query<Entity, With<AudioPlayer>>,
) {
    // 先停止菜单音乐
    if audio_manager.menu_music_playing {
        for entity in audio_query.iter() {
            commands.entity(entity).despawn();
        }
        audio_manager.menu_music_playing = false;
        crate::debug_log!("🔇 停止菜单音乐");
    }

    // 开始播放游戏音乐序列
    start_game_music_sequence(
        commands,
        game_assets,
        audio_settings,
        audio_manager,
        _audio_state_manager,
    );
}

/// 开始游戏音乐序列 - 从 WhyIFight 开始
pub fn start_game_music_sequence(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Res<AudioSettings>,
    mut audio_manager: ResMut<AudioManager>,
    _audio_state_manager: ResMut<AudioStateManager>,
) {
    if let Some(assets) = game_assets
        && !audio_manager.game_music_playing
        && audio_settings.music_enabled
    {
        // 播放第一首歌：why_i_fight.ogg（不循环）
        let entity = commands
            .spawn((
                AudioPlayer(assets.game_whyifight_music.clone()),
                PlaybackSettings::DESPAWN.with_volume(music_volume(&audio_settings)),
                GameMusicMarker,
            ))
            .id();

        audio_manager.game_music_playing = true;
        audio_manager.current_game_track = GameMusicTrack::WhyIFight;
        audio_manager.music_entity = Some(entity);

        crate::debug_log!("🎵 开始播放游戏音乐序列 - WhyIFight");
    }
}

/// 游戏音乐标记组件
#[derive(Component)]
pub struct GameMusicMarker;

/// 检查音乐播放状态并处理音乐切换
pub fn handle_music_transitions(
    mut commands: Commands,
    game_assets: Option<Res<GameAssets>>,
    audio_settings: Res<AudioSettings>,
    mut audio_manager: ResMut<AudioManager>,
    music_query: Query<Entity, (With<AudioPlayer>, With<GameMusicMarker>)>,
) {
    if !audio_manager.game_music_playing || !audio_settings.music_enabled {
        return;
    }

    // 检查当前音乐实体是否还存在
    if let Some(music_entity) = audio_manager.music_entity
        && music_query.get(music_entity).is_err()
    {
        // 音乐实体已经被销毁（播放完毕），需要切换到下一首
        if let Some(assets) = game_assets {
            match audio_manager.current_game_track {
                GameMusicTrack::WhyIFight => {
                    // WhyIFight 播放完毕，切换到 Game
                    let entity = commands
                        .spawn((
                            AudioPlayer(assets.game_music.clone()),
                            PlaybackSettings::DESPAWN.with_volume(music_volume(&audio_settings)),
                            GameMusicMarker,
                        ))
                        .id();

                    audio_manager.current_game_track = GameMusicTrack::Game;
                    audio_manager.music_entity = Some(entity);

                    crate::debug_log!("🎵 切换到音乐 - Game");
                }
                GameMusicTrack::Game => {
                    // Game 播放完毕，切换回 WhyIFight
                    let entity = commands
                        .spawn((
                            AudioPlayer(assets.game_whyifight_music.clone()),
                            PlaybackSettings::DESPAWN.with_volume(music_volume(&audio_settings)),
                            GameMusicMarker,
                        ))
                        .id();

                    audio_manager.current_game_track = GameMusicTrack::WhyIFight;
                    audio_manager.music_entity = Some(entity);

                    crate::debug_log!("🎵 切换到音乐 - WhyIFight");
                }
            }
        }
    }
}

/// 暂停时保持音乐播放
pub fn maintain_audio_during_pause(
    _audio_state_manager: Res<AudioStateManager>,
    audio_manager: Res<AudioManager>,
    audio_query: Query<&AudioPlayer>,
) {
    // 在暂停状态下，音乐继续播放
    // 这个系统确保音频状态在暂停时不被改变
    if audio_manager.game_music_playing {
        // 验证音频实体仍然存在
        let audio_entities_count = audio_query.iter().count();
        if audio_entities_count == 0 {
            crate::debug_log!(
                "⚠️ Warning: Audio state indicates music playing but no audio entities found"
            );
        }
        // 音乐继续播放，不做任何操作
        // Bevy的音频系统会自动处理播放状态
    }
}

/// 恢复游戏时的音频处理
pub fn resume_audio_after_pause(
    audio_state_manager: ResMut<AudioStateManager>,
    audio_manager: Res<AudioManager>,
) {
    // 从暂停恢复时，确保音频状态正确
    if audio_state_manager.music_playing && audio_manager.game_music_playing {
        crate::debug_log!("🎵 Music continues seamlessly after pause");
    } else if audio_state_manager.music_playing && !audio_manager.game_music_playing {
        crate::debug_log!("⚠️ Audio state mismatch detected - music should be playing");
        // 可以在这里添加音频恢复逻辑
    }
}

/// 保存音频状态到游戏状态
pub fn capture_audio_state(
    audio_manager: Res<AudioManager>,
    audio_state_manager: Res<AudioStateManager>,
    audio_settings: Res<AudioSettings>,
) -> AudioState {
    AudioState {
        music_playing: audio_manager.game_music_playing,
        music_volume: audio_settings.music_volume,
        sfx_volume: audio_settings.sfx_volume,
        master_volume: audio_settings.master_volume,
        music_enabled: audio_settings.music_enabled,
        music_position: audio_state_manager.music_position,
    }
}

/// 从游戏状态恢复音频状态
pub fn restore_audio_state(
    mut commands: Commands,
    audio_state: &AudioState,
    game_assets: Option<Res<GameAssets>>,
    mut audio_manager: ResMut<AudioManager>,
    mut audio_state_manager: ResMut<AudioStateManager>,
    mut audio_settings: ResMut<AudioSettings>,
    audio_query: Query<Entity, With<AudioPlayer>>,
) {
    // 更新音频设置
    audio_settings.music_volume = audio_state.music_volume;
    audio_settings.sfx_volume = audio_state.sfx_volume;
    audio_settings.master_volume = audio_state.master_volume;
    audio_settings.music_enabled = audio_state.music_enabled;

    // 更新音频状态管理器
    audio_state_manager.music_playing = audio_state.music_playing;
    audio_state_manager.music_volume = audio_state.music_volume;

    // 如果需要播放音乐但当前没有播放
    if audio_state.music_playing && !audio_manager.game_music_playing && audio_state.music_enabled {
        if let Some(assets) = game_assets {
            // 停止现有音频
            for entity in audio_query.iter() {
                commands.entity(entity).despawn();
            }

            // 开始播放游戏音乐
            commands.spawn((
                AudioPlayer(assets.game_music.clone()),
                PlaybackSettings::LOOP.with_volume(music_volume(&audio_settings)),
                GameMusicMarker,
            ));

            audio_manager.game_music_playing = true;
            crate::debug_log!("🎵 Audio state restored - game music playing");
        }
    }
    // 如果不需要播放音乐但当前在播放
    else if !audio_state.music_playing && audio_manager.game_music_playing {
        // 停止音乐
        for entity in audio_query.iter() {
            commands.entity(entity).despawn();
        }
        audio_manager.game_music_playing = false;
        crate::debug_log!("🔇 Audio state restored - music stopped");
    }

    crate::debug_log!("🔊 Audio state fully restored:");
    crate::debug_log!("   Music playing: {}", audio_state.music_playing);
    crate::debug_log!("   Music volume: {:.1}", audio_state.music_volume);
    crate::debug_log!("   Music enabled: {}", audio_state.music_enabled);
}

pub fn apply_audio_settings(
    audio_settings: Res<AudioSettings>,
    mut music_sinks: Query<&mut AudioSink, With<GameMusicMarker>>,
    mut sfx_sinks: Query<&mut AudioSink, Without<GameMusicMarker>>,
) {
    let music_volume = music_volume(&audio_settings);
    let sfx_volume = sfx_volume(&audio_settings);

    for mut sink in music_sinks.iter_mut() {
        sink.set_volume(music_volume);
    }

    for mut sink in sfx_sinks.iter_mut() {
        sink.set_volume(sfx_volume);
    }
}

/// 音频状态结构
#[derive(Clone, Debug)]
pub struct AudioState {
    pub music_playing: bool,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub master_volume: f32,
    pub music_enabled: bool,
    pub music_position: f32, // 未来实现
}

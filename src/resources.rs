use crate::components::SpriteAnimationSheets;
use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use std::io::ErrorKind;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

// Vec3 序列化支持
mod vec3_serde {
    use bevy::prelude::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Vec3Helper {
        x: f32,
        y: f32,
        z: f32,
    }

    pub fn serialize<S>(vec: &Vec3, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let helper = Vec3Helper {
            x: vec.x,
            y: vec.y,
            z: vec.z,
        };
        helper.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec3, D::Error>
    where
        D: Deserializer<'de>,
    {
        let helper = Vec3Helper::deserialize(deserializer)?;
        Ok(Vec3::new(helper.x, helper.y, helper.z))
    }
}

/// 游戏常量配置
pub struct GameConfig;

impl GameConfig {
    // 物理常量
    pub const GRAVITY: f32 = 800.0;
    pub const JUMP_VELOCITY: f32 = 400.0;
    pub const MOVE_SPEED: f32 = 250.0;
    pub const GROUND_LEVEL: f32 = -240.0;

    // 摄像机设置
    pub const CAMERA_FOLLOW_SPEED: f32 = 2.0;
    pub const CAMERA_OFFSET: f32 = 200.0;
    pub const CAMERA_IDLE_SPEED: f32 = 50.0;

    // 玩家设置
    pub const PLAYER_SIZE: Vec2 = Vec2::new(40.0, 60.0);
    pub const PLAYER_CROUCH_SIZE: Vec2 = Vec2::new(40.0, 30.0);
    pub const PLAYER_START_POS: Vec3 = Vec3::new(-400.0, -240.0, 1.0);

    // 地面设置
    pub const GROUND_SIZE: Vec2 = Vec2::new(2000.0, 50.0);
    pub const GROUND_POS: Vec3 = Vec3::new(0.0, -300.0, 0.0);
    pub const GROUND_COLOR: Color = Color::srgb(0.3, 0.3, 0.3);
}

/// Gameplay tuning loaded from disk for faster iteration and balancing.
#[derive(Resource, Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GameplayTuning {
    pub knife: KnifeCombatTuning,
    pub enemies: EnemyDirectorTuning,
    pub camera_feedback: CameraFeedbackTuning,
}

impl GameplayTuning {
    pub const FILE_PATH: &'static str = "assets/config/gameplay_tuning.ron";

    pub fn load_from_disk() -> Self {
        #[cfg(target_arch = "wasm32")]
        let file_content = include_str!("../assets/config/gameplay_tuning.ron");
        #[cfg(not(target_arch = "wasm32"))]
        let file_content = match std::fs::read_to_string(Self::FILE_PATH) {
            Ok(content) => content,
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    warn!(
                        "Failed to read gameplay tuning file '{}': {}",
                        Self::FILE_PATH,
                        error
                    );
                }
                return Self::default();
            }
        };

        match ron::from_str::<Self>(&file_content) {
            Ok(tuning) => {
                crate::debug_log!("Loaded gameplay tuning from {}", Self::FILE_PATH);
                tuning
            }
            Err(error) => {
                warn!(
                    "Failed to parse gameplay tuning '{}': {}. Falling back to defaults.",
                    Self::FILE_PATH,
                    error
                );
                Self::default()
            }
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct KnifeCombatTuning {
    pub max_combo_steps: u8,
    pub combo_buffer_window_secs: f32,
    pub combo_reset_window_secs: f32,
}

impl Default for KnifeCombatTuning {
    fn default() -> Self {
        Self {
            max_combo_steps: 3,
            combo_buffer_window_secs: 0.18,
            combo_reset_window_secs: 0.8,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnemyDirectorTuning {
    pub max_active_enemies: usize,
    pub spawn_interval_min_secs: f32,
    pub spawn_interval_max_secs: f32,
    pub spawn_weights: EnemySpawnWeights,
    pub slime: EnemyArchetypeTuning,
    pub familiar: EnemyArchetypeTuning,
    pub heroic_spirit: EnemyArchetypeTuning,
    pub slime_behavior: SlimeBehaviorTuning,
    pub familiar_behavior: FamiliarBehaviorTuning,
    pub heroic_spirit_behavior: HeroicSpiritBehaviorTuning,
}

impl Default for EnemyDirectorTuning {
    fn default() -> Self {
        Self {
            max_active_enemies: 18,
            spawn_interval_min_secs: 1.4,
            spawn_interval_max_secs: 3.0,
            spawn_weights: EnemySpawnWeights::default(),
            slime: EnemyArchetypeTuning {
                health: 5,
                patrol_range: 170.0,
                base_speed: 58.0,
                contact_damage: 11.0,
                spawn_y_offset: 16.0,
            },
            familiar: EnemyArchetypeTuning {
                health: 6,
                patrol_range: 300.0,
                base_speed: 92.0,
                contact_damage: 13.0,
                spawn_y_offset: 124.0,
            },
            heroic_spirit: EnemyArchetypeTuning {
                health: 14,
                patrol_range: 360.0,
                base_speed: 132.0,
                contact_damage: 19.0,
                spawn_y_offset: 40.0,
            },
            slime_behavior: SlimeBehaviorTuning::default(),
            familiar_behavior: FamiliarBehaviorTuning::default(),
            heroic_spirit_behavior: HeroicSpiritBehaviorTuning::default(),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnemySpawnWeights {
    pub slime: f32,
    pub familiar: f32,
    pub heroic_spirit: f32,
}

impl Default for EnemySpawnWeights {
    fn default() -> Self {
        Self {
            slime: 0.44,
            familiar: 0.33,
            heroic_spirit: 0.23,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnemyArchetypeTuning {
    pub health: i32,
    pub patrol_range: f32,
    pub base_speed: f32,
    pub contact_damage: f32,
    pub spawn_y_offset: f32,
}

impl Default for EnemyArchetypeTuning {
    fn default() -> Self {
        Self {
            health: 5,
            patrol_range: 170.0,
            base_speed: 58.0,
            contact_damage: 11.0,
            spawn_y_offset: 16.0,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SlimeBehaviorTuning {
    pub engage_distance: f32,
    pub burst_speed_multiplier: f32,
    pub burst_cooldown_secs: f32,
}

impl Default for SlimeBehaviorTuning {
    fn default() -> Self {
        Self {
            engage_distance: 88.0,
            burst_speed_multiplier: 1.95,
            burst_cooldown_secs: 1.25,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FamiliarBehaviorTuning {
    pub attack_min_distance: f32,
    pub attack_max_distance: f32,
    pub projectile_speed: f32,
    pub projectile_lifetime_secs: f32,
    pub cast_windup_secs: f32,
    pub attack_cooldown_secs: f32,
    pub telegraph_window_secs: f32,
}

impl Default for FamiliarBehaviorTuning {
    fn default() -> Self {
        Self {
            attack_min_distance: 120.0,
            attack_max_distance: 560.0,
            projectile_speed: 280.0,
            projectile_lifetime_secs: 3.0,
            cast_windup_secs: 0.22,
            attack_cooldown_secs: 1.35,
            telegraph_window_secs: 0.28,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HeroicSpiritBehaviorTuning {
    pub dash_trigger_distance: f32,
    pub dash_charge_secs: f32,
    pub dash_active_secs: f32,
    pub dash_cooldown_secs: f32,
    pub dash_speed_multiplier: f32,
    pub telegraph_window_secs: f32,
}

impl Default for HeroicSpiritBehaviorTuning {
    fn default() -> Self {
        Self {
            dash_trigger_distance: 120.0,
            dash_charge_secs: 0.20,
            dash_active_secs: 0.24,
            dash_cooldown_secs: 1.55,
            dash_speed_multiplier: 2.9,
            telegraph_window_secs: 0.24,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CameraFeedbackTuning {
    pub max_shake_intensity: f32,
    pub stack_blend: f32,
    pub decay_power: f32,
}

impl Default for CameraFeedbackTuning {
    fn default() -> Self {
        Self {
            max_shake_intensity: 10.0,
            stack_blend: 0.62,
            decay_power: 0.65,
        }
    }
}

/// 全局资源句柄。
///
/// 角色动画的纹理、图集布局和帧数必须成套使用，因此 HF 士郎只保存一个
/// `SpriteAnimationSheets`，不再在这里拆成几十个可以彼此失配的字段。
#[derive(Resource, Default)]
pub struct GameAssets {
    pub cover_textures: Vec<Handle<Image>>,
    pub current_cover_index: usize,
    pub shirou_initial_image: Handle<Image>,
    pub sakura_initial_image: Handle<Image>,
    pub hf_shirou_animation: Option<SpriteAnimationSheets>,
    pub font: Handle<Font>,
    pub volume_icon: Handle<Image>,
    pub volume_muted_icon: Handle<Image>,
    pub jump_sound: Handle<AudioSource>,
    pub land_sound: Handle<AudioSource>,
    pub footstep_sound: Handle<AudioSource>,
    pub menu_music: Handle<AudioSource>,
    pub game_music: Handle<AudioSource>,
    pub game_whyifight_music: Handle<AudioSource>,
}

impl GameAssets {
    /// 按列表顺序轮播。等待正在加载的图片，跳过加载失败的图片。
    pub fn loaded_cover_from(
        &self,
        start: usize,
        images: &Assets<Image>,
        server: Option<&AssetServer>,
    ) -> Option<usize> {
        let count = self.cover_textures.len();
        let start = start.min(count);
        for i in (start..count).chain(0..start) {
            let handle = &self.cover_textures[i];
            if images.contains(handle) {
                return Some(i);
            }
            if server.is_some_and(|s| s.load_state(handle.id()).is_loading()) {
                break;
            }
        }
        None
    }

    pub fn hf_shirou_sprite_animation_sheets(&self) -> Option<SpriteAnimationSheets> {
        self.hf_shirou_animation.clone()
    }
}

/// 音效设置资源
#[derive(Resource)]
pub struct AudioSettings {
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub music_enabled: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master_volume: 1.0,
            sfx_volume: 0.7,
            music_volume: 0.5,
            music_enabled: true,
        }
    }
}

/// 游戏统计资源
#[derive(Resource, Default)]
pub struct GameStats {
    pub distance_traveled: f32,
    pub jump_count: u32,
    pub play_time: f32,
}

fn default_save_file_version() -> String {
    "2.0".to_string()
}

/// 新的存档文件格式 - 包含元数据、游戏状态和校验和
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SaveFileData {
    #[serde(default = "default_save_file_version")]
    pub version: String,
    pub metadata: SaveFileMetadata,
    pub game_state: CompleteGameState,
    pub checksum: String,
}

impl SaveFileData {
    pub fn new(metadata: SaveFileMetadata, game_state: CompleteGameState) -> Self {
        let mut data = Self {
            version: if game_state.campaign.is_some() {
                "2.1"
            } else {
                "2.0"
            }
            .into(),
            metadata,
            game_state,
            checksum: String::new(),
        };
        // Calculate checksum after creating the struct
        data.checksum = Self::calculate_checksum_for(&data);
        data
    }

    fn calculate_checksum_for(data: &SaveFileData) -> String {
        use crate::systems::save::calculate_checksum;

        let mut temp_data = data.clone();
        temp_data.checksum = String::new();
        if let Ok(json) = serde_json::to_string_pretty(&temp_data) {
            calculate_checksum(json.as_bytes())
        } else {
            String::new()
        }
    }

    pub fn verify_checksum(&self) -> bool {
        let calculated = Self::calculate_checksum_for(self);
        calculated == self.checksum
    }

    /// Verifies a decoded on-disk payload without normalizing legacy enum names.
    ///
    /// Older saves serialized the current `Shirou`/`Sakura` variants as
    /// `Shirou1`/`Shirou2`. Deserializing and serializing those files again
    /// changes the bytes, so a semantic-only checksum check rejects valid old
    /// saves. The fallback blanks the checksum value in the original JSON and
    /// hashes the exact payload shape that was originally signed.
    pub fn verify_serialized_checksum(&self, serialized: &str) -> bool {
        if self.verify_checksum() {
            return true;
        }

        let Some(payload) = serialized_with_blank_checksum(serialized, &self.checksum) else {
            return false;
        };
        crate::systems::save::calculate_checksum(payload.as_bytes()) == self.checksum
    }
}

fn serialized_with_blank_checksum(serialized: &str, expected: &str) -> Option<String> {
    let key_start = serialized.rfind("\"checksum\"")?;
    let after_key = &serialized[key_start + "\"checksum\"".len()..];
    let colon_offset = after_key.find(':')?;
    let after_colon = key_start + "\"checksum\"".len() + colon_offset + 1;
    let value_start = serialized[after_colon..].find('"')? + after_colon;
    let value_end = serialized[value_start + 1..].find('"')? + value_start + 1;

    if &serialized[value_start + 1..value_end] != expected {
        return None;
    }

    let mut payload = String::with_capacity(serialized.len() - expected.len());
    payload.push_str(&serialized[..value_start + 1]);
    payload.push_str(&serialized[value_end..]);
    Some(payload)
}

/// 存档管理资源
#[derive(Resource)]
pub struct SaveManager {
    pub current_save: Option<SaveFileData>,
    pub save_file_path: String,
}

impl SaveManager {
    pub fn new() -> Self {
        Self {
            current_save: None,
            save_file_path: "save_data.json".to_string(),
        }
    }
}

impl Default for SaveManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 完整游戏状态 - 用于暂停存档系统
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct CompleteGameState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voyage: Option<crate::Voyage>,
    // Missing in pre-campaign v2 saves, which always belonged to Windheart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<crate::components::CampaignProgress>,
    // Player state
    #[serde(with = "vec3_serde")]
    pub player_position: Vec3,
    pub player_velocity: crate::components::Velocity,
    pub player_grounded: bool,
    pub player_crouching: bool,
    pub player_animation_state: String, // 当前动画状态

    // Camera state
    #[serde(with = "vec3_serde")]
    pub camera_position: Vec3,
    #[serde(with = "vec3_serde")]
    pub camera_target: Vec3,

    // Game metrics
    pub score: u32,
    pub distance_traveled: f32,
    pub jump_count: u32,
    pub play_time: f32,

    // Character selection and player count
    pub selected_character: crate::states::CharacterType,
    pub player_count: PlayerCount,

    // Audio state
    pub music_position: f32,
    pub music_playing: bool,
    pub audio_volume: f32,

    // Game entities state (for future expansion)
    pub entities_snapshot: Vec<EntitySnapshot>,

    // Timestamp
    pub save_timestamp: chrono::DateTime<chrono::Utc>,
}

/// 玩家数量枚举
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub enum PlayerCount {
    #[default]
    Single, // 1P
    Double, // 2P
}

impl PlayerCount {
    pub fn to_display_string(&self) -> &'static str {
        match self {
            PlayerCount::Single => "1P",
            PlayerCount::Double => "2P",
        }
    }
}

/// 实体快照 - 用于保存游戏实体状态
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct EntitySnapshot {
    pub entity_type: EntityType,
    pub position: Vec3,
    pub velocity: Option<crate::components::Velocity>,
    pub active: bool,
}

/// 实体类型枚举
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub enum EntityType {
    Player,
    Ground,
    Obstacle,
    Collectible,
    Effect,
    Camera,
}

impl Default for CompleteGameState {
    fn default() -> Self {
        Self {
            campaign: None,
            voyage: None,
            player_position: Vec3::ZERO,
            player_velocity: crate::components::Velocity { x: 0.0, y: 0.0 },
            player_grounded: true,
            player_crouching: false,
            player_animation_state: "idle".to_string(),
            camera_position: Vec3::ZERO,
            camera_target: Vec3::ZERO,
            score: 0,
            distance_traveled: 0.0,
            jump_count: 0,
            play_time: 0.0,
            selected_character: crate::states::CharacterType::Shirou,
            player_count: PlayerCount::Single,
            music_position: 0.0,
            music_playing: false,
            audio_volume: 0.5,
            entities_snapshot: Vec::new(),
            save_timestamp: chrono::Utc::now(),
        }
    }
}

/// Identity of the exact bytes shown to the player. The path always comes from
/// the directory entry, never from the untrusted file_path in a JSON payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveId {
    pub path: std::path::PathBuf,
    pub digest: blake3::Hash,
}

#[derive(Clone, Debug)]
pub struct SavePreview {
    pub stage: crate::Stage,
    pub checkpoint: Option<i32>,
    pub character: crate::states::CharacterType,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl From<&CompleteGameState> for SavePreview {
    fn from(state: &CompleteGameState) -> Self {
        let progress = state.campaign.as_ref();
        Self {
            stage: progress.map_or(crate::Stage::SkyCityOfWinds, |p| p.stage),
            checkpoint: progress.map(|p| p.checkpoint_id),
            character: state.selected_character.clone(),
            timestamp: state.save_timestamp,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SaveSlot {
    pub id: SaveId,
    pub name: String,
    pub preview: Option<SavePreview>,
    pub recoverable: bool,
}

#[derive(Resource)]
pub struct SaveFileManager {
    pub save_directory: String,
    pub save_files: Vec<SaveSlot>,
    pub deleted: Vec<SaveSlot>,
    pub scan_error: Option<String>,
}

impl SaveFileManager {
    pub fn new() -> Self {
        Self {
            save_directory: "saves".to_string(),
            save_files: Vec::new(),
            deleted: Vec::new(),
            scan_error: None,
        }
    }

    pub fn existing(&self, name: &str) -> Result<Option<&SaveSlot>, &'static str> {
        let mut matches = self.save_files.iter().filter(|s| s.name == name);
        let first = matches.next();
        if matches.next().is_some() {
            return Err("Multiple saves have this name. Choose another name.");
        }
        if first.is_some_and(|s| s.preview.is_none()) {
            return Err("This save is damaged. Choose another name or restore its backup.");
        }
        Ok(first)
    }
}

impl Default for SaveFileManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 存档文件元数据
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SaveFileMetadata {
    pub name: String,
    pub score: u32,
    pub distance: f32,
    pub play_time: f32,
    pub save_timestamp: chrono::DateTime<chrono::Utc>,
    pub file_path: String,
    #[serde(default)]
    pub selected_character: crate::states::CharacterType,
}

/// 暂停管理器
#[derive(Resource, Default)]
pub struct PauseManager {
    pub is_paused: bool,
    pub preserved_state: Option<CompleteGameState>,
    pub pause_timestamp: Option<Instant>,
}

impl PauseManager {
    pub fn new() -> Self {
        Self {
            is_paused: false,
            preserved_state: None,
            pause_timestamp: None,
        }
    }

    pub fn pause_game(&mut self, state: CompleteGameState) {
        self.is_paused = true;
        self.preserved_state = Some(state);
        self.pause_timestamp = Some(Instant::now());
    }

    pub fn clear_pause_state(&mut self) {
        self.is_paused = false;
        self.preserved_state = None;
        self.pause_timestamp = None;
    }

    pub fn resume_game(&mut self) -> Option<CompleteGameState> {
        let preserved_state = self.preserved_state.take();
        self.is_paused = false;
        self.pause_timestamp = None;
        preserved_state
    }
}

/// 音频状态管理器
#[derive(Resource)]
pub struct AudioStateManager {
    pub music_playing: bool,
    pub music_volume: f32,
    pub music_position: f32,
    pub sfx_enabled: bool,
}

impl Default for AudioStateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioStateManager {
    pub fn new() -> Self {
        Self {
            music_playing: false,
            music_volume: 0.5,
            music_position: 0.0,
            sfx_enabled: true,
        }
    }

    pub fn set_music_playing(&mut self, playing: bool) {
        self.music_playing = playing;
    }

    pub fn set_music_position(&mut self, position: f32) {
        self.music_position = position;
    }
}

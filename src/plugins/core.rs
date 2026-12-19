use bevy::prelude::*;

use crate::{
    asset_paths,
    components::SpriteAnimationSheets,
    events::{CameraImpulseEvent, DamageEvent},
    events::{StartLoadGame, StartSaveGame},
    resources::{
        AudioSettings, AudioStateManager, GameAssets, GameStats, PauseManager, SaveFileManager,
        SaveManager,
    },
    states::{CharacterSelection, CharacterType, GameState},
    systems,
};

/// Initializes global resources, schedules, and startup setup systems.
pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        systems::interfaces::configure_system_sets(app);
        app.init_state::<GameState>()
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .add_message::<StartSaveGame>()
            .add_message::<StartLoadGame>()
            .add_message::<DamageEvent>()
            .add_message::<CameraImpulseEvent>()
            .init_resource::<CharacterSelection>()
            .init_resource::<GameStats>()
            .init_resource::<AudioSettings>()
            .init_resource::<systems::settings_ui::VolumeControlState>()
            .init_resource::<systems::audio::AudioManager>()
            .init_resource::<SaveManager>()
            .init_resource::<SaveFileManager>()
            .init_resource::<PauseManager>()
            .init_resource::<AudioStateManager>()
            .init_resource::<systems::input::GameInput>()
            .insert_resource(systems::input::controls::CombatSettings::load())
            .init_resource::<systems::input::NetworkInputSyncState>()
            .init_resource::<systems::ui::SaveLoadUiState>()
            .init_resource::<systems::ui::LoadedGameState>()
            .insert_resource(systems::text_input::TextInputState::new(25))
            .init_resource::<systems::text_input::KeyboardInputHandler>()
            .init_resource::<systems::error_handling::ErrorRecoveryManager>()
            .init_resource::<systems::sprite_animation::AnimationRuntimeConfig>()
            .init_resource::<systems::camera::CameraShakeState>()
            .init_resource::<systems::combat::HitStopState>()
            .add_systems(
                Startup,
                (
                    systems::setup::load_gameplay_tuning,
                    setup_menu_resources,
                    setup_animation_data,
                ),
            )
            .add_systems(Update, warm_up_character.run_if(in_state(GameState::Menu)))
            .add_systems(
                OnEnter(GameState::Playing),
                (
                    prepare_character,
                    prepare_audio.run_if(not(resource_exists::<systems::audio::CombatSounds>)),
                )
                    .chain()
                    .after(systems::sky_level::spawn_sky_level_world)
                    .before(systems::game::setup_game)
                    .before(systems::audio::play_game_music_and_stop_menu),
            );
    }
}

fn setup_menu_resources(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(GameAssets {
        font: server.load(asset_paths::FONT_FIRA_SANS),
        volume_icon: server.load(asset_paths::IMAGE_UI_VOLUME_ICON),
        volume_muted_icon: server.load(asset_paths::IMAGE_UI_VOLUME_MUTED_ICON),
        menu_music: server.load(asset_paths::SOUND_MENU_MUSIC),
        ..default()
    });
}

/// Give the selected player's first visible frame a head start over attack boards.
fn warm_up_character(
    selection: Res<CharacterSelection>,
    server: Res<AssetServer>,
    mut assets: ResMut<GameAssets>,
) {
    if !selection.is_changed() {
        return;
    }
    match selection.selected_character {
        CharacterType::Shirou => {
            assets.shirou_initial_image = server.load(asset_paths::IMAGE_HF_SHIROU_CORE_SHEET);
        }
        CharacterType::Sakura => {
            assets.sakura_initial_image = server.load(asset_paths::IMAGE_CHAR_SAKURA_IDLE01);
        }
    }
}

fn prepare_character(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlases: ResMut<Assets<TextureAtlasLayout>>,
    mut game_assets: ResMut<GameAssets>,
    selection: Res<CharacterSelection>,
    loaded: Res<systems::ui::LoadedGameState>,
    sakura: Option<Res<systems::image_sequence_animation::SakuraSheets>>,
) {
    // setup_game restores the saved selection later in this same schedule.
    let character = loaded
        .state
        .as_ref()
        .filter(|_| loaded.should_restore)
        .map(|save| &save.selected_character)
        .unwrap_or(&selection.selected_character);

    match character {
        CharacterType::Shirou if game_assets.hf_shirou_animation.is_none() => {
            let repaired = systems::authored_sprite::ShirouSpriteOverrides::load(
                &asset_server,
                &mut texture_atlases,
            );
            let core = &repaired.locomotion;
            game_assets.shirou_initial_image = core.image.clone();
            game_assets.hf_shirou_animation = Some(shirou_sheets(
                &asset_server,
                &mut texture_atlases,
                core.image.clone(),
                core.layout.clone(),
            ));
            commands.insert_resource(repaired);
        }
        CharacterType::Sakura if sakura.is_none() => {
            game_assets.sakura_initial_image =
                asset_server.load(asset_paths::IMAGE_CHAR_SAKURA_IDLE01);
            commands.insert_resource(systems::image_sequence_animation::SakuraSheets::load(
                &asset_server,
                &mut texture_atlases,
            ));
        }
        _ => {}
    }
}

fn prepare_audio(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut game_assets: ResMut<GameAssets>,
) {
    game_assets.jump_sound = asset_server.load(asset_paths::SOUND_JUMP);
    game_assets.land_sound = asset_server.load(asset_paths::SOUND_LAND);
    game_assets.footstep_sound = asset_server.load(asset_paths::SOUND_FOOTSTEP);
    commands.insert_resource(systems::audio::CombatSounds::load(&asset_server));
    game_assets.game_whyifight_music = asset_server.load(asset_paths::SOUND_GAME_WHY_I_FIGHT_MUSIC);
    game_assets.game_music = asset_server.load(asset_paths::SOUND_GAME_MUSIC);
}

fn shirou_sheets(
    asset_server: &AssetServer,
    texture_atlases: &mut Assets<TextureAtlasLayout>,
    core_texture_handle: Handle<Image>,
    core_layout: Handle<TextureAtlasLayout>,
) -> SpriteAnimationSheets {
    let run_texture_handle = core_texture_handle.clone();
    let attack_texture_handle = asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_SHEET);
    let overedge_light_attack_texture_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_OVEREDGE_LIGHT_ATTACK_SHEET);
    let overedge_heavy_attack_texture_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_OVEREDGE_HEAVY_ATTACK_SHEET);

    let run_layout = core_layout.clone();
    let attack_layout = TextureAtlasLayout::from_grid(
        UVec2::new(256, 256),
        asset_paths::HF_SHIROU_ATTACK_COLS,
        1,
        None,
        None,
    );
    // Overedge light sheet: 2816x256, 11帧 1行
    let overedge_light_attack_layout =
        TextureAtlasLayout::from_grid(UVec2::new(256, 256), 11, 1, None, None);
    // Overedge heavy sheet: 4352x256, 17帧 1行
    let overedge_heavy_attack_layout =
        TextureAtlasLayout::from_grid(UVec2::new(256, 256), 17, 1, None, None);

    // Reference Board 精灵表布局
    let ref_ground_light_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_GROUND_LIGHT_CELL),
        asset_paths::REFERENCE_BOARD_GROUND_LIGHT_COLS,
        1,
        None,
        Some(UVec2::from(
            asset_paths::REFERENCE_BOARD_GROUND_LIGHT_OFFSET,
        )),
    );
    let ref_air_combo_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_AIR_COMBO_CELL),
        asset_paths::REFERENCE_BOARD_AIR_COMBO_COLS,
        asset_paths::REFERENCE_BOARD_AIR_COMBO_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_AIR_COMBO_OFFSET)),
    );
    let ref_heavy_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_HEAVY_CELL),
        asset_paths::REFERENCE_BOARD_HEAVY_COLS,
        asset_paths::REFERENCE_BOARD_HEAVY_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_HEAVY_OFFSET)),
    );
    let ref_ultimate_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_ULTIMATE_CELL),
        asset_paths::REFERENCE_BOARD_ULTIMATE_COLS,
        asset_paths::REFERENCE_BOARD_ULTIMATE_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_ULTIMATE_OFFSET)),
    );
    let ref_mobility_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_MOBILITY_CELL),
        asset_paths::REFERENCE_BOARD_MOBILITY_COLS,
        asset_paths::REFERENCE_BOARD_MOBILITY_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_MOBILITY_OFFSET)),
    );
    let ref_ninjutsu_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_NINJUTSU_CELL),
        asset_paths::REFERENCE_BOARD_NINJUTSU_COLS,
        asset_paths::REFERENCE_BOARD_NINJUTSU_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_NINJUTSU_OFFSET)),
    );
    let ref_weapon_proj_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_WEAPON_PROJ_CELL),
        asset_paths::REFERENCE_BOARD_WEAPON_PROJ_COLS,
        asset_paths::REFERENCE_BOARD_WEAPON_PROJ_ROWS,
        None,
        Some(UVec2::from(asset_paths::REFERENCE_BOARD_WEAPON_PROJ_OFFSET)),
    );
    let ref_advance_layout = TextureAtlasLayout::from_grid(
        UVec2::from(asset_paths::REFERENCE_BOARD_ADVANCED_OVERVIEW_CELL),
        asset_paths::REFERENCE_BOARD_ADVANCED_OVERVIEW_COLS,
        asset_paths::REFERENCE_BOARD_ADVANCED_OVERVIEW_ROWS,
        None,
        None,
    );

    // Reference Board 精灵表图片加载
    let ref_ground_light_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_GROUND_LIGHT_REFERENCE);
    let ref_air_combo_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_AIR_COMBO_REFERENCE);
    let ref_heavy_handle = asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_HEAVY_REFERENCE);
    let ref_ultimate_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_ULTIMATE_REFERENCE);
    let ref_mobility_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_MOBILITY_REFERENCE);
    let ref_ninjutsu_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_NINJUTSU_PROJECTILES_REFERENCE);
    let ref_weapon_proj_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ATTACK_WEAPON_PROJECTION_REFERENCE);
    let ref_advance_handle =
        asset_server.load(asset_paths::IMAGE_HF_SHIROU_ADVANCED_ATTACK_MODULES_OVERVIEW);
    let ref_ground_light_row_handles = asset_paths::IMAGE_HF_SHIROU_ATTACK_GROUND_LIGHT_ROW_SHEETS
        .iter()
        .map(|path| asset_server.load(*path))
        .collect();

    SpriteAnimationSheets {
        core_texture: core_texture_handle,
        core_layout,
        running_texture: run_texture_handle,
        running_layout: run_layout,
        attacking_texture: attack_texture_handle,
        attacking_layout: texture_atlases.add(attack_layout),
        overedge_light_attacking_texture: Some(overedge_light_attack_texture_handle),
        overedge_light_attacking_layout: Some(texture_atlases.add(overedge_light_attack_layout)),
        overedge_light_attacking_frame_count:
            asset_paths::HF_SHIROU_OVEREDGE_LIGHT_ATTACK_FRAME_COUNT,
        overedge_heavy_attacking_texture: Some(overedge_heavy_attack_texture_handle),
        overedge_heavy_attacking_layout: Some(texture_atlases.add(overedge_heavy_attack_layout)),
        overedge_heavy_attacking_frame_count:
            asset_paths::HF_SHIROU_OVEREDGE_HEAVY_ATTACK_FRAME_COUNT,
        reference_ground_light_texture: Some(ref_ground_light_handle),
        reference_ground_light_row_textures: ref_ground_light_row_handles,
        reference_ground_light_layout: Some(texture_atlases.add(ref_ground_light_layout)),
        reference_ground_light_frame_count: asset_paths::REFERENCE_BOARD_GROUND_LIGHT_COLS as usize,
        reference_air_combo_texture: Some(ref_air_combo_handle),
        reference_air_combo_row_textures: Vec::new(),
        reference_air_combo_layout: Some(texture_atlases.add(ref_air_combo_layout)),
        reference_air_combo_frame_count: (asset_paths::REFERENCE_BOARD_AIR_COMBO_COLS
            * asset_paths::REFERENCE_BOARD_AIR_COMBO_ROWS)
            as usize,
        reference_heavy_texture: Some(ref_heavy_handle),
        reference_heavy_row_textures: Vec::new(),
        reference_heavy_layout: Some(texture_atlases.add(ref_heavy_layout)),
        reference_heavy_frame_count: (asset_paths::REFERENCE_BOARD_HEAVY_COLS
            * asset_paths::REFERENCE_BOARD_HEAVY_ROWS)
            as usize,
        reference_ultimate_texture: Some(ref_ultimate_handle),
        reference_ultimate_row_textures: Vec::new(),
        reference_ultimate_layout: Some(texture_atlases.add(ref_ultimate_layout)),
        reference_ultimate_frame_count: (asset_paths::REFERENCE_BOARD_ULTIMATE_COLS
            * asset_paths::REFERENCE_BOARD_ULTIMATE_ROWS)
            as usize,
        reference_mobility_texture: Some(ref_mobility_handle),
        reference_mobility_row_textures: Vec::new(),
        reference_mobility_layout: Some(texture_atlases.add(ref_mobility_layout)),
        reference_mobility_frame_count: (asset_paths::REFERENCE_BOARD_MOBILITY_COLS
            * asset_paths::REFERENCE_BOARD_MOBILITY_ROWS)
            as usize,
        reference_ninjutsu_texture: Some(ref_ninjutsu_handle),
        reference_ninjutsu_row_textures: Vec::new(),
        reference_ninjutsu_layout: Some(texture_atlases.add(ref_ninjutsu_layout)),
        reference_ninjutsu_frame_count: (asset_paths::REFERENCE_BOARD_NINJUTSU_COLS
            * asset_paths::REFERENCE_BOARD_NINJUTSU_ROWS)
            as usize,
        reference_weapon_proj_texture: Some(ref_weapon_proj_handle),
        reference_weapon_proj_row_textures: Vec::new(),
        reference_weapon_proj_layout: Some(texture_atlases.add(ref_weapon_proj_layout)),
        reference_weapon_proj_frame_count: (asset_paths::REFERENCE_BOARD_WEAPON_PROJ_COLS
            * asset_paths::REFERENCE_BOARD_WEAPON_PROJ_ROWS)
            as usize,
        reference_advance_texture: Some(ref_advance_handle),
        reference_advance_layout: Some(texture_atlases.add(ref_advance_layout)),
        reference_advance_frame_count: (asset_paths::REFERENCE_BOARD_ADVANCED_OVERVIEW_COLS
            * asset_paths::REFERENCE_BOARD_ADVANCED_OVERVIEW_ROWS)
            as usize,
    }
}

/// Load Animation Data.
fn setup_animation_data(mut commands: Commands) {
    let animation_data = systems::sprite_animation::load_animation_data();
    commands.insert_resource(animation_data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CompleteGameState, systems::ui::LoadedGameState};
    use bevy::asset::AssetPlugin;

    #[test]
    fn restore_prepares_only_the_saved_character_and_resume_reuses_layouts() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .init_resource::<GameAssets>()
            .init_resource::<CharacterSelection>()
            .insert_resource(LoadedGameState {
                should_restore: true,
                state: Some(CompleteGameState {
                    selected_character: CharacterType::Sakura,
                    ..default()
                }),
                ..default()
            })
            .add_systems(Update, prepare_character);

        app.update();
        assert!(
            app.world()
                .contains_resource::<systems::image_sequence_animation::SakuraSheets>()
        );
        assert!(
            app.world()
                .resource::<GameAssets>()
                .hf_shirou_animation
                .is_none()
        );

        // A new run must ignore the previous snapshot even if it is still present.
        app.world_mut()
            .resource_mut::<LoadedGameState>()
            .should_restore = false;
        app.update();
        assert!(
            app.world()
                .resource::<GameAssets>()
                .hf_shirou_animation
                .is_some()
        );
        let count = app.world().resource::<Assets<TextureAtlasLayout>>().len();
        app.update();
        assert_eq!(
            app.world().resource::<Assets<TextureAtlasLayout>>().len(),
            count
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::systems::settings_ui::{
        SettingsBackButton, SettingsOverlayRoot, VolumeBarFill, VolumeControlState,
        VolumeDownButton, VolumeIconButton, VolumeIconImage, VolumePercentText, VolumeUpButton,
        close_settings_overlay_on_escape, handle_settings_back_button,
        handle_volume_control_interactions, update_volume_control_display,
    };
    use crate::systems::ui::{GameHUD, setup_game_hud};
    use crate::{components::*, resources::*, states::*, systems::*};
    use bevy::prelude::*;
    use std::fs;
    use std::marker::PhantomData;
    use std::time::Duration;

    fn advance_fixed_time(app: &mut App, secs: f32) {
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(Duration::from_secs_f32(secs));
    }

    fn test_image_handle(id: u128) -> Handle<Image> {
        Handle::Uuid(uuid::Uuid::from_u128(id), PhantomData)
    }

    fn test_layout_handle(id: u128) -> Handle<TextureAtlasLayout> {
        Handle::Uuid(uuid::Uuid::from_u128(id), PhantomData)
    }

    fn create_test_game_assets(
        volume_icon: Handle<Image>,
        volume_muted_icon: Handle<Image>,
    ) -> GameAssets {
        GameAssets {
            cover_textures: vec![Handle::default()],
            current_cover_index: 0,
            shirou_initial_image: Handle::default(),
            sakura_initial_image: Handle::default(),
            hf_shirou_animation: None,
            font: Handle::default(),
            volume_icon,
            volume_muted_icon,
            jump_sound: Handle::default(),
            land_sound: Handle::default(),
            footstep_sound: Handle::default(),
            menu_music: Handle::default(),
            game_music: Handle::default(),
            game_whyifight_music: Handle::default(),
        }
    }

    fn create_test_sprite_animation_sheets() -> SpriteAnimationSheets {
        let image = test_image_handle(0xA11CE);
        let layout = Handle::<TextureAtlasLayout>::default();

        SpriteAnimationSheets {
            core_texture: image.clone(),
            core_layout: layout.clone(),
            running_texture: image.clone(),
            running_layout: layout.clone(),
            attacking_texture: image.clone(),
            attacking_layout: layout.clone(),
            overedge_light_attacking_texture: None,
            overedge_light_attacking_layout: None,
            overedge_light_attacking_frame_count: 0,
            overedge_heavy_attacking_texture: None,
            overedge_heavy_attacking_layout: None,
            overedge_heavy_attacking_frame_count: 0,
            reference_ground_light_texture: Some(image.clone()),
            reference_ground_light_row_textures: vec![image.clone(); 5],
            reference_ground_light_layout: Some(layout.clone()),
            reference_ground_light_frame_count:
                crate::asset_paths::REFERENCE_BOARD_GROUND_LIGHT_COLS as usize,
            reference_air_combo_texture: Some(image.clone()),
            reference_air_combo_row_textures: vec![image.clone(); 5],
            reference_air_combo_layout: Some(layout.clone()),
            reference_air_combo_frame_count: crate::asset_paths::REFERENCE_BOARD_AIR_COMBO_COLS
                as usize,
            reference_heavy_texture: Some(image.clone()),
            reference_heavy_row_textures: vec![image.clone(); 5],
            reference_heavy_layout: Some(layout.clone()),
            reference_heavy_frame_count: crate::asset_paths::REFERENCE_BOARD_HEAVY_COLS as usize,
            reference_ultimate_texture: Some(image.clone()),
            reference_ultimate_row_textures: vec![image.clone(); 3],
            reference_ultimate_layout: Some(layout.clone()),
            reference_ultimate_frame_count: crate::asset_paths::REFERENCE_BOARD_ULTIMATE_COLS
                as usize,
            reference_mobility_texture: Some(image.clone()),
            reference_mobility_row_textures: vec![image.clone(); 4],
            reference_mobility_layout: Some(layout.clone()),
            reference_mobility_frame_count: crate::asset_paths::REFERENCE_BOARD_MOBILITY_COLS
                as usize,
            reference_ninjutsu_texture: Some(image.clone()),
            reference_ninjutsu_row_textures: vec![image.clone(); 4],
            reference_ninjutsu_layout: Some(layout.clone()),
            reference_ninjutsu_frame_count: crate::asset_paths::REFERENCE_BOARD_NINJUTSU_COLS
                as usize,
            reference_weapon_proj_texture: Some(image.clone()),
            reference_weapon_proj_row_textures: vec![image.clone(); 4],
            reference_weapon_proj_layout: Some(layout.clone()),
            reference_weapon_proj_frame_count: crate::asset_paths::REFERENCE_BOARD_WEAPON_PROJ_COLS
                as usize,
            reference_advance_texture: None,
            reference_advance_layout: None,
            reference_advance_frame_count: 0,
        }
    }

    fn create_hf_shirou_atlas_test_assets() -> GameAssets {
        let mut assets =
            create_test_game_assets(test_image_handle(0xF001), test_image_handle(0xF002));

        let mut sheets = create_test_sprite_animation_sheets();
        sheets.core_texture = test_image_handle(0xC001);
        sheets.running_texture = test_image_handle(0xC002);
        sheets.attacking_texture = test_image_handle(0xC003);
        sheets.core_layout = test_layout_handle(0xA001);
        sheets.running_layout = test_layout_handle(0xA002);
        sheets.attacking_layout = test_layout_handle(0xA003);
        sheets.overedge_light_attacking_texture = Some(test_image_handle(0xC004));
        sheets.overedge_heavy_attacking_texture = Some(test_image_handle(0xC005));
        sheets.overedge_light_attacking_layout = Some(test_layout_handle(0xA004));
        sheets.overedge_heavy_attacking_layout = Some(test_layout_handle(0xA005));
        sheets.reference_ground_light_row_textures = (0..5)
            .map(|index| test_image_handle(0xE100 + index))
            .collect();
        assets.hf_shirou_animation = Some(sheets);

        assets
    }

    #[test]
    fn test_game_config_constants() {
        // Test that game configuration constants are reasonable
        assert!(std::hint::black_box(GameConfig::GRAVITY) > 0.0);
        assert!(std::hint::black_box(GameConfig::JUMP_VELOCITY) > 0.0);
        assert!(std::hint::black_box(GameConfig::MOVE_SPEED) > 0.0);
        assert!(std::hint::black_box(GameConfig::CAMERA_FOLLOW_SPEED) > 0.0);

        // Test ground level is negative (below origin)
        assert!(std::hint::black_box(GameConfig::GROUND_LEVEL) < 0.0);
    }

    #[test]
    fn test_player_visual_anchor_keeps_feet_on_ground_band() {
        let visual_ground_top =
            GameConfig::GROUND_POS.y + GameConfig::GROUND_SIZE.y * 0.5 - GameConfig::GROUND_LEVEL;
        let sprite_bottom = -(0.5 + crate::systems::game::PLAYER_VISUAL_BASELINE_ANCHOR_Y)
            * crate::systems::game::PLAYER_RENDER_SIZE.y;

        let scaled_gap =
            |source_gap_px: f32| source_gap_px / 256.0 * crate::systems::game::PLAYER_RENDER_SIZE.y;
        let core_feet_y = sprite_bottom + scaled_gap(8.0);
        let overedge_feet_y = sprite_bottom + scaled_gap(4.0);
        let reference_feet_y = sprite_bottom + scaled_gap(20.0);

        assert!(
            (core_feet_y - visual_ground_top).abs() <= 2.0,
            "core atlas feet should align with the visual ground top"
        );
        assert!(
            (overedge_feet_y - visual_ground_top).abs() <= 4.0,
            "overedge atlas feet should not sink below the visual ground band"
        );
        assert!(
            (reference_feet_y - visual_ground_top).abs() <= 7.0,
            "reference atlas feet should not float far above the visual ground band"
        );
    }

    #[test]
    fn test_audio_settings_default() {
        let settings = AudioSettings::default();

        assert_eq!(settings.master_volume, 1.0);
        assert_eq!(settings.sfx_volume, 0.7);
        assert_eq!(settings.music_volume, 0.5);
        assert!(settings.music_enabled);
    }

    #[test]
    fn test_volume_up_button_adjusts_master_volume() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.5,
                ..Default::default()
            })
            .insert_resource(AudioStateManager {
                music_volume: 0.5,
                ..Default::default()
            })
            .init_resource::<VolumeControlState>()
            .add_systems(Update, handle_volume_control_interactions);

        app.world_mut().spawn((
            Button,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
            VolumeUpButton,
        ));

        app.update();

        let audio_settings = app.world().resource::<AudioSettings>();
        assert_eq!(audio_settings.master_volume, 0.6);
        let audio_state = app.world().resource::<AudioStateManager>();
        assert_eq!(audio_state.music_volume, 0.5);
    }

    #[test]
    fn test_volume_display_reflects_master_volume() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.3,
                ..Default::default()
            })
            .add_systems(Update, update_volume_control_display);

        let bar = app.world_mut().spawn((Node::default(), VolumeBarFill)).id();
        let label = app
            .world_mut()
            .spawn((Text::new(""), VolumePercentText))
            .id();

        app.update();

        let node = app.world().entity(bar).get::<Node>().expect("bar node");
        assert!(matches!(node.width, Val::Percent(value) if (value - 30.0).abs() < 0.001));
        let text = app
            .world()
            .entity(label)
            .get::<Text>()
            .expect("volume text");
        assert_eq!(text.as_str(), "30%");
    }

    #[test]
    fn test_volume_down_button_adjusts_and_clamps_master_volume() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.05,
                ..Default::default()
            })
            .init_resource::<VolumeControlState>()
            .add_systems(Update, handle_volume_control_interactions);

        app.world_mut().spawn((
            Button,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
            VolumeDownButton,
        ));

        app.update();

        assert_eq!(app.world().resource::<AudioSettings>().master_volume, 0.0);
    }

    #[test]
    fn test_volume_up_button_clamps_at_one() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.95,
                ..Default::default()
            })
            .init_resource::<VolumeControlState>()
            .add_systems(Update, handle_volume_control_interactions);

        app.world_mut().spawn((
            Button,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
            VolumeUpButton,
        ));

        app.update();

        assert_eq!(app.world().resource::<AudioSettings>().master_volume, 1.0);
    }

    #[test]
    fn test_volume_icon_image_switches_for_muted_and_audible() {
        let volume_icon = test_image_handle(1);
        let muted_icon = test_image_handle(2);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.0,
                ..Default::default()
            })
            .insert_resource(create_test_game_assets(
                volume_icon.clone(),
                muted_icon.clone(),
            ))
            .add_systems(Update, update_volume_control_display);

        let image = app
            .world_mut()
            .spawn((ImageNode::new(volume_icon.clone()), VolumeIconImage))
            .id();

        app.update();
        assert_eq!(
            app.world().entity(image).get::<ImageNode>().unwrap().image,
            muted_icon
        );

        app.world_mut()
            .resource_mut::<AudioSettings>()
            .master_volume = 0.4;
        app.update();
        assert_eq!(
            app.world().entity(image).get::<ImageNode>().unwrap().image,
            volume_icon
        );
    }

    #[test]
    fn test_volume_icon_button_restores_last_audible_volume() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(AudioSettings {
                master_volume: 0.7,
                ..Default::default()
            })
            .init_resource::<VolumeControlState>()
            .add_systems(Update, handle_volume_control_interactions);

        let button = app
            .world_mut()
            .spawn((
                Button,
                Interaction::Pressed,
                BackgroundColor(Color::NONE),
                VolumeIconButton,
            ))
            .id();

        app.update();
        assert_eq!(app.world().resource::<AudioSettings>().master_volume, 0.0);

        app.world_mut().entity_mut(button).insert(Interaction::None);
        app.update();
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.update();

        assert_eq!(app.world().resource::<AudioSettings>().master_volume, 0.7);
    }

    #[test]
    fn test_settings_overlay_cleanup_despawns_children() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, settings_ui::cleanup_settings_overlay);

        let root = app.world_mut().spawn(settings_ui::SettingsOverlayRoot).id();
        let child = app.world_mut().spawn(Node::default()).id();
        app.world_mut().entity_mut(root).add_child(child);

        app.update();

        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().get_entity(child).is_err());
    }

    #[test]
    fn test_settings_back_button_closes_overlay() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, handle_settings_back_button);

        let root = app.world_mut().spawn(SettingsOverlayRoot).id();
        app.world_mut().spawn((
            Button,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
            SettingsBackButton,
        ));

        app.update();

        assert!(app.world().get_entity(root).is_err());
    }

    #[test]
    fn test_escape_closes_settings_overlay() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, close_settings_overlay_on_escape);

        let root = app.world_mut().spawn(SettingsOverlayRoot).id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);

        app.update();

        assert!(app.world().get_entity(root).is_err());
    }

    #[test]
    fn test_game_stats_default() {
        let stats = GameStats::default();

        assert_eq!(stats.distance_traveled, 0.0);
        assert_eq!(stats.jump_count, 0);
        assert_eq!(stats.play_time, 0.0);
    }

    #[test]
    fn test_character_selection_default() {
        let selection = CharacterSelection::default();
        assert_eq!(selection.selected_character, CharacterType::Shirou);
    }

    #[test]
    fn test_character_type_texture_paths() {
        let shirou = CharacterType::Shirou;
        let sakura = CharacterType::Sakura;

        assert_eq!(
            shirou.get_texture_path(),
            crate::asset_paths::IMAGE_HF_SHIROU_IDLE
        );
        assert_eq!(
            sakura.get_texture_path(),
            crate::asset_paths::IMAGE_CHAR_SAKURA_IDLE01
        );
    }

    #[test]
    fn test_old_character_names_remain_loadable() {
        assert_eq!(
            serde_json::from_str::<CharacterType>("\"Shirou1\"").expect("legacy Shirou"),
            CharacterType::Shirou
        );
        assert_eq!(
            serde_json::from_str::<CharacterType>("\"Shirou2\"").expect("legacy Sakura"),
            CharacterType::Sakura
        );
    }

    #[test]
    fn test_cloud_assets_use_transparent_soft_variants() {
        assert_eq!(
            crate::asset_paths::CLOUD_IMAGES,
            &[
                "images/cloud/cloud_soft_01.png",
                "images/cloud/cloud_soft_02.png"
            ]
        );

        for path in crate::asset_paths::CLOUD_IMAGES {
            assert!(
                fs::metadata(format!("assets/{path}")).is_ok(),
                "cloud asset should exist at assets/{path}"
            );
            assert!(
                path.contains("soft"),
                "cloud asset should not point back to the old opaque rectangle texture"
            );
        }
    }

    #[test]
    fn test_save_file_data_uses_v2_schema() {
        let metadata = SaveFileMetadata {
            name: "schema-check".to_string(),
            score: 0,
            distance: 0.0,
            play_time: 0.0,
            save_timestamp: chrono::Utc::now(),
            file_path: "unused.json".to_string(),
            selected_character: CharacterType::Shirou,
        };
        let save_data = SaveFileData::new(metadata, CompleteGameState::default());

        assert_eq!(save_data.version, "2.0");
        assert!(save_data.verify_checksum());
    }

    #[test]
    fn test_save_manager_new() {
        let save_manager = crate::resources::SaveManager::new();

        assert!(save_manager.current_save.is_none());
        assert_eq!(save_manager.save_file_path, "save_data.json");
    }

    #[test]
    fn test_save_game_writes_v2_schema() {
        let temp_path =
            std::env::temp_dir().join(format!("emiyashiro-save-v2-{}.json", uuid::Uuid::new_v4()));

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<GameStats>()
            .init_resource::<CharacterSelection>()
            .init_resource::<SaveManager>()
            .init_resource::<save::Autosaves>()
            .add_systems(Update, (save::save_game, save::poll_autosaves).chain())
            .add_systems(Last, save::flush_on_exit);

        app.world_mut().resource_mut::<SaveManager>().save_file_path =
            temp_path.to_string_lossy().to_string();
        app.world_mut()
            .resource_mut::<GameStats>()
            .distance_traveled = 321.0;
        app.world_mut().resource_mut::<GameStats>().jump_count = 7;
        app.world_mut().resource_mut::<GameStats>().play_time = 42.0;

        app.world_mut().write_message(AppExit::Success);
        app.update();

        let json = fs::read_to_string(&temp_path).expect("save file should exist");
        let v2_save: SaveFileData = serde_json::from_str(&json).expect("should be SaveFileData v2");

        assert_eq!(v2_save.version, "2.0");
        assert_eq!(v2_save.game_state.distance_traveled, 321.0);
        assert_eq!(v2_save.game_state.jump_count, 7);
        assert!(v2_save.verify_checksum());

        let _ = fs::remove_file(temp_path);
    }

    #[test]
    fn test_load_game_rejects_deprecated_save_schema() {
        let temp_path = std::env::temp_dir().join(format!(
            "emiyashiro-deprecated-save-{}.json",
            uuid::Uuid::new_v4()
        ));

        let deprecated_json = serde_json::json!({
            "player_name": "DeprecatedPlayer",
            "selected_character": "Shirou2",
            "best_distance": 888.0,
            "total_jumps": 99,
            "total_play_time": 123.0,
            "save_time": chrono::Utc::now(),
        });
        let deprecated_json =
            serde_json::to_string_pretty(&deprecated_json).expect("serialize json");
        fs::write(&temp_path, deprecated_json.as_bytes()).expect("write deprecated save");

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CharacterSelection>()
            .init_resource::<SaveManager>()
            .add_systems(Update, save::load_game);

        app.world_mut().resource_mut::<SaveManager>().save_file_path =
            temp_path.to_string_lossy().to_string();

        app.update();

        let save_manager = app.world().resource::<SaveManager>();
        assert!(
            save_manager.current_save.is_none(),
            "deprecated save schema must be rejected"
        );
        let loaded_selection = app.world().resource::<CharacterSelection>();
        assert_eq!(loaded_selection.selected_character, CharacterType::Shirou);

        let _ = fs::remove_file(temp_path);
    }

    #[test]
    fn test_damage_event_transitions_to_game_over() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(Update, crate::systems::combat::apply_damage_events);

        let player = app.world_mut().spawn((Player, Health::new(10.0))).id();

        app.world_mut()
            .resource_mut::<Messages<crate::events::DamageEvent>>()
            .write(crate::events::DamageEvent {
                target: player,
                amount: 99.0,
                source: crate::events::DamageSource::EnemyContact,
            });

        app.update();
        app.update();

        let state = app.world().resource::<State<GameState>>();
        assert_eq!(*state.get(), GameState::GameOver);
    }

    #[test]
    fn test_revive_flow_restores_player_state() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .init_resource::<GameStats>()
            .add_systems(
                OnEnter(GameState::Reviving),
                crate::systems::death::revive_player,
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(10.0, -999.0, 0.0),
                Velocity::new(13.0, -25.0),
                PlayerState {
                    is_grounded: false,
                    is_crouching: true,
                },
                Health {
                    current: 0.0,
                    max: 100.0,
                },
                ShroudState {
                    is_released: true,
                    ..Default::default()
                },
                LedgeTraversal {
                    phase: LedgeTraversalPhase::Hanging {
                        anchor: Vec2::new(10.0, -999.0),
                        direction: 1.0,
                        elapsed_secs: 0.1,
                    },
                    regrab_cooldown_secs: 0.2,
                },
            ))
            .id();

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Reviving);
        app.update(); // enter Reviving and run revive_player
        app.update(); // transition to Playing

        let state = app.world().resource::<State<GameState>>();
        assert_eq!(*state.get(), GameState::Playing);

        let entity = app.world().entity(player);
        let transform = entity.get::<Transform>().expect("player transform");
        let velocity = entity.get::<Velocity>().expect("player velocity");
        let player_state = entity.get::<PlayerState>().expect("player state");
        let health = entity.get::<Health>().expect("player health");
        let shroud = entity.get::<ShroudState>().expect("player shroud");
        let traversal = entity.get::<LedgeTraversal>().expect("player traversal");

        assert_eq!(
            transform.translation,
            Vec3::new(
                10.0,
                GameConfig::GROUND_LEVEL,
                GameConfig::PLAYER_START_POS.z
            )
        );
        assert_eq!(velocity.x, 0.0);
        assert_eq!(velocity.y, 0.0);
        assert!(player_state.is_grounded);
        assert!(!player_state.is_crouching);
        assert_eq!(health.current, health.max);
        assert!(!shroud.is_released);
        assert!(matches!(traversal.phase, LedgeTraversalPhase::Inactive));
        assert_eq!(traversal.regrab_cooldown_secs, 0.0);
    }

    #[test]
    fn test_collision_system_keeps_grounded_when_near_ground_level() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(
            Update,
            crate::systems::collision::collision_detection_system,
        );

        let player_entity = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_translation(Vec3::new(0.0, GameConfig::GROUND_LEVEL, 0.0)),
                Velocity::default(),
                PlayerState {
                    is_grounded: false,
                    is_crouching: false,
                },
                crate::systems::collision::CollisionBox::new(GameConfig::PLAYER_SIZE),
            ))
            .id();

        app.world_mut().spawn((
            Ground,
            Transform::from_translation(GameConfig::GROUND_POS),
            crate::systems::collision::CollisionBox::new(GameConfig::GROUND_SIZE),
        ));

        app.update();

        let player_state = app
            .world()
            .entity(player_entity)
            .get::<PlayerState>()
            .expect("player state should exist");
        assert!(
            player_state.is_grounded,
            "near-ground image sequence should prevent false airborne state"
        );
    }

    #[test]
    fn test_setup_game_hud_is_idempotent() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, setup_game_hud);

        app.update();
        app.update();

        let hud_count = {
            let world = app.world_mut();
            let mut hud_query = world.query_filtered::<Entity, With<GameHUD>>();
            hud_query.iter(world).count()
        };
        assert_eq!(hud_count, 1);
    }

    #[test]
    fn test_scene_decoration_setup_is_idempotent_when_already_initialized() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .add_systems(Update, scene_decoration::setup_parallax_background);

        app.world_mut().spawn(scene_decoration::SceneDecoration {
            layer: scene_decoration::DecorationLayer::FarBackground,
            speed_multiplier: 0.2,
        });

        app.update();

        let decoration_count = {
            let world = app.world_mut();
            let mut query = world.query::<&scene_decoration::SceneDecoration>();
            query.iter(world).count()
        };
        assert_eq!(decoration_count, 1);
    }

    #[test]
    fn test_cleanup_scene_decorations_removes_all_entities() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, scene_decoration::cleanup_scene_decorations);

        app.world_mut().spawn(scene_decoration::SceneDecoration {
            layer: scene_decoration::DecorationLayer::FarBackground,
            speed_multiplier: 0.2,
        });
        app.world_mut().spawn(scene_decoration::SceneDecoration {
            layer: scene_decoration::DecorationLayer::MidBackground,
            speed_multiplier: 0.5,
        });

        app.update();

        let decoration_count = {
            let world = app.world_mut();
            let mut query = world.query::<&scene_decoration::SceneDecoration>();
            query.iter(world).count()
        };
        assert_eq!(decoration_count, 0);
    }

    #[test]
    fn test_arrow_up_maps_to_jump_input() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<input::GameInput>()
            .init_resource::<input::NetworkInputSyncState>()
            .init_resource::<crate::systems::network::NetworkResource>()
            .add_systems(Update, input::update_game_input);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);

        app.update();

        let game_input = app.world().resource::<input::GameInput>();
        assert!(game_input.jump);
    }

    #[test]
    fn test_horizontal_conflict_keeps_jump_update() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<input::GameInput>()
            .init_resource::<input::NetworkInputSyncState>()
            .init_resource::<crate::systems::network::NetworkResource>()
            .add_systems(Update, input::update_game_input);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::KeyA);
            keyboard.press(KeyCode::ArrowRight);
            keyboard.press(KeyCode::ArrowUp);
        }

        app.update();

        let game_input = app.world().resource::<input::GameInput>();
        assert!(
            game_input.jump,
            "jump input should not be dropped on left/right conflict"
        );
        assert!(!game_input.move_left);
        assert!(!game_input.move_right);
    }

    #[test]
    fn test_input_state_stream_uses_delta_and_throttle() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<input::GameInput>()
            .init_resource::<input::NetworkInputSyncState>()
            .init_resource::<crate::systems::network::NetworkResource>()
            .insert_resource(crate::systems::network::OnlineRun)
            .add_systems(Update, input::update_game_input);

        let (action_tx, mut action_rx) =
            tokio::sync::mpsc::unbounded_channel::<crate::protocol::PlayerAction>();
        {
            let mut net = app
                .world_mut()
                .resource_mut::<crate::systems::network::NetworkResource>();
            net.status = crate::systems::network::NetworkStatus::Connected;
            net.action_tx = Some(action_tx);
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);

        app.update();

        let first_action = action_rx
            .try_recv()
            .expect("first move input should send InputState");
        match first_action {
            crate::protocol::PlayerAction::InputState { x, y, .. } => {
                assert_eq!(x, 1.0);
                assert_eq!(y, 0.0);
            }
            other => panic!("expected InputState, got {:?}", other),
        }
        assert!(
            action_rx.try_recv().is_err(),
            "move-only input should not emit extra packets on first frame"
        );

        app.update();

        assert!(
            action_rx.try_recv().is_err(),
            "unchanged movement before throttle interval should not resend state"
        );
    }

    #[test]
    fn test_input_event_stream_is_edge_triggered_per_press_cycle() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<input::GameInput>()
            .init_resource::<input::NetworkInputSyncState>()
            .init_resource::<crate::systems::network::NetworkResource>()
            .insert_resource(crate::systems::network::OnlineRun)
            .add_systems(Update, input::update_game_input);

        let (action_tx, mut action_rx) =
            tokio::sync::mpsc::unbounded_channel::<crate::protocol::PlayerAction>();
        {
            let mut net = app
                .world_mut()
                .resource_mut::<crate::systems::network::NetworkResource>();
            net.status = crate::systems::network::NetworkStatus::Connected;
            net.action_tx = Some(action_tx);
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        app.update();
        let mut first_cycle_jump_events = 0usize;
        while let Ok(action) = action_rx.try_recv() {
            if matches!(
                action,
                crate::protocol::PlayerAction::InputEvent {
                    kind: crate::protocol::InputEventKind::Jump,
                    ..
                }
            ) {
                first_cycle_jump_events += 1;
            }
        }
        assert_eq!(first_cycle_jump_events, 1);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ArrowUp);
        app.update();
        let mut release_cycle_jump_events = 0usize;
        while let Ok(action) = action_rx.try_recv() {
            if matches!(
                action,
                crate::protocol::PlayerAction::InputEvent {
                    kind: crate::protocol::InputEventKind::Jump,
                    ..
                }
            ) {
                release_cycle_jump_events += 1;
            }
        }
        assert_eq!(release_cycle_jump_events, 0);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);
        app.update();
        let mut second_cycle_jump_events = 0usize;
        while let Ok(action) = action_rx.try_recv() {
            if matches!(
                action,
                crate::protocol::PlayerAction::InputEvent {
                    kind: crate::protocol::InputEventKind::Jump,
                    ..
                }
            ) {
                second_cycle_jump_events += 1;
            }
        }
        assert_eq!(second_cycle_jump_events, 1);
    }

    #[test]
    fn test_jump_allows_near_ground_recovery_when_ground_state_stale() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<input::GameInput>()
            .init_resource::<GameStats>()
            .add_systems(Update, crate::systems::player::player_jump);

        let player_entity = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_translation(Vec3::new(0.0, GameConfig::GROUND_LEVEL + 1.0, 0.0)),
                Velocity::default(),
                PlayerState {
                    is_grounded: false,
                    is_crouching: false,
                },
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowUp);

        app.update();

        let entity = app.world().entity(player_entity);
        let velocity = entity.get::<Velocity>().expect("velocity should exist");
        assert!(
            velocity.y > 0.0,
            "player should jump when near ground even if grounded flag is stale"
        );
    }

    #[test]
    fn test_character_select_and_start_same_frame_prefers_latest_selection() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .init_resource::<CharacterSelection>()
            .init_resource::<GameStats>()
            .init_resource::<PauseManager>()
            .init_resource::<crate::systems::ui::LoadedGameState>()
            .init_resource::<crate::systems::ui::SaveLoadUiState>()
            .add_systems(
                Update,
                (menu::handle_character_select, menu::handle_start_button)
                    .chain()
                    .run_if(in_state(GameState::Menu)),
            );

        // Bootstrap default state to Menu first.
        app.update();

        app.world_mut().spawn((
            CharacterSelectButton {
                character_type: CharacterType::Sakura,
            },
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
        ));

        app.world_mut().spawn((
            StartButton,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
        ));

        app.update();

        let selection = app.world().resource::<CharacterSelection>();
        assert_eq!(selection.selected_character, CharacterType::Sakura);

        app.update();
        let state = app.world().resource::<State<GameState>>();
        assert_eq!(*state.get(), GameState::Playing);
    }

    #[test]
    fn test_setup_game_spawns_hf_shirou_atlas_player_not_frame_fallback() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CharacterSelection>()
            .insert_resource(create_hf_shirou_atlas_test_assets())
            .insert_resource(crate::components::animation_data::AnimationDataMap::default())
            .init_resource::<crate::systems::ui::LoadedGameState>()
            .add_systems(Update, game::setup_game);

        app.update();

        let mut query = app.world_mut().query_filtered::<(
            &Sprite,
            &SpriteAnimationSheets,
            &crate::systems::sprite_animation::SpriteAnimation,
            Option<&crate::systems::image_sequence_animation::ImageSequenceAnimation>,
        ), With<Player>>();
        let players = query.iter(app.world()).collect::<Vec<_>>();
        assert_eq!(players.len(), 1);

        let (sprite, sheets, animation, image_sequence_animation) = players[0];
        assert_eq!(sprite.image, test_image_handle(0xC001));
        let atlas = sprite.texture_atlas.as_ref().expect("player atlas");
        assert_eq!(atlas.layout, test_layout_handle(0xA001));
        assert_eq!(atlas.index, 0);
        assert_eq!(
            sprite.custom_size,
            Some(crate::systems::game::PLAYER_RENDER_SIZE)
        );
        assert_eq!(sheets.core_texture, test_image_handle(0xC001));
        assert_eq!(sheets.running_texture, test_image_handle(0xC002));
        assert_eq!(sheets.attacking_texture, test_image_handle(0xC003));
        assert_eq!(sheets.reference_ground_light_row_textures.len(), 5);
        assert_eq!(animation.current_animation, AnimationType::Idle);
        assert!(
            image_sequence_animation.is_none(),
            "HF Shirou atlas player must not be downgraded to legacy frame animation"
        );
    }

    #[test]
    fn test_setup_game_spawns_sakura_with_large_square_image_frame() {
        let sakura_image = test_image_handle(0x5A6A);
        let mut assets =
            create_test_game_assets(test_image_handle(0xF001), test_image_handle(0xF002));
        assets.sakura_initial_image = sakura_image.clone();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(CharacterSelection {
                selected_character: CharacterType::Sakura,
            })
            .insert_resource(assets)
            .insert_resource(crate::components::animation_data::AnimationDataMap::default())
            .init_resource::<crate::systems::ui::LoadedGameState>()
            .add_systems(Update, game::setup_game);

        app.update();

        let mut query = app
            .world_mut()
            .query_filtered::<&Sprite, (With<Player>, Without<SpriteAnimationSheets>)>();
        let sprite = query.single(app.world()).expect("Sakura image player");
        assert_eq!(sprite.image, sakura_image);
        assert_eq!(sprite.custom_size, Some(game::SAKURA_RENDER_SIZE));
        assert!(sprite.texture_atlas.is_none());
    }

    #[test]
    fn test_new_game_snaps_existing_camera_to_spawn_view() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CharacterSelection>()
            .insert_resource(create_test_game_assets(
                test_image_handle(0xF001),
                test_image_handle(0xF002),
            ))
            .insert_resource(crate::components::animation_data::AnimationDataMap::default())
            .init_resource::<crate::systems::ui::LoadedGameState>()
            .add_systems(Update, game::setup_game);
        app.world_mut()
            .spawn((Camera::default(), Transform::from_xyz(900.0, 120.0, 0.0)));

        app.update();

        let mut camera_query = app
            .world_mut()
            .query_filtered::<&Transform, (With<Camera>, Without<Player>)>();
        let camera_transform = camera_query
            .single(app.world())
            .expect("single gameplay camera");
        assert_eq!(
            camera_transform.translation,
            game::initial_gameplay_camera_position(GameConfig::PLAYER_START_POS)
        );
    }

    #[test]
    fn test_escape_pause_toggle_is_edge_triggered() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<CharacterSelection>()
            .init_resource::<AudioStateManager>()
            .init_resource::<PauseManager>()
            .init_resource::<crate::systems::settings_ui::VolumeControlState>()
            .add_systems(
                Update,
                pause::handle_pause_input
                    .run_if(in_state(GameState::Playing).or_else(in_state(GameState::Paused))),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_translation(GameConfig::PLAYER_START_POS),
            Velocity::default(),
            PlayerState::default(),
        ));
        app.world_mut().spawn((Camera2d,));

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        app.update();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);

        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Paused
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Escape);

        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Paused
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
    }

    #[test]
    fn test_settings_overlay_blocks_pause_escape_resume() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<CharacterSelection>()
            .init_resource::<AudioStateManager>()
            .init_resource::<PauseManager>()
            .add_systems(
                Update,
                pause::handle_pause_input
                    .run_if(in_state(GameState::Playing).or_else(in_state(GameState::Paused))),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_translation(GameConfig::PLAYER_START_POS),
            Velocity::default(),
            PlayerState::default(),
        ));
        app.world_mut().spawn((Camera2d,));
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Paused);
        app.update();
        app.update();

        app.world_mut().spawn(SettingsOverlayRoot);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.update();

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Paused
        );
    }

    #[test]
    fn test_velocity_physics() {
        // Test velocity calculations
        let mut velocity = Velocity::new(100.0, 200.0);
        let delta_time = 1.0 / 60.0; // 60 FPS

        // Apply gravity
        velocity.y -= GameConfig::GRAVITY * delta_time;

        // Velocity should decrease due to gravity
        assert!(velocity.y < 200.0);

        // Horizontal velocity should remain unchanged
        assert_eq!(velocity.x, 100.0);
    }

    #[test]
    fn test_ground_collision_logic() {
        let ground_level = GameConfig::GROUND_LEVEL;
        let player_y = ground_level - 10.0; // Below ground

        // Test collision detection logic
        let should_collide = player_y <= ground_level;
        assert!(should_collide);

        // Test position correction
        let corrected_y = player_y.max(ground_level);
        assert_eq!(corrected_y, ground_level);
    }

    #[test]
    fn test_camera_follow_calculations() {
        let player_x = 100.0;
        let camera_x = 0.0;
        let target_x = player_x + GameConfig::CAMERA_OFFSET;

        // Test smooth following calculation
        let delta_time = 1.0 / 60.0;
        let follow_speed = GameConfig::CAMERA_FOLLOW_SPEED * delta_time;
        let distance = target_x - camera_x;
        let movement = distance * follow_speed;

        assert!(movement > 0.0); // Camera should move towards player
        assert!(movement < distance); // But not instantly
    }

    // 统一存档系统单元测试
    #[test]
    fn test_text_input_processing() {
        let mut text_input = text_input::TextInputState::new(25);

        // Test character input
        text_input.add_char('A');
        text_input.add_char('B');
        text_input.add_char('C');
        assert_eq!(text_input.current_text, "ABC");

        // Test backspace
        text_input.remove_char();
        assert_eq!(text_input.current_text, "AB");

        // Test length limit
        for _ in 0..30 {
            text_input.add_char('X');
        }
        assert!(text_input.current_text.len() <= 25);

        // Test activation/deactivation
        text_input.activate();
        assert!(text_input.is_active);
        text_input.deactivate();
        assert!(!text_input.is_active);
    }

    #[test]
    fn test_save_name_validation() {
        let validator = text_input::InputValidator::new();

        // Test valid names
        assert!(validator.validate_save_name("MyGame").is_ok());
        assert!(validator.validate_save_name("Game_123").is_ok());
        assert!(validator.validate_save_name("Test-Save").is_ok());

        // Test empty name (should return default, not error)
        let result = validator.validate_save_name("");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "DefaultSave");
        assert!(
            validator
                .validate_save_name("A".repeat(30).as_str())
                .is_err()
        ); // Too long
        assert!(validator.validate_save_name("Game@#$").is_err()); // Invalid chars

        // Test empty name handling (returns default)
        let result = validator.validate_save_name("");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "DefaultSave");
    }

    #[test]
    fn test_game_state_serialization() {
        let game_state = CompleteGameState {
            voyage: None,
            campaign: None,
            player_position: Vec3::new(100.0, 50.0, 0.0),
            player_velocity: Velocity::new(10.0, 5.0),
            score: 1500,
            distance_traveled: 2500.0,
            jump_count: 25,
            play_time: 120.0,
            music_position: 45.5,
            music_playing: true,
            audio_volume: 0.8,
            selected_character: CharacterType::Shirou,
            player_count: PlayerCount::Single,
            save_timestamp: chrono::Utc::now(),
            entities_snapshot: vec![],
            player_grounded: true,
            player_crouching: false,
            player_animation_state: "idle".to_string(),
            camera_position: Vec3::ZERO,
            camera_target: Vec3::ZERO,
        };

        // Test serialization
        let json = serde_json::to_string(&game_state).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("1500"));
        assert!(json.contains("Shirou"));

        // Test deserialization
        let deserialized: CompleteGameState = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.score, 1500);
        assert_eq!(deserialized.distance_traveled, 2500.0);
        assert_eq!(deserialized.selected_character, CharacterType::Shirou);
    }

    #[test]
    fn test_file_operations() {
        let save_manager = SaveFileManager::default();

        // Test save directory path
        assert_eq!(save_manager.save_directory, "saves");

        // Test save file metadata
        let metadata = SaveFileMetadata {
            name: "TestSave".to_string(),
            score: 1000,
            distance: 500.0,
            play_time: 60.0,
            save_timestamp: chrono::Utc::now(),
            file_path: "test.json".to_string(),
            selected_character: CharacterType::Shirou,
        };

        assert_eq!(metadata.name, "TestSave");
        assert_eq!(metadata.score, 1000);
    }

    #[test]
    fn test_english_text_constants() {
        use crate::systems::text_constants::SaveLoadText;

        // Test save dialog texts
        assert_eq!(SaveLoadText::SAVE_DIALOG_TITLE, "Save Game");
        assert_eq!(SaveLoadText::ENTER_SAVE_NAME, "Enter save name:");
        assert_eq!(SaveLoadText::SAVE_BUTTON, "Save");
        assert_eq!(SaveLoadText::CANCEL_BUTTON, "Cancel");

        // Test load table texts
        assert_eq!(SaveLoadText::LOAD_DIALOG_TITLE, "Load & Manage Saves");
        assert_eq!(SaveLoadText::COL_NAME, "Name");
        assert_eq!(SaveLoadText::COL_SCORE, "Score");

        // Test error messages
        assert_eq!(SaveLoadText::SAVE_ERROR, "Failed to save game");
        assert_eq!(SaveLoadText::LOAD_ERROR, "Failed to load game");
        assert_eq!(SaveLoadText::FILE_NOT_FOUND_ERROR, "Save file not found");
    }

    #[test]
    fn test_error_handling_system() {
        let mut error_manager = error_handling::ErrorRecoveryManager::new();

        // Test error message conversion
        let error = error_handling::SaveSystemError::FileNotFound("test.json".to_string());
        let message = error.to_user_message();
        assert_eq!(message, text_constants::SaveLoadText::FILE_NOT_FOUND_ERROR);

        // Test retry logic
        let action = error_manager.handle_save_error(error, "test_operation");
        assert!(
            matches!(
                action,
                error_handling::RecoveryAction::Retry
                    | error_handling::RecoveryAction::ShowError(_)
            ),
            "Unexpected recovery action: {:?}",
            action
        );
    }

    #[test]
    fn test_audio_state_management() {
        let mut audio_manager = AudioStateManager::default();

        // Test initial state
        assert!(!audio_manager.music_playing);
        assert_eq!(audio_manager.music_position, 0.0);
        assert_eq!(audio_manager.music_volume, 0.5);

        // Test state updates
        audio_manager.set_music_playing(true);
        audio_manager.set_music_position(30.5);
        audio_manager.music_volume = 0.8;

        assert!(audio_manager.music_playing);
        assert_eq!(audio_manager.music_position, 30.5);
        assert_eq!(audio_manager.music_volume, 0.8);
    }

    #[test]
    fn test_pause_manager_state_capture() {
        let mut pause_manager = PauseManager::default();

        // Test state capture
        let test_state = CompleteGameState {
            voyage: None,
            campaign: None,
            player_position: Vec3::new(50.0, 25.0, 0.0),
            player_velocity: Velocity::new(5.0, 2.5),
            score: 750,
            distance_traveled: 1250.0,
            jump_count: 15,
            play_time: 75.0,
            music_position: 22.5,
            music_playing: true,
            audio_volume: 0.9,
            selected_character: CharacterType::Sakura,
            player_count: PlayerCount::Double,
            save_timestamp: chrono::Utc::now(),
            entities_snapshot: vec![],
            player_grounded: true,
            player_crouching: false,
            player_animation_state: "idle".to_string(),
            camera_position: Vec3::ZERO,
            camera_target: Vec3::ZERO,
        };

        pause_manager.preserved_state = Some(test_state.clone());

        // Test state retrieval
        let retrieved_state = pause_manager.preserved_state.as_ref().unwrap();
        assert_eq!(retrieved_state.score, 750);
        assert_eq!(retrieved_state.distance_traveled, 1250.0);
        assert_eq!(retrieved_state.selected_character, CharacterType::Sakura);
    }

    #[test]
    fn test_menu_playing_paused_playing_transition_chain() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>();

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Menu
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Paused);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Paused
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
    }

    #[test]
    fn test_playing_gameover_reviving_playing_transition_chain() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::apply_damage_events,
                    crate::systems::death::handle_game_over_input
                        .run_if(in_state(GameState::GameOver)),
                ),
            )
            .add_systems(
                OnEnter(GameState::Reviving),
                crate::systems::death::revive_player,
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                Health::new(100.0),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        app.update();

        app.world_mut()
            .resource_mut::<Messages<crate::events::DamageEvent>>()
            .write(crate::events::DamageEvent {
                target: player,
                amount: 999.0,
                source: crate::events::DamageSource::EnemyContact,
            });
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::GameOver
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
    }

    #[test]
    fn test_save_load_rename_dialog_stateflow() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>();

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::SaveDialog);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::SaveDialog
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::LoadTable);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::LoadTable
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::RenameDialog);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::RenameDialog
        );

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::LoadTable);
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::LoadTable
        );
    }

    #[test]
    fn test_fixedupdate_player_move_jump_crouch_stable() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<input::GameInput>()
            .add_systems(
                Update,
                (
                    crate::systems::player::player_movement,
                    crate::systems::player::player_jump,
                    crate::systems::player::player_crouch,
                    crate::systems::player::physics_update_system,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<input::GameInput>()
            .move_right = true;
        for _ in 0..5 {
            advance_fixed_time(&mut app, 1.0 / 60.0);
            app.update();
        }

        let moved_x = app
            .world()
            .entity(player)
            .get::<Transform>()
            .expect("player transform")
            .translation
            .x;
        assert!(moved_x > 0.0);

        {
            let mut input_state = app.world_mut().resource_mut::<input::GameInput>();
            input_state.move_right = false;
            input_state.crouch = true;
        }
        advance_fixed_time(&mut app, 1.0 / 60.0);
        app.update();
        let crouching = app
            .world()
            .entity(player)
            .get::<PlayerState>()
            .expect("player state")
            .is_crouching;
        assert!(crouching);

        {
            let mut input_state = app.world_mut().resource_mut::<input::GameInput>();
            input_state.crouch = false;
            input_state.jump = true;
            input_state.jump_pressed_this_frame = true;
            input_state.jump_buffer_seconds = 0.15;
        }
        advance_fixed_time(&mut app, 1.0 / 60.0);
        app.update();

        let velocity_y = app
            .world()
            .entity(player)
            .get::<Velocity>()
            .expect("player velocity")
            .y;
        let jump_count = app.world().resource::<GameStats>().jump_count;
        assert!(
            velocity_y > 0.0,
            "jump should produce positive vertical velocity"
        );
        assert!(jump_count >= 1, "jump count should increase");
    }

    #[test]
    fn test_projectile_hit_enemy_applies_damage_and_despawns_projectile() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::projectile_enemy_collision,
                    crate::systems::combat::apply_damage_events,
                ),
            );

        let projectile = app
            .world_mut()
            .spawn((
                Projectile,
                ProjectileData::new(5, 0.0, 10.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::collision::CollisionBox::new(Vec2::new(20.0, 20.0)),
            ))
            .id();

        let enemy = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyState::new(5, 100.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
                Velocity::default(),
                crate::systems::collision::CollisionBox::new(Vec2::new(20.0, 20.0)),
            ))
            .id();

        app.update();
        app.update();

        let enemy_state = app
            .world()
            .entity(enemy)
            .get::<EnemyState>()
            .expect("enemy state");
        assert!(!enemy_state.is_alive, "enemy should be dead after hit");
        assert!(
            app.world().get_entity(projectile).is_err(),
            "projectile should be despawned after hit"
        );
    }

    #[test]
    fn test_knife_hit_enemy_applies_damage_and_despawns_slash() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::knife_enemy_collision,
                    crate::systems::combat::apply_damage_events,
                )
                    .chain(),
            );

        let slash = app
            .world_mut()
            .spawn((
                crate::systems::combat::KnifeSlash {
                    damage: 6.0,
                    lifetime: Timer::from_seconds(0.2, TimerMode::Once),
                    combo_step: 1,
                    knockback_x: 60.0,
                    knockback_y: 10.0,
                    hit_stop_secs: 0.02,
                },
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::collision::CollisionBox::new(Vec2::new(30.0, 20.0)),
            ))
            .id();

        let enemy = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyState::new(5, 100.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
                Velocity::default(),
                crate::systems::collision::CollisionBox::new(Vec2::new(20.0, 20.0)),
            ))
            .id();

        app.update();
        app.update();

        let enemy_state = app
            .world()
            .entity(enemy)
            .get::<EnemyState>()
            .expect("enemy state");
        assert!(
            !enemy_state.is_alive,
            "enemy should be dead after knife hit"
        );
        assert!(
            app.world().get_entity(slash).is_err(),
            "knife slash should be despawned after hit"
        );
    }

    #[test]
    fn buffered_finisher_is_identical_at_30_60_and_120_fps() {
        use crate::systems::combat::{
            KnifeSlash, player_knife_attack, resolve_pending_knife_attacks,
        };
        use AttackAnimationStyle::*;
        for fps in [30, 60, 120] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(Time::<Fixed>::from_hz(60.))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    // Round up to avoid losing a fixed tick at 120 Hz to integer truncation.
                    Duration::from_nanos(1_000_000_000_u64.div_ceil(fps)),
                ))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<input::GameInput>()
                .init_resource::<input::NetworkInputSyncState>()
                .init_resource::<crate::systems::network::NetworkResource>()
                .add_systems(PreUpdate, input::update_game_input)
                .add_systems(
                    FixedUpdate,
                    (
                        sprite_animation::tick_attack_animation_states,
                        player_knife_attack,
                        resolve_pending_knife_attacks,
                    )
                        .chain(),
                );
            let actor = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::default(),
                    Velocity::default(),
                    PlayerState::default(),
                    FacingDirection::Right,
                    ShroudState::default(),
                    AttackAnimationState::default(),
                ))
                .id();
            app.update();
            let mut moves = Vec::new();
            for frame in 0..fps {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                if frame == 0 {
                    keys.press(KeyCode::KeyJ);
                }
                if frame == fps / 10 {
                    keys.release(KeyCode::KeyJ);
                }
                if frame == fps / 6 {
                    keys.press(KeyCode::KeyJ);
                }
                if frame == fps * 2 / 5 {
                    keys.press(KeyCode::KeyK);
                }
                // A later request cannot overwrite a buffered finisher.
                if frame == fps * 13 / 30 {
                    keys.press(KeyCode::KeyL);
                }
                app.update();
                let state = app.world().get::<AttackAnimationState>(actor).unwrap();
                if state.trigger_serial as usize > moves.len() {
                    moves.push(state.style);
                }
            }
            assert_eq!(
                moves,
                [GroundLightRow(1), GroundLightRow(2), HeavyRefRow(5)]
            );
            let mut slashes = app.world_mut().query::<&KnifeSlash>();
            let steps: Vec<_> = slashes.iter(app.world()).map(|s| s.combo_step).collect();
            assert_eq!(steps, [1, 2, 3]);
        }
    }

    // These fixtures exercise the classic shortcuts, including row selection.
    fn classic_controls(app: &mut App) {
        app.insert_resource(input::controls::CombatSettings {
            layout: input::controls::Layout::Classic,
            ..default()
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<input::GameInput>()
        .init_resource::<input::NetworkInputSyncState>()
        .init_resource::<crate::systems::network::NetworkResource>()
        .add_systems(
            PreUpdate,
            (
                input::update_game_input,
                sprite_animation::tick_attack_animation_states,
            ),
        );
    }

    #[test]
    fn test_knife_combo_buffer_spawns_followup_slash() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            Velocity::default(),
            PlayerState::default(),
            FacingDirection::Right,
            AttackAnimationState::default(),
            ShroudState::default(),
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }
        for _ in 0..7 {
            app.update();
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();
        let slash_count_after_buffer_press = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            slash_count_after_buffer_press, 1,
            "buffer input should not spawn slash until cooldown reaches zero"
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }
        for _ in 0..50 {
            app.update();
        }

        let slash_steps = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query
                .iter(app.world())
                .map(|slash| slash.combo_step)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            slash_steps.len(),
            2,
            "queued combo should add a second slash after cooldown recovery"
        );
        assert!(
            slash_steps.contains(&2),
            "queued slash should enter combo step 2"
        );
    }

    #[test]
    fn test_switching_attack_families_resets_combo_step() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        let tap_attack = |app: &mut App, player: Entity, key: KeyCode, crouching: bool| {
            {
                let mut entity = app.world_mut().entity_mut(player);
                let mut state = entity.get_mut::<PlayerState>().expect("player state");
                state.is_grounded = true;
                state.is_crouching = crouching;
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keyboard.release(key);
                keyboard.clear();
            }
            for _ in 0..18 {
                app.update();
            }
        };

        tap_attack(&mut app, player, KeyCode::KeyL, false);
        tap_attack(&mut app, player, KeyCode::KeyL, false);
        tap_attack(&mut app, player, KeyCode::KeyL, true);
        tap_attack(&mut app, player, KeyCode::KeyK, false);

        let slash_steps = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query
                .iter(app.world())
                .map(|slash| slash.combo_step)
                .collect::<Vec<_>>()
        };

        assert!(
            slash_steps.len() >= 4,
            "test should observe each attack family transition"
        );
        assert_eq!(
            slash_steps[0], 1,
            "first ground light should start at combo step 1"
        );
        assert_eq!(
            slash_steps[1], 2,
            "same-family ground light should continue the combo"
        );
        assert_eq!(
            slash_steps[2], 1,
            "switching to mobility should reset combo step instead of inheriting light combo"
        );
        assert_eq!(
            slash_steps[3], 1,
            "switching to heavy should reset combo step instead of inheriting mobility combo"
        );
    }

    #[test]
    fn test_queued_attack_family_switch_resets_combo_step() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            Velocity::default(),
            PlayerState::default(),
            FacingDirection::Right,
            AttackAnimationState::default(),
            ShroudState::default(),
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }
        for _ in 0..7 {
            app.update();
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyK);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyK);
            keyboard.clear();
        }
        for _ in 0..30 {
            app.update();
        }

        let slash_steps = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query
                .iter(app.world())
                .map(|slash| slash.combo_step)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            slash_steps.len(),
            2,
            "queued family switch should produce the original slash and one queued follow-up"
        );
        assert_eq!(
            slash_steps,
            vec![1, 1],
            "queued heavy should start its own combo instead of inheriting light step 2"
        );
    }

    #[test]
    fn test_gameplay_x_uses_ninjutsu_windup_without_legacy_double_projectile() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::player_shoot_projectile,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyX);
        app.update();

        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::NinjutsuRefRow(1));
        let immediate_projectiles = {
            let mut query = app.world_mut().query::<&Projectile>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            immediate_projectiles, 0,
            "gameplay chain should not fire the legacy instant projectile before ninjutsu windup"
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyX);
            keyboard.clear();
        }
        for _ in 0..12 {
            app.update();
        }

        let projectile_types = {
            let mut query = app.world_mut().query::<&ProjectileType>();
            query.iter(app.world()).copied().collect::<Vec<_>>()
        };
        assert_eq!(
            projectile_types,
            vec![ProjectileType::Fireball],
            "X should resolve to exactly one generated ninjutsu projectile"
        );
    }

    #[test]
    fn test_overedge_activation_updates_player_body_without_reference_preview() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_message::<crate::events::DamageEvent>()
            .add_systems(Update, crate::systems::shirou::handle_shroud_input);

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Health::new(100.0),
                ShroudState::default(),
                AttackAnimationState::default(),
            ))
            .id();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::ControlLeft);
            keyboard.press(KeyCode::KeyV);
        }
        app.update();

        let (shroud_released, attack_style) = {
            let entity = app.world().entity(player);
            let shroud = entity.get::<ShroudState>().expect("shroud state");
            let attack_state = entity
                .get::<AttackAnimationState>()
                .expect("attack animation state");
            (shroud.is_released, attack_state.style)
        };
        let preview_count = {
            let mut query =
                app.world_mut()
                    .query::<&crate::systems::attack_modules::ReferenceAttackModulePreview>();
            query.iter(app.world()).count()
        };

        assert!(shroud_released, "Ctrl+V should enable the body upgrade");
        assert_eq!(
            attack_style,
            AttackAnimationStyle::OveredgeRelease,
            "activation should play on the player body instead of a separate preview sprite"
        );
        assert_eq!(
            preview_count, 0,
            "Overedge activation must not spawn the old center-screen reference preview"
        );
    }

    #[test]
    fn test_default_attack_input_uses_melee_windup_before_hitbox() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyJ);
        app.update();

        let slash_count_after_press = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            slash_count_after_press, 0,
            "default melee attack should wait for windup before spawning hitbox"
        );

        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("attack animation state");
        assert!(
            attack_state.is_active(),
            "default attack should trigger the melee animation state"
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();

        for _ in 0..7 {
            app.update();
        }

        let slash_count_after_windup = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlash>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            slash_count_after_windup, 1,
            "melee hitbox should appear once the swing reaches its active frames"
        );
    }

    #[test]
    fn test_overedge_j_attack_cycles_three_light_punches() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let mut shroud = ShroudState::default();
        shroud.enable_release();
        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                shroud,
            ))
            .id();

        let press_light = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyJ);
            app.update();

            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        };
        let advance_past_light_cooldown = |app: &mut App| {
            for _ in 0..18 {
                app.update();
            }
        };

        press_light(&mut app);
        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("first attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::GroundLightRow(3));

        advance_past_light_cooldown(&mut app);
        press_light(&mut app);
        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("second attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::GroundLightRow(4));

        advance_past_light_cooldown(&mut app);
        press_light(&mut app);
        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("third attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::GroundLightRow(5));
        assert_eq!(
            attack_state.duration, 0.36,
            "animation should fit the action lock"
        );
    }

    #[test]
    fn test_overedge_k_attack_uses_generated_heavy_module_style() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let mut shroud = ShroudState::default();
        shroud.enable_release();
        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                shroud,
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyK);
        app.update();

        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::HeavyRefRow(3));
        assert_eq!(
            attack_state.duration, 0.48,
            "animation should fit the action lock"
        );
    }

    #[test]
    fn test_overedge_attack_inputs_use_generated_reference_modules() {
        fn trigger_overedge_style(keys: &[KeyCode]) -> AttackAnimationStyle {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let mut shroud = ShroudState::default();
            shroud.enable_release();
            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Velocity::default(),
                    PlayerState::default(),
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    shroud,
                ))
                .id();

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                for key in keys {
                    keyboard.press(*key);
                }
            }
            app.update();

            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style
        }

        let row_light = trigger_overedge_style(&[KeyCode::KeyY]);
        let skill_light = trigger_overedge_style(&[KeyCode::KeyX]);
        let row_heavy = trigger_overedge_style(&[KeyCode::ShiftLeft, KeyCode::KeyI]);

        assert_eq!(row_light, AttackAnimationStyle::GroundLightRow(1));
        assert_eq!(skill_light, AttackAnimationStyle::NinjutsuRefRow(2));
        assert_eq!(row_heavy, AttackAnimationStyle::HeavyRefRow(3));
        assert!(row_light.uses_reference_sheet());
        assert!(skill_light.uses_reference_sheet());
        assert!(row_heavy.uses_reference_sheet());
    }

    #[test]
    fn test_reference_attack_row_shortcuts_select_expected_styles() {
        fn trigger_style(key: KeyCode, shift: bool) -> AttackAnimationStyle {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Velocity::default(),
                    PlayerState::default(),
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    ShroudState::default(),
                ))
                .id();

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                if shift {
                    keyboard.press(KeyCode::ShiftLeft);
                }
                keyboard.press(key);
            }
            app.update();

            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style
        }

        assert_eq!(
            trigger_style(KeyCode::KeyY, false),
            AttackAnimationStyle::GroundLightRow(1)
        );
        assert_eq!(
            trigger_style(KeyCode::KeyP, false),
            AttackAnimationStyle::GroundLightRow(5)
        );
        assert_eq!(
            trigger_style(KeyCode::KeyI, true),
            AttackAnimationStyle::HeavyRefRow(3)
        );
    }

    #[test]
    fn test_context_attack_keys_select_new_reference_atlas_rows() {
        fn trigger_style_with_shift(
            key: KeyCode,
            player_state: PlayerState,
            shift: bool,
        ) -> AttackAnimationStyle {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Velocity::default(),
                    player_state,
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    ShroudState::default(),
                ))
                .id();

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                if shift {
                    keyboard.press(KeyCode::ShiftLeft);
                }
                keyboard.press(key);
            }
            app.update();

            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style
        }

        fn trigger_style(key: KeyCode, player_state: PlayerState) -> AttackAnimationStyle {
            trigger_style_with_shift(key, player_state, false)
        }

        assert_eq!(
            trigger_style(KeyCode::KeyK, PlayerState::default()),
            AttackAnimationStyle::HeavyRefRow(1)
        );
        assert_eq!(
            trigger_style(
                KeyCode::KeyK,
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                }
            ),
            AttackAnimationStyle::UltimateRefRow(1)
        );
        assert_eq!(
            trigger_style(KeyCode::KeyX, PlayerState::default()),
            AttackAnimationStyle::NinjutsuRefRow(1)
        );
        assert_eq!(
            trigger_style(
                KeyCode::KeyX,
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                }
            ),
            AttackAnimationStyle::WeaponProjRefRow(1)
        );
        assert_eq!(
            trigger_style(
                KeyCode::KeyL,
                PlayerState {
                    is_grounded: false,
                    is_crouching: false,
                }
            ),
            AttackAnimationStyle::AirComboRow(1)
        );
        assert_eq!(
            trigger_style(
                KeyCode::KeyL,
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                }
            ),
            AttackAnimationStyle::MobilityRefRow(1)
        );
        assert_eq!(
            trigger_style(
                KeyCode::KeyO,
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                }
            ),
            AttackAnimationStyle::MobilityRefRow(2)
        );
        assert_eq!(
            trigger_style_with_shift(KeyCode::KeyX, PlayerState::default(), true),
            AttackAnimationStyle::NinjutsuRefRow(1)
        );
    }

    #[test]
    fn test_repeated_ninjutsu_attacks_skip_clone_split_row() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        let mut styles = Vec::new();
        for _ in 0..4 {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyX);
            app.update();
            styles.push(
                app.world()
                    .entity(player)
                    .get::<AttackAnimationState>()
                    .expect("attack animation state")
                    .style,
            );

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keyboard.release(KeyCode::KeyX);
                keyboard.clear();
            }
            for _ in 0..40 {
                app.update();
            }
        }

        assert_eq!(
            styles,
            vec![
                AttackAnimationStyle::NinjutsuRefRow(1),
                AttackAnimationStyle::NinjutsuRefRow(2),
                AttackAnimationStyle::NinjutsuRefRow(3),
                AttackAnimationStyle::NinjutsuRefRow(1),
            ],
            "normal X mashing must not roll into the generated clone/split row"
        );
    }

    #[test]
    fn test_reference_light_can_chain_before_full_row_animation_ends() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();
        assert_eq!(
            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style,
            AttackAnimationStyle::GroundLightRow(1)
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }
        for _ in 0..20 {
            app.update();
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();

        assert_eq!(
            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style,
            AttackAnimationStyle::GroundLightRow(2),
            "reference attacks should be cancellable before the full atlas row finishes"
        );
    }

    #[test]
    fn test_crouch_mobility_attack_dashes_without_downward_pull() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity { x: 0.0, y: -80.0 },
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                },
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();

        let velocity = app
            .world()
            .entity(player)
            .get::<Velocity>()
            .expect("velocity");
        assert!(
            velocity.x > 300.0,
            "mobility attack should commit to a readable forward dash"
        );
        assert!(
            velocity.y >= 0.0,
            "mobility attack should never pull the player into the floor"
        );
    }

    #[test]
    fn test_crouch_attack_slash_visual_stays_above_ground() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            Velocity::default(),
            PlayerState {
                is_grounded: true,
                is_crouching: true,
            },
            FacingDirection::Right,
            AttackAnimationState::default(),
            ShroudState::default(),
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }

        for _ in 0..8 {
            app.update();
        }

        let slash_positions = {
            let mut query = app
                .world_mut()
                .query_filtered::<&Transform, With<crate::systems::combat::KnifeSlash>>();
            query
                .iter(app.world())
                .map(|transform| transform.translation.y)
                .collect::<Vec<_>>()
        };
        assert!(
            !slash_positions.is_empty(),
            "crouch mobility attack should spawn a slash after windup"
        );
        assert!(
            slash_positions
                .iter()
                .all(|y| *y >= GameConfig::GROUND_LEVEL + 3.0),
            "crouch attack slash visuals and hitboxes should not sink into the floor"
        );
    }

    #[test]
    fn test_attack_momentum_preserves_dash_against_idle_movement() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<input::GameInput>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::player::player_movement,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                },
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        advance_fixed_time(&mut app, 1.0 / 60.0);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyL);
            keyboard.clear();
        }

        for _ in 0..4 {
            advance_fixed_time(&mut app, 1.0 / 60.0);
            app.update();
        }

        let entity = app.world().entity(player);
        let velocity = entity.get::<Velocity>().expect("velocity");
        let transform = entity.get::<Transform>().expect("transform");
        assert!(
            velocity.x >= 330.0,
            "attack momentum should keep dash speed from being swallowed by idle deceleration"
        );
        assert!(
            transform.translation.x > 20.0,
            "protected dash should produce visible movement commitment"
        );
    }

    #[test]
    fn test_wall_mobility_momentum_preserves_upward_launch() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<input::GameInput>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::player::player_movement,
                    crate::systems::player::player_jump,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                },
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyO);
        advance_fixed_time(&mut app, 1.0 / 60.0);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyO);
            keyboard.clear();
        }

        for _ in 0..4 {
            advance_fixed_time(&mut app, 1.0 / 60.0);
            app.update();
        }

        let entity = app.world().entity(player);
        let velocity = entity.get::<Velocity>().expect("velocity");
        let transform = entity.get::<Transform>().expect("transform");
        assert!(
            velocity.y >= 175.0,
            "wall mobility momentum should keep the upward launch through its active frames"
        );
        assert!(
            transform.translation.y > GameConfig::GROUND_LEVEL + 10.0,
            "wall mobility should visibly leave the ground instead of being flattened"
        );
    }

    #[test]
    fn test_direct_mobility_special_rows_have_safe_impulses() {
        fn trigger_direct_mobility(key: KeyCode) -> (AttackAnimationStyle, Velocity) {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Velocity::default(),
                    PlayerState {
                        is_grounded: true,
                        is_crouching: true,
                    },
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    ShroudState::default(),
                ))
                .id();

            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();

            let entity = app.world().entity(player);
            (
                entity
                    .get::<AttackAnimationState>()
                    .expect("attack animation state")
                    .style,
                entity.get::<Velocity>().expect("velocity").clone(),
            )
        }

        let (substitution_style, substitution_velocity) = trigger_direct_mobility(KeyCode::KeyI);
        assert_eq!(
            substitution_style,
            AttackAnimationStyle::MobilityRefRow(1),
            "player body should use a stable single-body dash pose for substitution"
        );
        assert!(
            substitution_velocity.x < -250.0 && substitution_velocity.y >= 90.0,
            "substitution row should be a backward evasive burst, not a static sprite swap"
        );

        let (wall_style, wall_velocity) = trigger_direct_mobility(KeyCode::KeyO);
        assert_eq!(
            wall_style,
            AttackAnimationStyle::MobilityRefRow(2),
            "player body should use a stable single-body mobility pose for wall movement"
        );
        assert!(
            wall_velocity.x > 340.0 && wall_velocity.y >= 200.0,
            "wall movement row should launch safely upward and forward"
        );
    }

    #[derive(Debug)]
    struct ReferenceSlashSnapshot {
        style: AttackAnimationStyle,
        player_velocity: Velocity,
        damage: f32,
        hitbox_size: Vec2,
        knockback_x: f32,
        knockback_y: f32,
        feedback: crate::systems::combat::KnifeSlashFeedback,
    }

    fn trigger_reference_slash(
        keys: &[KeyCode],
        player_state: PlayerState,
    ) -> ReferenceSlashSnapshot {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                player_state,
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            for key in keys {
                keyboard.press(*key);
            }
        }
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            for key in keys {
                keyboard.release(*key);
            }
            keyboard.clear();
        }

        for _ in 0..40 {
            app.update();
        }

        let style = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("attack animation state")
            .style;
        let player_velocity = app
            .world()
            .entity(player)
            .get::<Velocity>()
            .expect("player velocity")
            .clone();
        let mut query = app.world_mut().query::<(
            &crate::systems::combat::KnifeSlash,
            &crate::systems::collision::CollisionBox,
            &crate::systems::combat::KnifeSlashFeedback,
        )>();
        let (slash, collision, feedback) = query
            .iter(app.world())
            .next()
            .expect("reference slash should spawn after windup");

        ReferenceSlashSnapshot {
            style,
            player_velocity,
            damage: slash.damage,
            hitbox_size: collision.size,
            knockback_x: slash.knockback_x,
            knockback_y: slash.knockback_y,
            feedback: *feedback,
        }
    }

    #[test]
    fn test_ground_light_rows_have_distinct_runtime_attack_shapes() {
        let opener = trigger_reference_slash(&[KeyCode::KeyY], PlayerState::default());
        let thrust = trigger_reference_slash(&[KeyCode::KeyI], PlayerState::default());
        let launcher = trigger_reference_slash(&[KeyCode::KeyP], PlayerState::default());

        assert_eq!(opener.style, AttackAnimationStyle::GroundLightRow(1));
        assert_eq!(thrust.style, AttackAnimationStyle::GroundLightRow(3));
        assert_eq!(launcher.style, AttackAnimationStyle::GroundLightRow(5));
        assert!(
            thrust.hitbox_size.x > opener.hitbox_size.x + 45.0,
            "row 3 thrust should reach much farther than the jab opener"
        );
        assert!(
            launcher.hitbox_size.y > opener.hitbox_size.y * 2.0,
            "row 5 launcher should cover vertical space instead of reusing jab bounds"
        );
        assert!(
            opener.damage < thrust.damage && thrust.damage < launcher.damage,
            "ground rows should escalate damage across jab, thrust, and launcher"
        );
        assert!(
            thrust.player_velocity.x > opener.player_velocity.x + 60.0,
            "row 3 thrust should commit farther forward than row 1"
        );
        assert!(
            launcher.knockback_y > thrust.knockback_y + 50.0,
            "row 5 should be a real launcher in gameplay data"
        );
    }

    #[test]
    fn test_heavy_rows_scale_feedback_and_hitboxes_by_row() {
        let shoulder =
            trigger_reference_slash(&[KeyCode::ShiftLeft, KeyCode::KeyY], PlayerState::default());
        let eruption =
            trigger_reference_slash(&[KeyCode::ShiftLeft, KeyCode::KeyP], PlayerState::default());

        assert_eq!(shoulder.style, AttackAnimationStyle::HeavyRefRow(1));
        assert_eq!(eruption.style, AttackAnimationStyle::HeavyRefRow(5));
        assert!(
            eruption.damage > shoulder.damage * 1.35,
            "heavy row 5 should hit materially harder than the shoulder cleave"
        );
        assert!(
            eruption.hitbox_size.x > shoulder.hitbox_size.x + 70.0
                && eruption.hitbox_size.y > shoulder.hitbox_size.y + 60.0,
            "heavy row 5 should use eruption-scale bounds"
        );
        assert!(
            eruption.knockback_x > shoulder.knockback_x * 1.35,
            "heavy row 5 should carry eruption-scale horizontal force"
        );
        assert!(
            eruption.feedback.camera_intensity > shoulder.feedback.camera_intensity + 3.0,
            "heavy row 5 should produce stronger camera feedback than row 1"
        );
        assert!(
            eruption.feedback.hit_stop_freeze_speed < shoulder.feedback.hit_stop_freeze_speed,
            "heavy row 5 should freeze harder on impact than row 1"
        );
    }

    #[test]
    fn test_air_combo_rows_have_distinct_motion_roles() {
        let thrust = trigger_reference_slash(
            &[KeyCode::KeyU],
            PlayerState {
                is_grounded: false,
                is_crouching: false,
            },
        );
        let meteor = trigger_reference_slash(
            &[KeyCode::KeyP],
            PlayerState {
                is_grounded: false,
                is_crouching: false,
            },
        );

        assert_eq!(thrust.style, AttackAnimationStyle::AirComboRow(2));
        assert_eq!(meteor.style, AttackAnimationStyle::AirComboRow(5));
        assert!(
            thrust.hitbox_size.x > meteor.hitbox_size.x,
            "air row 2 should be the forward poke"
        );
        assert!(
            meteor.hitbox_size.y > thrust.hitbox_size.y * 2.0,
            "air row 5 should become a vertical meteor hitbox"
        );
        assert!(
            thrust.player_velocity.y > 0.0 && meteor.player_velocity.y < -120.0,
            "air row 2 should preserve hang time while row 5 commits downward"
        );
        assert!(
            meteor.knockback_y < thrust.knockback_y,
            "meteor row should not reuse upward air knockback"
        );
    }

    #[test]
    fn test_heavy_slash_feedback_is_stronger_than_light() {
        fn spawn_feedback_for_key(key: KeyCode) -> crate::systems::combat::KnifeSlashFeedback {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(
                    Update,
                    (
                        crate::systems::combat::player_knife_attack,
                        crate::systems::combat::resolve_pending_knife_attacks,
                    )
                        .chain(),
                );

            app.world_mut().spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ));

            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keyboard.release(key);
                keyboard.clear();
            }
            for _ in 0..28 {
                app.update();
            }

            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::KnifeSlashFeedback>();
            *query
                .iter(app.world())
                .next()
                .expect("knife slash feedback")
        }

        let light = spawn_feedback_for_key(KeyCode::KeyL);
        let heavy = spawn_feedback_for_key(KeyCode::KeyK);

        assert!(
            heavy.camera_intensity > light.camera_intensity + 1.5,
            "heavy attack should produce a stronger camera impulse than light attack"
        );
        assert!(
            heavy.camera_duration > light.camera_duration,
            "heavy attack should sustain camera impulse longer than light attack"
        );
        assert!(
            heavy.hit_stop_freeze_speed < light.hit_stop_freeze_speed,
            "heavy hitstop should freeze harder than light hitstop"
        );
        assert!(
            heavy.visual_expand > light.visual_expand,
            "heavy slash should read larger than light slash"
        );
    }

    #[test]
    fn test_knife_slash_visual_expands_and_expires() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(0.05),
            ))
            .add_systems(
                Update,
                crate::systems::combat::cleanup_expired_knife_slashes,
            );

        let slash = app
            .world_mut()
            .spawn((
                crate::systems::combat::KnifeSlash {
                    damage: 6.0,
                    lifetime: Timer::from_seconds(0.20, TimerMode::Once),
                    combo_step: 1,
                    knockback_x: 60.0,
                    knockback_y: 10.0,
                    hit_stop_secs: 0.02,
                },
                crate::systems::combat::KnifeSlashFeedback {
                    camera_intensity: 3.0,
                    camera_duration: 0.06,
                    hit_stop_freeze_speed: 0.14,
                    base_alpha: 0.30,
                    visual_expand: 0.30,
                    visual_spin: 0.0,
                },
                Sprite {
                    color: Color::srgba(1.0, 1.0, 1.0, 0.30),
                    ..default()
                },
                Transform::default(),
            ))
            .id();

        app.update();
        app.update();
        let scale_after_tick = app
            .world()
            .entity(slash)
            .get::<Transform>()
            .expect("slash transform")
            .scale;
        assert!(
            scale_after_tick.x > 1.0,
            "slash visual should expand during its active frames"
        );

        for _ in 0..5 {
            app.update();
        }
        assert!(
            app.world().get_entity(slash).is_err(),
            "slash entity should despawn after its active feedback window"
        );
    }

    #[test]
    fn test_clone_and_substitution_rows_do_not_spawn_fallback_vfx() {
        fn trigger_special_effect(
            key: KeyCode,
            shift: bool,
            player_state: PlayerState,
        ) -> (AttackAnimationStyle, usize, usize) {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Sprite::default(),
                    Velocity::default(),
                    player_state,
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    ShroudState::default(),
                ))
                .id();

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                if shift {
                    keyboard.press(KeyCode::ShiftLeft);
                }
                keyboard.press(key);
            }
            app.update();

            let style = app
                .world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style;
            let fallback_vfx_count = {
                let mut query = app
                    .world_mut()
                    .query::<&crate::systems::combat::AttackReferenceActionVfx>();
                query.iter(app.world()).count()
            };
            let player_count = {
                let mut query = app.world_mut().query::<&Player>();
                query.iter(app.world()).count()
            };

            (style, fallback_vfx_count, player_count)
        }

        let (clone_style, clone_vfx, clone_players) =
            trigger_special_effect(KeyCode::KeyX, true, PlayerState::default());
        assert_eq!(
            clone_style,
            AttackAnimationStyle::NinjutsuRefRow(1),
            "player body should not play the generated multi-body shadow-clone row"
        );
        assert_eq!(
            clone_vfx, 0,
            "missing sprite sheets must not fall back to fake rectangle VFX"
        );
        assert_eq!(
            clone_players, 1,
            "clone VFX must not duplicate the player entity"
        );

        let (sub_style, sub_vfx, sub_players) = trigger_special_effect(
            KeyCode::KeyI,
            false,
            PlayerState {
                is_grounded: true,
                is_crouching: true,
            },
        );
        assert_eq!(
            sub_style,
            AttackAnimationStyle::MobilityRefRow(1),
            "player body should not play the generated multi-body substitution row"
        );
        assert_eq!(
            sub_vfx, 0,
            "missing sprite sheets must not fall back to fake rectangle VFX"
        );
        assert_eq!(sub_players, 1);
    }

    #[test]
    fn test_reference_action_vfx_uses_generated_atlas_not_fallback_rectangles() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, crate::systems::combat::player_knife_attack);

        let player_image = test_image_handle(0xC10E);
        let reference_image = test_image_handle(0xA11CE);
        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            Sprite {
                image: player_image.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: Handle::default(),
                    index: 0,
                }),
                ..default()
            },
            Velocity::default(),
            PlayerState::default(),
            FacingDirection::Right,
            AttackAnimationState::default(),
            ShroudState::default(),
            create_test_sprite_animation_sheets(),
        ));

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::ShiftLeft);
            keyboard.press(KeyCode::KeyX);
        }
        app.update();

        let reference_vfx_sprites = {
            let mut query = app
                .world_mut()
                .query_filtered::<&Sprite, With<crate::systems::combat::AttackReferenceActionVfx>>(
                );
            query.iter(app.world()).cloned().collect::<Vec<_>>()
        };
        assert_eq!(reference_vfx_sprites.len(), 1);
        assert!(
            reference_vfx_sprites
                .iter()
                .all(|sprite| sprite.texture_atlas.is_some()),
            "reference action VFX must replay the generated attack atlas"
        );
        assert!(
            reference_vfx_sprites.iter().all(|sprite| sprite
                .custom_size
                .is_some_and(|size| size.x >= 156.0 && size.y >= 144.0)),
            "reference action VFX should render as a full generated module frame"
        );
        assert!(
            reference_vfx_sprites
                .iter()
                .all(|sprite| sprite.image == reference_image && sprite.image != player_image),
            "reference action VFX should use the generated module texture, not the player body"
        );
    }

    #[test]
    fn test_generated_split_rows_spawn_atlas_vfx_not_extra_players() {
        fn trigger_reference_vfx(
            key: KeyCode,
            shift: bool,
            player_state: PlayerState,
        ) -> (AttackAnimationStyle, usize, usize, usize, Vec2) {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, classic_controls))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f32(1.0 / 60.0),
                ))
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, crate::systems::combat::player_knife_attack);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                    Sprite::default(),
                    Velocity::default(),
                    player_state,
                    FacingDirection::Right,
                    AttackAnimationState::default(),
                    ShroudState::default(),
                    create_test_sprite_animation_sheets(),
                ))
                .id();

            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                if shift {
                    keyboard.press(KeyCode::ShiftLeft);
                }
                keyboard.press(key);
            }
            app.update();

            let style = app
                .world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style;
            let vfx_sprites = {
                let mut query = app
                    .world_mut()
                    .query_filtered::<&Sprite, With<crate::systems::combat::AttackReferenceActionVfx>>();
                query.iter(app.world()).cloned().collect::<Vec<_>>()
            };
            let player_count = {
                let mut query = app.world_mut().query::<&Player>();
                query.iter(app.world()).count()
            };
            let atlas_count = vfx_sprites
                .iter()
                .filter(|sprite| sprite.texture_atlas.is_some())
                .count();
            let largest_size = vfx_sprites
                .iter()
                .filter_map(|sprite| sprite.custom_size)
                .fold(Vec2::ZERO, |largest, size| largest.max(size));

            (
                style,
                vfx_sprites.len(),
                player_count,
                atlas_count,
                largest_size,
            )
        }

        let (sub_style, sub_vfx, sub_players, sub_atlas_count, sub_size) = trigger_reference_vfx(
            KeyCode::KeyI,
            false,
            PlayerState {
                is_grounded: true,
                is_crouching: true,
            },
        );
        assert_eq!(sub_style, AttackAnimationStyle::MobilityRefRow(1));
        assert_eq!(sub_vfx, 1);
        assert_eq!(sub_players, 1);
        assert_eq!(
            sub_atlas_count, 1,
            "substitution VFX should replay the generated mobility atlas row"
        );
        assert!(
            sub_size.x >= 156.0 && sub_size.y >= 144.0,
            "substitution VFX should render a complete generated module frame"
        );

        let (wall_style, wall_vfx, wall_players, wall_atlas_count, wall_size) =
            trigger_reference_vfx(
                KeyCode::KeyO,
                false,
                PlayerState {
                    is_grounded: true,
                    is_crouching: true,
                },
            );
        assert_eq!(wall_style, AttackAnimationStyle::MobilityRefRow(2));
        assert_eq!(wall_vfx, 1);
        assert_eq!(wall_players, 1);
        assert_eq!(
            wall_atlas_count, 1,
            "wall movement VFX should replay the generated mobility atlas row"
        );
        assert!(
            wall_size.x >= 156.0 && wall_size.y >= 144.0,
            "wall movement VFX should render a complete generated module frame"
        );

        let (clone_style, clone_vfx, clone_players, clone_atlas_count, clone_size) =
            trigger_reference_vfx(KeyCode::KeyX, true, PlayerState::default());
        assert_eq!(clone_style, AttackAnimationStyle::NinjutsuRefRow(1));
        assert_eq!(clone_vfx, 1);
        assert_eq!(clone_players, 1);
        assert_eq!(
            clone_atlas_count, 1,
            "shadow clone VFX should replay the generated ninjutsu atlas row"
        );
        assert!(
            clone_size.x >= 156.0 && clone_size.y >= 144.0,
            "shadow clone VFX should render a complete generated module frame"
        );
    }

    #[test]
    fn test_rapid_mixed_reference_attacks_keep_single_player_above_ground() {
        fn set_player_pose(app: &mut App, player: Entity, grounded: bool, crouching: bool, y: f32) {
            let mut entity = app.world_mut().entity_mut(player);
            entity
                .get_mut::<PlayerState>()
                .expect("player state")
                .set_grounded(grounded);
            entity
                .get_mut::<PlayerState>()
                .expect("player state")
                .set_crouching(crouching);
            entity
                .get_mut::<Transform>()
                .expect("player transform")
                .translation
                .y = y;
        }

        fn tap_keys(app: &mut App, keys: &[KeyCode]) {
            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                for key in keys {
                    keyboard.press(*key);
                }
            }
            advance_fixed_time(app, 1.0 / 60.0);
            app.update();
            {
                let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                for key in keys {
                    keyboard.release(*key);
                }
                keyboard.clear();
            }
        }

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .init_resource::<input::GameInput>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                    crate::systems::player::player_movement,
                    crate::systems::player::player_jump,
                    crate::systems::combat::animate_attack_reference_action_vfx,
                    crate::systems::combat::cleanup_expired_knife_slashes,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Sprite::default(),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
                create_test_sprite_animation_sheets(),
            ))
            .id();

        let script = [
            (true, false, GameConfig::GROUND_LEVEL, vec![KeyCode::KeyL]),
            (true, true, GameConfig::GROUND_LEVEL, vec![KeyCode::KeyL]),
            (true, true, GameConfig::GROUND_LEVEL, vec![KeyCode::KeyI]),
            (true, true, GameConfig::GROUND_LEVEL, vec![KeyCode::KeyO]),
            (
                false,
                false,
                GameConfig::GROUND_LEVEL + 72.0,
                vec![KeyCode::KeyL],
            ),
            (
                true,
                false,
                GameConfig::GROUND_LEVEL,
                vec![KeyCode::ShiftLeft, KeyCode::KeyX],
            ),
        ];

        let mut min_y = f32::MAX;
        for _ in 0..4 {
            for (grounded, crouching, y, keys) in &script {
                set_player_pose(&mut app, player, *grounded, *crouching, *y);
                tap_keys(&mut app, keys);
                for _ in 0..2 {
                    advance_fixed_time(&mut app, 1.0 / 60.0);
                    app.update();
                }

                let transform = app
                    .world()
                    .entity(player)
                    .get::<Transform>()
                    .expect("player transform");
                min_y = min_y.min(transform.translation.y);
                assert!(
                    transform.translation.y >= GameConfig::GROUND_LEVEL,
                    "rapid mixed attacks must not push the player below ground"
                );
            }
        }

        for _ in 0..72 {
            advance_fixed_time(&mut app, 1.0 / 60.0);
            app.update();
        }

        let player_count = {
            let mut query = app.world_mut().query::<&Player>();
            query.iter(app.world()).count()
        };
        let reference_vfx = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::AttackReferenceActionVfx>();
            query.iter(app.world()).count()
        };
        let pending_attacks = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::PendingKnifeAttack>();
            query.iter(app.world()).count()
        };

        assert_eq!(
            player_count, 1,
            "rapid inputs must not duplicate the player"
        );
        assert_eq!(
            reference_vfx, 0,
            "reference action VFX should clean up after pressure"
        );
        assert_eq!(
            pending_attacks, 0,
            "attack windups should settle after pressure"
        );
        assert!(
            min_y >= GameConfig::GROUND_LEVEL,
            "minimum observed player y should never enter the ground"
        );
    }

    #[test]
    fn test_reference_action_vfx_expires_quickly() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::animate_attack_reference_action_vfx,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            Sprite::default(),
            Velocity::default(),
            PlayerState::default(),
            FacingDirection::Right,
            AttackAnimationState::default(),
            ShroudState::default(),
            create_test_sprite_animation_sheets(),
        ));

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::ShiftLeft);
            keyboard.press(KeyCode::KeyX);
        }
        app.update();

        let initial_reference_vfx = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::AttackReferenceActionVfx>();
            query.iter(app.world()).count()
        };
        assert_eq!(initial_reference_vfx, 1);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::ShiftLeft);
            keyboard.release(KeyCode::KeyX);
            keyboard.clear();
        }
        for _ in 0..42 {
            app.update();
        }

        let remaining_reference_vfx = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::AttackReferenceActionVfx>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            remaining_reference_vfx, 0,
            "reference action VFX should fade before it can be mistaken for another player"
        );
    }

    #[test]
    fn test_shadow_clone_semantic_still_fires_clone_projectile() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Sprite::default(),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::ShiftLeft);
            keyboard.press(KeyCode::KeyX);
        }
        app.update();

        assert_eq!(
            app.world()
                .entity(player)
                .get::<AttackAnimationState>()
                .expect("attack animation state")
                .style,
            AttackAnimationStyle::NinjutsuRefRow(1),
            "player body should use the stable cast row while semantic clone is pending"
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::ShiftLeft);
            keyboard.release(KeyCode::KeyX);
            keyboard.clear();
        }
        for _ in 0..36 {
            app.update();
        }

        let projectile_types = {
            let mut query = app.world_mut().query::<&ProjectileType>();
            query.iter(app.world()).copied().collect::<Vec<_>>()
        };
        assert_eq!(
            projectile_types,
            vec![ProjectileType::Overedge],
            "stable player-body animation must not downgrade the shadow-clone attack semantic"
        );
    }

    #[test]
    fn test_ninjutsu_x_uses_windup_animation_then_projectile() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(
                Update,
                (
                    crate::systems::combat::player_knife_attack,
                    crate::systems::combat::resolve_pending_knife_attacks,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
                Velocity::default(),
                PlayerState::default(),
                FacingDirection::Right,
                AttackAnimationState::default(),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyX);
        app.update();

        let attack_state = app
            .world()
            .entity(player)
            .get::<AttackAnimationState>()
            .expect("attack animation state");
        assert_eq!(attack_state.style, AttackAnimationStyle::NinjutsuRefRow(1));
        let projectiles_after_press = {
            let mut query = app.world_mut().query::<&Projectile>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            projectiles_after_press, 0,
            "ninjutsu should wait for its cast animation windup before spawning"
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyX);
            keyboard.clear();
        }
        for _ in 0..12 {
            app.update();
        }

        let projectile_types = {
            let mut query = app.world_mut().query::<&ProjectileType>();
            query.iter(app.world()).copied().collect::<Vec<_>>()
        };
        assert_eq!(projectile_types, vec![ProjectileType::Fireball]);
    }

    #[test]
    fn test_overedge_disables_player_projectile_casting() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_systems(Update, crate::systems::combat::player_shoot_projectile);

        let mut shroud = ShroudState::default();
        shroud.enable_release();
        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
            FacingDirection::Right,
            shroud,
        ));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyX);
        app.update();

        let projectile_count = {
            let mut query = app.world_mut().query::<&Projectile>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            projectile_count, 0,
            "overedge form should not throw magic/projectile attacks"
        );
    }

    #[test]
    fn test_hit_stop_restores_virtual_speed_after_duration() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(0.02),
            ))
            .init_resource::<crate::systems::combat::HitStopState>()
            .add_systems(Update, crate::systems::combat::maintain_hit_stop_timescale);

        app.world_mut()
            .resource_mut::<crate::systems::combat::HitStopState>()
            .trigger(0.05, 0.1);

        app.update();
        let slowed_speed = app.world().resource::<Time<Virtual>>().relative_speed();
        assert!(
            slowed_speed < 0.2,
            "virtual time should be slowed while hit stop is active"
        );

        app.world_mut()
            .resource_mut::<crate::systems::combat::HitStopState>()
            .remaining = 0.0;
        app.update();
        let restored_speed = app.world().resource::<Time<Virtual>>().relative_speed();
        assert!(
            (restored_speed - 1.0).abs() < 0.001,
            "virtual time should recover to normal speed after hit stop ends"
        );
    }

    #[test]
    fn test_enemy_heroic_spirit_charge_transitions_to_dash() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(Update, crate::systems::enemy::enemy_patrol_ai);

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
        ));

        let enemy = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyType::EnemyHeroicSpirit,
                EnemyState::new(14, 360.0)
                    .with_spawn_origin(380.0)
                    .with_movement(132.0, 19.0, 0.0),
                Transform::from_xyz(380.0, GameConfig::GROUND_LEVEL + 30.0, 0.0),
                Velocity::default(),
            ))
            .id();

        app.update();
        let state_after_lock = app
            .world()
            .entity(enemy)
            .get::<EnemyState>()
            .expect("heroic enemy state");
        assert!(
            state_after_lock.dash_charge_timer > 0.0,
            "heroic spirit should enter dash charge state"
        );

        for _ in 0..16 {
            app.update();
        }
        let entity = app.world().entity(enemy);
        let state_after_dash = entity
            .get::<EnemyState>()
            .expect("heroic enemy state after dash");
        let velocity = entity.get::<Velocity>().expect("heroic velocity");
        assert!(
            state_after_dash.dash_active_timer > 0.0,
            "dash charge should transition into active dash"
        );
        assert!(
            velocity.x < 0.0,
            "dash should move toward player on negative X direction"
        );
    }

    #[test]
    fn test_passed_enemy_retires_without_turning_back_to_chase() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(Update, crate::systems::enemy::enemy_patrol_ai);

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(220.0, GameConfig::GROUND_LEVEL, 0.0),
        ));

        let enemy = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyType::EnemyHeroicSpirit,
                EnemyState::new(14, 360.0)
                    .with_spawn_origin(40.0)
                    .with_movement(132.0, 19.0, 0.0),
                Transform::from_xyz(40.0, GameConfig::GROUND_LEVEL + 30.0, 0.0),
                Velocity::default(),
            ))
            .id();

        app.update();
        app.update();

        let entity = app.world().entity(enemy);
        let transform = entity.get::<Transform>().expect("enemy transform");
        let state = entity.get::<EnemyState>().expect("enemy state");
        let velocity = entity.get::<Velocity>().expect("enemy velocity");

        assert!(
            transform.translation.x < 40.0,
            "passed enemy should continue offscreen instead of turning back"
        );
        assert!(
            velocity.x < 0.0,
            "passed enemy velocity should point away from the player"
        );
        assert_eq!(
            state.dash_charge_timer, 0.0,
            "passed heroic enemy should not reacquire a dash attack"
        );
    }

    #[test]
    fn test_passed_familiar_does_not_reacquire_ranged_attack() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(
                Update,
                (
                    crate::systems::enemy::enemy_patrol_ai,
                    crate::systems::enemy::enemy_ranged_attack,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(220.0, GameConfig::GROUND_LEVEL, 0.0),
        ));

        let enemy = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyType::Familiar,
                EnemyState::new(6, 300.0)
                    .with_spawn_origin(40.0)
                    .with_movement(92.0, 13.0, 0.0),
                Transform::from_xyz(40.0, GameConfig::GROUND_LEVEL + 124.0, 0.0),
                Velocity::default(),
            ))
            .id();

        app.update();

        let entity = app.world().entity(enemy);
        let state = entity.get::<EnemyState>().expect("familiar state");
        let velocity = entity.get::<Velocity>().expect("familiar velocity");

        assert!(
            velocity.x < 0.0,
            "passed familiar should keep leaving instead of hovering back into range"
        );
        assert!(
            !state.pending_ranged_shot,
            "passed familiar should not start a ranged windup behind the player"
        );
    }

    #[test]
    fn test_familiar_ranged_attack_uses_windup_then_cooldown() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1.0 / 60.0),
            ))
            .add_systems(
                Update,
                (
                    crate::systems::enemy::enemy_patrol_ai,
                    crate::systems::enemy::enemy_ranged_attack,
                )
                    .chain(),
            );

        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, GameConfig::GROUND_LEVEL, 0.0),
        ));

        let familiar = app
            .world_mut()
            .spawn((
                Enemy,
                EnemyType::Familiar,
                EnemyState::new(6, 300.0)
                    .with_spawn_origin(220.0)
                    .with_movement(92.0, 13.0, 0.0),
                Transform::from_xyz(220.0, GameConfig::GROUND_LEVEL + 124.0, 0.0),
                Velocity::default(),
            ))
            .id();

        app.update();

        let (pending_after_start, _windup_after_start) = app
            .world()
            .entity(familiar)
            .get::<EnemyState>()
            .map(|state| (state.pending_ranged_shot, state.ranged_windup_timer))
            .expect("familiar state");
        let projectiles_after_start = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::EnemyProjectile>();
            query.iter(app.world()).count()
        };
        assert!(
            pending_after_start,
            "familiar should enter windup before casting"
        );
        assert_eq!(
            projectiles_after_start, 0,
            "projectile should not spawn before windup ends"
        );

        for _ in 0..16 {
            app.update();
        }

        let (pending_after_fire, cooldown_after_fire) = app
            .world()
            .entity(familiar)
            .get::<EnemyState>()
            .map(|state| (state.pending_ranged_shot, state.ranged_cooldown))
            .expect("familiar state after fire");
        let projectiles_after_fire = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::EnemyProjectile>();
            query.iter(app.world()).count()
        };
        assert!(
            !pending_after_fire,
            "familiar should clear pending shot after firing"
        );
        assert!(
            cooldown_after_fire > 0.0,
            "familiar should enter ranged cooldown after firing"
        );
        assert_eq!(
            projectiles_after_fire, 1,
            "one projectile should be emitted"
        );

        app.update();
        let projectiles_after_short_wait = {
            let mut query = app
                .world_mut()
                .query::<&crate::systems::combat::EnemyProjectile>();
            query.iter(app.world()).count()
        };
        assert_eq!(
            projectiles_after_short_wait, 1,
            "cooldown should block immediate follow-up casts"
        );
    }

    #[test]
    fn test_player_crouch_syncs_collision_box_size() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<crate::systems::input::GameInput>()
            .add_systems(Update, crate::systems::player::player_crouch);

        let player = app
            .world_mut()
            .spawn((
                Player,
                PlayerState::default(),
                crate::systems::collision::CollisionBox::new(GameConfig::PLAYER_SIZE),
            ))
            .id();

        app.world_mut()
            .resource_mut::<crate::systems::input::GameInput>()
            .crouch = true;
        app.update();

        let state = app
            .world()
            .entity(player)
            .get::<PlayerState>()
            .expect("player state");
        let collision = app
            .world()
            .entity(player)
            .get::<crate::systems::collision::CollisionBox>()
            .expect("player collision");
        assert!(state.is_crouching, "player should enter crouch state");
        assert_eq!(
            collision.size,
            GameConfig::PLAYER_CROUCH_SIZE,
            "crouch should shrink collision box"
        );

        app.world_mut()
            .resource_mut::<crate::systems::input::GameInput>()
            .crouch = false;
        app.update();

        let state = app
            .world()
            .entity(player)
            .get::<PlayerState>()
            .expect("player state");
        let collision = app
            .world()
            .entity(player)
            .get::<crate::systems::collision::CollisionBox>()
            .expect("player collision");
        assert!(!state.is_crouching, "player should leave crouch state");
        assert_eq!(
            collision.size,
            GameConfig::PLAYER_SIZE,
            "standing should restore collision box"
        );
    }

    #[test]
    fn test_enemy_projectile_hit_player_applies_damage_and_despawns_projectile() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::enemy_projectile_player_collision,
                    crate::systems::combat::apply_damage_events,
                ),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                DamageInvulnerability::default(),
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::collision::CollisionBox::new(Vec2::new(24.0, 24.0)),
            ))
            .id();

        let projectile = app
            .world_mut()
            .spawn((
                crate::systems::combat::EnemyProjectile::new(7.0, 2.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::collision::CollisionBox::new(Vec2::new(18.0, 18.0)),
                Velocity::default(),
            ))
            .id();

        app.update();
        app.update();

        let health = app
            .world()
            .entity(player)
            .get::<Health>()
            .expect("player health");
        assert!(
            (health.current - 93.0).abs() < f32::EPSILON,
            "enemy projectile should damage player"
        );
        assert!(
            app.world().get_entity(projectile).is_err(),
            "enemy projectile should despawn on hit"
        );
    }

    #[test]
    fn damage_arcs_expire_on_the_first_vulnerable_step_without_refreshing_on_block() {
        use crate::{CameraImpulseEvent, DamageEvent, DamageSource};
        for (kind, length) in [
            (Protection::Hit, 27),
            (Protection::Revival, 75),
            (Protection::Step, 8),
        ] {
            let mut app = App::new();
            app.init_resource::<NextState<GameState>>()
                .add_message::<DamageEvent>()
                .add_message::<CameraImpulseEvent>()
                .add_systems(
                    Update,
                    (
                        crate::systems::player::update_player_damage_invulnerability,
                        combat::apply_damage_events,
                    )
                        .chain(),
                );
            let id = app
                .world_mut()
                .spawn((Player, Health::default(), DamageInvulnerability::new(kind)))
                .id();
            let window = |app: &App| {
                app.world()
                    .get::<DamageInvulnerability>(id)
                    .unwrap()
                    .visible_window()
            };
            let hit = DamageEvent {
                target: id,
                amount: 10.,
                source: DamageSource::EnemyProjectile,
            };
            assert_eq!(window(&app), Some((kind, 1.)));
            for step in 1..length {
                app.world_mut().write_message(hit.clone());
                app.update();
                assert_eq!(
                    window(&app),
                    Some((kind, (length - step) as f32 / length as f32))
                );
                assert_eq!(app.world().get::<Health>(id).unwrap().current, 100.);
            }
            app.world_mut().write_message(hit);
            app.update();
            assert_eq!(app.world().get::<Health>(id).unwrap().current, 90.);
            assert_eq!(window(&app), Some((Protection::Hit, 1.)));
            for _ in 0..27 {
                app.update();
            }
            assert!(window(&app).is_none());
            app.world_mut().write_message(DamageEvent {
                target: id,
                amount: 5.,
                source: DamageSource::ShroudDrain,
            });
            app.update();
            assert_eq!(app.world().get::<Health>(id).unwrap().current, 85.);
            assert!(window(&app).is_none());
        }
    }

    #[test]
    fn test_player_invulnerability_blocks_repeated_hostile_damage_same_frame() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(Update, crate::systems::combat::apply_damage_events);

        let player = app
            .world_mut()
            .spawn((Player, Health::new(100.0), DamageInvulnerability::default()))
            .id();

        {
            let mut messages = app
                .world_mut()
                .resource_mut::<Messages<crate::events::DamageEvent>>();
            messages.write(crate::events::DamageEvent {
                target: player,
                amount: 10.0,
                source: crate::events::DamageSource::EnemyContact,
            });
            messages.write(crate::events::DamageEvent {
                target: player,
                amount: 10.0,
                source: crate::events::DamageSource::EnemyProjectile,
            });
        }

        app.update();
        app.update();

        let health = app
            .world()
            .entity(player)
            .get::<Health>()
            .expect("player health");
        assert!(
            (health.current - 90.0).abs() < f32::EPSILON,
            "invulnerability should block repeated hostile damage bursts"
        );
    }

    #[test]
    fn test_player_enemy_contact_damage_updates_hud_health_text() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .init_resource::<GameStats>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::combat::apply_damage_events,
                    crate::systems::ui::update_game_hud,
                ),
            );

        app.world_mut()
            .spawn((Text::new("HP: 100/100"), crate::systems::ui::HealthDisplay));

        let player = app
            .world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::collision::CollisionBox::new(Vec2::new(24.0, 24.0)),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Messages<crate::events::DamageEvent>>()
            .write(crate::events::DamageEvent {
                target: player,
                amount: 12.0,
                source: crate::events::DamageSource::EnemyContact,
            });
        app.update();
        app.update();

        let health = app
            .world()
            .entity(player)
            .get::<Health>()
            .expect("player health");
        assert!(health.current < health.max);
        let expected = format!("HP: {:.0}/{:.0}", health.current, health.max);

        let health_text_value = {
            let mut query = app
                .world_mut()
                .query_filtered::<&Text, With<crate::systems::ui::HealthDisplay>>();
            let text = query.single(app.world()).expect("health HUD text");
            text.to_string()
        };
        assert_eq!(
            health_text_value, expected,
            "health HUD text should track player health"
        );
    }

    #[test]
    fn test_fall_death_then_press_r_revives_to_playing() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(ButtonInput::<KeyCode>::default())
            .init_resource::<GameStats>()
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    (
                        crate::systems::death::check_player_fall_death,
                        crate::systems::combat::apply_damage_events,
                    )
                        .run_if(in_state(GameState::Playing)),
                    crate::systems::death::handle_game_over_input
                        .run_if(in_state(GameState::GameOver)),
                ),
            )
            .add_systems(
                OnEnter(GameState::Reviving),
                crate::systems::death::revive_player,
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_xyz(180.0, -450.0, 0.0),
                Velocity::default(),
                PlayerState::default(),
                Health::new(100.0),
                ShroudState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Playing);
        app.update();
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::GameOver
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
        let transform = app
            .world()
            .entity(player)
            .get::<Transform>()
            .expect("player transform");
        assert_eq!(
            transform.translation,
            Vec3::new(
                180.0,
                GameConfig::GROUND_LEVEL,
                GameConfig::PLAYER_START_POS.z
            ),
            "revive should keep the death X position instead of returning to the level start"
        );
    }

    #[test]
    fn test_shroud_damage_event_pipeline_and_timeout_recovery() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, classic_controls))
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_resource(ButtonInput::<KeyCode>::default())
            .add_message::<crate::events::DamageEvent>()
            .add_message::<crate::events::CameraImpulseEvent>()
            .add_systems(
                Update,
                (
                    crate::systems::shirou::handle_shroud_input,
                    crate::systems::combat::apply_damage_events,
                    crate::systems::shirou::shroud_health_drain,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Health::new(20.0),
                ShroudState::default(),
                AttackAnimationState::default(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyV);
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyV);
            keyboard.clear();
        }

        {
            let entity_ref = app.world().entity(player);
            let health = entity_ref.get::<Health>().expect("health");
            let shroud = entity_ref.get::<ShroudState>().expect("shroud");
            assert_eq!(health.current, 20.0, "plain V should not cost HP");
            assert!(
                !shroud.is_released,
                "plain V should not enable the reference attack module"
            );
        }

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::KeyV);
            keyboard.press(KeyCode::ShiftLeft);
        }
        app.update();
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.release(KeyCode::KeyV);
            keyboard.release(KeyCode::ShiftLeft);
            keyboard.clear();
        }

        let entity_ref = app.world().entity(player);
        let health = entity_ref.get::<Health>().expect("health");
        let shroud = entity_ref.get::<ShroudState>().expect("shroud");
        let attack_state = entity_ref
            .get::<AttackAnimationState>()
            .expect("attack animation state");
        assert_eq!(
            health.current, 15.0,
            "activation should cost HP through damage events"
        );
        assert!(shroud.is_released, "Shift+V should enable release state");
        assert_eq!(
            attack_state.style,
            AttackAnimationStyle::OveredgeRelease,
            "Shift+V should play the Overedge release startup animation"
        );

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::KeyV);
            keyboard.press(KeyCode::ShiftLeft);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();

        let entity_ref = app.world().entity(player);
        let health = entity_ref.get::<Health>().expect("health");
        let shroud = entity_ref.get::<ShroudState>().expect("shroud");
        assert_eq!(
            health.current, 15.0,
            "pressing V while active should not repeatedly cost HP"
        );
        assert!(
            shroud.is_released,
            "repeated V should keep release state active"
        );

        let shroud_after = {
            let mut entity = app.world_mut().entity_mut(player);
            let mut shroud_state = entity.get_mut::<ShroudState>().expect("shroud");
            let expired = shroud_state.tick(Duration::from_secs_f32(
                ShroudState::OVEREDGE_DURATION_SECS + 0.2,
            ));
            assert!(expired, "tick should report timeout expiration");
            shroud_state.clone()
        };
        assert!(
            !shroud_after.is_released,
            "release should timeout and recover automatically"
        );
    }

    #[test]
    fn test_network_interpolation_is_monotonic_and_no_overshoot() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, crate::systems::network::interpolate_positions);

        let entity = app
            .world_mut()
            .spawn((
                crate::systems::network::RemotePlayer,
                Transform::from_xyz(0.0, 0.0, 0.0),
                crate::systems::network::InterpolationState {
                    start_pos: Vec3::new(0.0, 0.0, 0.0),
                    target_pos: Vec3::new(100.0, 0.0, 0.0),
                    start_time: 0.0,
                    duration: 0.5,
                },
            ))
            .id();

        app.world_mut()
            .entity_mut(entity)
            .insert(crate::systems::network::InterpolationState {
                start_pos: Vec3::new(0.0, 0.0, 0.0),
                target_pos: Vec3::new(100.0, 0.0, 0.0),
                start_time: -1.0,
                duration: 0.5,
            });
        app.update();
        let final_x = app
            .world()
            .entity(entity)
            .get::<Transform>()
            .expect("transform")
            .translation
            .x;
        assert!(
            (final_x - 100.0).abs() < 0.01,
            "should converge to target after sufficient time"
        );
        assert!(
            !app.world()
                .entity(entity)
                .contains::<crate::systems::network::InterpolationState>(),
            "interpolation component should be removed when completed"
        );
    }

    #[test]
    fn test_load_game_rejects_state_only_schema() {
        let temp_path = std::env::temp_dir().join(format!(
            "emiyashiro-state-only-{}.json",
            uuid::Uuid::new_v4()
        ));

        let state_only_schema = CompleteGameState {
            selected_character: CharacterType::Sakura,
            distance_traveled: 456.0,
            jump_count: 12,
            score: 987,
            ..Default::default()
        };
        let state_only_json =
            serde_json::to_string_pretty(&state_only_schema).expect("serialize state-only schema");
        fs::write(&temp_path, state_only_json.as_bytes()).expect("write state-only schema");

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CharacterSelection>()
            .init_resource::<SaveManager>()
            .add_systems(Update, save::load_game);

        app.world_mut().resource_mut::<SaveManager>().save_file_path =
            temp_path.to_string_lossy().to_string();
        app.update();

        let save_manager = app.world().resource::<SaveManager>();
        assert!(
            save_manager.current_save.is_none(),
            "state-only schema must be rejected"
        );
        let loaded_selection = app.world().resource::<CharacterSelection>();
        assert_eq!(loaded_selection.selected_character, CharacterType::Shirou);

        let _ = fs::remove_file(temp_path);
    }

    #[test]
    fn test_load_game_rejects_checksum_mismatch() {
        let temp_path = std::env::temp_dir().join(format!(
            "emiyashiro-invalid-checksum-{}.json",
            uuid::Uuid::new_v4()
        ));
        let metadata = SaveFileMetadata {
            name: "checksum".to_string(),
            score: 1,
            distance: 2.0,
            play_time: 3.0,
            save_timestamp: chrono::Utc::now(),
            file_path: temp_path.to_string_lossy().to_string(),
            selected_character: CharacterType::Sakura,
        };
        let mut save_data = SaveFileData::new(metadata, CompleteGameState::default());
        save_data.checksum = "broken".to_string();
        let json = serde_json::to_string_pretty(&save_data).expect("serialize save");
        fs::write(&temp_path, json).expect("write save");

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CharacterSelection>()
            .init_resource::<SaveManager>()
            .add_systems(Update, save::load_game);

        app.world_mut().resource_mut::<SaveManager>().save_file_path =
            temp_path.to_string_lossy().to_string();
        app.update();

        let save_manager = app.world().resource::<SaveManager>();
        assert!(
            save_manager.current_save.is_none(),
            "checksum mismatch must be rejected"
        );
        let loaded_selection = app.world().resource::<CharacterSelection>();
        assert_eq!(loaded_selection.selected_character, CharacterType::Shirou);

        let _ = fs::remove_file(temp_path);
    }
}

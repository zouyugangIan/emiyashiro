//! Menu UI Tests
//!
//! Property-based and unit tests for the menu UI system refactor.

use crate::components::*;
use crate::resources::*;
use crate::states::*;
use crate::systems::menu::*;
use crate::systems::settings_ui::{
    MenuSettingsButton, SettingsBackButton, SettingsOverlayRoot, SettingsPanelTitle, VolumeBarFill,
    VolumeDownButton, VolumeIconButton, VolumePercentText, VolumeUpButton,
};
use bevy::prelude::*;

/// Helper function to create mock GameAssets for testing
fn create_mock_game_assets() -> GameAssets {
    GameAssets {
        cover_textures: vec![Handle::default()],
        current_cover_index: 0,
        shirou_initial_image: Handle::default(),
        sakura_initial_image: Handle::default(),
        hf_shirou_animation: None,
        font: Handle::default(),
        volume_icon: Handle::default(),
        volume_muted_icon: Handle::default(),
        jump_sound: Handle::default(),
        land_sound: Handle::default(),
        footstep_sound: Handle::default(),
        menu_music: Handle::default(),
        game_music: Handle::default(),
        game_whyifight_music: Handle::default(),
        background_music: Handle::default(),
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn test_menu_settings_button_opens_settings_overlay() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.init_state::<GameState>();
        app.insert_resource(create_mock_game_assets());
        app.insert_resource(AudioSettings::default());
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_menu_settings_button);

        app.update();
        let button = app
            .world_mut()
            .query_filtered::<Entity, With<MenuSettingsButton>>()
            .single(app.world())
            .expect("settings button");
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);

        app.update();

        let count = app
            .world_mut()
            .query_filtered::<Entity, With<SettingsOverlayRoot>>()
            .iter(app.world())
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_menu_settings_button_does_not_spawn_duplicate_overlay() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.init_state::<GameState>();
        app.insert_resource(create_mock_game_assets());
        app.insert_resource(AudioSettings::default());
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_menu_settings_button);

        app.update();
        let button = app
            .world_mut()
            .query_filtered::<Entity, With<MenuSettingsButton>>()
            .single(app.world())
            .expect("settings button");
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.update();
        app.world_mut().entity_mut(button).insert(Interaction::None);
        app.update();
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.update();

        let count = app
            .world_mut()
            .query_filtered::<Entity, With<SettingsOverlayRoot>>()
            .iter(app.world())
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_settings_overlay_contains_volume_controls() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.init_state::<GameState>();
        app.insert_resource(create_mock_game_assets());
        app.insert_resource(AudioSettings::default());
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_menu_settings_button);

        app.update();
        let button = app
            .world_mut()
            .query_filtered::<Entity, With<MenuSettingsButton>>()
            .single(app.world())
            .expect("settings button");
        app.world_mut()
            .entity_mut(button)
            .insert(Interaction::Pressed);
        app.update();

        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<SettingsPanelTitle>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<SettingsBackButton>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<VolumeIconButton>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<VolumeDownButton>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<VolumeUpButton>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<VolumeBarFill>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<VolumePercentText>>()
                .iter(app.world())
                .count(),
            1
        );
    }

    #[test]
    fn both_covers_fit_the_artwork_column_without_cropping() {
        let mut app = App::new();
        app.add_systems(Startup, setup_menu);
        app.update();
        let world = app.world_mut();
        let mut covers = world.query_filtered::<(&Node, &ImageNode, &ZIndex), Or<(With<CoverImage1>,With<CoverImage2>)>>();
        let mut layers = Vec::new();
        for (node, image, z) in covers.iter(world) {
            assert_eq!(node.position_type, PositionType::Absolute);
            assert_eq!(node.width, Val::Percent(100.0));
            assert_eq!(node.height, Val::Percent(100.0));
            assert!(matches!(node.padding.left, Val::Percent(w) if w > 0.0 && w < 50.0));
            assert_eq!(image.image_mode, bevy::ui::widget::NodeImageMode::Auto);
            assert_eq!(image.rect, None);
            layers.push((z.0, image.color.alpha()));
        }
        layers.sort_by_key(|v| v.0);
        assert_eq!(layers, [(0, 1.0), (1, 0.0)]);
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;
    use std::time::Duration;

    fn menu() -> App {
        let mut app = App::new();
        let mut assets = create_mock_game_assets();
        assets.cover_textures.clear();
        app.init_resource::<Time>()
            .init_resource::<Assets<Image>>()
            .insert_resource(assets)
            .add_systems(Startup, setup_menu)
            .add_systems(Update, cover_fade_animation);
        app
    }

    fn add_cover(app: &mut App, width: u32, height: u32) -> Handle<Image> {
        let mut image = Image::default();
        image.texture_descriptor.size.width = width;
        image.texture_descriptor.size.height = height;
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.world_mut()
            .resource_mut::<GameAssets>()
            .cover_textures
            .push(handle.clone());
        handle
    }

    fn tick(app: &mut App, millis: u64) -> (ImageNode, ImageNode) {
        let world = app.world_mut();
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(millis));
        app.update();
        let world = app.world_mut();
        let base = world
            .query_filtered::<&ImageNode, With<CoverImage1>>()
            .single(world)
            .unwrap()
            .clone();
        let top = world
            .query_filtered::<&ImageNode, With<CoverImage2>>()
            .single(world)
            .unwrap()
            .clone();
        assert!(base.rect.is_none() && top.rect.is_none());
        (base, top)
    }

    #[test]
    fn fades_in_order_and_wraps_without_flashing_the_following_image() {
        use bevy::image::{CompressedImageFormats, ImageType};
        use std::path::Path;

        let mut app = menu();
        let covers: Vec<_> = crate::asset_paths::UI_COVER_IMAGES
            .iter()
            .map(|path| {
                let file = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("assets")
                    .join(path);
                let image = Image::from_buffer(
                    &std::fs::read(&file).unwrap(),
                    ImageType::Extension(file.extension().unwrap().to_str().unwrap()),
                    CompressedImageFormats::NONE,
                    true,
                    default(),
                    default(),
                )
                .unwrap_or_else(|err| panic!("{path}: {err}"));
                app.world_mut().resource_mut::<Assets<Image>>().add(image)
            })
            .collect();
        assert!(covers.len() >= 2);
        app.world_mut().resource_mut::<GameAssets>().cover_textures = covers.clone();
        for (current, next) in covers.iter().zip(covers.iter().cycle().skip(1)) {
            let (base, top) = tick(&mut app, 4000);
            assert_eq!(&base.image, current);
            assert_eq!(top.color.alpha(), 0.0);
            let (base, top) = tick(&mut app, 500);
            assert_eq!(&base.image, current);
            assert_eq!(&top.image, next);
            assert_eq!(top.color.alpha(), 0.5);
            assert!(base.color.alpha() > 0.0 && base.color.alpha() < 1.0);
            let (base, top) = tick(&mut app, 500);
            assert_eq!(&base.image, next);
            assert_eq!(top.color.alpha(), 0.0);
        }
    }

    #[test]
    fn empty_or_single_cover_waits_and_missing_images_are_skipped() {
        let mut app = menu();
        tick(&mut app, 6000);
        let a = add_cover(&mut app, 8, 8);
        let (base, top) = tick(&mut app, 6000);
        assert_eq!(base.image, a);
        assert_eq!(top.color.alpha(), 0.0);
        let missing = add_cover(&mut app, 8, 8);
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .remove(missing.id());
        let b = add_cover(&mut app, 8, 8);
        assert_eq!(tick(&mut app, 4500).1.image, b);
        assert_eq!(tick(&mut app, 500).0.image, b);
    }
}

#[cfg(test)]
mod button_interaction_tests {
    use super::*;

    /// Feature: menu-ui-refactor, Property 9: Button interactions update BackgroundColor
    /// Validates: Requirements 4.2
    ///
    /// Tests that button Interaction state changes update BackgroundColor appropriately.
    #[test]
    fn test_button_interactions_update_background_color() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();
        app.init_resource::<crate::systems::ui::LoadedGameState>();
        app.init_resource::<GameStats>();
        app.init_resource::<PauseManager>();
        app.init_resource::<SaveFileManager>();

        // Create mock GameAssets
        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add the setup_menu system and button handlers
        app.add_systems(Startup, setup_menu);
        app.add_systems(
            Update,
            (
                handle_start_button,
                handle_load_button,
                handle_character_select,
            ),
        );

        // Run the app for one frame to execute startup systems
        app.update();

        // Query for StartButton entities
        let mut start_button_query = app
            .world_mut()
            .query_filtered::<(Entity, &BackgroundColor), With<StartButton>>();
        let start_buttons: Vec<(Entity, BackgroundColor)> = start_button_query
            .iter(app.world())
            .map(|(e, bg)| (e, *bg))
            .collect();

        assert!(
            !start_buttons.is_empty(),
            "Should have StartButton entities"
        );

        // Test that buttons have BackgroundColor component
        for (entity, bg_color) in &start_buttons {
            // Verify the button has a BackgroundColor
            assert!(
                app.world().entity(*entity).contains::<BackgroundColor>(),
                "StartButton entity {:?} should have BackgroundColor component",
                entity
            );

            // Verify initial color is set (default state)
            let color = bg_color.0;
            assert!(
                color.alpha() > 0.0,
                "StartButton BackgroundColor should have non-zero alpha, got {}",
                color.alpha()
            );
        }

        // Simulate interaction state change by manually setting Interaction component
        for (entity, _) in &start_buttons {
            // Set to Hovered state
            app.world_mut()
                .entity_mut(*entity)
                .insert(Interaction::Hovered);
        }

        // Run update to process button handlers
        app.update();

        // Query again to check if color changed
        let mut start_button_query = app
            .world_mut()
            .query_filtered::<&BackgroundColor, With<StartButton>>();
        let hovered_colors: Vec<BackgroundColor> =
            start_button_query.iter(app.world()).copied().collect();

        // Verify that BackgroundColor was updated (hovered state should be different)
        for bg_color in &hovered_colors {
            let color = bg_color.0;
            // The hovered color should be Color::srgba(0.3, 0.3, 0.3, 0.8)
            // Convert to Srgba to access components
            let srgba = color.to_srgba();
            assert!(
                (srgba.red - 0.3).abs() < 0.01,
                "Hovered button red channel should be ~0.3, got {}",
                srgba.red
            );
            assert!(
                (srgba.alpha - 0.8).abs() < 0.01,
                "Hovered button alpha should be ~0.8, got {}",
                srgba.alpha
            );
        }
    }

    /// Unit test: Start button click triggers GameState::Playing transition
    /// Validates: Requirements 4.1, 4.4
    #[test]
    fn test_start_button_triggers_playing_state() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();
        app.init_resource::<crate::systems::ui::LoadedGameState>();
        app.init_resource::<GameStats>();
        app.init_resource::<PauseManager>();
        app.init_resource::<SaveFileManager>();

        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add systems
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_start_button);

        // Run startup
        app.update();

        // Verify initial state is Menu
        let current_state = app.world().resource::<State<GameState>>();
        assert_eq!(
            **current_state,
            GameState::Menu,
            "Initial state should be Menu"
        );

        // Find and press the start button
        let mut start_button_query = app
            .world_mut()
            .query_filtered::<Entity, With<StartButton>>();
        let start_buttons: Vec<Entity> = start_button_query.iter(app.world()).collect();
        assert!(!start_buttons.is_empty(), "Should have StartButton");

        for entity in start_buttons {
            app.world_mut()
                .entity_mut(entity)
                .insert(Interaction::Pressed);
        }

        // Run update to process button handler
        app.update();

        // Apply state transitions
        app.update();

        // Verify state changed to Playing
        let new_state = app.world().resource::<State<GameState>>();
        assert_eq!(
            **new_state,
            GameState::Playing,
            "State should transition to Playing after start button press"
        );
    }

    /// Unit test: Load button click triggers GameState::LoadTable transition
    /// Validates: Requirements 4.1, 4.4
    #[test]
    fn test_load_button_triggers_load_table_state() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();
        app.init_resource::<crate::systems::ui::LoadedGameState>();
        app.init_resource::<GameStats>();
        app.init_resource::<PauseManager>();
        app.init_resource::<SaveFileManager>();

        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add systems
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_load_button);

        // Run startup
        app.update();

        // Verify initial state is Menu
        let current_state = app.world().resource::<State<GameState>>();
        assert_eq!(
            **current_state,
            GameState::Menu,
            "Initial state should be Menu"
        );

        // Find and press the load button
        let mut load_button_query = app
            .world_mut()
            .query_filtered::<Entity, With<crate::systems::ui::LoadButton>>();
        let load_buttons: Vec<Entity> = load_button_query.iter(app.world()).collect();
        assert!(!load_buttons.is_empty(), "Should have LoadButton");

        for entity in load_buttons {
            app.world_mut()
                .entity_mut(entity)
                .insert(Interaction::Pressed);
        }

        // Run update to process button handler
        app.update();

        // Apply state transitions
        app.update();

        // Verify state changed to LoadTable
        let new_state = app.world().resource::<State<GameState>>();
        assert_eq!(
            **new_state,
            GameState::LoadTable,
            "State should transition to LoadTable after load button press"
        );
    }

    /// Unit test: Character select button updates CharacterSelection resource
    /// Validates: Requirements 4.1, 4.4
    #[test]
    fn test_character_select_button_updates_selection() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();
        app.init_resource::<crate::systems::ui::LoadedGameState>();
        app.init_resource::<GameStats>();
        app.init_resource::<PauseManager>();
        app.init_resource::<SaveFileManager>();

        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add systems
        app.add_systems(Startup, setup_menu);
        app.add_systems(Update, handle_character_select);

        // Run startup
        app.update();

        // Verify initial character selection
        let initial_selection = app.world().resource::<CharacterSelection>();
        let initial_char = initial_selection.selected_character.clone();

        // Find character select buttons
        let mut char_button_query = app
            .world_mut()
            .query_filtered::<(Entity, &CharacterSelectButton), ()>();
        let char_buttons: Vec<(Entity, CharacterType)> = char_button_query
            .iter(app.world())
            .map(|(e, btn)| (e, btn.character_type.clone()))
            .collect();

        assert!(
            !char_buttons.is_empty(),
            "Should have CharacterSelectButton entities"
        );

        // Press a character button with a different character type
        for (entity, char_type) in &char_buttons {
            if *char_type != initial_char {
                app.world_mut()
                    .entity_mut(*entity)
                    .insert(Interaction::Pressed);

                // Run update to process button handler
                app.update();

                // Verify character selection changed
                let new_selection = app.world().resource::<CharacterSelection>();
                assert_eq!(
                    new_selection.selected_character, *char_type,
                    "Character selection should update to {:?}",
                    char_type
                );

                break;
            }
        }
    }
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    /// Feature: menu-ui-refactor, Property 10: Cleanup removes all menu entities
    /// Validates: Requirements 4.5
    ///
    /// Tests that cleanup_menu execution removes all MenuUI entities from the world.
    #[test]
    fn test_cleanup_removes_all_menu_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();

        // Create mock GameAssets
        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add the setup_menu system only (not cleanup yet)
        app.add_systems(Startup, setup_menu);

        // Run the app for one frame to execute startup systems
        app.update();

        // Query for MenuUI entities before cleanup
        let mut menu_query_before = app.world_mut().query_filtered::<Entity, With<MenuUI>>();
        let menu_entities_before: Vec<Entity> = menu_query_before.iter(app.world()).collect();

        assert!(
            !menu_entities_before.is_empty(),
            "Should have MenuUI entities before cleanup, found {}",
            menu_entities_before.len()
        );

        println!(
            "MenuUI entities before cleanup: {}",
            menu_entities_before.len()
        );

        // Now add and run cleanup_menu system
        app.add_systems(Update, cleanup_menu);
        app.update();

        // Query for MenuUI entities after cleanup
        let mut menu_query_after = app.world_mut().query_filtered::<Entity, With<MenuUI>>();
        let menu_entities_after: Vec<Entity> = menu_query_after.iter(app.world()).collect();

        println!(
            "MenuUI entities after cleanup: {}",
            menu_entities_after.len()
        );

        // Verify all MenuUI entities were removed
        assert!(
            menu_entities_after.is_empty(),
            "All MenuUI entities should be removed after cleanup, but {} remain",
            menu_entities_after.len()
        );

        // Verify specific component types are also gone
        let mut cover1_query = app
            .world_mut()
            .query_filtered::<Entity, With<CoverImage1>>();
        let cover1_entities: Vec<Entity> = cover1_query.iter(app.world()).collect();
        assert!(
            cover1_entities.is_empty(),
            "CoverImage1 entities should be removed after cleanup"
        );

        let mut cover2_query = app
            .world_mut()
            .query_filtered::<Entity, With<CoverImage2>>();
        let cover2_entities: Vec<Entity> = cover2_query.iter(app.world()).collect();
        assert!(
            cover2_entities.is_empty(),
            "CoverImage2 entities should be removed after cleanup"
        );

        let mut start_button_query = app
            .world_mut()
            .query_filtered::<Entity, With<StartButton>>();
        let start_button_entities: Vec<Entity> = start_button_query.iter(app.world()).collect();
        assert!(
            start_button_entities.is_empty(),
            "StartButton entities should be removed after cleanup"
        );
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    /// Integration test: Complete menu initialization and cleanup flow
    /// Validates: Requirements 4.3
    ///
    /// Tests the full lifecycle of menu setup and cleanup.
    #[test]
    fn test_complete_menu_lifecycle() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();

        // Create mock GameAssets
        let game_assets = create_mock_game_assets();

        app.insert_resource(game_assets);

        // Add systems
        app.add_systems(Startup, setup_menu);

        // Initialize menu
        app.update();

        // Verify menu entities were created
        let mut menu_query = app.world_mut().query_filtered::<Entity, With<MenuUI>>();
        let menu_entities: Vec<Entity> = menu_query.iter(app.world()).collect();
        assert!(
            !menu_entities.is_empty(),
            "Menu should be initialized with entities"
        );

        // Verify cover images exist
        let mut cover1_query = app
            .world_mut()
            .query_filtered::<Entity, With<CoverImage1>>();
        let cover1_count = cover1_query.iter(app.world()).count();
        assert_eq!(cover1_count, 1, "Should have exactly one CoverImage1");

        let mut cover2_query = app
            .world_mut()
            .query_filtered::<Entity, With<CoverImage2>>();
        let cover2_count = cover2_query.iter(app.world()).count();
        assert_eq!(cover2_count, 1, "Should have exactly one CoverImage2");

        // Verify buttons exist
        let mut start_button_query = app
            .world_mut()
            .query_filtered::<Entity, With<StartButton>>();
        let start_button_count = start_button_query.iter(app.world()).count();
        assert_eq!(start_button_count, 1, "Should have exactly one StartButton");

        // Add cleanup system and run
        app.add_systems(Update, cleanup_menu);
        app.update();

        // Verify all menu entities were cleaned up
        let mut menu_query_after = app.world_mut().query_filtered::<Entity, With<MenuUI>>();
        let menu_entities_after: Vec<Entity> = menu_query_after.iter(app.world()).collect();
        assert!(
            menu_entities_after.is_empty(),
            "All menu entities should be cleaned up"
        );
    }

    /// Integration test: Fallback when assets not loaded
    /// Validates: Requirements 4.3
    ///
    /// Tests that the menu handles missing assets gracefully.
    #[test]
    fn test_menu_fallback_without_assets() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));

        // Add required resources but NO GameAssets
        app.init_resource::<CharacterSelection>();
        app.init_state::<GameState>();

        // Add systems
        app.add_systems(Startup, setup_menu);

        // Initialize menu without assets
        app.update();

        // Verify menu entities were still created (fallback behavior)
        let mut menu_query = app.world_mut().query_filtered::<Entity, With<MenuUI>>();
        let menu_entities: Vec<Entity> = menu_query.iter(app.world()).collect();
        assert!(
            !menu_entities.is_empty(),
            "Menu should create fallback entities even without assets"
        );

        // Verify fallback background was created (should have MenuUI but no CoverImage markers)
        let mut fallback_query = app.world_mut().query_filtered::<Entity, (
            With<MenuUI>,
            Without<CoverImage1>,
            Without<CoverImage2>,
        )>();
        let fallback_entities: Vec<Entity> = fallback_query.iter(app.world()).collect();
        assert!(
            !fallback_entities.is_empty(),
            "Should have fallback background when assets are not loaded"
        );
    }
}

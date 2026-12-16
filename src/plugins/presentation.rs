use bevy::prelude::*;

use crate::{
    states::GameState,
    systems::{self, interfaces::GameSystemSet},
};

/// Rendering-adjacent systems: animation, audio transitions, VFX and scene decoration.
pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            systems::audio::play_menu_music
                .in_set(GameSystemSet::Audio)
                .run_if(in_state(GameState::Menu)),
        )
        .add_systems(
            Update,
            systems::audio::apply_audio_settings
                .in_set(GameSystemSet::Audio)
                .run_if(resource_changed::<crate::resources::AudioSettings>),
        )
        .add_systems(
            OnEnter(GameState::Playing),
            (
                systems::audio::play_game_music_and_stop_menu,
                systems::scene_decoration::setup_parallax_background,
            ),
        )
        .add_systems(
            Update,
            (
                systems::player::sync_player_sprite_facing,
                systems::enemy::update_enemy_telegraph_visuals,
                systems::audio::trigger_audio_effects,
                systems::combat::animate_projectile_visuals,
                systems::bow::draw_arrows,
                systems::combat::trails::draw,
                systems::combat::animate_attack_reference_action_vfx,
                systems::attack_modules::update_reference_attack_module_previews,
                systems::audio::handle_music_transitions,
            )
                .in_set(GameSystemSet::Animation)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            Update,
            (
                systems::image_sequence_animation::setup_sakura_image_sequence_animation,
                systems::image_sequence_animation::update_image_sequence_animation_state,
                systems::image_sequence_animation::advance_sakura_attack_image_sequences,
                systems::image_sequence_animation::advance_image_sequence_animations,
            )
                .chain()
                .after(systems::sprite_animation::tick_attack_animation_states)
                .in_set(GameSystemSet::Animation)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            Update,
            (
                systems::sprite_animation::tick_attack_animation_states,
                systems::sprite_animation::update_character_animation_state,
                systems::sprite_animation::update_sprite_animations,
            )
                .chain()
                .after(systems::player::sync_player_sprite_facing)
                .in_set(GameSystemSet::Animation)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            Update,
            (
                systems::scene_decoration::spawn_enhanced_clouds,
                systems::scene_decoration::spawn_ground_decorations,
                systems::scene_decoration::move_scene_decorations,
                systems::scene_decoration::cleanup_offscreen_decorations,
                systems::scene_decoration::loop_far_background,
                systems::scene_decoration::dynamic_lighting,
            )
                .in_set(GameSystemSet::Animation)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            Update,
            (
                systems::visual_effects::trigger_jump_effect,
                systems::visual_effects::trigger_land_effect,
                systems::visual_effects::trigger_run_effect,
                systems::visual_effects::trigger_crouch_effect,
                systems::visual_effects::update_visual_effects,
            )
                .in_set(GameSystemSet::Animation)
                .run_if(in_state(GameState::Playing)),
        );
    }
}

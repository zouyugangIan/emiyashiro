//! 死亡与复活系统

use bevy::prelude::*;

use crate::{
    components::{
        DamageInvulnerability, FacingDirection, Health, LedgeTraversal, Player, PlayerState,
        Protection, ShroudState, Velocity,
    },
    events::{DamageEvent, DamageSource},
    resources::{GameAssets, GameConfig, GameStats},
    states::GameState,
};

const DEATH_ZONE_Y: f32 = -400.0;

type RevivePlayerItem<'a> = (
    &'a mut Transform,
    &'a mut Velocity,
    &'a mut PlayerState,
    &'a mut Health,
    &'a mut ShroudState,
    Option<&'a mut FacingDirection>,
    Option<&'a mut DamageInvulnerability>,
    Option<&'a mut LedgeTraversal>,
    Option<&'a mut crate::components::SkyMotion>,
);

#[derive(Component)]
pub struct GameOverUiRoot;

#[derive(Component)]
pub struct RespawnDelay(Timer);

/// 检测玩家是否坠落到死亡区并发出伤害事件。
pub fn check_player_fall_death(
    player_query: Query<(Entity, &Transform), With<Player>>,
    mut damage_writer: MessageWriter<DamageEvent>,
    sky_level: Option<Res<crate::components::SkyLevelRuntime>>,
) {
    let death_zone_y = sky_level
        .as_deref()
        .filter(|level| level.active)
        .map(|_| crate::components::SKY_LEVEL_KILL_Y)
        .unwrap_or(DEATH_ZONE_Y);
    if let Some((player_entity, transform)) = player_query.iter().next()
        && transform.translation.y < death_zone_y
    {
        damage_writer.write(DamageEvent {
            target: player_entity,
            amount: f32::MAX,
            source: DamageSource::Fall,
        });
    }
}

/// 显示游戏失败界面。
pub fn setup_game_over_ui(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    game_assets: Option<Res<GameAssets>>,
    input: crate::systems::input::MenuInput,
) {
    let font = game_assets
        .as_ref()
        .map(|assets| assets.font.clone())
        .unwrap_or_else(|| asset_server.load("fonts/FiraSans-Bold.ttf"));

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
            GameOverUiRoot,
            RespawnDelay(Timer::from_seconds(1.8, TimerMode::Once)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("RETURNING TO LANTERN"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(56.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.2, 0.2)),
            ));
            parent.spawn((
                Text::new(if input.pad_prompts() {
                    "R or South   /   Revive now"
                } else {
                    "R   /   Revive now"
                }),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            parent.spawn((
                Text::new(if input.pad_prompts() {
                    "M or Select   /   Menu"
                } else {
                    "Press M for Menu"
                }),
                TextFont {
                    font: font.into(),
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
                TextColor(Color::srgb(0.85, 0.85, 0.85)),
            ));
        });
}

/// 处理失败状态下的输入。
pub fn handle_game_over_input(
    time: Res<Time>,
    mut delays: Query<&mut RespawnDelay>,
    input: crate::systems::input::MenuInput,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if input.edge(KeyCode::KeyM, GamepadButton::Select) {
        next_state.set(GameState::Menu);
    } else if input.edge(KeyCode::KeyR, GamepadButton::South)
        || delays
            .iter_mut()
            .any(|mut delay| delay.0.tick(time.delta()).is_finished())
    {
        next_state.set(GameState::Reviving);
    }
}

/// 执行复活流程并恢复可控状态。
pub fn revive_player(
    mut player_query: Query<RevivePlayerItem, With<Player>>,
    mut game_stats: ResMut<GameStats>,
    mut next_state: ResMut<NextState<GameState>>,
    sky_level: Option<Res<crate::components::SkyLevelRuntime>>,
) {
    if let Some((
        mut transform,
        mut velocity,
        mut player_state,
        mut health,
        mut shroud,
        mut facing,
        mut invulnerability,
        mut traversal,
        motion,
    )) = player_query.iter_mut().next()
    {
        let is_sky_level = sky_level.as_deref().is_some_and(|level| level.active);
        transform.translation = sky_level
            .as_deref()
            .filter(|level| level.active)
            .map(|level| level.checkpoint_position)
            .unwrap_or_else(|| {
                Vec3::new(
                    transform.translation.x,
                    transform.translation.y.max(GameConfig::GROUND_LEVEL),
                    GameConfig::PLAYER_START_POS.z,
                )
            });
        velocity.x = 0.0;
        velocity.y = 0.0;
        player_state.is_grounded = !is_sky_level;
        player_state.is_crouching = false;
        if let Some(facing) = facing.as_deref_mut() {
            *facing = FacingDirection::Right;
        }
        health.current = health.max;
        shroud.disable_release();
        if let Some(invulnerability) = invulnerability.as_deref_mut() {
            // Practice rematches have the same opening as the first attempt.
            *invulnerability = if is_sky_level
                && sky_level
                    .as_ref()
                    .is_some_and(|l| l.boss_practice.is_none())
            {
                DamageInvulnerability::new(Protection::Revival)
            } else {
                default()
            };
        }
        if let Some(traversal) = traversal.as_deref_mut() {
            traversal.reset();
        }

        if let Some(mut motion) = motion {
            *motion = default();
        }
        if !is_sky_level
            || sky_level
                .as_ref()
                .is_some_and(|level| level.boss_practice.is_some())
        {
            *game_stats = GameStats::default();
        }

        NextState::set_if_neq(&mut next_state, GameState::Playing);
    }
}

/// 清理失败界面。
pub fn cleanup_game_over_ui(mut commands: Commands, query: Query<Entity, With<GameOverUiRoot>>) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
}

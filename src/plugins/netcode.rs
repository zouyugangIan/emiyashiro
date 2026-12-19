use bevy::prelude::*;

use crate::states::GameState;
use crate::systems::{
    interfaces::GameSystemSet,
    network::{
        ClientPredictionConfig, MyNetworkId, NetworkConfig, NetworkEntityMap,
        NetworkLifecycleState, NetworkReconnectState, NetworkResource, NetworkSnapshotState,
        OnlineRun, apply_server_corrections, auto_reconnect_network, handle_network_events,
        interpolate_positions, leave_online_run, send_heartbeat_ping_system, send_ping_system,
        update_network_status,
    },
};

/// Client netcode systems: connection lifecycle, packet handling and interpolation.
pub struct NetcodePlugin;

impl Plugin for NetcodePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetworkResource>()
            .init_resource::<NetworkConfig>()
            .init_resource::<ClientPredictionConfig>()
            .init_resource::<NetworkReconnectState>()
            .init_resource::<NetworkEntityMap>()
            .init_resource::<MyNetworkId>()
            .init_resource::<NetworkSnapshotState>()
            .init_resource::<NetworkLifecycleState>()
            .add_systems(
                OnEnter(GameState::Menu),
                leave_online_run.run_if(resource_exists::<OnlineRun>),
            )
            .add_systems(
                OnEnter(GameState::LoadTable),
                leave_online_run.run_if(resource_exists::<OnlineRun>),
            )
            .add_systems(
                Update,
                (
                    update_network_status,
                    auto_reconnect_network,
                    handle_network_events,
                    apply_server_corrections,
                    send_ping_system,
                    send_heartbeat_ping_system,
                    interpolate_positions,
                )
                    .chain()
                    .in_set(GameSystemSet::GameLogic)
                    .run_if(resource_exists::<OnlineRun>)
                    .run_if(
                        |state: Res<State<GameState>>,
                         level: Option<Res<crate::SkyLevelRuntime>>| {
                            !level.is_some_and(|l| l.boss_practice.is_some())
                                && matches!(
                                    state.get(),
                                    GameState::Playing
                                        | GameState::Paused
                                        | GameState::Reviving
                                        | GameState::GameOver
                                        | GameState::Victory
                                )
                        },
                    ),
            );
    }
}

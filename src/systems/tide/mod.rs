//! Return Tide. The map owns the authored anchors. No transient physics state
//! is part of the persistent voyage.
use super::sky_level::grid_translation;
use crate::{components::*, states::GameState};
use bevy::prelude::*;
use bevy_ecs_ldtk::prelude::{GridCoords, LdtkProject};

#[derive(Resource)]
pub struct Art {
    pub folk: Handle<Image>,
    pub brackets: Handle<Image>,
    pub ledges: Handle<Image>,
    emblems: Handle<Image>,
    volley: Handle<Image>,
    field: Handle<Image>,
    fx: Handle<Image>,
    relics: Handle<Image>,
    weapons: Handle<Image>,
    map: Option<Handle<LdtkProject>>,
    required: Vec<Handle<Image>>,
    waiting: f32,
    retry: u8,
}

impl Art {
    pub fn load(server: &AssetServer, stage: Stage, authored: bool) -> Self {
        let image = |path: &'static str| server.load::<Image>(path);
        let mut required = vec![
            stage.spec().vista,
            "images/levels/lantern.png",
            "images/levels/seal.png",
        ];
        required.push(
            [
                "images/bosses/breakwater.png",
                "images/bosses/weaver.png",
                "images/bosses/sunfall.png",
                "images/bosses/giant.png",
                "images/bosses/eclipse.png",
                "images/bosses/undertow.png",
            ][stage.number() - 1],
        );
        if stage.spec().support.is_some() {
            required.push("images/bosses/wards.png");
        }
        Self {
            emblems: image(super::ui::theme::EMBLEMS),
            ledges: image("images/levels/folk/ledges.png"),
            folk: image(stage.folk()),
            volley: image("images/return_tide/volley.png"),
            brackets: image("images/levels/folk/brackets.png"),
            field: image("images/return_tide/field.png"),
            fx: image("images/return_tide/fx.png"),
            relics: image("images/return_tide/relics.png"),
            weapons: image("images/return_tide/weapons.png"),
            map: authored.then(|| server.load(stage.spec().map)),
            required: required.into_iter().map(image).collect(),
            waiting: 0.,
            retry: 0,
        }
    }
    fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.required.iter().chain([
            &self.folk,
            &self.field,
            &self.fx,
            &self.brackets,
            &self.ledges,
            &self.emblems,
            &self.volley,
            &self.relics,
            &self.weapons,
        ])
    }
    fn cell(&self, i: usize, size: f32) -> Sprite {
        let start = Vec2::new((i % 4) as f32, (i / 4) as f32) * 128.;
        Sprite {
            image: self.field.clone(),
            rect: Some(Rect::from_corners(start, start + Vec2::splat(128.))),
            custom_size: Some(Vec2::splat(size)),
            ..default()
        }
    }
}

pub fn check_loading(
    (mut level, mut art): (ResMut<SkyLevelRuntime>, ResMut<Art>),
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<GameState>>,
    player: Query<&Sprite, With<Player>>,
    lamps: Query<&SkyCheckpoint>,
) {
    if level.loading == LoadPhase::Ready {
        return;
    }
    let actor = player.single().ok().map(|p| &p.image);
    if level.loading == LoadPhase::Failed {
        if keys.just_pressed(KeyCode::KeyM) {
            next.set(GameState::Menu);
        }
        if keys.just_pressed(KeyCode::KeyR) {
            for handle in art.images().chain(actor) {
                if !server.is_loaded(handle.id())
                    && let Some(path) = handle.path()
                {
                    server.reload(path.clone());
                }
            }
            if let Some(map) = &art.map
                && (!level.level_ready || !level.player_initialized || !server.is_loaded(map.id()))
            {
                server.reload(level.stage.spec().map);
            }
            art.waiting = 0.;
            art.retry = 12;
            level.loading = LoadPhase::Waiting;
        }
        return;
    }
    art.waiting += time.delta_secs();
    if art.retry > 0 {
        art.retry -= 1;
        return;
    }
    let map = art.map.as_ref().map(|map| server.load_state(map.id()));
    let mut complete = map.as_ref().is_none_or(|s| s.is_loaded()) && actor.is_some();
    let mut failed = map.is_some_and(|s| s.is_failed());
    for handle in art.images().chain(actor) {
        let state = server.load_state(handle.id());
        complete &= state.is_loaded();
        failed |= state.is_failed();
    }
    if failed || art.waiting > 45. {
        level.loading = LoadPhase::Failed;
        warn!("Stage {:?} could not finish loading", level.stage);
    } else if complete
        && level.level_ready
        && level.player_initialized
        && lamps.iter().count()
            == if level.ascent.is_some() {
                super::sky_level::ascent::LAMPS
            } else {
                8
            }
    {
        level.loading = LoadPhase::Ready;
    }
}

mod flight;
pub mod lessons;
pub use flight::{Tide, move_body, step};

fn enabled(level: &SkyLevelRuntime) -> bool {
    level.active && level.ready()
}
/// The same conditions control the signs, HUD prompt and actual pickup.
fn choice_open(level: &SkyLevelRuntime, arenas: &SkyEncounterState) -> bool {
    level.boss_practice.is_none()
        && level.visiting.is_none()
        && level.voyage.boon.is_none()
        && arenas.completed_arenas.contains(&2)
}

fn blessing_hint(boon: Blessing, stage: Stage) -> &'static str {
    match boon {
        Blessing::High if stage.number() < 3 => "High   /   Throw faster after jumping",
        Blessing::High => "High   /   Throw faster after a wall kick",
        Blessing::Low => "Low   /   Recall clears one more bolt",
    }
}

fn face(x: f32) -> FacingDirection {
    if x < 0. {
        FacingDirection::Left
    } else {
        FacingDirection::Right
    }
}
fn point(cell: GridCoords) -> Vec2 {
    grid_translation(cell, 0.).truncate()
}
const RELICS: [[f32; 4]; 6] = [
    [105., 1., 405., 503.],
    [552., 46., 970., 476.],
    [1047., 4., 1512., 503.],
    [61., 516., 485., 1024.],
    [495., 591., 1033., 940.],
    [1140., 505., 1422., 1012.],
];
const WEAPONS: [[f32; 4]; 4] = [
    [24., 21., 601., 620.],
    [660., 22., 1221., 593.],
    [63., 635., 570., 1234.],
    [645., 623., 1229., 1245.],
];
fn rect([a, b, c, d]: [f32; 4]) -> Rect {
    Rect::new(a, b, c, d)
}

#[derive(Component)]
pub struct Cue {
    at: Vec2,
    index: usize,
    angle: f32,
}
pub(crate) fn cue(commands: &mut Commands, index: usize, at: Vec2, angle: f32) {
    commands.spawn((Cue { index, at, angle }, SkyLevelOwned));
}
mod display;
pub(super) use display::Effect;
pub use display::{hud, landmarks, missile_art, visuals};
mod journal;
pub use journal::journal;

#[cfg(test)]
mod tests;

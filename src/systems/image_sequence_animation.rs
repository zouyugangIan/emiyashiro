//! Sakura's hand-drawn boards have irregular gutters and pivots. The same
//! geometry as Shirou's repaired poses keeps her feet fixed when mirrored.
use super::{authored_sprite::AuthoredSheet, combat::action::Action, game::SAKURA_RENDER_SIZE};
use crate::{asset_paths::SAKURA_SHEETS, components::*};
use bevy::{prelude::*, sprite::Anchor};

#[derive(Resource)]
pub struct SakuraSheets {
    sheets: [AuthoredSheet; 8],
}

impl SakuraSheets {
    pub fn load(server: &AssetServer, layouts: &mut Assets<TextureAtlasLayout>) -> Self {
        let sheets = SAKURA_SHEETS.map(|(path, data, rows)| {
            let sheet = AuthoredSheet::load(path, data, server, layouts);
            assert_eq!(sheet.frames(), 4 * rows, "incomplete animation {path}");
            sheet
        });
        Self { sheets }
    }
}

#[derive(Component, Default)]
pub struct ImageSequenceAnimation {
    current: Option<AnimationType>,
    elapsed: f32,
    shown: Option<(usize, usize, bool)>,
    extension: Option<Entity>,
}

impl ImageSequenceAnimation {
    fn locomotion(&mut self, body: &PlayerState, v: &Velocity, dt: f32) -> usize {
        use AnimationType::*;
        let next = if !body.is_grounded {
            Jumping
        } else if body.is_crouching {
            Crouching
        } else if v.x.abs() > 10. {
            Running
        } else {
            Idle
        };
        if self.current.as_ref() == Some(&next) {
            self.elapsed += dt;
        } else {
            self.current = Some(next.clone());
            self.elapsed = 0.;
        }
        match next {
            Running => 4 + (self.elapsed / 0.075) as usize % 8,
            Jumping if v.y > 90. => 12,
            Jumping if v.y < -90. => 14,
            Jumping => 13,
            Crouching => 15,
            _ => [0, 1, 2, 3, 2, 1][(self.elapsed / 0.16) as usize % 6],
        }
    }
}

/// Each row is an authored four-pose sequence. The first exposure showing
/// contact varies: e.g. the cast holds energy for two poses, a jab only one.
fn attack_pose(state: &AttackAnimationState, action: Option<&Action>) -> (usize, usize) {
    use AttackAnimationStyle::*;
    let Some(cue) = action.filter(|a| a.serial == state.trigger_serial) else {
        // Release uses the incantation and opening of the shadow garden.
        return if state.style == OveredgeRelease {
            (6, 8 + usize::from(state.remaining < state.duration * 0.5))
        } else {
            (0, 0)
        };
    };
    let (sheet, contact) = match cue.style {
        GroundLightRow(_) => (1, 1),
        HeavyRefRow(_) => (2, 1),
        AirComboRow(_) => (3, 1),
        MobilityRefRow(_) => (4, 1),
        NinjutsuRefRow(4) => (5, 1),
        NinjutsuRefRow(_) => (5, 2),
        UltimateRefRow(1) => (6, 2),
        UltimateRefRow(_) => (6, 1),
        WeaponProjRefRow(1 | 3 | 4) => (7, 2),
        WeaponProjRefRow(_) => (7, 1),
        _ => return (0, 0),
    };
    let row = usize::from(cue.style.reference_row().unwrap() - 1);
    // Hold the contact drawing during hit stop, then play the follow-through
    // quickly even when the move has a long recovery.
    let elapsed = state.duration - state.remaining;
    let column = if elapsed + 1e-6 < cue.windup {
        cue.frame_at(state, 4, contact)
    } else {
        let recovery = (state.duration - cue.windup).min(0.44);
        (contact + ((elapsed - cue.windup) / recovery * (4 - contact) as f32) as usize).min(3)
    };
    (sheet, row * 4 + column)
}

type Body<'a> = (
    Entity,
    &'a PlayerState,
    &'a Velocity,
    &'a AttackAnimationState,
    Option<&'a Action>,
    &'a mut ImageSequenceAnimation,
    &'a mut Sprite,
    &'a mut Anchor,
);

pub fn update_image_sequence_animation_state(
    mut commands: Commands,
    time: Res<Time>,
    sheets: Res<SakuraSheets>,
    mut query: Query<Body, With<Player>>,
) {
    for (entity, body, v, attack, cue, mut playback, mut sprite, mut anchor) in &mut query {
        let (sheet, index) = if attack.is_active() {
            playback.current = None;
            attack_pose(attack, cue)
        } else {
            (0, playback.locomotion(body, v, time.delta_secs()))
        };
        let key = (sheet, index, sprite.flip_x);
        if playback.shown == Some(key) {
            continue;
        }
        playback.shown = Some(key);
        let pose = sheets.sheets[sheet].pose(index);
        pose.apply(&mut sprite, &mut anchor, Vec2::ONE, SAKURA_RENDER_SIZE.y);
        if let Some(old) = playback.extension.take() {
            commands.entity(old).despawn();
        }
        if let Some(strip) = pose.extension(sprite.flip_x, SAKURA_RENDER_SIZE.y) {
            playback.extension = Some(commands.spawn((ChildOf(entity), strip)).id());
        }
    }
}

//! One clock for anticipation, contact and follow-through. Authored boards mix
//! character poses and standalone effects; only the former belong on the actor.
use super::*;
use AttackAnimationStyle::*;
use bevy::sprite::Anchor;

#[derive(Component)]
pub struct Action {
    pub style: AttackAnimationStyle,
    pub facing: f32,
    pub serial: u32,
    pub windup: f32,
    pub connected: bool,
    pub combo_remaining: f32,
}

impl Action {
    pub fn frame(&self, state: &AttackAnimationState, count: usize) -> usize {
        let contact = match self.style {
            GroundLightRow(1) | MobilityRefRow(_) => 2,
            NinjutsuRefRow(1..=3) => 5,
            WeaponProjRefRow(_) | GroundLightRow(5) => 4,
            _ => 3,
        };
        self.frame_at(state, count, contact)
    }

    pub fn frame_at(&self, state: &AttackAnimationState, count: usize, contact: usize) -> usize {
        let contact = contact.min(count.saturating_sub(1));
        let elapsed = state.duration - state.remaining;
        let cursor = if elapsed + 1e-6 < self.windup {
            contact as f32 * elapsed / self.windup
        } else {
            contact as f32
                + (count - contact) as f32 * (elapsed - self.windup)
                    / (state.duration - self.windup).max(0.001)
        };
        ((cursor + 0.00001) as usize).min(count.saturating_sub(1))
    }

    // Explicit hip and sole positions in the 256px boards. Keep the torso
    // visible while an eruption or dive impact plays on its own entity.
    pub fn body(&self, sprite: &mut Sprite, anchor: &mut Anchor, i: usize) {
        let Some(atlas) = &mut sprite.texture_atlas else {
            return;
        };
        let (x, y, scale) = match self.style {
            GroundLightRow(1) => ([128., 105., 102., 104., 90., 87., 83., 103.][i], 236., 1.05),
            GroundLightRow(2 | 5) | HeavyRefRow(2) => {
                ([121., 99., 97., 120., 86., 85., 85., 102.][i], 229., 1.04)
            }
            AirComboRow(3) => {
                if i == 5 {
                    atlas.index -= 1;
                }
                (
                    128.,
                    [177., 187., 191., 193., 201., 201., 202., 187.][i],
                    1.28,
                )
            }
            AirComboRow(5) => {
                if i == 5 {
                    atlas.index -= 1;
                }
                (123., 194., 1.30)
            }
            HeavyRefRow(1) | AirComboRow(1) => {
                ([123., 118., 105., 94., 87., 87., 98., 120.][i], 195., 1.26)
            }
            HeavyRefRow(3) | AirComboRow(2) => {
                ([102., 93., 85., 80., 80., 70., 99., 116.][i], 183., 1.46)
            }
            HeavyRefRow(4) | AirComboRow(4) => (115., 177., 1.51),
            HeavyRefRow(5) | UltimateRefRow(_) => {
                let j = [0, 1, 2, 3, 3, 2, 1, 7][i];
                atlas.index = atlas.index - i + j;
                if matches!(self.style, HeavyRefRow(5) | UltimateRefRow(2)) {
                    ([113., 123., 106., 86., 0., 0., 0., 111.][j], 187., 1.42)
                } else {
                    (118., [194., 190., 183., 212., 0., 0., 0., 194.][j], 1.37)
                }
            }
            MobilityRefRow(1 | 3) => (
                [120., 127., 131., 117., 117., 120.][i],
                [202., 196., 193., 192., 192., 200.][i],
                1.20,
            ),
            MobilityRefRow(2) => (124., [177., 165., 165., 177., 179., 201.][i], 1.22),
            MobilityRefRow(4) => {
                // The first three cells include a painted wall. The kick itself
                // is isolated in the second half of the fourth row.
                atlas.index = atlas.index - i + [5, 4, 3, 3, 4, 5][i];
                (131., 211., 1.10)
            }
            NinjutsuRefRow(4) => {
                atlas.index = atlas.index - i + [0, 0, 1, 1, 2, 2, 6, 7][i];
                (116., 190., 1.35)
            }
            WeaponProjRefRow(_) => {
                let (x, y) = match self.style {
                    WeaponProjRefRow(1) => (
                        [91., 91., 91., 110., 93., 91.][i],
                        [194., 194., 205., 195., 195., 195.][i],
                    ),
                    WeaponProjRefRow(2) => ([91., 91., 91., 110., 116., 116.][i], 195.),
                    WeaponProjRefRow(3) => (
                        [91., 101., 101., 97., 80., 97.][i],
                        [194., 205., 205., 201., 190., 201.][i],
                    ),
                    _ => (
                        [91., 91., 98., 113., 88., 111.][i],
                        [194., 194., 208., 211., 211., 201.][i],
                    ),
                };
                (x, y, 1.31)
            }
            _ => return,
        };
        let Some(size) = &mut sprite.custom_size else {
            return;
        };
        *size *= scale;
        anchor.0 = Vec2::new(
            (x / 256. - 0.5) * self.facing,
            0.5 - y / 256. + GameConfig::PLAYER_SIZE.y * 0.5 / size.y,
        );
    }
}

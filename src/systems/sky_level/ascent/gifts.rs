//! Spatial draft. Offers use the same coordinates for collision and artwork.
//! Shards belong to the current chamber until its next lantern is lit.
use super::{BASE, CELL, PATHS, RISE};
use crate::{
    components::*,
    systems::{
        tide,
        ui::theme::{GOLD, Glyph, INK, PAPER},
    },
};
use bevy::prelude::*;

const PAIRS: [[Gift; 2]; 3] = [
    [Gift::Cloudstep, Gift::Backdraft],
    [Gift::Upwelling, Gift::Frost],
    [Gift::Overheat, Gift::Shelter],
];
const ICE: Color = Color::srgb_u8(120, 236, 255);
const FLAME: Color = Color::srgb_u8(255, 158, 88);

impl Gift {
    fn label(self) -> (&'static str, &'static str, Glyph) {
        match self {
            Self::Cloudstep => ("Cloudstep", "Jump again in midair", Glyph::Orbit),
            Self::Backdraft => ("Backdraft", "One lava rescue per section", Glyph::Lantern),
            Self::Upwelling => ("Upwelling", "Embers launch you upward", Glyph::Arrow),
            Self::Frost => ("Frost", "Embers freeze lava for 3s", Glyph::Flower),
            Self::Overheat => ("Overheat", "+40% lava speed   /   2x points", Glyph::Sword),
            Self::Shelter => ("Shelter", "40% slower lava", Glyph::Beacon),
        }
    }
}

fn altar(leg: i32, side: usize) -> Vec2 {
    Vec2::new([8.5, 32.5][side] * CELL, (BASE + leg * RISE) as f32 * CELL)
}

fn embers(leg: i32) -> impl Iterator<Item = (u16, Vec2)> {
    [2, 5, 8].into_iter().map(move |i| {
        let x = PATHS[leg as usize][i];
        let y = BASE + leg * RISE + (i as i32 + 1) * 3;
        let bit = 1 << (leg * 3 + i as i32 / 3);
        (
            bit,
            Vec2::new((x as f32 + 0.5) * CELL, y as f32 * CELL + 45.),
        )
    })
}

impl Ascent {
    pub(crate) fn has(&self, gift: Gift) -> bool {
        self.gifts.contains(&Some(gift))
    }

    pub(crate) fn reset_chamber(&mut self) {
        self.leg_ticks = 0;
        self.freeze_ticks = 0;
        self.boost_ticks = 0;
        self.spent_jump = false;
        self.spent_rescue = false;
    }

    pub fn points(&self) -> u32 {
        let bonus = if self.has(Gift::Overheat) {
            (self.embers & 0b111_000_000).count_ones()
        } else {
            0
        };
        100 * (self.embers.count_ones() + bonus)
    }

    pub(crate) fn kit(&self) -> String {
        let mut items = vec![format!(
            "{} / 9 embers    ·    {} pts",
            self.embers.count_ones(),
            self.points()
        )];
        for gift in self.gifts.iter().flatten() {
            let used = matches!(gift, Gift::Cloudstep) && self.spent_jump
                || matches!(gift, Gift::Backdraft) && self.spent_rescue;
            items.push(format!(
                "{}{}",
                gift.label().0,
                if used { " (spent)" } else { "" }
            ));
        }
        items.join("     /     ")
    }

    pub(super) fn offer(&mut self, leg: i32, feet: Vec2, commands: &mut Commands) {
        let Some(pair) = PAIRS.get(leg as usize) else {
            return;
        };
        let slot = &mut self.gifts[leg as usize];
        if slot.is_some() {
            return;
        }
        for (side, gift) in pair.iter().enumerate() {
            let pos = altar(leg, side);
            if pos.distance(feet) < 39. {
                *slot = Some(*gift);
                tide::cue(commands, 9, pos + Vec2::Y * 44., 0.);
                return;
            }
        }
    }

    pub(super) fn collect(&mut self, leg: i32, feet: Vec2, commands: &mut Commands) {
        if leg as usize >= PATHS.len() {
            return;
        }
        for (bit, pos) in embers(leg) {
            if self.embers & bit != 0 || (feet + Vec2::Y * 30.).distance(pos) > 45. {
                continue;
            }
            self.embers |= bit;
            tide::cue(commands, 9, pos, 0.);
            // The second pick also recharges the opening gift. A single
            // mote can never be collected twice by hovering back through it.
            if self.gifts[1].is_some() {
                self.spent_jump = false;
                self.spent_rescue = false;
            }
            if self.has(Gift::Upwelling) {
                self.boost_ticks = self.boost_ticks.max(14);
            }
            if self.has(Gift::Frost) {
                self.freeze_ticks += 180;
            }
        }
    }
}

#[derive(Component)]
pub struct Offering {
    leg: i32,
    bit: Option<u16>,
}

fn glyph(sheet: &Handle<Image>, icon: Glyph, size: f32, tint: Color) -> Sprite {
    let index = icon as u32;
    let origin = Vec2::new((index % 4) as f32, (index / 4) as f32) * 128.;
    Sprite {
        image: sheet.clone(),
        rect: Some(Rect::from_corners(origin, origin + Vec2::splat(128.))),
        color: tint,
        custom_size: Some(Vec2::splat(size)),
        ..default()
    }
}

pub fn build(commands: &mut Commands, server: &AssetServer) {
    let sheet = server.load("images/ui/glyphs.png");
    let font = server.load::<Font>("fonts/Lato-Semibold.ttf");
    let text = |title: &str, y: f32, size: f32, color| {
        (
            Text2d::new(title),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            Transform::from_xyz(0., y, 0.04),
        )
    };
    for (index, pair) in PAIRS.iter().enumerate() {
        let leg = index as i32;
        for (side, gift) in pair.iter().enumerate() {
            let accent = if side == 0 { GOLD } else { ICE };
            let pos = altar(leg, side);
            let (name, description, icon) = gift.label();
            commands
                .spawn((
                    SkyLevelOwned,
                    Offering { leg, bit: None },
                    Transform::from_translation(pos.extend(0.1)),
                    Visibility::Hidden,
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Sprite::from_color(INK.with_alpha(0.93), Vec2::new(252., 64.)),
                        Transform::from_xyz(0., 108., 0.),
                    ));
                    parent.spawn((
                        Sprite::from_color(accent, Vec2::new(252., 2.)),
                        Transform::from_xyz(0., 140., 0.01),
                    ));
                    parent.spawn(text(name, 121., 21., accent));
                    parent.spawn(text(description, 94., 16., PAPER));
                    parent.spawn((
                        Sprite::from_color(INK.with_alpha(0.88), Vec2::splat(40.)),
                        Transform::from_xyz(0., 36., 0.02)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                    ));
                    parent.spawn((
                        glyph(&sheet, icon, 34., accent),
                        Transform::from_xyz(0., 36., 0.04),
                    ));
                });
        }
        for (bit, pos) in embers(leg) {
            commands.spawn((
                SkyLevelOwned,
                Offering {
                    leg,
                    bit: Some(bit),
                },
                Transform::from_translation(pos.extend(0.7)),
                Visibility::Hidden,
                glyph(&sheet, Glyph::Star, 30., GOLD),
                children![(
                    Sprite::from_color(INK.with_alpha(0.88), Vec2::splat(27.)),
                    Transform::from_xyz(0., 0., -0.01)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4))
                )],
            ));
        }
    }
}

pub fn show(
    level: Res<SkyLevelRuntime>,
    mut offers: Query<(&Offering, &Transform, &mut Visibility)>,
    mut lines: Gizmos,
) {
    let Some(run) = &level.ascent else { return };
    for (item, pose, mut visibility) in &mut offers {
        let active = level.checkpoint_id == item.leg
            && match item.bit {
                None => run.leg_ticks == 0 && run.gifts[item.leg as usize].is_none(),
                Some(bit) => run.embers & bit == 0 && pose.translation.y > run.surface(item.leg),
            };
        visibility.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if active && item.bit.is_some() {
            let pulse = (level.elapsed_ticks as f32 * 0.06 + pose.translation.x).sin();
            let tint = if run.has(Gift::Frost) { ICE } else { FLAME };
            lines.circle_2d(pose.translation.truncate(), 22. + pulse * 2., tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embers_trigger_once_and_chain_with_either_opening_pick() {
        let mut world = World::new();
        for gift in PAIRS[1] {
            let mut run = Ascent {
                spent_jump: true,
                spent_rescue: true,
                ..default()
            };
            run.gifts[1] = Some(gift);
            let (_, at) = embers(1).next().unwrap();
            for _ in 0..2 {
                run.collect(1, at - Vec2::Y * 30., &mut world.commands());
            }
            assert_eq!(run.points(), 100);
            assert!(!run.spent_jump && !run.spent_rescue);
            assert_eq!(
                (run.boost_ticks, run.freeze_ticks),
                if gift == Gift::Frost {
                    (0, 180)
                } else {
                    (14, 0)
                }
            );
        }
    }

    #[test]
    fn overheat_only_doubles_the_last_three_and_has_a_real_time_cost() {
        let mut world = World::new();
        let mut run = Ascent {
            leg_ticks: 720,
            ..default()
        };
        for leg in 0..3 {
            for (_, at) in embers(leg) {
                run.collect(leg, at - Vec2::Y * 30., &mut world.commands());
            }
        }
        assert_eq!(run.points(), 900);
        let normal = run.surface(2);
        run.gifts[2] = Some(Gift::Overheat);
        assert!(run.surface(2) > normal);
        assert_eq!(run.points(), 1200);
        run.gifts[2] = Some(Gift::Shelter);
        assert!(run.surface(2) < normal);
        assert_eq!(run.points(), 900);
    }
}

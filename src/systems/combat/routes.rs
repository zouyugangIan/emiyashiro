//! Resolve a single press against the preceding move. Never retain invisible
//! per-family cursors when changing routes or timing out.
use super::action::Action;
use crate::{
    components::{
        AttackAnimationStyle::{self, *},
        PlayerState,
    },
    systems::input::controls::{Intent::*, Press},
};

#[derive(Debug, Clone, Copy)]
pub(super) struct Move {
    pub style: AttackAnimationStyle,
    pub step: u8,
}

impl Move {
    fn single(style: AttackAnimationStyle) -> Self {
        Self { style, step: 1 }
    }
}

pub(super) fn resolve(
    press: Press,
    state: &PlayerState,
    previous: Option<&Action>,
    released: bool,
    active: bool,
) -> Move {
    let last = previous.filter(|a| a.combo_remaining > 0.).map(|a| a.style);
    let air = !state.is_grounded;
    let down = press.down || (press.classic && state.is_crouching);
    let moving = press.horizontal != 0;
    let stepping = active && matches!(last, Some(MobilityRefRow(1..=3)));
    let sequence = |family: fn(u8) -> AttackAnimationStyle, rows: &[u8]| {
        let index = rows
            .iter()
            .position(|&row| Some(family(row)) == last)
            .map_or(0, |i| (i + 1) % rows.len());
        Move {
            style: family(rows[index]),
            step: index as u8 + 1,
        }
    };
    if press.classic {
        let rows = |normal: &'static [u8], enhanced: &'static [u8]| {
            if released { enhanced } else { normal }
        };
        return match press.intent {
            Direct(row) if press.shift => Move::single(HeavyRefRow(row)),
            Direct(row) if air => Move::single(AirComboRow(row)),
            Direct(row) if down => Move::single(MobilityRefRow(row.min(4))),
            Direct(row) => Move::single(GroundLightRow(row)),
            Light if air => sequence(AirComboRow, rows(&[1, 2, 3, 4, 5], &[2, 4, 5])),
            Light if down => sequence(MobilityRefRow, rows(&[1, 2], &[3, 4, 2])),
            Light => sequence(GroundLightRow, rows(&[1, 2, 3, 4, 5], &[3, 4, 5])),
            Heavy if down => sequence(UltimateRefRow, rows(&[1, 2, 3], &[2, 3])),
            Heavy => sequence(HeavyRefRow, rows(&[1, 2, 3, 4, 5], &[3, 5, 4])),
            Ranged if press.shift => Move::single(NinjutsuRefRow(4)),
            Ranged if down => sequence(WeaponProjRefRow, rows(&[1, 2, 3, 4], &[2, 3, 4])),
            Ranged => sequence(NinjutsuRefRow, rows(&[1, 2, 3], &[2, 3, 4])),
            _ => unreachable!("classic keys map to attacks or release"),
        };
    }
    match press.intent {
        Light if stepping => Move::single(MobilityRefRow(4)),
        Light if air => sequence(AirComboRow, &[1, 2, 4]),
        Light if down => Move::single(GroundLightRow(4)),
        Light => sequence(GroundLightRow, &[1, 2, 3]),
        Heavy if air => Move::single(AirComboRow(if down { 3 } else { 5 })),
        Heavy if down => Move::single(GroundLightRow(5)),
        Heavy => match last {
            Some(GroundLightRow(1)) => Move {
                style: HeavyRefRow(2),
                step: 2,
            },
            Some(GroundLightRow(2)) => Move {
                style: HeavyRefRow(5),
                step: 3,
            },
            Some(GroundLightRow(4)) => Move {
                style: HeavyRefRow(4),
                step: 2,
            },
            _ if moving => Move::single(HeavyRefRow(3)),
            _ => Move::single(HeavyRefRow(1)),
        },
        Step => Move::single(MobilityRefRow(if down {
            2
        } else if moving {
            1
        } else {
            3
        })),
        Ranged if stepping || press.shift => Move::single(NinjutsuRefRow(4)),
        Ranged if down => sequence(WeaponProjRefRow, &[1, 2, 3, 4]),
        Ranged => sequence(NinjutsuRefRow, &[1, 2, 3]),
        Ultimate => Move::single(UltimateRefRow(if down {
            3
        } else if moving {
            2
        } else {
            1
        })),
        Release | Direct(_) => unreachable!("release and classic shortcuts are handled separately"),
    }
}

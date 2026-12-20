//! Resolve a single press against the preceding move. Never retain invisible
//! per-family cursors when changing routes or timing out.
use super::{BufferedAction, action::Action};
use crate::{
    components::{
        AttackAnimationState,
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

fn hit_cancel(action: &Action, next: AttackAnimationStyle) -> Option<f32> {
    match (action.style, next) {
        (GroundLightRow(1 | 2), GroundLightRow(2 | 3) | HeavyRefRow(2 | 5))
        | (AirComboRow(1 | 2 | 4), AirComboRow(2..=5))
        | (GroundLightRow(1 | 2) | AirComboRow(1 | 2), MobilityRefRow(1..=3)) => {
            Some(action.windup + 0.05)
        }
        _ => None,
    }
}

/// Collision runs after input. Keep an early press conditional until the
/// cancel point, without letting a whiff leak into the recovery buffer.
pub(super) fn take_press(
    slot: &mut Option<BufferedAction>,
    fresh: Option<Press>,
    previous: Option<&Action>,
    animation: &AttackAnimationState,
    state: &PlayerState,
    released: bool,
) -> Option<Press> {
    match *slot {
        Some(BufferedAction::Throw { .. }) => None,
        Some(BufferedAction::Attack(press)) => {
            *slot = None;
            Some(press)
        }
        Some(BufferedAction::OnHit { press, serial }) => {
            if animation.is_active()
                && let Some(a) = previous.filter(|a| a.serial == serial)
                && let Some(at) =
                    hit_cancel(a, resolve(press, state, previous, released, true).style)
            {
                if animation.duration - animation.remaining + 1e-6 < at {
                    return None;
                }
                if a.connected {
                    *slot = None;
                    return Some(press);
                }
            }
            *slot = None;
            fresh
        }
        None => fresh,
    }
}

pub(super) fn ready(
    slot: &mut Option<BufferedAction>,
    press: Press,
    next: AttackAnimationStyle,
    previous: Option<&Action>,
    animation: &AttackAnimationState,
    max_buffer: f32,
) -> bool {
    let elapsed = animation.duration - animation.remaining;
    let frames = match animation.style {
        HeavyRefRow(_) | UltimateRefRow(_) | WeaponProjRefRow(_) | NinjutsuRefRow(_) => 8.,
        _ => 6.,
    };
    let window = max_buffer.min(frames / 60.) + 1e-6;
    if let Some(a) = previous {
        let hit = hit_cancel(a, next);
        let cancel = match (a.style, next) {
            (MobilityRefRow(1..=3), NinjutsuRefRow(4) | MobilityRefRow(4)) => Some(0.10),
            _ if a.connected => hit,
            _ => None,
        };
        if let Some(at) = cancel {
            if elapsed + 1e-6 >= at {
                return true;
            }
            *slot = Some(BufferedAction::Attack(press));
            return false;
        }
        if animation.remaining > window
            && hit.is_some_and(|at| elapsed < at && at - elapsed <= window)
        {
            *slot = Some(BufferedAction::OnHit {
                press,
                serial: a.serial,
            });
            return false;
        }
    }
    if animation.remaining <= window {
        *slot = Some(BufferedAction::Attack(press));
    }
    false
}

//! Breakwater Knight. Lock each target at the start of its tell. Only the
//! second phase chains moves, so the first cycle teaches each escape separately.
use super::*;
use bevy::sprite::Anchor;

pub const CENTER: f32 = 68.;
const FOAM: Color = Color::srgb_u8(146, 255, 254);
const EMBER: Color = Color::srgb_u8(255, 105, 66);
const GOLD: Color = Color::srgb_u8(255, 232, 157);

impl Duel {
    pub fn is_flood_tide(&self) -> bool {
        self.stage == Stage::DuskCoast && self.enraged
    }

    pub(super) fn recovery_time(&self) -> u16 {
        if self.stage != Stage::DuskCoast {
            RECOVERY
        } else if self.enraged {
            58
        } else {
            78
        }
    }

    pub(super) fn coast_round(&mut self, from: f32, target: f32, enraged: bool) {
        self.enraged = enraged;
        self.coast_origin = from;
        self.facing_left = target < from;
        match self.round % 3 {
            1 => self.dive(from, target),
            2 => self.start(
                Attack::HighTide,
                Rect::new(
                    self.arena.left,
                    self.arena.floor + 40.,
                    self.arena.right,
                    self.arena.floor + 128.,
                ),
                46,
                14,
            ),
            _ => {
                let direction = if self.facing_left { -1. } else { 1. };
                let to = (target + direction * 112.)
                    .clamp(self.arena.left + 56., self.arena.right - 56.);
                let end = to + direction * 104.;
                let floor = self.arena.floor;
                let area = Rect::new(from.min(end) - 24., floor, from.max(end) + 24., floor + 56.);
                self.start(
                    Attack::Rush { from, to },
                    area,
                    if enraged { 54 } else { TELL },
                    24,
                );
            }
        }
    }

    pub(super) fn dive(&mut self, from: f32, target: f32) {
        let to = target.clamp(self.arena.left + 70., self.arena.right - 70.);
        self.facing_left = to < from;
        let floor = self.arena.floor;
        let zone = Rect::new(to - 110., floor, to + 110., floor + 182.);
        self.start(
            Attack::Dive { from, to },
            zone,
            if self.enraged { 46 } else { 54 },
            10,
        );
    }

    pub(super) fn breakers(&mut self, from: f32) {
        let far = (from - self.arena.left).max(self.arena.right - from);
        let duration = (far / if self.enraged { 12. } else { 10. }).ceil() as u16 + 3;
        self.start(
            Attack::Breaker { from },
            self.arena.lane(false, 45.),
            30,
            duration,
        );
    }

    pub(super) fn wave(&self, s: Strike, from: f32, direction: f32) -> Rect {
        let travel = (self.tick - s.warning) as f32 * if self.enraged { 12. } else { 10. };
        let x = from + travel * direction;
        Rect::new(x - 30., self.arena.floor, x + 30., self.arena.floor + 45.)
    }

    pub(super) fn return_wave(&self) -> Option<Rect> {
        let Phase::Strike(s) = self.phase else {
            return None;
        };
        let Attack::Breaker { from } = s.attack else {
            return None;
        };
        (self.tick >= s.warning).then(|| self.wave(s, from, -1.))
    }

    pub(super) fn coast_pose(&self, strike: Strike) -> Vec2 {
        let y = self.arena.floor + CENTER;
        match strike.attack {
            Attack::Rush { .. } => Vec2::new(self.rush_x(strike), y),
            Attack::Dive { from, to } => {
                let t = (self.tick.saturating_sub(9) as f32 / (strike.warning - 9) as f32).min(1.);
                Vec2::new(from + (to - from) * t, y + 4. * t * (1. - t) * 207.)
            }
            Attack::Breaker { from } => Vec2::new(from, y),
            _ => Vec2::new(self.coast_origin, y),
        }
    }
}

// Artwork is packed around the actual silhouettes. Foot origins keep the
// knight planted as the scarf, stance and facing change between key poses.
const POSES: [([f32; 4], f32, f32); 6] = [
    ([45., 2., 495., 486.], 180., 470.),
    ([507., 22., 939., 486.], 698., 469.),
    ([941., 118., 1536., 486.], 1215., 469.),
    ([50., 490., 489., 991.], 197., 981.),
    ([494., 558., 1036., 1000.], 717., 982.),
    ([1072., 600., 1536., 1001.], 1240., 978.),
];

fn keyframe(duel: &Duel) -> usize {
    let Phase::Strike(s) = duel.phase else {
        return if duel.tick < duel.recovery_time() - 16 {
            5
        } else {
            0
        };
    };
    let t = duel.tick;
    match s.attack {
        Attack::Rush { .. } if t >= s.warning => 2,
        Attack::Rush { .. } if t < 9 || (duel.enraged && (23..32).contains(&t)) => 0,
        Attack::Dive { .. } if t >= s.warning => 4,
        Attack::Dive { .. } if t >= 9 => 3,
        Attack::Breaker { .. } => {
            if t < 17 {
                4
            } else {
                0
            }
        }
        Attack::HighTide if t >= s.warning => 2,
        Attack::HighTide if t < 26 => 0,
        _ => 1,
    }
}

pub fn animate(
    mut actors: Query<(&Duel, &EnemyState, &Transform, &mut Sprite, &mut Anchor)>,
    mut lines: Gizmos,
) {
    for (duel, enemy, pose, mut sprite, mut anchor) in &mut actors {
        if duel.stage != Stage::DuskCoast {
            continue;
        }
        if !enemy.is_alive {
            sprite.color = Color::NONE;
            continue;
        }
        let frame = keyframe(duel);
        let ([l, t, r, b], x, foot) = POSES[frame];
        let rect = Rect::new(l, t, r, b);
        let size = rect.size() * 0.39;
        sprite.rect = Some(rect);
        sprite.custom_size = Some(size);
        sprite.flip_x = !duel.facing_left;
        let dir = if duel.facing_left { -1. } else { 1. };
        anchor.0 = Vec2::new(
            ((x - l) / rect.width() - 0.5) * -dir,
            0.5 - (foot - t) / rect.height() + CENTER / size.y,
        );
        sprite.color = if duel.enraged {
            Color::srgb(1.0, 0.78, 0.71)
        } else {
            Color::WHITE
        };
        let at = pose.translation.truncate();
        let sea = Vec2::new(at.x, duel.arena.floor);
        let color = if duel.enraged { EMBER } else { FOAM };
        if duel.enraged {
            for i in 0..13 {
                let age = ((duel.tick as f32 * 0.023) + i as f32 * 0.39).fract();
                let p =
                    sea + Vec2::new((i as f32 * 8.41).cos() * 51. - dir * age * 27., age * 161.);
                lines.line_2d(p, p + Vec2::new(-dir * 2., 7.), EMBER.with_alpha(1. - age));
            }
        }
        let Phase::Strike(strike) = duel.phase else {
            // A shrinking gold arc shows exactly how long the opening lasts.
            let fraction = 1. - duel.tick as f32 / duel.recovery_time() as f32;
            for i in 0..(32. * fraction) as u32 {
                let a = i as f32 * std::f32::consts::TAU / 32.;
                lines.line_2d(
                    at + Vec2::from_angle(a) * 60.,
                    at + Vec2::from_angle(a + 0.15) * 60.,
                    GOLD,
                );
            }
            continue;
        };
        let progress = (duel.tick as f32 / strike.warning as f32).min(1.);
        let zone = strike.area;
        let bright = if progress > 0.8 { GOLD } else { color };
        match strike.attack {
            Attack::Rush { from, to } => {
                if progress < 1. {
                    let end = Vec2::new(to, sea.y + 6.);
                    let start = Vec2::new(from, end.y);
                    lines.line_2d(start, end, bright);
                    for i in 0..6 {
                        let tip = start.lerp(end, (progress + i as f32 / 6.).fract());
                        for y in [-4., 8.] {
                            lines.line_2d(tip, tip + Vec2::new(-dir * 10., y), bright);
                        }
                    }
                    lines.circle_2d(at, 78. * (1. - progress) + 12., bright);
                } else {
                    for i in 0..13 {
                        let p = sea + Vec2::new(dir * 50., 8. + i as f32 * 6.);
                        lines.line_2d(
                            p,
                            p - Vec2::new(dir * (90. + (i * 43 % 110) as f32), 12.),
                            color.with_alpha(0.78),
                        );
                    }
                }
            }
            Attack::Dive { to, .. } => {
                let target = Vec2::new(to, sea.y);
                for sign in [-1., 1.] {
                    let edge = target + Vec2::X * sign * 110.;
                    lines.line_2d(
                        edge,
                        edge + Vec2::Y * zone.height(),
                        bright.with_alpha(0.64),
                    );
                    lines.line_2d(edge, target, bright);
                    lines.circle_2d(
                        target + Vec2::new(sign * 110. * (1. - progress), 14.),
                        9.,
                        GOLD,
                    );
                }
                if progress == 1. {
                    let f = (duel.tick - strike.warning) as f32 / strike.active as f32;
                    for i in -12..=12 {
                        let d = Vec2::new(i as f32 * 9., 50. + (i * i * 47 % 121) as f32);
                        lines.line_2d(target + d * f, target + d * (0.45 + f * 0.55), color);
                    }
                }
            }
            Attack::Breaker { from } => {
                for sign in [-1., 1.] {
                    let center = if progress < 1. {
                        Vec2::new(from + sign * (1. - progress) * 70., sea.y + 20.)
                    } else {
                        duel.wave(strike, from, sign).center()
                    };
                    if !(duel.arena.left - 30. ..=duel.arena.right + 30.).contains(&center.x) {
                        continue;
                    }
                    for i in 0..9 {
                        let a = i as f32 * 0.12;
                        let crest = center + Vec2::new(sign * (20. - 40. * a), 24. * (1. - a * a));
                        lines.line_2d(
                            crest,
                            center + Vec2::new(sign * (14. - 62. * a), -20.),
                            color,
                        );
                        lines.line_2d(crest, crest + Vec2::new(7. * sign, 3.), Color::WHITE);
                    }
                }
            }
            Attack::HighTide => {
                for y in [zone.min.y, zone.max.y] {
                    lines.line_2d(Vec2::new(zone.min.x, y), Vec2::new(zone.max.x, y), bright);
                }
                for i in 0..22 {
                    let x = zone.min.x
                        + ((i as f32 / 22. + progress * dir).rem_euclid(1.)) * zone.width();
                    let y = zone.min.y + (i * 31 % 84) as f32;
                    let p = Vec2::new(x, y);
                    lines.line_2d(
                        p,
                        p - Vec2::X * dir * if progress < 1. { 16. } else { 132. },
                        bright,
                    );
                }
            }
            _ => {}
        }
    }
}

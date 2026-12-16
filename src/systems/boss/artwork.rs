//! The exported poses have irregular gutters. Store each body pivot separately
//! from its silhouette so that extending an arm never moves the actor's feet.
use super::*;
use bevy::sprite::Anchor;

pub fn costume(
    assets: &AssetServer,
    stage: Stage,
    part: BossPart,
    arena: Arena,
    position: &mut Vec3,
) -> (Sprite, CollisionBox) {
    if part == BossPart::Ward {
        position.y += 13.;
        let mut sprite = Sprite::from_image(assets.load("images/bosses/wards.png"));
        sprite.rect = Some(match stage {
            Stage::TidalStation => Rect::new(0., 0., 724., 724.),
            Stage::SkyCityOfWinds => Rect::new(724., 0., 1448., 724.),
            _ => Rect::new(1448., 0., 2172., 724.),
        });
        sprite.custom_size = Some(Vec2::splat(60.));
        return (sprite, CollisionBox::new(Vec2::splat(52.)));
    }
    let (path, height, body) = match stage {
        Stage::DuskCoast => ("breakwater", coast::CENTER, Vec2::new(82., 135.)),
        Stage::TidalStation => ("weaver", 96. + 61., Vec2::new(88., 110.)),
        Stage::RedCanyon => ("sunfall", 192., Vec2::new(95., 72.)),
        Stage::SkyCityOfWinds => ("giant", 82., Vec2::new(124., 164.)),
        Stage::MoonCity => ("eclipse", 63., Vec2::new(66., 126.)),
        Stage::InvertedHarbor => ("undertow", 96. + 65., Vec2::new(88., 110.)),
    };
    position.y = arena.floor + height;
    (
        Sprite::from_image(assets.load(format!("images/bosses/{path}.png"))),
        CollisionBox::new(body),
    )
}

// Left, top, right, bottom, horizontal pivot, baseline.
type Pose = [u16; 6];
const WEAVER: [Pose; 6] = [
    [40, 4, 435, 477, 250, 469],
    [507, 41, 910, 467, 717, 459],
    [911, 42, 1517, 460, 1320, 452],
    [28, 488, 425, 997, 223, 989],
    [458, 557, 995, 986, 725, 978],
    [1085, 587, 1500, 982, 1280, 974],
];
const SUNFALL: [Pose; 6] = [
    [15, 48, 505, 487, 203, 382],
    [522, 129, 945, 472, 713, 344],
    [982, 5, 1525, 497, 1238, 387],
    [22, 504, 485, 1015, 203, 847],
    [516, 532, 1004, 985, 655, 950],
    [1008, 666, 1524, 934, 1219, 909],
];
const GIANT: [Pose; 6] = [
    [25, 9, 479, 455, 252, 447],
    [548, 71, 966, 451, 759, 443],
    [968, 68, 1534, 450, 1325, 442],
    [40, 499, 458, 990, 245, 982],
    [496, 575, 992, 998, 798, 990],
    [1034, 610, 1510, 990, 1290, 982],
];
const ECLIPSE: [Pose; 6] = [
    [74, 17, 473, 473, 249, 465],
    [521, 130, 965, 458, 746, 450],
    [977, 137, 1520, 460, 1282, 452],
    [63, 507, 480, 974, 247, 966],
    [520, 574, 992, 973, 747, 965],
    [1043, 685, 1534, 965, 1279, 957],
];
const UNDERTOW: [Pose; 6] = [
    [39, 0, 476, 502, 217, 442],
    [571, 43, 952, 499, 731, 444],
    [984, 38, 1526, 497, 1258, 440],
    [11, 506, 462, 1020, 222, 959],
    [490, 541, 1019, 1001, 790, 941],
    [1081, 560, 1496, 1004, 1257, 949],
];

fn frame(duel: &Duel) -> usize {
    let Phase::Strike(s) = duel.phase else {
        return if duel.vulnerable() && duel.tick < duel.recovery_time() - 12 {
            5
        } else {
            0
        };
    };
    let alternate = matches!(
        s.attack,
        Attack::Swarm | Attack::Ring(1 | 3) | Attack::Quake | Attack::Pursuit | Attack::Echo
    );
    if duel.tick >= s.warning {
        return if alternate { 4 } else { 2 };
    }
    if duel.tick < s.warning / 4 {
        0
    } else if alternate {
        3
    } else {
        1
    }
}

pub(super) fn animate(duel: &Duel, sprite: &mut Sprite, anchor: &mut Anchor) {
    let (poses, scale, height) = match duel.stage {
        Stage::TidalStation => (&WEAVER, 0.33, 61.),
        Stage::RedCanyon => (&SUNFALL, 0.42, 36.),
        Stage::SkyCityOfWinds => (&GIANT, 0.46, 82.),
        Stage::MoonCity => (&ECLIPSE, 0.37, 63.),
        Stage::InvertedHarbor => (&UNDERTOW, 0.38, 55.),
        Stage::DuskCoast => return,
    };
    let [l, t, r, b, x, foot] = poses[frame(duel)].map(f32::from);
    let rect = Rect::new(l, t, r, b);
    sprite.rect = Some(rect);
    sprite.custom_size = Some(rect.size() * scale);
    sprite.flip_x = !duel.facing_left;
    anchor.0 = Vec2::new(
        ((x - l) / rect.width() - 0.5) * if sprite.flip_x { -1. } else { 1. },
        0.5 - (foot - t - height / scale) / rect.height(),
    );
    sprite.color = if duel.enraged && !duel.vulnerable() {
        Color::srgb(1.0, 0.78, 0.8)
    } else {
        Color::WHITE
    };
}

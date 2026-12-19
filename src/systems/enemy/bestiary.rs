//! Each family defines its silhouette, physical footprint and action cadence.
//! AI and telegraphs share the same dash distance and locked volley angles.
use super::*;
use bevy::sprite::Anchor;

pub(super) fn angles(member: Option<&SkyEncounterEnemy>) -> &'static [f32] {
    let Some(member) = member.filter(|m| m.arena >= 4) else {
        return &[0.];
    };
    match member.stage {
        Stage::DuskCoast => &[0.],
        Stage::TidalStation => &[-0.23, 0.23],
        Stage::RedCanyon => &[0., -0.38, 0.38],
        Stage::SkyCityOfWinds => &[0., -0.27, 0.27],
        Stage::MoonCity => &[0., -0.15, 0.15],
        Stage::InvertedHarbor => &[-0.42, -0.14, 0.14, 0.42],
    }
}

pub(super) struct Dash {
    pub warning: f32,
    pub duration: f32,
    pub multiplier: f32,
    pub cooldown: f32,
    pub recovery: f32,
}

// Inclusive origin in image pixels after the exclusive source rectangle.
// Ground actors use a sole pivot, flyers use the thorax.
pub(super) struct Skin {
    pub(super) frames: [[u16; 6]; 4],
    pub(super) scale: f32,
    pub(super) body: Vec2,
    pub(super) cadence: f32,
}
impl From<SkyEnemyKind> for EnemyType {
    fn from(kind: SkyEnemyKind) -> Self {
        match kind {
            SkyEnemyKind::Slime => Self::Slime,
            SkyEnemyKind::Familiar => Self::Familiar,
            SkyEnemyKind::HeroicSpirit => Self::EnemyHeroicSpirit,
        }
    }
}

impl EnemyType {
    pub(super) fn dash(
        self,
        tuning: &EnemyDirectorTuning,
        member: Option<&SkyEncounterEnemy>,
    ) -> Option<Dash> {
        let shield = &tuning.heroic_spirit_behavior;
        let stage = member.map(|m| m.stage);
        let mut dash = match self {
            Self::Slime => Some(Dash {
                warning: 0.30,
                duration: if stage == Some(Stage::TidalStation) {
                    0.44
                } else {
                    0.32
                },
                multiplier: tuning.slime_behavior.burst_speed_multiplier.max(1.) * 1.8,
                cooldown: tuning.slime_behavior.burst_cooldown_secs.max(0.75),
                recovery: 0.25,
            }),
            Self::EnemyHeroicSpirit => Some(Dash {
                warning: shield
                    .dash_charge_secs
                    .max(if member.is_some() { 0.38 } else { 0.05 }),
                duration: shield.dash_active_secs.max(0.08),
                multiplier: shield.dash_speed_multiplier.max(1.2)
                    * if stage == Some(Stage::MoonCity) {
                        1.25
                    } else {
                        1.
                    },
                cooldown: shield.dash_cooldown_secs.max(0.6),
                recovery: 0.36,
            }),
            Self::Familiar => None,
        }?;
        // Telegraph and physics share the same range, including these variants.
        match (stage.unwrap_or(Stage::DuskCoast), self) {
            (Stage::RedCanyon, Self::Slime) => {
                dash.warning = 0.41;
                dash.multiplier *= 1.4;
            }
            (Stage::TidalStation, Self::EnemyHeroicSpirit) => {
                dash.warning = 0.6;
                dash.recovery = 0.58;
                dash.duration = 0.33;
            }
            (Stage::SkyCityOfWinds, Self::Slime) => {
                dash.warning = 0.39;
                dash.duration = 0.5;
            }
            (Stage::MoonCity, Self::Slime) => {
                dash.duration = 0.25;
                dash.multiplier *= 1.52;
                dash.cooldown = 0.88;
            }
            (Stage::InvertedHarbor, Self::EnemyHeroicSpirit) => {
                dash.warning = 0.54;
                dash.duration = 0.36;
                dash.cooldown = 1.32;
            }
            _ => (),
        }
        Some(dash)
    }
    pub(super) fn skin(self) -> Skin {
        match self {
            Self::Slime => Skin {
                frames: [
                    [51, 92, 323, 267, 185, 260],
                    [402, 92, 693, 267, 541, 260],
                    [764, 64, 1023, 265, 889, 259],
                    [1082, 89, 1423, 264, 1250, 258],
                ],
                scale: 0.225,
                body: Vec2::new(46., 32.),
                cadence: 7.,
            },
            Self::Familiar => Skin {
                frames: [
                    [65, 338, 322, 643, 144, 530],
                    [384, 443, 719, 636, 473, 520],
                    [763, 303, 1046, 641, 844, 530],
                    [1050, 375, 1428, 612, 1181, 537],
                ],
                scale: 0.25,
                body: Vec2::new(48., 32.),
                cadence: 10.,
            },
            Self::EnemyHeroicSpirit => Skin {
                frames: [
                    [65, 662, 304, 1018, 139, 1012],
                    [346, 667, 643, 1014, 450, 1008],
                    [674, 657, 983, 1018, 804, 1012],
                    [984, 707, 1431, 1015, 1212, 1009],
                ],
                scale: 0.30,
                body: Vec2::new(44., 80.),
                cadence: 5.5,
            },
        }
    }
    pub(crate) fn footprint(self) -> Vec2 {
        self.skin().body
    }
    pub(super) fn sprite(self, assets: &AssetServer) -> Sprite {
        let mut sprite = Sprite::from_image(assets.load("images/levels/bestiary.png"));
        self.skin().pose(&mut sprite, &mut Anchor::default(), 0, 0.);
        sprite
    }
}

impl Skin {
    fn pose(&self, sprite: &mut Sprite, anchor: &mut Anchor, index: usize, ground_offset: f32) {
        let [l, t, r, b, x, y] = self.frames[index].map(f32::from);
        let rect = Rect::new(l, t, r, b);
        let size = rect.size() * self.scale;
        sprite.rect = Some(rect);
        sprite.custom_size = Some(size);
        anchor.0 = Vec2::new(
            ((x - l) / rect.width() - 0.5) * if sprite.flip_x { -1. } else { 1. },
            0.5 - (y - t) / rect.height() + ground_offset / size.y,
        );
    }
}

type Actors<'w, 's> = Query<
    'w,
    's,
    (
        &'static EnemyType,
        &'static EnemyState,
        &'static Transform,
        &'static mut Sprite,
        &'static mut Anchor,
        Option<&'static SkyEncounterEnemy>,
    ),
    OrdinaryEnemy,
>;

pub fn update_enemy_telegraph_visuals(
    mut actors: Actors,
    art: Option<Res<crate::systems::tide::Art>>,
    tuning: Option<Res<GameplayTuning>>,
    time: Res<Time>,
    mut lines: Gizmos,
) {
    let defaults = GameplayTuning::default();
    let tuning = &tuning.as_deref().unwrap_or(&defaults).enemies;
    let gold = Color::srgb_u8(255, 211, 90);
    for (kind, state, pose, mut sprite, mut anchor, member) in &mut actors {
        let skin = if let (Some(member), Some(art)) = (member, art.as_deref()) {
            if sprite.image != art.folk {
                sprite.image = art.folk.clone();
            }
            super::folk::costume(member.stage, *kind)
        } else {
            kind.skin()
        };
        let flying = *kind == EnemyType::Familiar;
        let at = pose.translation.truncate();
        let phase = state.phase();
        sprite.color = Color::WHITE;
        let mut direction = state.move_direction;
        let index = match phase {
            EnemyPhase::Patrol => {
                ((time.elapsed_secs() * skin.cadence + state.hover_phase) as usize) % 2
            }
            EnemyPhase::Windup => {
                let left = state.dash_charge_timer.max(state.ranged_windup_timer);
                let progress = 1. - (left / state.warning_duration.max(0.01)).clamp(0., 1.);
                let accent = if flying {
                    Color::srgb_u8(236, 144, 255)
                } else {
                    gold
                };
                sprite.color = Color::srgb(1., 1. - 0.24 * progress, 1. - 0.44 * progress);
                lines.circle_2d(at, 13. + (1. - progress) * 23., accent);
                if flying {
                    direction = state.ranged_shot_direction.x;
                    for angle in angles(member) {
                        let axis = Vec2::from_angle(*angle).rotate(state.ranged_shot_direction);
                        for i in 1..=6 {
                            let p = at + axis * (i as f32 * 28.);
                            lines.line_2d(p, p + axis * 17., accent);
                        }
                    }
                } else if let Some(dash) = kind.dash(tuning, member) {
                    direction = state.dash_direction;
                    let (l, r) = state.patrol_world_bounds();
                    let x = at.x + direction * state.base_speed * dash.multiplier * dash.duration;
                    let x = if member.is_some() { x.clamp(l, r) } else { x };
                    let base = at - Vec2::Y * (skin.body.y * 0.5 - 5.);
                    let tip = Vec2::new(x + direction * skin.body.x * 0.5, base.y);
                    lines.line_2d(base, tip, accent);
                    for dy in [-5., 5.] {
                        lines.line_2d(tip, tip + Vec2::new(-direction * 10., dy), Color::WHITE);
                    }
                }
                2
            }
            EnemyPhase::Strike => {
                if !flying {
                    direction = state.dash_direction;
                    for i in 0..4 {
                        let p = at + Vec2::Y * (i as f32 - 1.5) * 7.;
                        lines.line_2d(
                            p,
                            p - Vec2::X * direction * (30. + i as f32 * 6.),
                            gold.with_alpha(0.75),
                        );
                    }
                }
                3
            }
            EnemyPhase::Stagger => {
                sprite.color = Color::srgb(1., 0.46, 0.39);
                1
            }
            EnemyPhase::Recover => {
                sprite.color = Color::srgb(0.72, 0.78, 0.95);
                0
            }
            EnemyPhase::Defeated => {
                sprite.color =
                    Color::srgba(0.58, 0.45, 0.64, (1. - state.death_age / 0.38).max(0.));
                1
            }
        };
        sprite.flip_x = direction > 0.;
        skin.pose(
            &mut sprite,
            &mut anchor,
            index,
            if flying { 0. } else { skin.body.y * 0.5 },
        );
    }
}

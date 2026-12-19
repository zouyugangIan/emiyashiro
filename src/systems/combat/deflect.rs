//! A light opener turns one incoming bolt around. The other bolts in a
//! spread stay live, even on the simulation step that catches the first.
use super::{EnemyProjectile, HitStopState, KnifeSlash, action::Action, trails::Trail};
use crate::{
    components::*,
    systems::{bow, collision::CollisionBox, tide::Tide},
};
use bevy::prelude::*;

const SPEED: f32 = 560.;
const DAMAGE: i32 = 6;

type Blades<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static CollisionBox,
        &'static mut Trail,
    ),
    With<KnifeSlash>,
>;
type Bolts<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static Velocity,
        &'static CollisionBox,
    ),
    With<EnemyProjectile>,
>;

pub fn deflect_bolt(
    mut commands: Commands,
    mut players: Query<(&Transform, &AttackAnimationState, &mut Action), With<Player>>,
    mut blades: Blades,
    bolts: Bolts,
    mut stop: ResMut<HitStopState>,
    mut tide: ResMut<Tide>,
) {
    use AttackAnimationStyle::{AirComboRow, GroundLightRow};
    if bolts.is_empty() {
        return;
    }
    for (pose, body, mut blade) in &mut blades {
        if blade.deflected || !matches!(blade.style, GroundLightRow(1) | AirComboRow(1)) {
            continue;
        }
        let Ok((player, animation, mut action)) = players.get_mut(blade.owner) else {
            continue;
        };
        if action.serial != blade.serial || animation.trigger_serial != blade.serial {
            continue;
        }
        let area = body.world_bounds(pose.translation);
        let origin = player.translation.truncate();
        let closest = bolts
            .iter()
            .filter_map(|(id, at, velocity, hitbox)| {
                let delta = at.translation.truncate() - origin;
                let incoming = Vec2::new(velocity.x, velocity.y);
                if delta.x * blade.facing <= 0.
                    || incoming.x * blade.facing >= 0.
                    || delta.dot(incoming) >= 0.
                    || area
                        .intersect(hitbox.world_bounds(at.translation))
                        .is_empty()
                {
                    return None;
                }
                Some((
                    delta.length_squared(),
                    id,
                    at.translation,
                    -incoming.normalize(),
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, id, at, axis)) = closest else {
            continue;
        };
        blade.deflected = true;
        blade.color = bow::GOLD;
        action.connected = true;
        // Keep the original collider and the exact incoming line. The ordinary
        // friendly projectile pipeline owns damage, boss guard and cleanup.
        commands.entity(id).remove::<EnemyProjectile>().insert((
            Projectile,
            ProjectileData::new(DAMAGE, SPEED, 1.1),
            Velocity::new(axis.x * SPEED, axis.y * SPEED),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_z(axis.to_angle())),
            Sprite::from_color(Color::WHITE, Vec2::new(19., 5.)),
            children![
                (
                    Sprite::from_color(bow::GOLD, Vec2::new(38., 10.)),
                    Transform::from_xyz(-9., 0., -0.02)
                ),
                (
                    Sprite::from_color(bow::GOLD.with_alpha(0.6), Vec2::new(46., 3.)),
                    Transform::from_xyz(-35., 0., -0.01)
                ),
            ],
        ));
        bow::flash(&mut commands, at, 46., bow::GOLD);
        commands.spawn(AudioTrigger::new(SoundType::Guard));
        stop.trigger(3. / 60., 0.1);
        tide.say("Deflected   /   Follow up with an attack");
    }
}

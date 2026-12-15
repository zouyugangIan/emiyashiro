//! 碰撞检测系统
//!
//! 包含游戏中所有的碰撞检测逻辑，提供精确和高效的碰撞处理。

use crate::{components::*, resources::*};
use bevy::prelude::*;

type GroundCollisionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static CollisionBox,
        Option<&'static SkyMergedCollider>,
        Has<SkyCombatGate>,
    ),
    (With<Ground>, Without<Player>),
>;
type PlayerCollisionQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Velocity,
        &'static mut PlayerState,
        &'static CollisionBox,
        Option<&'static LedgeTraversal>,
        Option<&'static mut SkyMotion>,
    ),
    With<Player>,
>;

/// 碰撞检测结果
#[derive(Debug, Clone)]
pub struct CollisionResult {
    /// 是否发生碰撞
    pub collided: bool,
    /// 碰撞点
    pub contact_point: Vec2,
    /// 碰撞法向量
    pub normal: Vec2,
    /// 穿透深度
    pub penetration: f32,
}

impl Default for CollisionResult {
    fn default() -> Self {
        Self {
            collided: false,
            contact_point: Vec2::ZERO,
            normal: Vec2::ZERO,
            penetration: 0.0,
        }
    }
}

/// 碰撞盒组件
///
/// 定义实体的碰撞边界。
#[derive(Component, Debug, Clone)]
pub struct CollisionBox {
    /// 碰撞盒的大小
    pub size: Vec2,
    /// 相对于实体中心的偏移
    pub offset: Vec2,
    /// 是否为触发器（不阻挡移动，只检测碰撞）
    pub is_trigger: bool,
}

impl CollisionBox {
    /// 创建新的碰撞盒
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            offset: Vec2::ZERO,
            is_trigger: false,
        }
    }

    /// 创建触发器碰撞盒
    pub fn trigger(size: Vec2) -> Self {
        Self {
            size,
            offset: Vec2::ZERO,
            is_trigger: true,
        }
    }

    /// 设置偏移
    pub fn with_offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// 获取世界空间中的碰撞盒
    pub fn world_bounds(&self, position: Vec3) -> Rect {
        let center = Vec2::new(position.x, position.y) + self.offset;

        Rect::from_center_size(center, self.size)
    }
}

/// 碰撞检测系统
///
/// 检测玩家与地面和其他物体的碰撞。
pub fn collision_detection_system(
    mut player_query: PlayerCollisionQuery,
    ground_query: GroundCollisionQuery,
    sky_level: Option<Res<crate::components::SkyLevelRuntime>>,
) {
    let Ok((mut transform, mut velocity, mut state, body, traversal, mut motion)) =
        player_query.single_mut()
    else {
        return;
    };
    if traversal.is_some_and(LedgeTraversal::is_active) {
        state.is_grounded = false;
        if let Some(m) = motion.as_deref_mut() {
            *m = default();
        }
        return;
    }
    let mut bounds = body.world_bounds(transform.translation);
    let mut grounded = false;
    // Gates and legacy solid walls are the only full AABBs.
    for (pose, collider, surface, gate) in &ground_query {
        if collider.is_trigger || surface.is_some() {
            continue;
        }
        let mut wall = collider.world_bounds(pose.translation);
        if gate {
            // A closed gate seals the entire vertical route, including a wind
            // launch above the artwork. Its base must not push feet underground.
            wall.min.y = SKY_LEVEL_KILL_Y;
            wall.max.y = SKY_LEVEL_HEIGHT;
        }
        let hit = check_aabb_collision(&bounds, &wall);
        if hit.collided {
            resolve_collision(&mut transform, &mut velocity, &hit);
            bounds = body.world_bounds(transform.translation);
            grounded |= hit.normal.y > 0.5;
        }
    }

    // Sweep feet from the previous step. Only the highest crossed surface wins,
    // independent of ECS iteration order, including at tile seams.
    let previous = motion
        .as_deref()
        .and_then(|m| m.previous_feet)
        .unwrap_or(bounds.min.y);
    let mut landing: Option<(f32, bool)> = None;
    if velocity.y <= 0.0 {
        for (pose, collider, surface, _) in &ground_query {
            let Some(surface) = surface else { continue };
            let platform = collider.world_bounds(pose.translation);
            let top = platform.max.y;
            if bounds.max.x > platform.min.x + 3.0
                && bounds.min.x < platform.max.x - 3.0
                && previous >= top - 0.5
                && bounds.min.y <= top + 0.5
                && landing.is_none_or(|(height, _)| top > height)
            {
                landing = Some((top, surface.can_drop));
            }
        }
    }
    if let Some((top, _)) = landing {
        transform.translation.y += top - bounds.min.y;
        velocity.y = 0.0;
        grounded = true;
    }
    if let Some(mut motion) = motion {
        motion.can_drop = landing.is_some_and(|(_, drop)| drop);
        motion.previous_feet = None;
    }
    let near_ground = !sky_level.as_deref().is_some_and(|level| level.active)
        && transform.translation.y <= GameConfig::GROUND_LEVEL + 2.0;
    state.is_grounded = grounded || near_ground;
}

/// AABB（轴对齐包围盒）碰撞检测
///
/// 检测两个矩形是否碰撞。
fn check_aabb_collision(rect1: &Rect, rect2: &Rect) -> CollisionResult {
    let mut result = CollisionResult::default();

    // 检查是否重叠
    if rect1.max.x < rect2.min.x
        || rect1.min.x > rect2.max.x
        || rect1.max.y < rect2.min.y
        || rect1.min.y > rect2.max.y
    {
        return result; // 没有碰撞
    }

    result.collided = true;

    // 计算重叠区域
    let overlap_x = (rect1.max.x - rect2.min.x).min(rect2.max.x - rect1.min.x);
    let overlap_y = (rect1.max.y - rect2.min.y).min(rect2.max.y - rect1.min.y);

    // 确定碰撞方向（最小穿透方向）
    if overlap_x < overlap_y {
        // 水平碰撞
        result.penetration = overlap_x;
        result.normal = if rect1.center().x < rect2.center().x {
            Vec2::new(-1.0, 0.0) // 从右侧碰撞
        } else {
            Vec2::new(1.0, 0.0) // 从左侧碰撞
        };
        result.contact_point = Vec2::new(
            if rect1.center().x < rect2.center().x {
                rect2.min.x
            } else {
                rect2.max.x
            },
            rect1.center().y,
        );
    } else {
        // 垂直碰撞
        result.penetration = overlap_y;
        result.normal = if rect1.center().y < rect2.center().y {
            Vec2::new(0.0, -1.0) // 从上方碰撞
        } else {
            Vec2::new(0.0, 1.0) // 从下方碰撞
        };
        result.contact_point = Vec2::new(
            rect1.center().x,
            if rect1.center().y < rect2.center().y {
                rect2.min.y
            } else {
                rect2.max.y
            },
        );
    }

    result
}

/// 解决碰撞
///
/// 根据碰撞结果调整实体位置和速度。
fn resolve_collision(
    transform: &mut Transform,
    velocity: &mut Velocity,
    collision: &CollisionResult,
) {
    // 移动实体出碰撞区域
    let separation = collision.normal * collision.penetration;
    transform.translation.x += separation.x;
    transform.translation.y += separation.y;

    // 调整速度（移除朝向碰撞面的速度分量）
    let velocity_dot_normal = velocity.x * collision.normal.x + velocity.y * collision.normal.y;

    if velocity_dot_normal < 0.0 {
        velocity.x -= velocity_dot_normal * collision.normal.x;
        velocity.y -= velocity_dot_normal * collision.normal.y;
    }
}

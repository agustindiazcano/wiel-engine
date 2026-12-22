use crate::engine::types::InstanceRaw;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};

/// 3D rigid transform with non-uniform scale.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn new(position: Vec3, rotation: Quat, scale: Vec3) -> Self {
        Self {
            position,
            rotation,
            scale,
        }
    }

    pub fn from_pos(position: Vec3) -> Self {
        Self {
            position,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn from_pos_yaw(position: Vec3, yaw: f32) -> Self {
        Self {
            position,
            rotation: Quat::from_rotation_y(yaw),
            scale: Vec3::ONE,
        }
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }

    pub fn to_instance(&self, color: [f32; 4]) -> InstanceRaw {
        InstanceRaw::new(self.to_matrix(), color)
    }
}

/// Axis-aligned bounding box in world space.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_center_half(center: Vec3, half: Vec3) -> Self {
        Self {
            min: center - half,
            max: center + half,
        }
    }

    /// Tests whether a circle on the XZ plane intersects this AABB's XZ footprint.
    pub fn intersects_circle_xz(&self, pos: Vec2, radius: f32) -> bool {
        let closest = Vec2::new(
            pos.x.clamp(self.min.x, self.max.x),
            pos.y.clamp(self.min.z, self.max.z),
        );
        pos.distance_squared(closest) <= radius * radius
    }

    /// Pushes a circle on the XZ plane out of this AABB cleanly.
    /// Returns the original position if there is no overlap.
    pub fn resolve_circle_xz(&self, pos: Vec2, radius: f32) -> Vec2 {
        let closest = Vec2::new(
            pos.x.clamp(self.min.x, self.max.x),
            pos.y.clamp(self.min.z, self.max.z),
        );
        let delta = pos - closest;
        let dist_sq = delta.length_squared();

        if dist_sq > 1e-10 {
            if dist_sq < radius * radius {
                let dist = dist_sq.sqrt();
                closest + (delta / dist) * radius
            } else {
                pos
            }
        } else {
            // Center is inside (or exactly on the boundary of) the AABB.
            // Push out along the nearest face.
            let pen_left = pos.x - self.min.x;
            let pen_right = self.max.x - pos.x;
            let pen_back = pos.y - self.min.z;
            let pen_front = self.max.z - pos.y;

            let min_pen = pen_left.min(pen_right).min(pen_back).min(pen_front);
            if min_pen == pen_left {
                Vec2::new(self.min.x - radius, pos.y)
            } else if min_pen == pen_right {
                Vec2::new(self.max.x + radius, pos.y)
            } else if min_pen == pen_back {
                Vec2::new(pos.x, self.min.z - radius)
            } else {
                Vec2::new(pos.x, self.max.z + radius)
            }
        }
    }

    /// Slab intersection test for a 2D line segment on the XZ plane.
    /// Returns the earliest hit parameter `t` in `0.0..=1.0`, if any.
    pub fn intersect_segment_xz(&self, a: Vec2, b: Vec2) -> Option<f32> {
        let d = b - a;
        let mut tmin = 0.0_f32;
        let mut tmax = 1.0_f32;

        // X slab
        if d.x.abs() < 1e-8 {
            if a.x < self.min.x || a.x > self.max.x {
                return None;
            }
        } else {
            let inv_d = 1.0 / d.x;
            let mut t1 = (self.min.x - a.x) * inv_d;
            let mut t2 = (self.max.x - a.x) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        // Z slab (stored in Vec2::y)
        if d.y.abs() < 1e-8 {
            if a.y < self.min.z || a.y > self.max.z {
                return None;
            }
        } else {
            let inv_d = 1.0 / d.y;
            let mut t1 = (self.min.z - a.y) * inv_d;
            let mut t2 = (self.max.z - a.y) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        Some(tmin)
    }
}

/// 3D ray with origin and direction.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    /// Intersects this ray with the horizontal plane `Y = y`.
    /// Returns `None` if parallel or if the intersection lies behind the ray origin.
    pub fn intersect_ground_y(&self, y: f32) -> Option<Vec3> {
        if self.dir.y.abs() < 1e-6 {
            return None;
        }
        let t = (y - self.origin.y) / self.dir.y;
        if t < 0.0 {
            return None;
        }
        Some(self.origin + self.dir * t)
    }
}

/// View frustum with six inward-facing normalized planes `(nx, ny, nz, d)`.
/// Extracted using Gribb/Hartmann for wgpu's `[0, 1]` clip-space Z range.
#[derive(Copy, Clone, Debug)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);

        let raw = [
            r3 + r0, // Left:   x >= -w
            r3 - r0, // Right:  x <=  w
            r3 + r1, // Bottom: y >= -w
            r3 - r1, // Top:    y <=  w
            r2,      // Near:   z >=  0  (wgpu depth 0..1)
            r3 - r2, // Far:    z <=  w
        ];

        let mut planes = [Vec4::ZERO; 6];
        for (dst, p) in planes.iter_mut().zip(raw.iter()) {
            let len = p.truncate().length();
            *dst = if len > 1e-8 { *p / len } else { *p };
        }

        Self { planes }
    }

    /// Returns `true` if a bounding sphere intersects or lies inside the frustum.
    pub fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        for plane in &self.planes {
            let dist = plane.truncate().dot(center) + plane.w;
            if dist < -radius {
                return false;
            }
        }
        true
    }

    /// `false` only if the capsule of `radius` around segment `a`-`b` is outside one of the planes.
    pub fn intersects_capsule(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        self.planes.iter().all(|plane| plane.truncate().dot(a).max(plane.truncate().dot(b)) + plane.w >= -radius)
    }
}

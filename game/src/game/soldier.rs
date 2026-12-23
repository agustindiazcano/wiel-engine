//! Articulated marine shared by the player, the allied squad and the first-person arms.
//! Feet are auto-grounded, and both hands are solved onto the weapon with two-bone IK.

use glam::{Mat3, Mat4, Quat, Vec3};

use toaster_engine::characters::{Frame, BONES};
use crate::game::models::soldier::{BOOT, FOREARM, PALM, SHIN, THIGH, UPPER_ARM};
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::content::CharacterId;
use crate::game::weapons::WeaponKind;

const HIP_HEIGHT: f32 = THIGH + SHIN + BOOT;
/// Bladed stance: the support (left, +X) shoulder leads.
const TORSO_YAW: f32 = -0.42;
/// Joint offsets of the procedural soldier; textured characters bring their own.
const FRAME: Frame = Frame { shoulder: Vec3::new(0.200, 0.435, -0.005), neck: Vec3::new(0.0, 0.565, 0.010) };
const CULL_RADIUS: f32 = 1.35;

/// Which set of body meshes a soldier wears. All outfits share one skeleton.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outfit {
    Marine,
    /// Police tactical officer in navy uniform.
    Officer,
    // Civilians of the refinery.
    ScientistM,
    ScientistF,
    Worker,
    /// Enemy soldier in olive drab.
    Garrison,
}

impl Outfit {
    /// Textured model of this outfit.
    fn character(self) -> CharacterId {
        match self {
            Self::Marine => CharacterId::Marine,
            Self::Officer => CharacterId::Officer,
            Self::ScientistM => CharacterId::ScientistM,
            Self::ScientistF => CharacterId::ScientistF,
            Self::Worker => CharacterId::Worker,
            Self::Garrison => CharacterId::Garrison,
        }
    }

    /// Body, face and helmet.
    fn torso(self) -> [MeshId; 3] {
        match self {
            Self::Officer => [MeshId::OfficerBody, MeshId::OfficerFace, MeshId::OfficerHelmet],
            // Civilians only have textured models: without BC textures they borrow the marine.
            _ => [MeshId::HumanoidBody, MeshId::HumanoidFace, MeshId::HumanoidHead],
        }
    }

    /// Left thigh, left shin, right thigh, right shin.
    fn legs(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerThighL, MeshId::OfficerShin, MeshId::OfficerThighR, MeshId::OfficerShin],
            _ => [MeshId::HumanoidThigh, MeshId::HumanoidShin, MeshId::HumanoidThigh, MeshId::HumanoidShin],
        }
    }

    /// Right upper arm, right forearm, left upper arm, left forearm.
    fn arms(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerUpperArmR, MeshId::OfficerForearmR, MeshId::OfficerUpperArmL, MeshId::OfficerForearmL],
            _ => [MeshId::HumanoidUpperArm, MeshId::HumanoidForearmR, MeshId::HumanoidUpperArm, MeshId::HumanoidForearm],
        }
    }

    /// Weapon model: the officer carries a black carbine as the assault rifle.
    pub fn weapon(self, weapon: WeaponKind) -> MeshId {
        match (self, weapon) {
            (Self::Officer, WeaponKind::AssaultRifle) => MeshId::WeaponCarbine,
            _ => weapon.mesh(),
        }
    }

    /// Same as `arms`, with open hands where the outfit has them.
    fn bind_arms(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerUpperArmR, MeshId::OfficerForearmOpenR, MeshId::OfficerUpperArmL, MeshId::OfficerForearmOpenL],
            _ => self.arms(),
        }
    }
}

/// Everything needed to pose one soldier for one frame (all angles in radians).
pub struct SoldierPose {
    pub ground: Vec3,
    pub yaw: f32,
    /// 0 idle, 1 full run.
    pub stride: f32,
    pub phase: f32,
    /// Travel direction relative to `yaw`: 0 forward, PI backpedal.
    pub move_angle: f32,
    pub lean: f32,
    pub recoil: f32,
    /// 0 when not reloading, else progress in (0, 1).
    pub reload: f32,
    pub death: f32,
    pub weapon: WeaponKind,
    /// Empty hands: 0 relaxed at the sides, 1 raised in panic.
    pub unarmed: Option<f32>,
    /// On a bench at `ground`, legs hanging.
    pub seated: bool,
    pub outfit: Outfit,
    pub tint: [f32; 4],
}

/// Weapon grip position relative to the soldier's ground point, before yaw.
fn grip_local(weapon: WeaponKind) -> Vec3 {
    match weapon {
        WeaponKind::Pistol => Vec3::new(-0.055, 1.445, 0.45),
        WeaponKind::Flamethrower | WeaponKind::M249 => Vec3::new(-0.135, 1.265, 0.26),
        _ => Vec3::new(-0.105, 1.385, 0.285),
    }
}

/// World-space muzzle of the idle aiming pose; the origin of tracers and hit tests.
pub fn muzzle_world(ground: Vec3, yaw: f32, weapon: WeaponKind) -> Vec3 {
    let [y, z] = weapon.muzzle_local();
    ground + Quat::from_rotation_y(yaw) * (grip_local(weapon) + Vec3::new(0.0, y, z))
}

/// Two-bone IK: elbow position for a chain `a -> elbow -> target`, bending toward `pole`.
/// Targets out of reach are pulled back onto the reachable sphere (returned as second value).
fn solve_two_bone(a: Vec3, target: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let to = target - a;
    let dir = to.normalize_or(Vec3::Z);
    let d = to.length().clamp((l1 - l2).abs() + 0.01, l1 + l2 - 0.002);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let height = (l1 * l1 - along * along).max(0.0).sqrt();
    let bend = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
    (a + dir * along + bend * height, a + dir * d)
}

/// Rotation whose -Y axis runs along `dir` and whose +Z axis leans toward `face`.
fn limb_basis(dir: Vec3, face: Vec3) -> Mat3 {
    let y = -dir.normalize_or(Vec3::NEG_Y);
    let z = (face - y * face.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat3::from_cols(y.cross(z), y, z)
}

fn limb(origin: Vec3, dir: Vec3, face: Vec3) -> Mat4 {
    Mat4::from_translation(origin) * Mat4::from_mat3(limb_basis(dir, face))
}

/// Upper arm and forearm matrices reaching from `shoulder` to a palm contact point.
/// `palm` is the direction the palm presses toward. The third matrix is the forearm before its
/// wrist twist, aligned with the elbow hinge.
fn arm(shoulder: Vec3, contact: Vec3, palm: Vec3, pole: Vec3) -> [Mat4; 3] {
    let (elbow, hand) = solve_two_bone(shoulder, contact - palm * 0.030, UPPER_ARM, FOREARM + PALM, pole);
    [limb(shoulder, elbow - shoulder, pole), limb(elbow, hand - elbow, palm), limb(elbow, hand - elbow, pole)]
}

/// Both arms gripping a weapon: `[right upper, right fore, left upper, left fore]`, plus the
/// right and left elbow hinges.
fn arms(weapon_mat: &Mat4, weapon: WeaponKind, reload: f32, right_shoulder: Vec3, left_shoulder: Vec3) -> ([Mat4; 4], [Mat4; 2]) {
    let at = |p: Vec3| weapon_mat.transform_point3(p);
    let dir = |d: Vec3| weapon_mat.transform_vector3(d).normalize_or(d);
    // Right palm presses the grip from -X; the left cups the handguard from below.
    let [ru, rf, rh] = arm(right_shoulder, at(Vec3::new(-0.012, -0.040, -0.026)), dir(Vec3::X), dir(Vec3::new(-0.75, -1.0, -0.15)));
    let hold = Vec3::from_array(weapon.support_local());
    let mag = Vec3::new(0.0, -0.13, 0.09);
    // While reloading the support hand travels to the magazine and back.
    let k = (reload * std::f32::consts::PI).sin().max(0.0).powf(0.6);
    let palm = if weapon == WeaponKind::Pistol { Vec3::new(-1.0, 0.25, 0.0) } else { Vec3::new(-0.35, 1.0, 0.0) };
    let [lu, lf, lh] = arm(left_shoulder, at(hold.lerp(mag, k)), dir(palm.normalize()), dir(Vec3::new(0.70, -1.0, 0.0)));
    ([ru, rf, lu, lf], [rh, lh])
}

/// Arms without a weapon, in the same order as `arms`: they swing against the legs, or cover the head.
fn empty_arms(body: &Mat4, panic: f32, phase: f32, stride: f32, right_shoulder: Vec3, left_shoulder: Vec3) -> ([Mat4; 4], [Mat4; 2]) {
    let side = |s: f32, shoulder: Vec3| {
        let swing = -(phase.sin() * s) * 0.24 * stride;
        let hang = Vec3::new(s * 0.27, -0.06 + swing.abs() * 0.25, 0.05 + swing);
        let cover = Vec3::new(s * 0.13, 0.72 + 0.03 * (phase * 2.0 + s).sin(), 0.12);
        let at = body.transform_point3(hang.lerp(cover, panic));
        let palm = body.transform_vector3(Vec3::new(-s, 0.0, 0.0).lerp(Vec3::new(-s * 0.5, 0.2, -1.0), panic)).normalize_or(Vec3::X);
        let pole = body.transform_vector3(Vec3::new(s * (0.25 + panic), -0.3, -1.0 + 1.4 * panic)).normalize_or(Vec3::NEG_Z);
        arm(shoulder, at, palm, pole)
    };
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0, right_shoulder), side(1.0, left_shoulder));
    ([ru, rf, lu, lf], [rh, lh])
}

/// Leg chain for one side: returns thigh and shin matrices (hip-space) and the lowest sole height.
fn leg(side: f32, hip_yaw: f32, swing: f32, knee: f32) -> (Mat4, Mat4, f32) {
    let thigh = Mat4::from_rotation_y(hip_yaw + side * 0.10) * Mat4::from_translation(Vec3::new(side * 0.098, 0.0, 0.0)) * Mat4::from_rotation_z(side * 0.045) * Mat4::from_rotation_x(-swing);
    let shin = thigh * Mat4::from_translation(Vec3::new(0.0, -THIGH, 0.0)) * Mat4::from_rotation_x(knee);
    let sole = |z: f32| shin.transform_point3(Vec3::new(0.0, -(SHIN + BOOT), z)).y;
    (thigh, shin, sole(-0.07).min(sole(0.16)))
}

pub struct Skeleton {
    pub weapon: Mat4,
    body: Mat4,
    head: Mat4,
    legs: [Mat4; 4],
    arms: [Mat4; 4],
    /// Pelvis, which follows the legs instead of the torso.
    pelvis: Mat4,
    hinges: [Mat4; 2],
}

impl Skeleton {
    /// Matrices in the order of `characters::Bone`.
    fn palette(&self) -> [Mat4; BONES] {
        let ([ru, rf, lu, lf], [rh, lh], [lt, ls, rt, rs]) = (self.arms, self.hinges, self.legs);
        [self.body, self.head, self.pelvis, ru, rh, rf, lu, lh, lf, lt, ls, rt, rs]
    }
}

pub fn pose(p: &SoldierPose, frame: &Frame) -> Skeleton {
    let alive = 1.0 - p.death;
    let stride = p.stride * alive;
    let root = Mat4::from_rotation_translation(
        Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(-p.death * std::f32::consts::FRAC_PI_2),
        p.ground + Vec3::new(0.0, p.death * 0.26, 0.0),
    );

    // Hips turn toward the travel direction; past 90 degrees the gait plays backwards instead.
    let mut travel = (p.move_angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let mut phase = p.phase;
    if travel.abs() > std::f32::consts::FRAC_PI_2 + 0.1 {
        travel -= std::f32::consts::PI.copysign(travel);
        phase = -phase;
    }
    let gait = stride.min(1.0);
    let torso_yaw = if p.unarmed.is_some() { 0.0 } else { TORSO_YAW };
    let hip_yaw = torso_yaw * 0.55 * (1.0 - gait) + travel.clamp(-1.1, 1.1) * gait;

    let swing = |ph: f32| (ph.sin() * 0.62 + 0.10) * stride;
    let knee = |ph: f32| (0.22 + 0.95 * ph.cos().max(0.0).powf(1.4)) * stride;
    // Idle: staggered fighting stance with soft knees.
    let idle = 1.0 - gait;
    let (lt, ls, l_low) = leg(1.0, hip_yaw, swing(phase) + 0.30 * idle, knee(phase) + 0.26 * idle);
    let (rt, rs, r_low) = leg(-1.0, hip_yaw, swing(phase + std::f32::consts::PI) - 0.14 * idle, knee(phase + std::f32::consts::PI) + 0.12 * idle);
    let (mut lt, mut ls, mut rt, mut rs) = (lt, ls, rt, rs);
    let mut hip_y = (-l_low.min(r_low)).clamp(0.60, HIP_HEIGHT + 0.06);
    if p.seated {
        (lt, ls, _) = leg(1.0, 0.0, 1.42, 1.25);
        (rt, rs, _) = leg(-1.0, 0.0, 1.50, 1.38);
        hip_y = 0.13;
    }
    let hips = root * Mat4::from_translation(Vec3::new(0.0, hip_y, 0.0));
    let drop = hip_y - HIP_HEIGHT;

    let lean = p.lean + 0.07;
    let sway = phase.sin() * 0.05 * stride;
    let body = hips * Mat4::from_rotation_y(torso_yaw + sway) * Mat4::from_rotation_x(lean * 0.9);
    let neck = body.transform_point3(frame.neck);
    let long_gun = p.weapon != WeaponKind::Pistol && p.unarmed.is_none();
    let head_rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(-p.death * std::f32::consts::FRAC_PI_2 + 0.06 + p.lean * 0.3) * Quat::from_rotation_z(if long_gun { 0.10 } else { 0.0 });
    let head = Mat4::from_rotation_translation(head_rot, neck);

    let k = (p.reload * std::f32::consts::PI).sin().max(0.0);
    let fall = p.death * 0.35;
    let grip = grip_local(p.weapon) + Vec3::new(0.0, drop * 0.85 - p.lean * 0.10 - k * 0.06 - fall, p.lean * 0.38 - p.recoil * 0.055 - fall * 0.2);
    let weapon = root * Mat4::from_translation(grip) * Mat4::from_rotation_x(-p.recoil * 0.035 - k * 0.38 + p.death * 0.7) * Mat4::from_rotation_z(k * 0.30);
    let shoulder = |s: f32| body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
    let (arms, hinges) = match p.unarmed {
        Some(panic) => empty_arms(&body, panic * alive, phase, stride, shoulder(-1.0), shoulder(1.0)),
        None => arms(&weapon, p.weapon, p.reload, shoulder(-1.0), shoulder(1.0)),
    };
    Skeleton { weapon, body, head, legs: [hips * lt, hips * ls, hips * rt, hips * rs], arms, pelvis: hips * Mat4::from_rotation_y(hip_yaw), hinges }
}

/// Unarmed T-pose for model inspection: legs straight, arms along X, palms down.
/// Returns body, head, legs and arms in the order used by `Outfit`.
fn bind_pose(ground: Vec3, yaw: f32) -> (Mat4, Mat4, [Mat4; 4], [Mat4; 4]) {
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), ground);
    let hips = root * Mat4::from_translation(Vec3::Y * HIP_HEIGHT);
    let (lt, ls, _) = leg(1.0, 0.0, 0.0, 0.0);
    let (rt, rs, _) = leg(-1.0, 0.0, 0.0, 0.0);
    let arm = |s: f32| {
        let shoulder = Vec3::new(s * FRAME.shoulder.x, FRAME.shoulder.y, FRAME.shoulder.z);
        let dir = Vec3::X * s;
        [hips * limb(shoulder, dir, Vec3::new(0.0, 0.86, -0.50)), hips * limb(shoulder + dir * UPPER_ARM, dir, Vec3::NEG_Y)]
    };
    let ([ru, rf], [lu, lf]) = (arm(-1.0), arm(1.0));
    (hips, hips * Mat4::from_translation(FRAME.neck), [hips * lt, hips * ls, hips * rt, hips * rs], [ru, rf, lu, lf])
}

pub fn submit_bind_pose(renderer: &mut Renderer, ground: Vec3, yaw: f32, outfit: Outfit, tint: [f32; 4]) {
    let id = outfit.character();
    if let Some(bones) = renderer.character_bind_pose(id) {
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), ground);
        return renderer.submit_character(id, &bones.map(|b| root * b), tint, ground + Vec3::new(0.0, 0.9, 0.0), CULL_RADIUS);
    }
    let (body, head, legs, arms) = bind_pose(ground, yaw);
    let center = ground + Vec3::new(0.0, 0.9, 0.0);
    let meshes = outfit.torso().into_iter().chain(outfit.legs()).chain(outfit.bind_arms());
    for (mesh, m) in meshes.zip([body, head, head].into_iter().chain(legs).chain(arms)) {
        renderer.submit(mesh, InstanceRaw::new(m, tint), center, CULL_RADIUS);
    }
}

/// Poses and submits a full third-person soldier. Returns the weapon matrix for muzzle effects.
pub fn submit_soldier(renderer: &mut Renderer, p: &SoldierPose) -> Mat4 {
    let id = p.outfit.character();
    let textured = renderer.character_frame(id);
    let s = pose(p, &textured.unwrap_or(FRAME));
    let center = p.ground + Vec3::new(0.0, 0.9, 0.0);
    if textured.is_some() {
        renderer.submit_character(id, &s.palette(), p.tint, center, CULL_RADIUS);
        if p.unarmed.is_none() {
            let instance = InstanceRaw::new(s.weapon, p.tint);
            renderer.submit(p.outfit.weapon(p.weapon), instance, center, CULL_RADIUS);
        }
        return s.weapon;
    }
    let mut part = |mesh: MeshId, model: Mat4| {
        renderer.submit(mesh, InstanceRaw::new(model, p.tint), center, CULL_RADIUS);
    };
    for (mesh, m) in p.outfit.torso().into_iter().zip([s.body, s.head, s.head]) {
        part(mesh, m);
    }
    for (mesh, m) in p.outfit.legs().into_iter().zip(s.legs) {
        part(mesh, m);
    }
    for (mesh, m) in p.outfit.arms().into_iter().zip(s.arms) {
        part(mesh, m);
    }
    if p.unarmed.is_none() {
        part(p.outfit.weapon(p.weapon), s.weapon);
    }
    s.weapon
}

/// First-person arms and weapon. `view` maps (-right, up, forward) eye space to world space and
/// `weapon_local` places the weapon in that same space.
pub fn submit_viewmodel(renderer: &mut Renderer, view: Mat4, weapon_local: Mat4, weapon: WeaponKind, reload: f32, outfit: Outfit, tint: [f32; 4]) -> Mat4 {
    let (arms, hinges) = arms(&weapon_local, weapon, reload, Vec3::new(-0.23, -0.34, 0.02), Vec3::new(0.13, -0.40, 0.14));
    let id = outfit.character();
    let textured = renderer.character_frame(id).is_some();
    if textured {
        // Only arm triangles are drawn, so the torso bones can stay at the origin.
        let still = Mat4::IDENTITY;
        let s = Skeleton { weapon: still, body: still, head: still, legs: [still; 4], arms, pelvis: still, hinges };
        renderer.submit_character_arms(id, &s.palette().map(|m| view * m), tint);
    }
    for (mesh, m) in outfit.arms().into_iter().zip(arms).filter(|_| !textured) {
        renderer.submit_uncullable(mesh, InstanceRaw::new(view * m, tint));
    }
    let world = view * weapon_local;
    renderer.submit_uncullable(outfit.weapon(weapon), InstanceRaw::new(world, tint));
    world
}

/// Emissive muzzle flash matrix at the weapon's muzzle.
pub fn flash_matrix(weapon_mat: Mat4, weapon: WeaponKind, size: f32, spin: f32) -> Mat4 {
    let [y, z] = weapon.muzzle_local();
    weapon_mat * Mat4::from_translation(Vec3::new(0.0, y, z + size * 0.6)) * Mat4::from_rotation_z(spin) * Mat4::from_scale(Vec3::new(size, size, size * 1.8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pose(weapon: WeaponKind, stride: f32, phase: f32) -> SoldierPose {
        SoldierPose { ground: Vec3::ZERO, yaw: 0.0, stride, phase, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0, weapon, unarmed: None, seated: false, outfit: Outfit::Officer, tint: [1.0; 4] }
    }

    #[test]
    fn two_bone_ik_preserves_bone_lengths() {
        for t in [Vec3::new(0.2, 0.1, 0.4), Vec3::new(0.0, -0.05, 0.12), Vec3::new(2.0, 0.0, 0.0)] {
            let (e, h) = solve_two_bone(Vec3::ZERO, t, 0.29, 0.33, Vec3::new(-0.4, -1.0, 0.0));
            assert!((e.length() - 0.29).abs() < 1e-3);
            assert!((h.distance(e) - 0.33).abs() < 1e-3);
        }
    }

    #[test]
    fn hands_reach_every_weapon() {
        for w in WeaponKind::ALL {
            let s = pose(&test_pose(w, 0.0, 0.0), &FRAME);
            let palm = |m: Mat4| m.transform_point3(Vec3::new(0.0, -(FOREARM + PALM), 0.030));
            let left = s.weapon.transform_point3(Vec3::from_array(w.support_local()));
            let right = s.weapon.transform_point3(Vec3::new(-0.012, -0.040, -0.026));
            assert!(palm(s.arms[1]).distance(right) < 0.03, "{w:?} right {}", palm(s.arms[1]).distance(right));
            assert!(palm(s.arms[3]).distance(left) < 0.03, "{w:?} left {}", palm(s.arms[3]).distance(left));
        }
    }

    /// The T-pose stands on the ground, spans the bone lengths and has no mirrored limbs
    /// (a negative determinant would flip the triangle winding).
    #[test]
    fn bind_pose_is_a_t_pose() {
        let (_, _, legs, arms) = bind_pose(Vec3::ZERO, 0.0);
        let sole = legs[1].transform_point3(Vec3::new(0.0, -(SHIN + BOOT), 0.0));
        assert!(sole.y.abs() < 0.01, "sole at {}", sole.y);
        for (fore, side) in [(arms[1], -1.0), (arms[3], 1.0)] {
            let palm = fore.transform_point3(Vec3::new(0.0, -(FOREARM + PALM), 0.0));
            let reach = side * (FRAME.shoulder.x + UPPER_ARM + FOREARM + PALM);
            assert!(palm.distance(Vec3::new(reach, HIP_HEIGHT + FRAME.shoulder.y, FRAME.shoulder.z)) < 1e-3);
        }
        assert!(legs.iter().chain(&arms).all(|m| m.determinant() > 0.99));
    }

    #[test]
    fn feet_stay_on_the_ground_through_the_gait() {
        for stride in [0.0f32, 0.5, 1.0, 1.35] {
            for i in 0..32 {
                let s = pose(&test_pose(WeaponKind::AssaultRifle, stride, i as f32 * 0.2), &FRAME);
                let sole = |m: Mat4| [-0.07f32, 0.16].map(|z| m.transform_point3(Vec3::new(0.0, -(SHIN + BOOT), z)).y).into_iter().fold(f32::MAX, f32::min);
                let low = sole(s.legs[1]).min(sole(s.legs[3]));
                assert!(low.abs() < 0.02, "stride {stride} step {i}: sole at {low}");
            }
        }
    }

    #[test]
    fn muzzle_matches_idle_weapon_matrix() {
        for w in WeaponKind::ALL {
            let s = pose(&test_pose(w, 0.0, 0.0), &FRAME);
            let [y, z] = w.muzzle_local();
            assert!(s.weapon.transform_point3(Vec3::new(0.0, y, z)).distance(muzzle_world(Vec3::ZERO, 0.0, w)) < 0.08);
        }
    }
}

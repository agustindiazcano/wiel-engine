//! Render-only scenes: the reference instancing scene (48/192/768 instances) and a representative game
//! scene built from the production meshes (articulated soldiers, props, hive, emissive tracers).
//! Both are pure functions of the step index (deterministic replay, no solver).
use crate::meshes::ENGINE_BASE;
use crate::sim::*;
use glam::{Mat4, Quat, Vec3};

fn e(id: crate::engine::types::MeshId) -> u32 {
    (ENGINE_BASE + id as usize) as u32
}

fn push(g: &mut DrawGroup, m: Mat4, c: [f32; 4]) {
    g.mats.extend_from_slice(&m.to_cols_array());
    g.colors.extend_from_slice(&c);
}

// ---------------------------------------------------------------------------------------------
pub struct RefScene {
    groups: Vec<DrawGroup>,
    base: Vec<(Vec3, f32)>, // per instance: position, phase
    meshes: Vec<usize>,     // per instance: group index
    scales: Vec<f32>,
    step: u32,
    n: u32,
}

impl RefScene {
    pub fn new(n: u32, seed: u32) -> Self {
        use crate::engine::types::MeshId as M;
        let mut rng = rng::Rng::new(seed);
        let ids = [0u32, 1, e(M::Crate), e(M::Cylinder)];
        let mut groups: Vec<DrawGroup> = ids.iter().map(|&m| DrawGroup { mesh: m, ..Default::default() }).collect();
        // static ground
        let side = (n as f32).sqrt().ceil() as u32;
        let sp = 1.7;
        let half = side as f32 * sp * 0.5 + 2.0;
        groups[1].mats.extend_from_slice(&Mat4::from_scale_rotation_translation(Vec3::new(half, 0.5, half), Quat::IDENTITY, Vec3::new(0.0, -0.5, 0.0)).to_cols_array());
        groups[1].colors.extend_from_slice(&[0.30, 0.31, 0.33, 1.0]);
        groups[1].n_static = 1;
        let mut base = Vec::new();
        let mut meshes = Vec::new();
        let mut scales = Vec::new();
        for i in 0..n {
            let (x, z) = ((i % side) as f32, (i / side) as f32);
            let pos = Vec3::new((x - (side as f32 - 1.0) * 0.5) * sp, 0.0, (z - (side as f32 - 1.0) * 0.5) * sp);
            let k = (i % 4) as usize;
            let (s, y) = match k { 0 => (0.55, 0.55), 1 => (0.5, 0.5), 2 => (0.5, 0.0), _ => (0.5, 0.0) };
            base.push((Vec3::new(pos.x, y, pos.z), rng.range(0.0, 6.283)));
            meshes.push(k);
            scales.push(s);
            let col = match k { 0 => [0.9, 0.35, 0.25, 1.0], 1 => [0.3, 0.6, 0.9, 1.0], 2 => [0.85, 0.75, 0.4, 1.0], _ => [0.5, 0.75, 0.5, 1.0] };
            groups[if k == 1 { 1 } else { k }].colors.extend_from_slice(&col);
            groups[if k == 1 { 1 } else { k }].mats.extend_from_slice(&[0.0; 16]);
        }
        let mut s = Self { groups, base, meshes, scales, step: 0, n };
        s.update();
        s
    }
    fn update(&mut self) {
        let t = self.step as f32 / 60.0;
        let mut off = [0usize, 1, 0, 0];
        for i in 0..self.base.len() {
            let (p, ph) = self.base[i];
            let k = self.meshes[i];
            let s = self.scales[i];
            let rot = Quat::from_rotation_y(t * 0.8 + ph);
            let bob = (t * 1.5 + ph).sin() * 0.15;
            let scale = if k == 1 { Vec3::splat(s) } else { Vec3::splat(s) };
            let m = Mat4::from_scale_rotation_translation(scale, rot, p + Vec3::new(0.0, bob, 0.0));
            let g = &mut self.groups[k];
            let o = off[k];
            g.mats[o * 16..o * 16 + 16].copy_from_slice(&m.to_cols_array());
            off[k] += 1;
        }
        let _ = self.n;
    }
}

impl Scene for RefScene {
    fn step(&mut self) {
        self.step += 1;
        self.update();
    }
    fn groups(&self) -> &[DrawGroup] { &self.groups }
    fn stats(&self) -> SimStats { SimStats { bodies: self.base.len() as u32, active: self.base.len() as u32, contacts: 0 } }
    fn step_index(&self) -> u32 { self.step }
    fn phases(&self) -> Vec<Phase> { vec![Phase { name: "anim", start: 60, end: 360 }] }
    fn total_steps(&self) -> u32 { 360 }
}

// ---------------------------------------------------------------------------------------------
pub struct GameScene {
    groups: Vec<DrawGroup>,
    // soldiers: (circle centre, radius, angular speed, phase, palette)
    soldiers: Vec<(Vec3, f32, f32, f32, usize)>,
    part_ids: [usize; 8],
    n_static: [usize; 16],
    step: u32,
    tracer_group: usize,
    flare_group: usize,
}

const PAL: [[[f32; 4]; 5]; 3] = [
    [[0.21, 0.36, 0.44, 1.0], [0.16, 0.34, 0.58, 1.0], [0.17, 0.22, 0.29, 1.0], [0.24, 0.35, 0.40, 1.0], [0.92, 0.96, 1.0, 1.0]],
    [[0.42, 0.30, 0.20, 1.0], [0.35, 0.28, 0.18, 1.0], [0.25, 0.2, 0.16, 1.0], [0.40, 0.3, 0.22, 1.0], [0.8, 0.8, 0.8, 1.0]],
    [[0.30, 0.34, 0.26, 1.0], [0.24, 0.3, 0.2, 1.0], [0.2, 0.24, 0.17, 1.0], [0.3, 0.34, 0.26, 1.0], [0.85, 0.9, 0.85, 1.0]],
];
const SKIN: [f32; 4] = [0.72, 0.5, 0.38, 1.0];

impl GameScene {
    pub fn new(n_soldiers: u32, seed: u32) -> Self {
        use crate::engine::types::MeshId as M;
        let mut rng = rng::Rng::new(seed);
        // group order: 0 ground cube, soldier parts (body, face, helmet, leg, arm, rifle), props..., tracers, flares
        let list: Vec<u32> = vec![
            1,
            e(M::HumanoidBody), e(M::HumanoidFace), e(M::HumanoidHead), e(M::HumanoidLeg), e(M::HumanoidArm), e(M::WeaponRifle),
            e(M::Crate), e(M::Cylinder), e(M::Sandbag), e(M::Tree), e(M::RuinWall), e(M::AlienHiveSpire), e(M::AlienEgg),
            e(M::Tracer), 0,
        ];
        let mut groups: Vec<DrawGroup> = list.iter().map(|&m| DrawGroup { mesh: m, ..Default::default() }).collect();
        let mut n_static = [0usize; 16];
        // ground
        push(&mut groups[0], Mat4::from_scale_rotation_translation(Vec3::new(48.0, 0.5, 48.0), Quat::IDENTITY, Vec3::new(0.0, -0.5, 0.0)), [0.27, 0.27, 0.25, 1.0]);
        // props scattered deterministically (static)
        let mut place = |groups: &mut Vec<DrawGroup>, g: usize, count: u32, rng: &mut rng::Rng, scale: [f32; 3], col: [f32; 4], yaw_rand: bool| {
            for _ in 0..count {
                let (x, z) = (rng.range(-42.0, 42.0), rng.range(-42.0, 42.0));
                let yaw = if yaw_rand { rng.range(0.0, 6.283) } else { 0.0 };
                let m = Mat4::from_scale_rotation_translation(Vec3::from(scale), Quat::from_rotation_y(yaw), Vec3::new(x, 0.0, z));
                push(&mut groups[g], m, col);
            }
        };
        place(&mut groups, 7, 36, &mut rng, [1.0; 3], [0.45, 0.38, 0.28, 1.0], true);
        place(&mut groups, 8, 28, &mut rng, [1.0; 3], [0.35, 0.4, 0.45, 1.0], true);
        place(&mut groups, 9, 40, &mut rng, [1.0; 3], [0.55, 0.5, 0.4, 1.0], true);
        place(&mut groups, 10, 24, &mut rng, [1.0; 3], [0.25, 0.32, 0.2, 1.0], true);
        place(&mut groups, 11, 14, &mut rng, [1.0; 3], [0.4, 0.4, 0.42, 1.0], true);
        place(&mut groups, 12, 8, &mut rng, [1.0; 3], [0.3, 0.26, 0.24, 1.0], true);
        place(&mut groups, 13, 24, &mut rng, [1.0; 3], [0.5, 0.45, 0.35, 1.0], true);
        for (i, g) in groups.iter_mut().enumerate() {
            g.n_static = g.count() as u32;
            n_static[i] = g.count();
        }
        // soldiers (dynamic)
        let mut soldiers = Vec::new();
        for i in 0..n_soldiers {
            let squad = (i % 3) as usize;
            let c = [Vec3::new(-12.0, 0.0, 6.0), Vec3::new(14.0, 0.0, -4.0), Vec3::new(0.0, 0.0, -22.0)][squad];
            soldiers.push((c, 4.0 + (i / 3) as f32 * 0.9, 0.18 + 0.03 * (i % 5) as f32, rng.range(0.0, 6.283), squad));
        }
        // allocate dynamic slots
        for g in 1..=6 {
            for _ in 0..n_soldiers {
                groups[g].mats.extend_from_slice(&[0.0; 16]);
                groups[g].colors.extend_from_slice(&[0.0; 4]);
            }
        }
        for g in 1..=6 {
            // legs and arms: 2 per soldier
            if g == 4 || g == 5 {
                for _ in 0..n_soldiers {
                    groups[g].mats.extend_from_slice(&[0.0; 16]);
                    groups[g].colors.extend_from_slice(&[0.0; 4]);
                }
            }
        }
        // tracers / flares (emissive, dynamic)
        for _ in 0..24 {
            groups[14].mats.extend_from_slice(&[0.0; 16]);
            groups[14].colors.extend_from_slice(&[1.0, 0.7, 0.25, 3.5]);
        }
        for _ in 0..6 {
            groups[15].mats.extend_from_slice(&[0.0; 16]);
            groups[15].colors.extend_from_slice(&[1.0, 0.5, 0.2, 5.0]);
        }
        let mut s = Self { groups, soldiers, part_ids: [1, 2, 3, 4, 4, 5, 5, 6], n_static, step: 0, tracer_group: 14, flare_group: 15 };
        s.update();
        s
    }

    fn update(&mut self) {
        let t = self.step as f32 / 60.0;
        let mut off = [0usize; 16];
        for g in 0..16 {
            off[g] = self.n_static[g];
        }
        let ns = self.soldiers.len();
        let (mut body_o, mut face_o, mut helm_o, mut leg_o, mut arm_o, mut rifle_o) = (off[1], off[2], off[3], off[4], off[5], off[6]);
        for si in 0..ns {
            let (c, r, w, ph, squad) = self.soldiers[si];
            let a = ph + t * w;
            let pos = c + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
            let yaw = -a + std::f32::consts::PI; // tangent heading
            let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), pos);
            let walk = t * 7.0 + ph * 3.0;
            let swing = walk.sin() * 0.62;
            let bob = (walk * 2.0).abs().sin() * 0.05;
            let lean = 0.08;
            let root = root * Mat4::from_translation(Vec3::new(0.0, bob, 0.0));
            let pal = &PAL[squad];
            let mut put = |g: usize, o: &mut usize, m: Mat4, col: [f32; 4]| {
                let grp = &mut self.groups[g];
                grp.mats[*o * 16..*o * 16 + 16].copy_from_slice(&m.to_cols_array());
                grp.colors[*o * 4..*o * 4 + 4].copy_from_slice(&col);
                *o += 1;
            };
            put(1, &mut body_o, root * Mat4::from_translation(Vec3::new(0.0, 0.97, 0.0)) * Mat4::from_rotation_x(lean) * Mat4::from_scale(Vec3::new(1.0, 1.0, 0.91)), pal[0]);
            let head = root * Mat4::from_translation(Vec3::new(0.0, 1.50, lean * 0.22)) * Mat4::from_rotation_x(lean * 0.3) * Mat4::from_scale(Vec3::splat(1.02));
            put(2, &mut face_o, head, SKIN);
            put(3, &mut helm_o, head, pal[1]);
            let ls = Vec3::new(0.93, 1.0, 0.93);
            put(4, &mut leg_o, root * Mat4::from_translation(Vec3::new(-0.16, 0.65, 0.0)) * Mat4::from_rotation_x(swing) * Mat4::from_scale(ls), pal[2]);
            put(4, &mut leg_o, root * Mat4::from_translation(Vec3::new(0.16, 0.65, 0.0)) * Mat4::from_rotation_x(-swing) * Mat4::from_scale(ls), pal[2]);
            put(5, &mut arm_o, root * Mat4::from_translation(Vec3::new(0.247, 1.22, 0.02)) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.46) * Mat4::from_scale(Vec3::new(0.94, 0.59, 0.94)), pal[3]);
            put(5, &mut arm_o, root * Mat4::from_translation(Vec3::new(-0.24, 1.20, 0.04)) * Mat4::from_rotation_y(0.84) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.21) * Mat4::from_scale(Vec3::new(0.94, 1.04, 0.94)), pal[3]);
            put(6, &mut rifle_o, root * Mat4::from_translation(Vec3::new(0.24, 1.12, 0.34)) * Mat4::from_scale(Vec3::new(0.98, 0.98, 1.0)), pal[4]);
        }
        // tracers: streaks flying across the field
        let tg = self.tracer_group;
        for i in 0..24 {
            let f = (t * 0.9 + i as f32 / 24.0).fract();
            let lane = (i as f32 * 1.7).sin() * 18.0;
            let p = Vec3::new(-40.0 + f * 80.0, 1.3 + (i % 4) as f32 * 0.25, lane);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(0.05, 0.05, 1.4), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), p);
            self.groups[tg].mats[i * 16..i * 16 + 16].copy_from_slice(&m.to_cols_array());
        }
        let fg = self.flare_group;
        for i in 0..6 {
            let a = t * 0.4 + i as f32;
            let p = Vec3::new(a.cos() * (6.0 + i as f32 * 3.0), 3.0 + (a * 2.0).sin() * 0.5, a.sin() * (6.0 + i as f32 * 3.0));
            self.groups[fg].mats[i * 16..i * 16 + 16].copy_from_slice(&Mat4::from_scale_rotation_translation(Vec3::splat(0.25), Quat::IDENTITY, p).to_cols_array());
        }
        let _ = self.part_ids;
    }
}

impl Scene for GameScene {
    fn step(&mut self) {
        self.step += 1;
        self.update();
    }
    fn groups(&self) -> &[DrawGroup] { &self.groups }
    fn stats(&self) -> SimStats {
        let n: usize = self.groups.iter().map(|g| g.count()).sum();
        SimStats { bodies: self.soldiers.len() as u32, active: self.soldiers.len() as u32, contacts: n as u32 }
    }
    fn step_index(&self) -> u32 { self.step }
    fn phases(&self) -> Vec<Phase> { vec![Phase { name: "anim", start: 60, end: 360 }] }
    fn total_steps(&self) -> u32 { 360 }
}

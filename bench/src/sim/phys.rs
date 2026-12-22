//! Rigid-body scenes (balls, box stack, ragdolls) on rapier3d (enhanced-determinism build).
use super::rng::Rng;
use super::*;
use rapier3d::prelude::*;

struct Draw {
    body: RigidBodyHandle,
    group: usize,
    scale: [f32; 3],
}

enum Kind {
    Balls { center: [f32; 3], radius: f32, strength: f32, at: u32 },
    Boxes { center: [f32; 3], radius: f32, strength: f32, at: u32 },
    Ragdolls,
}

pub struct PhysScene {
    kind: Kind,
    pipeline: PhysicsPipeline,
    params: IntegrationParameters,
    islands: IslandManager,
    broad: DefaultBroadPhase,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    joints: ImpulseJointSet,
    multibody: MultibodyJointSet,
    ccd: CCDSolver,
    draws: Vec<Draw>,
    groups: Vec<DrawGroup>,
    step_idx: u32,
    total: u32,
    phases: Vec<Phase>,
}

fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match (i as i32).rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

impl PhysScene {
    fn empty(kind: Kind, total: u32, phases: Vec<Phase>) -> Self {
        let mut params = IntegrationParameters::default();
        params.dt = DT;
        // 8 solver iterations (rapier default is 4): needed for a 200-box stack to rest without creep.
        params.num_solver_iterations = std::num::NonZeroUsize::new(8).unwrap();
        Self {
            kind,
            pipeline: PhysicsPipeline::new(),
            params,
            islands: IslandManager::new(),
            broad: DefaultBroadPhase::new(),
            narrow: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            joints: ImpulseJointSet::new(),
            multibody: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            draws: Vec::new(),
            groups: vec![
                DrawGroup { mesh: MESH_SPHERE, ..Default::default() },
                DrawGroup { mesh: MESH_CUBE, ..Default::default() },
            ],
            step_idx: 0,
            total,
            phases,
        }
    }

    fn add_static_box(&mut self, c: [f32; 3], h: [f32; 3], color: [f32; 3], visible: bool, groups: InteractionGroups) {
        let rb = RigidBodyBuilder::fixed().translation(vector![c[0], c[1], c[2]]).build();
        let handle = self.bodies.insert(rb);
        let col = ColliderBuilder::cuboid(h[0], h[1], h[2])
            .friction(0.8)
            .restitution(0.3)
            .collision_groups(groups)
            .build();
        self.colliders.insert_with_parent(col, handle, &mut self.bodies);
        if visible {
            let g = &mut self.groups[1];
            g.mats.extend_from_slice(&compose(c, [0.0, 0.0, 0.0, 1.0], h));
            g.colors.extend_from_slice(&[color[0], color[1], color[2], 1.0]);
            g.n_static += 1;
        }
    }

    fn add_dynamic(&mut self, rb: RigidBody, col: Collider, group: usize, scale: [f32; 3], color: [f32; 3]) -> RigidBodyHandle {
        let handle = self.bodies.insert(rb);
        self.colliders.insert_with_parent(col, handle, &mut self.bodies);
        self.draws.push(Draw { body: handle, group, scale });
        let g = &mut self.groups[group];
        g.mats.extend_from_slice(&[0.0; 16]);
        g.colors.extend_from_slice(&[color[0], color[1], color[2], 1.0]);
        handle
    }

    fn arena(&mut self, half: f32, wall_h: f32) {
        // Physical walls are `wall_h` tall; only the lowest 0.7 m is drawn so the camera sees the interior.
        let vis = 0.35f32;
        let all = InteractionGroups::new(Group_::GROUND, Group_::ALL);
        self.add_static_box([0.0, -0.5, 0.0], [half + 0.5, 0.5, half + 0.5], [0.20, 0.21, 0.23], true, all);
        let t = 0.25;
        let wc = [0.13, 0.14, 0.16];
        for (c, h) in [
            ([0.0, wall_h * 0.5, half + t], [half + t * 2.0, wall_h * 0.5, t]),
            ([0.0, wall_h * 0.5, -half - t], [half + t * 2.0, wall_h * 0.5, t]),
            ([half + t, wall_h * 0.5, 0.0], [t, wall_h * 0.5, half]),
            ([-half - t, wall_h * 0.5, 0.0], [t, wall_h * 0.5, half]),
        ] {
            self.add_static_box(c, h, wc, false, all);
            // visible low rim: same footprint, height 2*vis
            let rim_c = [c[0], vis, c[2]];
            let rim_h = [h[0], vis, h[2]];
            let g = &mut self.groups[1];
            g.mats.extend_from_slice(&compose(rim_c, [0.0, 0.0, 0.0, 1.0], rim_h));
            g.colors.extend_from_slice(&[wc[0], wc[1], wc[2], 1.0]);
            g.n_static += 1;
        }
    }

    pub fn balls(n: u32, seed: u32) -> Self {
        // Timeline: 60 warm-up steps, impulse at step 240, 540 measured steps (9 s).
        let phases = vec![
            Phase { name: "fall", start: 60, end: 240 },
            Phase { name: "impulse", start: 240, end: 300 },
            Phase { name: "settle", start: 300, end: 600 },
        ];
        let mut s = Self::empty(Kind::Balls { center: [0.0, 0.5, 0.0], radius: 6.0, strength: 9.0, at: 240 }, 600, phases);
        s.arena(5.0, 7.0);
        let mut rng = Rng::new(seed);
        let side = (n as f32).cbrt().ceil() as u32;
        let sp = 0.62;
        let r = 0.27;
        let mut k = 0;
        'o: for y in 0..side + 2 {
            for z in 0..side {
                for x in 0..side {
                    if k >= n {
                        break 'o;
                    }
                    let px = (x as f32 - side as f32 * 0.5) * sp + rng.range(-0.04, 0.04);
                    let pz = (z as f32 - side as f32 * 0.5) * sp + rng.range(-0.04, 0.04);
                    let py = 1.0 + y as f32 * sp;
                    let rb = RigidBodyBuilder::dynamic().translation(vector![px, py, pz]).build();
                    let col = ColliderBuilder::ball(r).restitution(0.55).friction(0.4).density(1.0)
                        .collision_groups(InteractionGroups::new(Group_::BODY, Group_::ALL)).build();
                    let c = hsv(rng.f32(), 0.55, 0.9);
                    s.add_dynamic(rb, col, 0, [r, r, r], c);
                    k += 1;
                }
            }
        }
        s
    }

    pub fn boxes(_seed: u32) -> Self {
        // 5x5 footprint x 8 layers = 200 boxes. Rest until step 300, radial impulse at 300.
        let phases = vec![
            Phase { name: "rest", start: 60, end: 300 },
            Phase { name: "impulse_peak", start: 300, end: 360 },
            Phase { name: "recovery", start: 360, end: 660 },
        ];
        let mut s = Self::empty(Kind::Boxes { center: [0.0, 0.2, 0.0], radius: 9.0, strength: 7.0, at: 300 }, 660, phases);
        s.arena(7.0, 3.0);
        let h = [0.4, 0.25, 0.4];
        let mut idx = 0;
        for layer in 0..8 {
            for z in 0..5 {
                for x in 0..5 {
                    let off = if layer % 2 == 1 { 0.2 } else { 0.0 };
                    let px = (x as f32 - 2.0) * 0.82 + off - 0.1;
                    let pz = (z as f32 - 2.0) * 0.82;
                    let py = h[1] + 0.002 + layer as f32 * (2.0 * h[1] + 0.004);
                    let rb = RigidBodyBuilder::dynamic().translation(vector![px, py, pz]).build();
                    let col = ColliderBuilder::cuboid(h[0], h[1], h[2]).restitution(0.1).friction(0.7).density(1.0)
                        .collision_groups(InteractionGroups::new(Group_::BODY, Group_::ALL)).build();
                    let c = hsv(((idx * 37) % 100) as f32 / 100.0, 0.45, 0.85);
                    s.add_dynamic(rb, col, 1, h, c);
                    idx += 1;
                }
            }
        }
        s
    }

    pub fn ragdolls(n: u32, seed: u32) -> Self {
        let phases = vec![
            Phase { name: "fall", start: 30, end: 150 },
            Phase { name: "pile", start: 150, end: 450 },
        ];
        let mut s = Self::empty(Kind::Ragdolls, 450, phases);
        s.arena(6.0, 3.0);
        let mut rng = Rng::new(seed);
        let side = (n as f32).sqrt().ceil() as u32;
        for i in 0..n {
            let gx = (i % side) as f32 - (side as f32 - 1.0) * 0.5;
            let gz = (i / side) as f32 - (side as f32 - 1.0) * 0.5;
            let base = [gx * 1.5 + rng.range(-0.2, 0.2), 1.6 + rng.range(0.0, 2.5) + (i % 3) as f32 * 0.6, gz * 1.5 + rng.range(-0.2, 0.2)];
            let tilt = [rng.range(-0.8, 0.8), rng.range(0.0, 6.28), rng.range(-0.8, 0.8)];
            s.ragdoll(i, base, tilt);
        }
        s
    }

    fn ragdoll(&mut self, id: u32, base: [f32; 3], tilt: [f32; 3]) {
        // (half extents, center, is_ball) in the standing pose; torso-centered pivot at y=1.2.
        struct P { h: [f32; 3], c: [f32; 3], ball: bool }
        let p = |h: [f32; 3], c: [f32; 3]| P { h, c, ball: false };
        let parts = [
            p([0.17, 0.10, 0.10], [0.0, 0.95, 0.0]),         // 0 pelvis
            p([0.18, 0.24, 0.10], [0.0, 1.29, 0.0]),         // 1 torso
            P { h: [0.12, 0.12, 0.12], c: [0.0, 1.65, 0.0], ball: true }, // 2 head
            p([0.05, 0.13, 0.05], [-0.28, 1.40, 0.0]),       // 3 upper arm L
            p([0.04, 0.12, 0.04], [-0.28, 1.15, 0.0]),       // 4 forearm L
            p([0.05, 0.13, 0.05], [0.28, 1.40, 0.0]),        // 5 upper arm R
            p([0.04, 0.12, 0.04], [0.28, 1.15, 0.0]),        // 6 forearm R
            p([0.07, 0.20, 0.07], [-0.09, 0.65, 0.0]),       // 7 thigh L
            p([0.06, 0.20, 0.06], [-0.09, 0.25, 0.0]),       // 8 shin L
            p([0.07, 0.20, 0.07], [0.09, 0.65, 0.0]),        // 9 thigh R
            p([0.06, 0.20, 0.06], [0.09, 0.25, 0.0]),        // 10 shin R
        ];
        // (parent, child, world anchor, kind: 0 spherical, 1 hinge-elbow, 2 hinge-knee, limit)
        let links: [(usize, usize, [f32; 3], u8, f32); 10] = [
            (0, 1, [0.0, 1.05, 0.0], 0, 0.6),
            (1, 2, [0.0, 1.53, 0.0], 0, 0.7),
            (1, 3, [-0.28, 1.53, 0.0], 0, 1.4),
            (3, 4, [-0.28, 1.27, 0.0], 1, 0.0),
            (1, 5, [0.28, 1.53, 0.0], 0, 1.4),
            (5, 6, [0.28, 1.27, 0.0], 1, 0.0),
            (0, 7, [-0.09, 0.85, 0.0], 0, 1.0),
            (7, 8, [-0.09, 0.45, 0.0], 2, 0.0),
            (0, 9, [0.09, 0.85, 0.0], 0, 1.0),
            (9, 10, [0.09, 0.45, 0.0], 2, 0.0),
        ];
        let rot = Rotation::from_euler_angles(tilt[0], tilt[1], tilt[2]);
        let pivot = vector![0.0, 1.2, 0.0];
        let mut hs = Vec::new();
        let mut centers = Vec::new();
        let bit = 1u32 << (id % 24);
        let grp = InteractionGroups::new(Group::from_bits_truncate(bit), Group::ALL.difference(Group::from_bits_truncate(bit)));
        let col_h = [(0.55, 0.62, 0.7), (0.0, 0.0, 0.0)];
        let _ = col_h;
        let hue = (id as f32 * 0.137) % 1.0;
        for (k, part) in parts.iter().enumerate() {
            let local = vector![part.c[0], part.c[1], part.c[2]] - pivot;
            let pos = rot * local + vector![base[0], base[1], base[2]];
            let rb = RigidBodyBuilder::dynamic().translation(pos).rotation(rot.scaled_axis()).linear_damping(0.05).angular_damping(0.4).build();
            let col = if part.ball {
                ColliderBuilder::ball(part.h[0]).density(900.0)
            } else {
                ColliderBuilder::cuboid(part.h[0], part.h[1], part.h[2]).density(900.0)
            }
            .friction(0.8)
            .restitution(0.05)
            .collision_groups(grp)
            .build();
            let color = if k == 2 { hsv(0.08, 0.35, 0.9) } else if k < 2 { hsv(hue, 0.6, 0.85) } else { hsv(hue, 0.35, 0.7) };
            let (g, sc) = if part.ball { (0, [part.h[0]; 3]) } else { (1, part.h) };
            hs.push(self.add_dynamic(rb, col, g, sc, color));
            centers.push(vector![part.c[0], part.c[1], part.c[2]]);
        }
        for (pa, ch, w, kind, lim) in links {
            let wv = vector![w[0], w[1], w[2]];
            let a1 = point![wv.x - centers[pa].x, wv.y - centers[pa].y, wv.z - centers[pa].z];
            let a2 = point![wv.x - centers[ch].x, wv.y - centers[ch].y, wv.z - centers[ch].z];
            let joint: GenericJoint = match kind {
                0 => SphericalJointBuilder::new()
                    .local_anchor1(a1)
                    .local_anchor2(a2)
                    .limits(JointAxis::AngX, [-lim, lim])
                    .limits(JointAxis::AngY, [-lim, lim])
                    .limits(JointAxis::AngZ, [-lim, lim])
                    .contacts_enabled(false)
                    .build()
                    .into(),
                1 => RevoluteJointBuilder::new(Vector::x_axis())
                    .local_anchor1(a1)
                    .local_anchor2(a2)
                    .limits([-2.4, 0.0])
                    .contacts_enabled(false)
                    .build()
                    .into(),
                _ => RevoluteJointBuilder::new(Vector::x_axis())
                    .local_anchor1(a1)
                    .local_anchor2(a2)
                    .limits([0.0, 2.4])
                    .contacts_enabled(false)
                    .build()
                    .into(),
            };
            self.joints.insert(hs[pa], hs[ch], joint, true);
        }
    }

    fn radial_impulse(&mut self, center: [f32; 3], radius: f32, strength: f32) {
        let c = vector![center[0], center[1], center[2]];
        for (_, b) in self.bodies.iter_mut() {
            if !b.is_dynamic() {
                continue;
            }
            let d = b.translation() - c;
            let dist = d.norm();
            if dist > radius {
                continue;
            }
            let fall = 1.0 - dist / radius;
            let dir = if dist > 1e-4 { d / dist } else { vector![0.0, 1.0, 0.0] };
            let dv = (dir + vector![0.0, 0.35, 0.0]) * (strength * fall);
            let m = b.mass();
            b.apply_impulse(dv * m, true);
        }
    }

    fn write_instances(&mut self) {
        let mut offsets = [0usize; 2];
        for g in 0..2 {
            offsets[g] = self.groups[g].n_static as usize;
        }
        for d in &self.draws {
            let b = &self.bodies[d.body];
            let t = b.translation();
            let q = b.rotation().coords;
            let m = compose([t.x, t.y, t.z], [q[0], q[1], q[2], q[3]], d.scale);
            let off = offsets[d.group];
            self.groups[d.group].mats[off * 16..off * 16 + 16].copy_from_slice(&m);
            offsets[d.group] += 1;
        }
    }
}

#[allow(non_snake_case)]
mod Group_ {
    use rapier3d::prelude::Group;
    pub const GROUND: Group = Group::GROUP_31;
    pub const BODY: Group = Group::GROUP_1;
    pub const ALL: Group = Group::ALL;
}

impl Scene for PhysScene {
    fn step(&mut self) {
        match self.kind {
            Kind::Balls { center, radius, strength, at } | Kind::Boxes { center, radius, strength, at } => {
                if self.step_idx == at {
                    self.radial_impulse(center, radius, strength);
                }
            }
            Kind::Ragdolls => {}
        }
        self.pipeline.step(
            &vector![0.0, -9.81, 0.0],
            &self.params,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multibody,
            &mut self.ccd,
            None,
            &(),
            &(),
        );
        self.step_idx += 1;
        self.write_instances();
    }
    fn groups(&self) -> &[DrawGroup] {
        &self.groups
    }
    fn stats(&self) -> SimStats {
        let mut contacts = 0u32;
        for pair in self.narrow.contact_pairs() {
            for m in &pair.manifolds {
                contacts += m.points.len() as u32;
            }
        }
        SimStats {
            bodies: self.draws.len() as u32,
            active: self.islands.active_dynamic_bodies().len() as u32,
            contacts,
        }
    }
    fn step_index(&self) -> u32 {
        self.step_idx
    }
    fn phases(&self) -> Vec<Phase> {
        self.phases.clone()
    }
    fn total_steps(&self) -> u32 {
        self.total
    }
}

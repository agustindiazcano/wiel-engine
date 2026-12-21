// Shared vertex animation for every beast rig (see src/engine/mesh/beasts.rs for pivots).
// Species are selected by the part id range baked in the vertex normal.w.
const BPI: f32 = 3.14159265359;

struct BeastInstanceInput {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = uniform scale
    @location(4) anim_params: vec3<f32>, // x = yaw, y = gait phase, z = death_t (0..1)
};

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
};

fn rot_x(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

fn rot_y(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

fn rot_z(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

fn about_x(ps: Posed, pivot: vec3<f32>, a: f32) -> Posed {
    return Posed(pivot + rot_x(ps.p - pivot, a), rot_x(ps.n, a));
}

fn about_y(ps: Posed, pivot: vec3<f32>, a: f32) -> Posed {
    return Posed(pivot + rot_y(ps.p - pivot, a), rot_y(ps.n, a));
}

fn about_z(ps: Posed, pivot: vec3<f32>, a: f32) -> Posed {
    return Posed(pivot + rot_z(ps.p - pivot, a), rot_z(ps.n, a));
}

fn side_of(right: bool) -> f32 {
    return select(-1.0, 1.0, right);
}

// Theropods (raptor, rex): parts 0..=15
fn animate_theropod(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32) -> Posed {
    var ps = ps_in;
    if (part == 2 || part == 3) {
        let s = side_of(part == 3);
        let ph = phase + select(0.0, BPI, part == 3);
        if (ps_in.p.y < 0.62) {
            ps = about_x(ps, vec3<f32>(s * 0.25, 0.58, 0.22), max(0.0, cos(ph)) * 0.6 * alive);
        }
        ps = about_x(ps, vec3<f32>(s * 0.20, 0.98, 0.0), -sin(ph) * 0.62 * alive);
    } else {
        if (part == 5) {
            ps = about_y(ps, vec3<f32>(0.0, 1.0, -1.25), sin(phase - 1.5) * 0.38 * alive);
        }
        if (part == 4 || part == 5) {
            ps = about_y(ps, vec3<f32>(0.0, 1.0, -0.36), sin(phase - 0.7) * 0.22 * alive);
            ps = about_x(ps, vec3<f32>(0.0, 1.0, -0.36), -0.05 + cos(phase * 2.0) * 0.04 * alive);
        }
        if (part == 1) {
            ps = about_x(ps, vec3<f32>(0.0, 1.30, 0.80), sin(phase * 2.0) * 0.07 * alive);
            ps = about_y(ps, vec3<f32>(0.0, 1.30, 0.80), sin(phase * 0.37) * 0.18 * alive);
        }
        if (part == 6) {
            ps = about_x(ps, vec3<f32>(0.0, 1.05, 0.55), sin(phase * 2.0 + 0.5) * 0.25 * alive);
        }
        ps = about_x(ps, vec3<f32>(0.0, 0.98, 0.0), sin(phase * 2.0) * 0.035 * alive);
    }
    ps.p.y = ps.p.y + abs(sin(phase)) * 0.06 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.0, 0.0), d * 1.42);
        ps.p.y = ps.p.y + d * 0.18;
    }
    return ps;
}

// Land squid: parts 16..=31
fn animate_squid(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let p0 = ps_in.p;
    if (part >= 18 && part <= 25) {
        let k = f32(part - 18);
        let a = k * BPI * 0.25 + BPI * 0.125;
        let t = clamp((length(p0.xz) - 0.32) / 1.35, 0.0, 1.0);
        let ph = phase + f32((part - 18) % 2) * BPI + k * 0.3;
        let tangent = vec3<f32>(-sin(a), 0.0, cos(a));
        let lift = max(0.0, sin(ph)) * 0.32 * t * alive;
        let sweep = cos(ph) * 0.30 * t * t * alive;
        let writhe = sin(time * 2.6 + k * 1.7) * 0.06 * t;
        ps.p = ps.p + tangent * (sweep + writhe) + vec3<f32>(0.0, lift, 0.0);
        ps.p = ps.p + vec3<f32>(cos(a), 0.0, sin(a)) * (d * 0.55 * t);
    } else if (part == 26 || part == 27) {
        let s = side_of(part == 27);
        let t = clamp((p0.z - 0.35) / 1.9, 0.0, 1.0);
        ps.p.x = ps.p.x + sin(phase * 1.7 + s * 1.3) * 0.38 * t * t * alive;
        ps.p.y = ps.p.y + (sin(phase * 1.3 + s) * 0.30 + 0.12) * t * t * alive;
    } else {
        let pulse = 1.0 + sin(phase * 2.0) * 0.06 * alive * clamp(p0.y - 1.0, 0.0, 1.0);
        ps.p.x = ps.p.x * pulse;
        ps.p.z = ps.p.z * pulse;
        ps = about_z(ps, vec3<f32>(0.0, 0.8, 0.0), sin(phase) * 0.05 * alive);
        ps.p.y = ps.p.y + abs(sin(phase)) * 0.07 * alive;
    }
    if (d > 0.001) {
        ps.p.y = ps.p.y * (1.0 - 0.72 * d) + 0.04 * d;
        ps.p.x = ps.p.x * (1.0 + 0.3 * d);
        ps.p.z = ps.p.z * (1.0 + 0.3 * d);
    }
    return ps;
}

// Humanoid machines: parts 32..=47
fn animate_humanoid(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let right = part == 35 || part == 37;
    let s = side_of(right);
    let ph = phase + select(0.0, BPI, right);
    if (part == 36 || part == 37) {
        if (ps_in.p.y < 0.55) {
            ps = about_x(ps, vec3<f32>(s * 0.12, 0.52, 0.02), max(0.0, cos(ph)) * 0.75 * alive);
        }
        ps = about_x(ps, vec3<f32>(s * 0.11, 0.95, 0.0), -sin(ph) * 0.5 * alive);
    } else {
        if (part == 34 || part == 35) {
            if (ps_in.p.y < 1.22) {
                ps = about_x(ps, vec3<f32>(s * 0.29, 1.20, 0.0), -0.38);
            }
            ps = about_x(ps, vec3<f32>(s * 0.27, 1.48, 0.0), sin(ph) * 0.42 * alive);
        }
        if (part == 33) {
            ps = about_y(ps, vec3<f32>(0.0, 1.6, 0.0), sin(time * 0.9 + phase * 0.13) * 0.35 * alive);
        }
        ps = about_x(ps, vec3<f32>(0.0, 0.95, 0.0), 0.07 + sin(phase * 2.0) * 0.02 * alive);
    }
    ps.p.y = ps.p.y + abs(sin(phase)) * 0.035 * alive;
    if (d > 0.001) {
        ps = about_x(ps, vec3<f32>(0.0, 0.0, -0.1), -d * 1.5);
        ps.p.y = ps.p.y + d * 0.12;
    }
    return ps;
}

// Hunter-seeker: parts 48..=63 (hovering)
fn animate_sentinel(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let p0 = ps_in.p;
    if (part >= 50) {
        let k = f32(part - 50);
        let t = clamp((-0.5 - p0.z) / 2.6, 0.0, 1.0);
        let w = phase * 2.2 + time * 1.5 - t * 5.0 + k * 0.8;
        ps.p.x = ps.p.x + sin(w) * 0.32 * t;
        ps.p.y = ps.p.y + cos(w * 0.9 + k) * 0.22 * t - d * t * 1.1;
    } else if (p0.z > 0.72) {
        // Mandibles snap open and shut.
        let snap = (sin(time * 7.0 + phase) * 0.5 + 0.5) * 0.25 * alive;
        ps = about_y(ps, vec3<f32>(0.0, 1.7, 0.70), snap * sign(p0.x));
    }
    ps = about_x(ps, vec3<f32>(0.0, 1.7, 0.0), 0.12 * alive);
    ps.p.y = ps.p.y + sin(phase * 0.9 + time * 1.3) * 0.13 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 1.7, 0.0), d * 0.85);
        ps.p.y = ps.p.y - d * 1.38;
    }
    return ps;
}

// Siege walker: parts 64..=79 (tripod gait)
fn animate_walker(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32) -> Posed {
    var ps = ps_in;
    if (part >= 65) {
        let k = part - 65;
        let kf = f32(k);
        let a = select(BPI + 0.9 - 0.9 * (kf - 3.0), -0.9 + 0.9 * kf, k < 3);
        let ph = phase + f32(k % 2) * BPI;
        let hip = vec3<f32>(cos(a) * 0.9, 2.5, sin(a) * 1.1);
        let lw = clamp(1.0 - ps_in.p.y / 3.45, 0.0, 1.0);
        ps = about_y(ps, hip, sin(ph) * 0.22 * alive);
        ps.p.y = ps.p.y + max(0.0, cos(ph)) * 0.65 * lw * alive;
        if (d > 0.001) {
            ps.p.y = ps.p.y * (1.0 - 0.5 * d);
            ps.p.x = ps.p.x * (1.0 + 0.25 * d * lw);
            ps.p.z = ps.p.z * (1.0 + 0.25 * d * lw);
        }
    } else {
        ps = about_z(ps, vec3<f32>(0.0, 2.6, 0.0), sin(phase) * 0.035 * alive);
        ps.p.y = ps.p.y + sin(phase * 2.0) * 0.08 * alive;
        if (d > 0.001) {
            ps = about_x(ps, vec3<f32>(0.0, 2.6, 0.0), d * 0.22);
            ps.p.y = ps.p.y - d * 1.45;
        }
    }
    return ps;
}

fn animate_beast(part: i32, pos: vec3<f32>, nrm: vec3<f32>, anim: vec3<f32>, time: f32) -> Posed {
    let phase = anim.y;
    let d = anim.z;
    let alive = select(1.0, 0.0, d > 0.001);
    let ps = Posed(pos, nrm);
    if (part < 16) {
        return animate_theropod(part, ps, phase, d, alive);
    } else if (part < 32) {
        return animate_squid(part, ps, phase, d, alive, time);
    } else if (part < 48) {
        return animate_humanoid(part, ps, phase, d, alive, time);
    } else if (part < 64) {
        return animate_sentinel(part, ps, phase, d, alive, time);
    }
    return animate_walker(part, ps, phase, d, alive);
}

// Local-to-world placement shared by all passes.
fn beast_world(ps: Posed, inst: BeastInstanceInput) -> Posed {
    let yaw = inst.anim_params.x;
    let s = abs(inst.pos_scale.w);
    return Posed(inst.pos_scale.xyz + rot_y(ps.p, yaw) * s, normalize(rot_y(ps.n, yaw)));
}

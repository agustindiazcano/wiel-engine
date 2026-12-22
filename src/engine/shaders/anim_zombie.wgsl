// Zombie skeleton. Part ids (normal.w): 0 torso, 1 head, 2/3 upper arms (+X / -X), 4/5 thighs,
// 6/7 shins, 8/9 forearms. Even = +X side. Pivots must match mesh/zombie.rs.

struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos (y = terrain height), w = uniform scale
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
};

fn turn(q: Posed, pivot: vec3<f32>, angle: f32) -> Posed {
    return Posed(pivot + rot_x(q.p - pivot, angle), rot_x(q.n, angle));
}

fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed {
    let part = i32(round(vert.normal.w * 127.0));
    let phase = inst.anim_params.y;
    let death_t = inst.anim_params.z;
    let alive = select(1.0, 0.0, death_t > 0.001);
    let side = select(-1.0, 1.0, (part & 1) == 0);
    let swing = sin(phase) * side * alive;
    let lift = max(cos(phase) * side, 0.0) * alive;

    let hip = vec3<f32>(0.0, 0.92, 0.0);
    var q = Posed(vert.pos, vert.normal.xyz);

    if (part >= 4 && part <= 7) {
        if (part >= 6) {
            q = turn(q, vec3<f32>(side * 0.105, 0.49, 0.0), 0.16 + lift * 0.85);
        }
        q = turn(q, vec3<f32>(side * 0.10, 0.92, 0.0), -0.12 - swing * 0.46);
        q.p.y = q.p.y - 0.012;
    } else {
        if (part == 1) {
            // Loose neck: the head lolls out of step with the gait.
            q = turn(q, vec3<f32>(0.0, 1.46, 0.0), -0.10 + sin(phase * 0.5) * 0.12 * alive);
        } else if (part >= 2) {
            if (part >= 8) {
                q = turn(q, vec3<f32>(side * 0.205, 1.13, 0.0), -0.42 - 0.18 * side + sin(phase + 1.1) * 0.10 * alive);
            }
            // Asymmetric reach: one arm grabs, the other hangs lower.
            q = turn(q, vec3<f32>(side * 0.19, 1.42, 0.0), -0.98 + side * 0.26 + swing * 0.20);
        }
        let sway = sin(phase) * 0.06 * alive;
        q = turn(q, hip, 0.20);
        q.p = vec3<f32>(q.p.x + (q.p.y - hip.y) * sway, q.p.y + abs(sin(phase)) * 0.035 * alive, q.p.z);
    }

    if (death_t > 0.001) {
        q = turn(q, vec3<f32>(0.0, 0.12, 0.0), death_t * 1.48);
        q.p.y = q.p.y - death_t * 0.05;
    }
    return q;
}

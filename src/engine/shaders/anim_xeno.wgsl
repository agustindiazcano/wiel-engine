// Xenomorph skeleton. Part ids (normal.w): 0 torso, 1 head, 2/3 arms, 4/5 legs, 6 tail root,
// 7 tail tip. Pivots must match mesh/xeno.rs. Negative scale selects the quadruped Runner gait.

struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = signed scale (< 0 => quadruped Runner)
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed {
    let part = i32(round(vert.normal.w * 127.0));
    let is_quad = inst.pos_scale.w < 0.0;
    let walk_phase = inst.anim_params.y;
    let death_t = inst.anim_params.z;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let gait = sin(walk_phase);
    let swing = gait * alive_mult;
    let bob = abs(gait) * select(0.055, 0.075, is_quad) * alive_mult;

    let hip_pivot = vec3<f32>(0.0, 0.76, 0.0);
    let neck_pivot = vec3<f32>(0.0, 1.44, 0.02);
    let tail_root = vec3<f32>(0.0, 0.78, -0.18);
    let tail_mid = vec3<f32>(0.0, 0.86, -1.15);

    let lean = select(0.24, 1.18, is_quad);
    let body_drop = select(0.0, 0.28, is_quad);

    var q = Posed(vert.pos, vert.normal.xyz);

    if (part == 4 || part == 5) {
        let side = select(-0.16, 0.16, part == 5);
        let sign_s = select(1.0, -1.0, part == 5);
        let pivot = vec3<f32>(side, 0.76, -0.02);
        if (is_quad) {
            let gallop_leg = -sin(walk_phase + select(0.0, 0.16, part == 5)) * 0.85 * alive_mult;
            // Crouch: compress the leg below the hip before rotating it.
            q.p.y = pivot.y + (q.p.y - pivot.y) * 0.72;
            q = turn(q, pivot, 0.42 + gallop_leg);
            q.p.y = q.p.y - body_drop + bob * 0.5;
        } else {
            q = turn(q, pivot, sign_s * swing * 0.62);
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.6 + select(0.0, 0.15, part == 3)) * 0.75 * alive_mult;
            q = turn(q, pivot, -lean + gallop_arm);
        } else {
            q = turn(q, pivot, -0.85 + sign_s * swing * 0.35);
        }
        q = turn(q, hip_pivot, lean);
        q.p.y = q.p.y - body_drop + bob;
    } else if (part == 6 || part == 7) {
        let yaw1 = sin_cos(sin(walk_phase * 1.65) * 0.48 * alive_mult);
        // Dying: cancel the body fall so the tail drops flat behind the corpse.
        let pitch1 = sin_cos(cos(walk_phase * 1.3) * 0.22 * alive_mult - death_t * 1.42);

        if (part == 7) {
            let yaw2 = sin_cos(sin(walk_phase * 1.65 - 1.1) * 0.72 * alive_mult);
            let pitch2 = sin_cos(cos(walk_phase * 1.3 - 0.8) * 0.35 * alive_mult);
            q.p = tail_mid + rot_y(rot_x(q.p - tail_mid, pitch2), yaw2);
            q.n = rot_y(rot_x(q.n, pitch2), yaw2);
        }

        q.p = tail_root + rot_y(rot_x(q.p - tail_root, pitch1), yaw1);
        q.n = rot_y(rot_x(q.n, pitch1), yaw1);

        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, sin_cos(lean));
        q.p = q.p + (attached_root - tail_root);
        q.p.y = q.p.y - body_drop + bob * 0.8;
    } else {
        if (part == 1) {
            q = turn(q, neck_pivot, select(-0.14, -0.82, is_quad));
        }
        q = turn(q, hip_pivot, lean);
        q.p.y = q.p.y - body_drop + bob;
    }

    if (is_dying) {
        q = turn(q, vec3<f32>(0.0, 0.14, 0.0), death_t * 1.48);
        q.p.y = q.p.y - death_t * 0.05;
    }
    return q;
}

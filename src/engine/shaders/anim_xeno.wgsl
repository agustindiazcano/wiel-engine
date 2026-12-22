// Xenomorph skeleton. Part ids (normal.w): 0 torso, 1 head, 2/3 arms, 4/5 legs, 6 tail root,
// 7 tail tip. Pivots must match mesh/xeno.rs. Negative scale selects the quadruped Runner gait.

struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = signed scale (< 0 => quadruped Runner)
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
};

fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed {
    let part = i32(round(vert.normal.w * 127.0));
    let is_quad = inst.pos_scale.w < 0.0;
    let walk_phase = inst.anim_params.y;
    let death_t = inst.anim_params.z;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let swing = sin(walk_phase) * alive_mult;
    let bob = abs(sin(walk_phase)) * select(0.055, 0.075, is_quad) * alive_mult;

    let hip_pivot = vec3<f32>(0.0, 0.76, 0.0);
    let neck_pivot = vec3<f32>(0.0, 1.44, 0.02);
    let tail_root = vec3<f32>(0.0, 0.78, -0.18);
    let tail_mid = vec3<f32>(0.0, 0.86, -1.15);

    let lean = select(0.24, 1.18, is_quad);
    let body_drop = select(0.0, 0.28, is_quad);

    var p = vert.pos;
    var n = vert.normal.xyz;

    if (part == 4 || part == 5) {
        let side = select(-0.16, 0.16, part == 5);
        let sign_s = select(1.0, -1.0, part == 5);
        let pivot = vec3<f32>(side, 0.76, -0.02);
        if (is_quad) {
            let gallop_leg = -sin(walk_phase + select(0.0, 0.16, part == 5)) * 0.85 * alive_mult;
            let rel = p - pivot;
            let crouched = vec3<f32>(rel.x, rel.y * 0.72, rel.z);
            let angle = 0.42 + gallop_leg;
            p = pivot + rot_x(crouched, angle);
            n = rot_x(n, angle);
            p.y = p.y - body_drop + bob * 0.5;
        } else {
            let angle = sign_s * swing * 0.62;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.6 + select(0.0, 0.15, part == 3)) * 0.75 * alive_mult;
            let angle = -lean + gallop_arm;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        } else {
            let angle = -0.85 + sign_s * swing * 0.35;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y - body_drop + bob;
    } else if (part == 6 || part == 7) {
        let yaw1 = sin(walk_phase * 1.65) * 0.48 * alive_mult;
        // Dying: cancel the body fall so the tail drops flat behind the corpse.
        let pitch1 = cos(walk_phase * 1.3) * 0.22 * alive_mult - death_t * 1.42;

        if (part == 7) {
            let yaw2 = sin(walk_phase * 1.65 - 1.1) * 0.72 * alive_mult;
            let pitch2 = cos(walk_phase * 1.3 - 0.8) * 0.35 * alive_mult;
            let d2 = p - tail_mid;
            p = tail_mid + rot_y(rot_x(d2, pitch2), yaw2);
            n = rot_y(rot_x(n, pitch2), yaw2);
        }

        let d1 = p - tail_root;
        p = tail_root + rot_y(rot_x(d1, pitch1), yaw1);
        n = rot_y(rot_x(n, pitch1), yaw1);

        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, lean);
        p = p + (attached_root - tail_root);
        p.y = p.y - body_drop + bob * 0.8;
    } else {
        if (part == 1) {
            let head_counter = select(-0.14, -0.82, is_quad);
            p = neck_pivot + rot_x(p - neck_pivot, head_counter);
            n = rot_x(n, head_counter);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y - body_drop + bob;
    }

    if (is_dying) {
        let fall_pivot = vec3<f32>(0.0, 0.14, 0.0);
        let fall_angle = death_t * 1.48;
        p = fall_pivot + rot_x(p - fall_pivot, fall_angle);
        n = rot_x(n, fall_angle);
        p.y = p.y - death_t * 0.05;
    }
    return Posed(p, n);
}

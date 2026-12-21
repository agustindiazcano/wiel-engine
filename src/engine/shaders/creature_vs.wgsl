// Shared vertex stages for GPU-animated creatures. The prepended module provides
// `animate(vert, inst) -> Posed`.

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
};

// Pitches the position around `pivot` and the normal with it.
fn turn(q: Posed, pivot: vec3<f32>, angle: f32) -> Posed {
    let sc = sin_cos(angle);
    return Posed(pivot + rot_x(q.p - pivot, sc), rot_x(q.n, sc));
}

fn creature_world(p: vec3<f32>, yaw: vec2<f32>, inst: CreatureInstance) -> vec3<f32> {
    return inst.pos_scale.xyz + rot_y(p, yaw) * abs(inst.pos_scale.w);
}

@vertex
fn vs_main(vert: VertexInput, inst: CreatureInstance) -> VertexOutput {
    let posed = animate(vert, inst);
    let yaw = sin_cos(inst.anim_params.x);
    let world = creature_world(posed.p, yaw, inst);
    return surface_output(world, rot_y(posed.n, yaw), vert.pos, vert, inst.inst_color.rgb, -inst.inst_color.a);
}

@vertex
fn vs_shadow(vert: VertexInput, inst: CreatureInstance) -> @builtin(position) vec4<f32> {
    let world = creature_world(animate(vert, inst).p, sin_cos(inst.anim_params.x), inst);
    return scene.light_view_proj * vec4<f32>(world, 1.0);
}

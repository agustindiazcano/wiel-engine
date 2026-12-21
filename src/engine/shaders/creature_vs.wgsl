// Shared vertex stages for GPU-animated creatures. The prepended module provides
// `animate(vert, inst) -> Posed`.

fn creature_world(p: vec3<f32>, inst: CreatureInstance) -> vec4<f32> {
    return vec4<f32>(inst.pos_scale.xyz + rot_y(p, inst.anim_params.x) * abs(inst.pos_scale.w), 1.0);
}

@vertex
fn vs_main(vert: VertexInput, inst: CreatureInstance) -> VertexOutput {
    let posed = animate(vert, inst);
    let world = creature_world(posed.p, inst).xyz;
    let n = rot_y(posed.n, inst.anim_params.x);
    return surface_output(world, n, vert.pos, vert, inst.inst_color.rgb, -inst.inst_color.a);
}

@vertex
fn vs_shadow(vert: VertexInput, inst: CreatureInstance) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * creature_world(animate(vert, inst).p, inst);
}

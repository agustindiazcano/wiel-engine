// Shared vertex stages for GPU-animated creatures. The prepended module provides
// `animate(vert, inst) -> Posed`.

fn creature_world(p: vec3<f32>, inst: CreatureInstance) -> vec4<f32> {
    return vec4<f32>(inst.pos_scale.xyz + rot_y(p, inst.anim_params.x) * abs(inst.pos_scale.w), 1.0);
}

@vertex
fn vs_main(vert: VertexInput, inst: CreatureInstance) -> VertexOutput {
    let posed = animate(vert, inst);
    let world_pos4 = creature_world(posed.p, inst);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world_pos4;
    out.world_pos = world_pos4.xyz;
    out.world_normal = normalize(rot_y(posed.n, inst.anim_params.x));
    out.vert_color = vert.color.rgb;
    out.inst_color = vec4<f32>(inst.inst_color.rgb, 1.0);
    out.light_pos = scene.light_view_proj * world_pos4;
    out.mat_id = unpack_mat(vert.color.a);
    out.uv_pos = vec4<f32>(vert.pos, inst.inst_color.a);
    out.uv_n = vert.normal.xyz;
    return out;
}

@vertex
fn vs_shadow(vert: VertexInput, inst: CreatureInstance) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * creature_world(animate(vert, inst).p, inst);
}

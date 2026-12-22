// Vertex stages for instanced static / rigid meshes.

struct InstanceInput {
    @location(3) model_0: vec4<f32>,
    @location(4) model_1: vec4<f32>,
    @location(5) model_2: vec4<f32>,
    @location(6) model_3: vec4<f32>,
    @location(7) inst_color: vec4<f32>,
};

fn static_world(vert: VertexInput, inst: InstanceInput) -> vec4<f32> {
    let model = mat4x4<f32>(inst.model_0, inst.model_1, inst.model_2, inst.model_3);
    var w = model * vec4<f32>(vert.pos, 1.0);
    // Wind: foliage stores its bend weight in the otherwise unused part id.
    let bend = vert.normal.w;
    if (bend > 0.0) {
        let t = scene.camera_pos.w;
        let phase = w.x * 0.35 + w.z * 0.27;
        let gust = sin(t * 1.3 + phase) * 0.6 + sin(t * 3.1 + phase * 2.3) * 0.25;
        w.x = w.x + gust * bend * 0.22;
        w.z = w.z + gust * bend * 0.13;
    }
    return w;
}

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let world_pos4 = static_world(vert, inst);
    let nmat = normal_matrix_3x3(mat4x4<f32>(inst.model_0, inst.model_1, inst.model_2, inst.model_3));

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world_pos4;
    out.world_pos = world_pos4.xyz;
    out.world_normal = normalize(nmat * vert.normal.xyz);
    out.vert_color = vert.color.rgb;
    out.inst_color = inst.inst_color;
    out.light_pos = scene.light_view_proj * world_pos4;
    out.mat_id = unpack_mat(vert.color.a);
    let obj_scale = vec3<f32>(length(inst.model_0.xyz), length(inst.model_1.xyz), length(inst.model_2.xyz));
    out.uv_pos = vec4<f32>(vert.pos * obj_scale, 0.0);
    out.uv_n = vert.normal.xyz;
    return out;
}

@vertex
fn vs_shadow(vert: VertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * static_world(vert, inst);
}

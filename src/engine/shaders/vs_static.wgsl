// Vertex stages for instanced static / rigid meshes.

struct InstanceInput {
    // First three rows of the affine model matrix.
    @location(3) row_0: vec4<f32>,
    @location(4) row_1: vec4<f32>,
    @location(5) row_2: vec4<f32>,
    @location(6) inst_color: vec4<f32>,
};

fn static_world(pos: vec3<f32>, inst: InstanceInput) -> vec3<f32> {
    let p = vec4<f32>(pos, 1.0);
    return vec3<f32>(dot(inst.row_0, p), dot(inst.row_1, p), dot(inst.row_2, p));
}

// Wind: foliage stores its bend weight in the otherwise unused part id. Not applied to the
// shadow pass, so static casters never move.
fn apply_wind(w: vec3<f32>, bend: f32) -> vec3<f32> {
    if (bend <= 0.0) {
        return w;
    }
    let t = scene.camera_pos.w;
    let phase = w.x * 0.35 + w.z * 0.27;
    let gust = sin(t * 1.3 + phase) * 0.6 + sin(t * 3.1 + phase * 2.3) * 0.25;
    return vec3<f32>(w.x + gust * bend * 0.22, w.y, w.z + gust * bend * 0.13);
}

// Cofactor matrix of the linear part: proportional to the inverse transpose without dividing
// by the determinant, whose sign still has to be applied for mirrored instances.
fn static_normal(n: vec3<f32>, inst: InstanceInput) -> vec3<f32> {
    let c0 = cross(inst.row_1.xyz, inst.row_2.xyz);
    let c1 = cross(inst.row_2.xyz, inst.row_0.xyz);
    let c2 = cross(inst.row_0.xyz, inst.row_1.xyz);
    let flip = select(1.0, -1.0, dot(inst.row_0.xyz, c0) < 0.0);
    return normalize(vec3<f32>(dot(c0, n), dot(c1, n), dot(c2, n)) * flip);
}

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let world = apply_wind(static_world(vert.pos, inst), vert.normal.w);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * vec4<f32>(world, 1.0);
    out.world_pos = world;
    out.world_normal = static_normal(vert.normal.xyz, inst);
    out.vert_color = vert.color.rgb;
    out.inst_color = inst.inst_color;
    out.light_pos = scene.light_view_proj * vec4<f32>(world, 1.0);
    out.mat_id = unpack_mat(vert.color.a);
    // Object scale = length of each matrix column.
    let obj_scale = sqrt(inst.row_0.xyz * inst.row_0.xyz + inst.row_1.xyz * inst.row_1.xyz + inst.row_2.xyz * inst.row_2.xyz);
    out.uv_pos = vec4<f32>(vert.pos * obj_scale, 0.0);
    out.uv_n = vert.normal.xyz;
    return out;
}

@vertex
fn vs_shadow(vert: VertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * vec4<f32>(static_world(vert.pos, inst), 1.0);
}

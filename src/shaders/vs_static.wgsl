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
    var world = apply_wind(static_world(vert.pos, inst), vert.normal.w);
    if (scene.light_count.w > 0.0 && unpack_mat(vert.color.a) == MAT_WATER) {
        world.y = world.y + waves(world.xz).x;
    }

    // Object scale = length of each matrix column.
    let obj_scale = sqrt(inst.row_0.xyz * inst.row_0.xyz + inst.row_1.xyz * inst.row_1.xyz + inst.row_2.xyz * inst.row_2.xyz);
    // Alpha above 1 marks emissive instances.
    let glow = select(0.0, inst.inst_color.a, inst.inst_color.a > 1.0);
    var out = surface_output(world, static_normal(vert.normal.xyz, inst), vert.pos * obj_scale, vert, inst.inst_color.rgb, glow);
    // Negative part id: window with a room behind it.
    let code = round(-vert.normal.w * 127.0);
    if (code >= 1.0) {
        out.obj_pos = vec4<f32>(room_corner(code), 0.0, out.obj_pos.w);
        out.mat_params = vec4<f32>(inst.row_0.w * 1.7 + inst.row_2.w * 0.9, select(0.0, 1.0, out.mat_id == MAT_GLOW), 0.0, 0.0);
        out.mat_id = MAT_ROOM;
        out.world_pos.w = 0.0;
    }
    return out;
}

// Depth prepass: the pipeline masks the color out.
@fragment
fn fs_depth() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@vertex
fn vs_shadow(vert: VertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * vec4<f32>(static_world(vert.pos, inst), 1.0);
}

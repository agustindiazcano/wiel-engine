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

// Grass bending around one nearby actor/vehicle capsule (`[center.xyz, radius]`).
fn grass_push_one(w: vec3<f32>, cap: vec4<f32>, bend: f32) -> vec3<f32> {
    let r = cap.w;
    if (r <= 0.05) {
        return vec3<f32>(0.0);
    }
    let rel = w.xz - cap.xz;
    let dy = abs(w.y - cap.y);
    let reach = r + 0.65;
    let d2 = dot(rel, rel);
    if (d2 >= reach * reach || dy > r + 1.4) {
        return vec3<f32>(0.0);
    }
    let inv_d = inverseSqrt(max(d2, 0.0025));
    let dist = d2 * inv_d;
    let strength = (1.0 - dist / reach) * bend;
    let push = rel * inv_d * (strength * min(r * 0.65 + 0.25, 0.72));
    return vec3<f32>(push.x, -strength * 0.28, push.y);
}

// Radial foliage shockwave displacement from one active explosion (`[center.xyz, radius]`).
fn foliage_blast_one(w: vec3<f32>, blast: vec4<f32>, strength: f32, bend: f32, t: f32) -> vec3<f32> {
    let radius = blast.w;
    if (strength <= 0.005 || radius <= 0.1) {
        return vec3<f32>(0.0);
    }
    let rel = w.xz - blast.xz;
    let dy = abs(w.y - blast.y);
    let d2 = dot(rel, rel);
    if (d2 >= radius * radius || dy > radius * 0.65 + 3.0) {
        return vec3<f32>(0.0);
    }
    let inv_d = inverseSqrt(max(d2, 0.04));
    let dist = d2 * inv_d;
    let falloff = 1.0 - dist / radius;
    let flutter = 1.0 + sin(t * 28.0 - dist * 3.2) * 0.18;
    let amp = falloff * (0.55 + 0.45 * falloff) * strength * bend * flutter;
    let push = rel * inv_d * (amp * 1.35);
    return vec3<f32>(push.x, -amp * 0.52, push.y);
}

// Wind + actor grass collision + explosion shockwaves: foliage stores its bend weight in normal.w.
fn apply_wind(w: vec3<f32>, bend: f32) -> vec3<f32> {
    if (bend <= 0.0) {
        return w;
    }
    let t = scene.camera_pos.w;
    let phase = w.x * 0.35 + w.z * 0.27;
    let gust = sin(t * 1.3 + phase) * 0.6 + sin(t * 3.1 + phase * 2.3) * 0.25;
    var out = vec3<f32>(w.x + gust * bend * 0.22, w.y, w.z + gust * bend * 0.13);
    // Unrolled in groups of 4 to avoid dynamic uniform indexing spills on iGPUs.
    if (scene.fx[9].z > 0.5 && scene.fx[9].x > 0.0) {
        let count = scene.fx[9].x;
        var delta = vec3<f32>(0.0);
        if (count > 0.0) {
            delta += grass_push_one(w, scene.capsules[0], bend);
            delta += grass_push_one(w, scene.capsules[1], bend);
            delta += grass_push_one(w, scene.capsules[2], bend);
            delta += grass_push_one(w, scene.capsules[3], bend);
        }
        if (count > 4.0) {
            delta += grass_push_one(w, scene.capsules[4], bend);
            delta += grass_push_one(w, scene.capsules[5], bend);
            delta += grass_push_one(w, scene.capsules[6], bend);
            delta += grass_push_one(w, scene.capsules[7], bend);
        }
        if (count > 8.0) {
            delta += grass_push_one(w, scene.capsules[8], bend);
            delta += grass_push_one(w, scene.capsules[9], bend);
            delta += grass_push_one(w, scene.capsules[10], bend);
            delta += grass_push_one(w, scene.capsules[11], bend);
        }
        if (count > 12.0) {
            delta += grass_push_one(w, scene.capsules[12], bend);
            delta += grass_push_one(w, scene.capsules[13], bend);
            delta += grass_push_one(w, scene.capsules[14], bend);
            delta += grass_push_one(w, scene.capsules[15], bend);
        }
        out = out + clamp(delta, vec3<f32>(-0.85, -0.45, -0.85), vec3<f32>(0.85, 0.0, 0.85));
    }
    if (dot(scene.foliage_blast_strength, vec4<f32>(1.0)) > 0.005) {
        var bdelta = vec3<f32>(0.0);
        bdelta += foliage_blast_one(w, scene.foliage_blasts[0], scene.foliage_blast_strength.x, bend, t);
        bdelta += foliage_blast_one(w, scene.foliage_blasts[1], scene.foliage_blast_strength.y, bend, t);
        bdelta += foliage_blast_one(w, scene.foliage_blasts[2], scene.foliage_blast_strength.z, bend, t);
        bdelta += foliage_blast_one(w, scene.foliage_blasts[3], scene.foliage_blast_strength.w, bend, t);
        out = out + clamp(bdelta, vec3<f32>(-1.45, -0.75, -1.45), vec3<f32>(1.45, 0.0, 1.45));
    }
    return out;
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
    let mat_id = unpack_mat(vert.color.a);
    let water_id = select(0.0, -inst.inst_color.a, mat_id == MAT_WATER && inst.inst_color.a < 0.0);
    if (water_id == 0.0 && scene.light_count.w > 0.0 && mat_id == MAT_WATER) {
        world.y = world.y + waves(world.xz).x;
    }

    // Object scale = length of each matrix column.
    let obj_scale = sqrt(inst.row_0.xyz * inst.row_0.xyz + inst.row_1.xyz * inst.row_1.xyz + inst.row_2.xyz * inst.row_2.xyz);
    // Alpha above 1 marks emissive instances.
    let glow = select(0.0, inst.inst_color.a, inst.inst_color.a > 1.0);
    var out = surface_output(world, static_normal(vert.normal.xyz, inst), vert.pos * obj_scale, vert, inst.inst_color.rgb, glow);
    out.mat_params.w = select(out.mat_params.w, water_id, mat_id == MAT_WATER);
    // Negative part id: window with a room behind it, except on a ground, where it is its mix.
    let code = round(-vert.normal.w * 127.0);
    if (code >= 1.0 && out.mat_id != MAT_GROUND) {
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
    var world = static_world(vert.pos, inst);
    if (scene.fx[9].w > 0.5 && vert.normal.w > 0.0) {
        world = apply_wind(world, vert.normal.w);
    }
    return scene.light_view_proj * vec4<f32>(world, 1.0);
}

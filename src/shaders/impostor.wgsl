// RAM-Cached Octahedral Impostors for distant trees, palms, and storm clouds.
// Turns a 500-800 triangle distant prop into a single camera-facing quad with octahedral
// view selection, directional PBR lighting, and atmospheric fog.

struct ImpostorInst {
    // xyz = world center, w = world radius (half quad size)
    @location(0) pos_r: vec4<f32>,
    // rgb = linear tint, a = atlas layer index
    @location(1) tint_layer: vec4<f32>,
    // x = yaw (rad), y = scale_y, zw = reserved
    @location(2) extra: vec4<f32>,
};

@group(1) @binding(0) var imp_albedo: texture_2d_array<f32>;
@group(1) @binding(1) var imp_normal: texture_2d_array<f32>;
@group(1) @binding(2) var imp_sampler: sampler;

struct ImpOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) @interpolate(flat) tint_layer: vec4<f32>,
    @location(3) @interpolate(flat) cell_uv: vec2<f32>,
    @location(4) @interpolate(flat) yaw: f32,
};

const OCT_GRID: f32 = 8.0;

// Hemi-octahedral mapping from upper-hemisphere view direction `d` (d.y >= 0) to [0, 1]^2.
fn hemi_oct_encode(d: vec3<f32>) -> vec2<f32> {
    let v = vec3<f32>(d.x, max(d.y, 0.001), d.z);
    let p = v.xz / (abs(v.x) + v.y + abs(v.z));
    return vec2<f32>(p.x + p.y, p.x - p.y) * 0.5 + 0.5;
}

@vertex
fn vs_impostor(@builtin(vertex_index) vi: u32, inst: ImpostorInst) -> ImpOut {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let to_cam = normalize(scene.camera_pos.xyz - inst.pos_r.xyz);
    let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(to_cam.y) > 0.96);
    let right = normalize(cross(up_ref, to_cam));
    let up = cross(to_cam, right);

    let r = inst.pos_r.w;
    let world = inst.pos_r.xyz + right * (corner.x * r) + up * (corner.y * r * inst.extra.y);

    // Rotate view direction into instance local space (-yaw) to select the matching octahedral cell.
    let c = cos(-inst.extra.x);
    let s = sin(-inst.extra.x);
    let local_view = normalize(vec3<f32>(to_cam.x * c - to_cam.z * s, max(to_cam.y, 0.02), to_cam.x * s + to_cam.z * c));
    let oct = clamp(hemi_oct_encode(local_view), vec2<f32>(0.0), vec2<f32>(0.999));
    let cell = floor(oct * OCT_GRID);

    var out: ImpOut;
    out.clip = scene.view_proj * vec4<f32>(world, 1.0);
    out.uv = corner * vec2<f32>(0.5, -0.5) + 0.5;
    out.world_pos = world;
    out.tint_layer = inst.tint_layer;
    out.cell_uv = cell / OCT_GRID;
    out.yaw = inst.extra.x;
    return out;
}

@fragment
fn fs_impostor(in: ImpOut) -> @location(0) vec4<f32> {
    let pad = 0.02;
    let local_uv = clamp(in.uv, vec2<f32>(pad), vec2<f32>(1.0 - pad));
    let atlas_uv = in.cell_uv + local_uv / OCT_GRID;
    let layer = i32(in.tint_layer.w + 0.5);

    let alb = textureSample(imp_albedo, imp_sampler, atlas_uv, layer);
    if (alb.a < 0.42) {
        discard;
    }
    let n_pack = textureSample(imp_normal, imp_sampler, atlas_uv, layer);
    let ln = normalize(n_pack.xyz * 2.0 - 1.0);
    // Around the mesh the atlas is empty (black, half a shade): take out of the filtered texel what came from there.
    let base = alb.rgb / alb.a;
    let shade = (n_pack.a - 0.5 * (1.0 - alb.a)) / alb.a;
    let c = cos(in.yaw);
    let s = sin(in.yaw);
    let n = normalize(vec3<f32>(ln.x * c - ln.z * s, ln.y, ln.x * s + ln.z * c));

    let l = scene.sun_dir.xyz;
    let ndotl = max(dot(n, l), 0.0);
    let back_sss = max(dot(-n, l), 0.0) * 0.25;
    let direct = scene.sun_color.rgb * ((ndotl + back_sss) * 2.2 * cloud_shade(in.world_pos));
    let hemi = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(n.y * 0.5 + 0.5, 0.0, 1.0)) * scene.sun_dir.w;
    var col = base * in.tint_layer.rgb * (direct + hemi * shade);

    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let fog_t = fog_factor(dist);
    let haze = air(in.world_pos, v, fog_t, scene.fog_color.rgb);
    col = mix(col, haze.rgb, haze.a);
    return vec4<f32>(view_filter(col), 1.0);
}

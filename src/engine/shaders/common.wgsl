// Shared scene contract, material table, noise and shadow filtering.
// Concatenated (Rust `concat!`) in front of every lit / shadow / sky shader module.

struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,   // xyz = camera world pos, w = elapsed time
    sun_dir: vec4<f32>,      // xyz = normalized direction TO sun/moon, w = ambient strength
    sun_color: vec4<f32>,    // rgb = sun/moon color, w = fog start
    fog_color: vec4<f32>,    // rgb = fog color, w = fog end
    sky_color: vec4<f32>,    // rgb = sky hemisphere ambient, w = graphics_mode
    ground_color: vec4<f32>, // rgb = ground bounce ambient, w = time_of_day (0 day, 1 sunset, 2 night)
    flash_pos: vec4<f32>,    // xyz = player flashlight / muzzle world pos, w = muzzle flash intensity
    flash_dir: vec4<f32>,    // xyz = player aim dir normalized, w = flashlight strength
    inv_view_proj: mat4x4<f32>,
    map_params: vec4<f32>,   // x = 1 on LV-426, y = BLACKSTORM sky (0 clear, 1 scorched), z = in space, w = radius of the planet
    light_count: vec4<f32>,  // x = active point lights
    point_lights: array<vec4<f32>, 24>, // per light: [pos.xyz, radius], [rgb, intensity]
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;
@group(0) @binding(1)
var shadow_map: texture_depth_2d;
@group(0) @binding(2)
var shadow_sampler: sampler_comparison;
@group(0) @binding(3)
var mat_albedo_rough: texture_2d_array<f32>;
@group(0) @binding(4)
var mat_normal_height: texture_2d_array<f32>;
@group(0) @binding(5)
var mat_sampler: sampler;

const PI: f32 = 3.14159265359;
// Must match SHADOW_MAP_SIZE in renderer.rs.
const SHADOW_SIZE: f32 = 1024.0;
const LOG2_TEX_SIZE: f32 = 9.0;
const TEX_SIZE: f32 = 512.0;

// Material ids: must match MAT_* in types.rs (id == texture array layer).
const MAT_TERRAIN: u32 = 0u;
const MAT_STONE: u32 = 1u;
const MAT_WOOD: u32 = 2u;
const MAT_CLOTH: u32 = 3u;
const MAT_PLAIN: u32 = 4u;
const MAT_PAINT: u32 = 5u;
const MAT_CONCRETE: u32 = 6u;
const MAT_FOLIAGE: u32 = 7u;
const MAT_RESIN: u32 = 8u;
const MAT_SKIN: u32 = 9u;
const MAT_GUNMETAL: u32 = 10u;
const MAT_BARK: u32 = 11u;
const MAT_ROCK: u32 = 12u;
const MAT_CAMO: u32 = 13u;
const MAT_CHITIN: u32 = 14u;
const MAT_TWILL: u32 = 15u;
// Self-lit: no texture layer, drawn through the emissive path.
const MAT_GLOW: u32 = 18u;
const MAT_WATER: u32 = 19u;
const MAT_LAST: f32 = 19.0;
const GLOW_STRENGTH: f32 = 1.7;
const MAX_POINT_LIGHTS: u32 = 12u;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>, // xyz = normal, w = part_id / 127 (static meshes: wind weight)
    @location(2) color: vec4<f32>,  // rgb = linear albedo, a = material id / 255
};

// Scalars share the w components. Material constants, fog, tint and shadow coordinates are
// evaluated per vertex.
struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    // w = fx: > 0 is the emissive strength, < 0 is minus the hit flash.
    @location(0) world_pos: vec4<f32>,
    // w = fog factor.
    @location(1) world_normal: vec4<f32>,
    // rgb = vertex albedo * instance tint, w = shadow map u.
    @location(2) tint: vec4<f32>,
    // Object-space position and normal for texture mapping, so textures stick to moving parts.
    // w = shadow map v and depth.
    @location(3) obj_pos: vec4<f32>,
    @location(4) obj_n: vec4<f32>,
    @location(5) @interpolate(flat) mat_params: vec4<f32>,
    @location(6) @interpolate(flat) mat_id: u32,
};

fn unpack_mat(a: f32) -> u32 {
    return u32(clamp(round(a * 255.0), 0.0, MAT_LAST));
}

// x = tiles per meter, y = POM depth (0 = no parallax), z = metallic, w = dielectric F0.
fn material_params(id: u32) -> vec4<f32> {
    switch id {
        case 0u: { return vec4<f32>(0.34, 0.030, 0.0, 0.04); }
        case 1u: { return vec4<f32>(0.70, 0.030, 0.0, 0.04); }
        case 2u: { return vec4<f32>(0.85, 0.030, 0.0, 0.04); }
        case 3u: { return vec4<f32>(4.50, 0.0, 0.0, 0.03); }
        case 4u: { return vec4<f32>(4.00, 0.0, 0.0, 0.045); }
        case 5u: { return vec4<f32>(0.55, 0.0, 0.10, 0.05); }
        case 6u: { return vec4<f32>(0.45, 0.022, 0.0, 0.04); }
        case 7u: { return vec4<f32>(2.60, 0.0, 0.0, 0.04); }
        case 8u: { return vec4<f32>(0.42, 0.055, 0.0, 0.07); }
        case 9u: { return vec4<f32>(3.60, 0.0, 0.0, 0.035); }
        case 10u: { return vec4<f32>(3.20, 0.0, 0.75, 0.05); }
        case 11u: { return vec4<f32>(0.80, 0.030, 0.0, 0.04); }
        case 12u: { return vec4<f32>(0.26, 0.026, 0.0, 0.05); }
        case 13u: { return vec4<f32>(1.70, 0.0, 0.0, 0.03); }
        case 15u: { return vec4<f32>(7.00, 0.0, 0.0, 0.03); }
        case 16u: { return vec4<f32>(8.00, 0.0, 0.0, 0.04); }
        case 17u: { return vec4<f32>(8.00, 0.0, 0.30, 0.05); }
        default: { return vec4<f32>(1.60, 0.0, 0.0, 0.09); }
    }
}

struct SurfaceUv {
    uv: vec2<f32>,
    ddx_uv: vec2<f32>,
    ddy_uv: vec2<f32>,
    lod: f32,
};

// Box-projected UV. `dpx` / `dpy` are the derivatives of the continuous object-space position
// `p`, so the axis switch on smooth surfaces never produces a mip seam.
fn surface_uv(p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, n: vec3<f32>, scale: f32) -> SurfaceUv {
    let dx = dpx * scale;
    let dy = dpy * scale;
    let a = abs(n);
    var s: SurfaceUv;
    if (a.y >= a.x && a.y >= a.z) {
        s.uv = p.xz * scale;
        // Slow domain warp hides the tile grid on ground planes (the only materials this coarse).
        if (scale < 0.40) {
            s.uv = s.uv + (1.3 * scale) * sin(p.zx * 0.23 + vec2<f32>(0.0, 1.7));
        }
        s.ddx_uv = dx.xz;
        s.ddy_uv = dy.xz;
    } else if (a.x >= a.z) {
        s.uv = p.zy * scale;
        s.ddx_uv = dx.zy;
        s.ddy_uv = dy.zy;
    } else {
        s.uv = p.xy * scale;
        s.ddx_uv = dx.xy;
        s.ddy_uv = dy.xy;
    }
    // Geometric mean of both footprint axes: sharper than max() at grazing angles, no shimmer.
    let area2 = max(dot(s.ddx_uv, s.ddx_uv) * dot(s.ddy_uv, s.ddy_uv), 1e-24);
    s.lod = clamp(0.25 * log2(area2) + LOG2_TEX_SIZE, 0.0, 9.0);
    return s;
}

// Rotations take `sc` = (sin, cos) so one evaluation serves a position and its normal.
fn sin_cos(angle: f32) -> vec2<f32> {
    return vec2<f32>(sin(angle), cos(angle));
}

fn rot_x(v: vec3<f32>, sc: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(v.x, v.y * sc.y - v.z * sc.x, v.y * sc.x + v.z * sc.y);
}

fn rot_y(v: vec3<f32>, sc: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(v.x * sc.y + v.z * sc.x, v.y, -v.x * sc.x + v.z * sc.y);
}

fn tonemap_aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn fog_factor(dist: f32) -> f32 {
    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let t = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// Per-vertex half of VertexOutput, shared by the static and creature vertex stages.
fn surface_output(world: vec3<f32>, n: vec3<f32>, obj_pos: vec3<f32>, vert: VertexInput, inst_tint: vec3<f32>, fx: f32) -> VertexOutput {
    let world4 = vec4<f32>(world, 1.0);
    // The light projection is orthographic (w = 1): map straight to shadow map uv + depth.
    let light = (scene.light_view_proj * world4).xyz;
    let shadow = vec3<f32>(light.x * 0.5 + 0.5, light.y * -0.5 + 0.5, light.z);
    let mat_id = unpack_mat(vert.color.a);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world4;
    out.world_pos = vec4<f32>(world, select(fx, GLOW_STRENGTH + abs(fx), mat_id == MAT_GLOW));
    out.world_normal = vec4<f32>(n, fog_factor(length(scene.camera_pos.xyz - world)));
    out.tint = vec4<f32>(vert.color.rgb * inst_tint, shadow.x);
    out.obj_pos = vec4<f32>(obj_pos, shadow.y);
    out.obj_n = vec4<f32>(vert.normal.xyz, shadow.z);
    out.mat_params = material_params(mat_id);
    out.mat_id = mat_id;
    return out;
}

// Zenith color derived from the hemisphere ambient; the horizon always equals the fog color.
fn sky_zenith() -> vec3<f32> {
    return scene.sky_color.rgb * mix(vec3<f32>(0.36, 0.55, 0.92), vec3<f32>(0.45, 0.60, 0.66), scene.map_params.x);
}

// Cheap analytic environment used for reflections.
fn sky_env(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    let sky = mix(scene.fog_color.rgb, sky_zenith(), sqrt(up));
    return mix(scene.ground_color.rgb * 0.6, sky, smoothstep(-0.12, 0.10, dir.y));
}

// Sea and rivers: four moving waves bend the normal, which mirrors the sky over a dark body.
// Everything is per pixel, fog included, because the mesh is a coarse plane.
fn water_color(p: vec3<f32>, body: vec3<f32>, shadow: f32) -> vec3<f32> {
    let to_cam = scene.camera_pos.xyz - p;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let t = scene.camera_pos.w;
    let a = vec4<f32>(
        dot(p.xz, vec2<f32>(0.21, 0.13)) + t * 0.9,
        dot(p.xz, vec2<f32>(-0.17, 0.38)) + t * 1.3,
        dot(p.xz, vec2<f32>(0.92, -0.55)) + t * 1.9,
        dot(p.xz, vec2<f32>(0.61, 1.73)) + t * 2.6,
    );
    // The short waves fade first: they would shimmer in the distance.
    let k = cos(a + sin(a.wzyx) * 0.8) * vec4<f32>(0.075, 0.075, 0.060, 0.045) * clamp(vec4<f32>(420.0, 260.0, 120.0, 70.0) / dist, vec4<f32>(0.0), vec4<f32>(1.0));
    let slope = k.x * vec2<f32>(0.85, 0.52) + k.y * vec2<f32>(-0.41, 0.91) + k.z * vec2<f32>(0.86, -0.51) + k.w * vec2<f32>(0.33, 0.94);
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let l = scene.sun_dir.xyz;
    var r = reflect(-v, n);
    r.y = abs(r.y);
    let f = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let f2 = f * f;
    let fres = 0.03 + 0.80 * f2 * f2 * f;
    let light = scene.sun_color.rgb * (max(l.y, 0.0) * shadow) + scene.sky_color.rgb * scene.sun_dir.w;
    var col = mix(body * light * (0.85 + 2.2 * (k.x + k.y)), sky_env(r), fres);
    let s = max(dot(r, l), 0.0);
    let s4 = s * s * s * s;
    let s32 = s4 * s4 * s4 * s4 * s4 * s4 * s4 * s4;
    col = col + scene.sun_color.rgb * (s32 * s32 * s32 * s32 * 2.2 + s32 * 0.10) * shadow;
    // Broken crests
    let streak = 0.5 + 0.5 * sin(dot(p.xz, vec2<f32>(5.3, 2.1)) + a.z * 1.7) * sin(dot(p.xz, vec2<f32>(-1.9, 4.7)) - a.w);
    let crest = smoothstep(0.165, 0.235, k.x + k.y + k.z + 0.5 * k.w) * streak;
    col = mix(col, light * 0.8, crest * 0.5);
    col = col + body * eval_point_lights(p, n);
    return mix(col, scene.fog_color.rgb, fog_factor(dist));
}

// Diffuse-only wrapped point lights with a smooth window falloff (zero contribution at radius).
// The loop bound is uniform, so maps without lights (count = 0) pay a single compare.
fn eval_point_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    let count = min(u32(scene.light_count.x), MAX_POINT_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let pr = scene.point_lights[i * 2u];
        let ci = scene.point_lights[i * 2u + 1u];
        let to_l = pr.xyz - world_pos;
        let d2 = dot(to_l, to_l);
        let r2 = pr.w * pr.w;
        if (d2 >= r2) {
            continue;
        }
        let d = sqrt(d2);
        let l = to_l / max(d, 1e-4);
        let win = 1.0 - d2 / r2;
        let atten = win * win / (1.0 + 10.0 * d2 / r2);
        let wrap = clamp((dot(n, l) + 0.25) / 1.25, 0.0, 1.0);
        acc = acc + ci.rgb * (ci.w * atten * wrap);
    }
    return acc;
}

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
    map_params: vec4<f32>,   // x = 1 on an alien world, y = storm (0 clear, 1 scorched), z = in space, w = radius of the planet
    light_count: vec4<f32>,  // x = active point lights, y = 1 with a clear sea at y = 0, z = view (0 eye, 1 thermal, 2 night vision), w = no wave is higher
    point_lights: array<vec4<f32>, 24>, // per light: [pos.xyz, radius], [rgb, intensity]
    sea: array<vec4<f32>, 15>, // `Sea::pack`: x, z, phase and height of 8 waves, whirlpools (8 to 10), pressures, shape, saturations
    // Only read with FX. `prev_view_proj` belongs to the last frame.
    prev_view_proj: mat4x4<f32>,
    far_light_view_proj: mat4x4<f32>,
    // [0] x = texels of the shadow map, y = those of the far one (0 = none), z = filter, w = meters of full detail
    // [1] x = ambient occlusion, y = contact shadows, z = steps of the reflections, w = 1 with the image of the sky
    // [2] x = haze near the ground, y = cloud shadows, z = 1 with relief, w = wetness
    // [3] xy = pixels drawn, zw = depth buffer to meters: w / (depth - z)
    // [4] xy = 1 / size of the images, z = frame, w = anisotropy
    // [5] x = mip bias, y = 1 with detail on the surfaces, z = 1 with the depth of the scene, w = 1 with the last frame
    // [6] x = physical sky & aerial perspective, y = hex-tiling & terrain blend, z = close-range WGSL Shader Twins, w = wet ripples & unit sheen
    // [7] rgb = Jerlov deep-water scatter tint, w = zoom factor (ADS/scope brings detail closer)
    // [8] x = gi_mode (0 off, 1 SSILVB AO, 2 SSILVB GI half, 3 SSILVB GI high), y = skylighting, z = capsule_shadows, w = cloud_mode (0..3)
    // [9] x = active capsule shadow count, y = mips over those of a texture of 512 (also without FX), zw = reserved
    fx: array<vec4<f32>, 10>,
    // Analytical soft grounding shadow capsules: [center.xyz, radius]
    capsules: array<vec4<f32>, 16>,
    // Radial foliage shockwaves from explosions: [center.xyz, radius] and per-slot strength.
    foliage_blasts: array<vec4<f32>, 4>,
    foliage_blast_strength: vec4<f32>,
    water_extinction: vec4<f32>,
    water_scatter: vec4<f32>,
    water_sss: vec4<f32>,
    water_foam: vec4<f32>,
    water_bodies: vec4<f32>,
    // [coverage, thickness, altitude, type_id (0=Cumulus, 1=Stratus, 2=Anvil, 3=Cirrus, 4=ValleyMist)]
    cloud_params: vec4<f32>,
    // [world_x, world_y, world_z, intensity] for internal storm-cloud lightning scattering
    cloud_flash: vec4<f32>,
    // [mist_speed, mist_height, wind_x, wind_z]
    mist_params: vec4<f32>,
    // [space_storm (0=Off, 1=Nebula, 2=IonStorm, 3=SolarFlare), 0, 0, 0]
    space_params: vec4<f32>,
};

// The advanced renderer, and its shader for what is far away. Constants of the pipeline, so the
// plain modes do not pay for them.
override FX: bool = false;
override FAR: bool = false;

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
// Ambient occlusion and contact shadows of this frame, at half size.
@group(0) @binding(6)
var screen_light: texture_2d<f32>;
// Meters along the view, at half size.
@group(0) @binding(7)
var screen_depth: texture_2d<f32>;
@group(0) @binding(8)
var last_frame: texture_2d<f32>;
// Sky around the scene as an octahedron, rougher in each mip.
@group(0) @binding(9)
var sky_image: texture_2d<f32>;
@group(0) @binding(10)
var clamp_sampler: sampler;
@group(0) @binding(11)
var far_shadow_map: texture_depth_2d;
// `shadow_map` without the comparison.
@group(0) @binding(12)
var shadow_depth: texture_2d<f32>;
// Half-res SSILVB 1-bounce screen-space global illumination (SVGF-filtered linear HDR).
@group(0) @binding(13)
var screen_gi: texture_2d<f32>;

struct LocalLights {
    counts: vec4<u32>, // x = point_count, y = area_count, z = spot_count, w = srs_budget
    params: vec4<f32>, // x = froxel_near, y = froxel_far, z = fog_density, w = froxel_active
    tiles: vec4<u32>,  // x = tile_cols, y = tile_rows, z = froxel_w, w = froxel_h
    grid: vec4<u32>,   // x = froxel_d, y = has_tiles, z = has_area, w = has_spot
    extra: vec4<u32>,  // x = env_probe_count, y = smoke_shadow_count, z = feature_flags, w = bits of the snow cover
};

@group(0) @binding(14)
var<uniform> local_lights: LocalLights;
@group(0) @binding(15)
var tile_lights: texture_2d_array<u32>;
@group(0) @binding(16)
var ltc_lut: texture_2d_array<f32>;
@group(0) @binding(17)
var froxel_vol: texture_3d<f32>;
// Packed L1-cached local light payloads: row 0 = 128 point lights, row 1 = 24 LTC area + 16 spotlights.
@group(0) @binding(18)
var light_data: texture_2d<f32>;

struct WaterOptics {
    extinction: vec4<f32>, // alpha = turbidity
    scatter: vec4<f32>,    // alpha = refraction strength
    sss: vec4<f32>,        // alpha = optical preset enabled
    foam: vec4<f32>,
};

struct WaterBody {
    bounds: vec4<f32>, // center XYZ, radius
    optics: WaterOptics,
    shore: vec4<f32>, // retained level, wetness, reserved
};

struct WaterRipple {
    ring: vec4<f32>, // center XZ, radius, width
    effect: vec4<f32>, // strength, body index, course XZ (zero for rings)
};

struct WaterInteraction {
    bodies: array<WaterBody, 128>,
    counts: vec4<f32>,
    ripples: array<WaterRipple, 16>,
};

@group(0) @binding(19)
var<uniform> water_interaction: WaterInteraction;

fn ocean_optics() -> WaterOptics {
    return WaterOptics(scene.water_extinction, scene.water_scatter, scene.water_sss, scene.water_foam);
}

fn body_contains(bounds: vec4<f32>, xz: vec2<f32>) -> bool {
    let d = xz - bounds.xz;
    return dot(d, d) <= bounds.w * bounds.w;
}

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
const MAT_MOLDED: u32 = 16u;
const MAT_ANODIZED: u32 = 17u;
// Waves of the water shader.
const MAT_RIPPLE: u32 = 18u;
// Self-lit: no texture layer, drawn through the emissive path.
const MAT_GLOW: u32 = 19u;
const MAT_WATER: u32 = 20u;
const MAT_SEABED: u32 = 21u;
const MAT_LAST: f32 = 21.0;
// Window with a room behind it. Never stored in a vertex: `vs_static.wgsl` sets it (`Vertex::room_part`).
const MAT_ROOM: u32 = 22u;
// Opt-in textureless vitreous glaze, dielectric exterior.
const MAT_GLAZED_CERAMIC: u32 = 23u;
// Pane to look through, blended in the pass of the water.
const MAT_GLASS: u32 = 24u;
// `MAT_PLAIN` unless the advanced renderer draws them (`cold_on` in fs_photoreal.wgsl).
const MAT_SNOW: u32 = 25u;
const MAT_ICE: u32 = 26u;
// POM terrain materials (`SAND_LAYER` = 22, `ASPHALT_LAYER` = 23).
const MAT_SAND: u32 = 27u;
const MAT_ASPHALT: u32 = 28u;
const SAND_LAYER: u32 = 22u;
const ASPHALT_LAYER: u32 = 23u;
// Glossy interior floor materials (`POLISHED_FLOOR_LAYER` = 24, `WOOD_FINE_LAYER` = 25).
const MAT_POLISHED_FLOOR: u32 = 29u;
const MAT_WOOD_FINE: u32 = 30u;
const POLISHED_FLOOR_LAYER: u32 = 24u;
const WOOD_FINE_LAYER: u32 = 25u;
// Ground that mixes materials: must match MAT_GROUND and GROUND_MATERIALS in types.rs. The ids from
// here on are pairs of them, and all become this one after the vertex stage.
const MAT_GROUND: u32 = 32u;
const GROUND_SLOTS: u32 = 5u;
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
    // Invariant: the depth prepass and the shaded pass must land on the same depth.
    @builtin(position) @invariant clip_pos: vec4<f32>,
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
    // `MAT_GROUND`: how much there is of each material after the first one.
    @location(7) ground: vec4<f32>,
};

fn unpack_mat(a: f32) -> u32 {
    let id = round(a * 255.0);
    if (id == f32(MAT_GLAZED_CERAMIC)) { return MAT_GLAZED_CERAMIC; }
    if (id == f32(MAT_GLASS)) { return MAT_GLASS; }
    if (id == f32(MAT_SNOW)) { return MAT_SNOW; }
    if (id == f32(MAT_ICE)) { return MAT_ICE; }
    if (id == f32(MAT_SAND)) { return MAT_SAND; }
    if (id == f32(MAT_ASPHALT)) { return MAT_ASPHALT; }
    if (id == f32(MAT_POLISHED_FLOOR)) { return MAT_POLISHED_FLOOR; }
    if (id == f32(MAT_WOOD_FINE)) { return MAT_WOOD_FINE; }
    if (id >= f32(MAT_GROUND) && id < f32(MAT_GROUND + GROUND_SLOTS * GROUND_SLOTS)) { return MAT_GROUND; }
    return u32(clamp(id, 0.0, MAT_LAST));
}

// x = tiles per meter, y = POM depth (0 = no parallax), z = metallic, w = dielectric F0.
fn material_params(id: u32) -> vec4<f32> {
    switch id {
        case 0u: { return vec4<f32>(0.34, 0.030, 0.0, 0.04); }
        case 1u: { return vec4<f32>(0.70, 0.030, 0.0, 0.04); }
        case 2u: { return vec4<f32>(0.85, 0.030, 0.0, 0.04); }
        case 3u: { return vec4<f32>(4.50, 0.0, 0.0, 0.03); }
        case 4u, MAT_SNOW, MAT_ICE: { return vec4<f32>(4.00, 0.0, 0.0, 0.045); }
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
        // n=1.50 gives dielectric F0=((n-1)/(n+1))^2=0.04.
        case MAT_GLAZED_CERAMIC: { return vec4<f32>(1.0, 0.0, 0.0, 0.04); }
        case MAT_SAND: { return vec4<f32>(0.38, 0.036, 0.0, 0.04); }
        case MAT_ASPHALT: { return vec4<f32>(0.55, 0.024, 0.0, 0.045); }
        case MAT_POLISHED_FLOOR: { return vec4<f32>(0.50, 0.0, 0.0, 0.055); }
        case MAT_WOOD_FINE: { return vec4<f32>(0.65, 0.0, 0.0, 0.048); }
        default: { return vec4<f32>(1.60, 0.0, 0.0, 0.09); }
    }
}

// Layer of the plain look of a material.
fn plain_layer(id: u32) -> u32 {
    if (id == MAT_SAND) { return SAND_LAYER; }
    if (id == MAT_ASPHALT) { return ASPHALT_LAYER; }
    if (id == MAT_POLISHED_FLOOR) { return POLISHED_FLOOR_LAYER; }
    if (id == MAT_WOOD_FINE) { return WOOD_FINE_LAYER; }
    return select(id, MAT_PLAIN, id == MAT_SNOW || id == MAT_ICE);
}

fn ground_slot(k: u32) -> vec4<f32> {
    return vec4<f32>(f32(k == 1u), f32(k == 2u), f32(k == 3u), f32(k == 4u));
}

fn ground_material(k: i32) -> u32 {
    switch k {
        case 1: { return MAT_CONCRETE; }
        case 2: { return MAT_ROCK; }
        case 3: { return MAT_PLAIN; }
        case 4: { return MAT_RESIN; }
        default: { return MAT_TERRAIN; }
    }
}

struct GroundMix {
    main: u32,
    other: u32,
    // How much there is of `other`: up to a half.
    share: f32,
};

// The two materials that a pixel of the ground shows. The border wanders instead of following the
// triangles, and nothing changes where there is a single material.
fn ground_mix(w: vec4<f32>, p: vec2<f32>) -> GroundMix {
    let first = 1.0 - w.x - w.y - w.z - w.w;
    if (max(max(max(w.x, w.y), max(w.z, w.w)), first) > 0.996) {
        var only = 0;
        if (w.x > 0.5) { only = 1; } else if (w.y > 0.5) { only = 2; } else if (w.z > 0.5) { only = 3; } else if (w.w > 0.5) { only = 4; }
        return GroundMix(ground_material(only), MAT_TERRAIN, 0.0);
    }
    var a = 0;
    var b = 0;
    var wa = first;
    var wb = -1.0;
    for (var k = 1; k < 5; k = k + 1) {
        let v = w[k - 1];
        if (v > wa) {
            b = a;
            wb = wa;
            a = k;
            wa = v;
        } else if (v > wb) {
            b = k;
            wb = v;
        }
    }
    // Always seen from the same one of the two, so that both sides of the border agree.
    if (a > b) {
        let k = a;
        a = b;
        b = k;
        let v = wa;
        wa = wb;
        wb = v;
    }
    let ragged = air_noise(p * 0.9) + 0.5 * air_noise(p * 3.7 + 11.0) - 0.75;
    let d = wb - wa + ragged * 0.9 * min(4.0 * wa * wb, 1.0);
    let t = smoothstep(-0.34, 0.34, d);
    if (t > 0.5) {
        return GroundMix(ground_material(b), ground_material(a), 1.0 - t);
    }
    return GroundMix(ground_material(a), ground_material(b), t);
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
    s.lod = clamp(0.25 * log2(area2) + LOG2_TEX_SIZE + scene.fx[9].y, 0.0, 9.0);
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

fn is_toaster() -> bool {
    return scene.sky_color.w < 0.5;
}

fn is_thermal() -> bool {
    return scene.light_count.z == 1.0;
}

// Last step of every pixel: a thermal camera only sees shades of gray, and night goggles amplify
// the little light there is.
fn view_filter(col: vec3<f32>) -> vec3<f32> {
    if (scene.light_count.z == 0.0) {
        return col;
    }
    if (!is_thermal()) {
        let v = pow(dot(col, vec3<f32>(0.30, 0.55, 0.15)) * 1.45, 0.74);
        return vec3<f32>(0.10, 0.92, 0.26) * v + vec3<f32>(0.55, 0.35, 0.45) * max(v - 0.95, 0.0);
    }
    return vec3<f32>(pow(dot(col, vec3<f32>(0.34, 0.50, 0.16)), 0.85) * 0.82);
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
    let smooth_f = t * t * (3.0 - 2.0 * t);
    // HL2-style dual-zone near fog when dense visibility (<= 40 m, down to 1.0 m) is requested:
    // smooth exponential-squared close density avoids pop-in while reaching full opacity by fog_end.
    if (fog_end <= 40.0) {
        let near_scale = max(fog_end * 0.42, 0.35);
        let exp2_f = 1.0 - exp(-pow(max(dist - fog_start * 0.5, 0.0) / near_scale, 2.0));
        let dense_w = smoothstep(40.0, 12.0, fog_end);
        return mix(smooth_f, max(exp2_f, smooth_f), dense_w);
    }
    return smooth_f;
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
    out.mat_params = material_params(select(mat_id, MAT_TERRAIN, mat_id == MAT_GROUND));
    out.mat_id = mat_id;
    out.ground = vec4<f32>(0.0);
    if (mat_id == MAT_GROUND) {
        let pair = u32(round(vert.color.a * 255.0)) - MAT_GROUND;
        out.ground = mix(ground_slot(pair / GROUND_SLOTS), ground_slot(pair % GROUND_SLOTS), clamp(-vert.normal.w, 0.0, 1.0));
    }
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

// ---------------------------------------------------------------- advanced renderer
const SKY_MIPS: f32 = 5.0;

fn octahedron(d: vec3<f32>) -> vec2<f32> {
    let p = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    let q = select((1.0 - abs(p.yx)) * s, p, d.y >= 0.0);
    return q * 0.5 + 0.5;
}

fn sky_blurred(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    return textureSampleLevel(sky_image, clamp_sampler, octahedron(dir), roughness * SKY_MIPS).rgb;
}

// Spatiotemporal blue-noise approximation (R2 golden-ratio sequence over IGN):
// suppresses temporal white-noise flicker when accumulated under TAA.
fn screen_noise(pixel: vec2<f32>) -> f32 {
    let f = scene.fx[4].z % 64.0;
    let p = pixel + vec2<f32>(0.754877666 * f * 37.0, 0.569840291 * f * 37.0);
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Translucent smoke shadow attenuation (packed into light_data row 2, texels 32..63).
// Up to 16 dense smoke/explosion plumes cast soft analytical shadows onto terrain and units.
fn eval_smoke_shadows(p: vec3<f32>, sun_dir: vec3<f32>) -> f32 {
    let count = min(local_lights.extra.y, 16u);
    if (count == 0u || sun_dir.y <= 0.04) {
        return 1.0;
    }
    var trans = 1.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let bx = i32(32u + i * 2u);
        let sp = textureLoad(light_data, vec2<i32>(bx, 2), 0);
        let r = sp.w;
        let to_s = sp.xyz - p;
        let proj = dot(to_s, sun_dir);
        if (proj <= -r) {
            continue;
        }
        let perp = to_s - sun_dir * max(proj, 0.0);
        let d2 = dot(perp, perp);
        let r2 = r * r;
        if (d2 >= r2) {
            continue;
        }
        let info = textureLoad(light_data, vec2<i32>(bx + 1, 2), 0);
        let k = 1.0 - d2 / r2;
        trans *= 1.0 - clamp(k * k * info.w, 0.0, 0.62);
    }
    return clamp(trans, 0.34, 1.0);
}

// Local staggered environment probe radiance (packed into light_data row 2, texels 0..31).
// Returns (rgb = blended local reflection/ambient, a = blend weight).
fn eval_local_probes(p: vec3<f32>, dir: vec3<f32>, roughness: f32) -> vec4<f32> {
    let count = min(local_lights.extra.x, 8u);
    if (count == 0u) {
        return vec4<f32>(0.0);
    }
    var acc_col = vec3<f32>(0.0);
    var acc_w = 0.0;
    var acc_indoor = 0.0;
    let d_xz = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(1e-5, 0.0));
    let lobe_pow = mix(3.2, 1.1, roughness);
    for (var i = 0u; i < count; i = i + 1u) {
        let bx = i32(i * 4u);
        let t0 = textureLoad(light_data, vec2<i32>(bx, 2), 0);
        let dist = length(p - t0.xyz);
        if (dist >= t0.w) {
            continue;
        }
        let w = smoothstep(t0.w, t0.w * 0.22, dist);
        let t1 = textureLoad(light_data, vec2<i32>(bx + 1, 2), 0);
        let t2 = textureLoad(light_data, vec2<i32>(bx + 2, 2), 0);
        let t3 = textureLoad(light_data, vec2<i32>(bx + 3, 2), 0);
        let hemi = mix(t2.rgb, t1.rgb, clamp(dir.y * 0.5 + 0.5, 0.0, 1.0));
        let accent_dot = max(dot(d_xz, vec2<f32>(t2.w, t3.w)), 0.0);
        let horiz = 1.0 - abs(dir.y) * 0.65;
        let col = hemi + t3.rgb * (pow(accent_dot, lobe_pow) * horiz);
        acc_col += col * w;
        acc_indoor += t1.w * w;
        acc_w += w;
    }
    if (acc_w <= 1e-4) {
        return vec4<f32>(0.0);
    }
    let indoor = acc_indoor / acc_w;
    let blend = clamp(acc_w * mix(0.55, 0.92, indoor), 0.0, 0.95);
    return vec4<f32>(acc_col / acc_w, blend);
}

// What the last frame shows in the direction `r` from `p`, and how much to trust it.
// Supports Rough SSR mip-chain sampling + virtual reflection motion vectors when `rough_ssr` is active.
fn screen_reflection(p: vec3<f32>, r_in: vec3<f32>, roughness: f32, pixel: vec2<f32>) -> vec4<f32> {
    let steps = i32(scene.fx[1].z);
    let rough_on = (local_lights.extra.z & 1u) != 0u;
    var r = r_in;
    if (rough_on && roughness > 0.06) {
        // Subtle STBN-jittered cone perturbation for satin/rough reflections without temporal fizz.
        let n0 = screen_noise(pixel) - 0.5;
        let n1 = screen_noise(pixel + vec2<f32>(19.3, 41.7)) - 0.5;
        let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(r.y) > 0.9);
        let t_ax = normalize(cross(up, r));
        let b_ax = cross(r, t_ax);
        let spread = roughness * roughness * 0.24;
        r = normalize(r + (t_ax * n0 + b_ax * n1) * spread);
    }
    let start = (scene.view_proj * vec4<f32>(p, 1.0)).w;
    let half_size = scene.fx[3].xy * 0.5;
    // Each step is a fixed part longer than the one before, up to some 80 m.
    let grow = pow(80.0 / (0.02 * start + 0.06), 1.0 / f32(steps));
    var t = (0.02 * start + 0.06) * mix(1.0, grow, screen_noise(pixel));
    var last = 0.0;
    for (var i = 0; i < steps; i = i + 1) {
        let clip = scene.view_proj * vec4<f32>(p + r * t, 1.0);
        let ndc = clip.xy / clip.w;
        if (clip.w < 0.1 || abs(ndc.x) > 1.0 || abs(ndc.y) > 1.0) {
            break;
        }
        let at = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * half_size;
        let behind = clip.w - textureLoad(screen_depth, vec2<i32>(at), 0).r;
        if (behind > 0.0 && behind < (t - last) * 1.5 + 0.02 * clip.w) {
            var a = last;
            var b = t;
            for (var k = 0; k < 4; k = k + 1) {
                let m = (a + b) * 0.5;
                let c = scene.view_proj * vec4<f32>(p + r * m, 1.0);
                let q = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5) * half_size;
                if (c.w > textureLoad(screen_depth, vec2<i32>(q), 0).r) { b = m; } else { a = m; }
            }
            // Virtual reflection motion vector: reproject the reflected virtual hit point via prev_view_proj.
            let hit_world = p + r * b;
            let old = scene.prev_view_proj * vec4<f32>(hit_world, 1.0);
            let uv = vec2<f32>(old.x / old.w * 0.5 + 0.5, 0.5 - old.y / old.w * 0.5);
            let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
            // The sky is better known by its own image.
            if (edge <= 0.0 || old.w <= 0.0) {
                break;
            }
            var mip = 0.0;
            if (rough_on) {
                mip = clamp(roughness * roughness * 4.2 + log2(1.0 + b * roughness * 0.28), 0.0, 4.0);
            }
            return vec4<f32>(min(textureSampleLevel(last_frame, clamp_sampler, uv, mip).rgb, vec3<f32>(12.0)), smoothstep(0.0, 0.12, edge));
        }
        last = t;
        t = t * grow;
    }
    return vec4<f32>(0.0);
}

// Light that a surface at `p` mirrors from the direction `r`.
fn mirrored(p: vec3<f32>, r: vec3<f32>, roughness: f32, pixel: vec2<f32>) -> vec3<f32> {
    if (!FX || FAR || scene.fx[1].w == 0.0) {
        return sky_env(r);
    }
    var env_base = sky_blurred(r, roughness);
    if (local_lights.extra.x > 0u) {
        let probe = eval_local_probes(p, r, roughness);
        env_base = mix(env_base, probe.rgb, probe.a);
    }
    let rough_on = (local_lights.extra.z & 1u) != 0u;
    let share = select(
        (1.0 - smoothstep(0.22, 0.42, roughness)),
        (1.0 - smoothstep(0.48, 0.78, roughness)),
        rough_on,
    ) * scene.fx[5].w;
    if (scene.fx[1].z == 0.0 || share <= 0.0) {
        return env_base;
    }
    let hit = screen_reflection(p, r, roughness, pixel);
    return mix(env_base, hit.rgb, hit.a * share);
}

fn air_hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1130));
    let d = q + dot(q, q.yx + 33.33);
    return fract((d.x + d.y) * d.x * 7.13);
}

fn air_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(air_hash(i), air_hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(air_hash(i + vec2<f32>(0.0, 1.0)), air_hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn cloud_hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn cloud_vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(cloud_hash21(i), cloud_hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(cloud_hash21(i + vec2<f32>(0.0, 1.0)), cloud_hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn cloud_fbm2(p: vec2<f32>) -> f32 {
    return 0.60 * cloud_vnoise(p) + 0.36 * cloud_vnoise(vec2<f32>(p.x * 2.4 - p.y * 1.8, p.x * 1.8 + p.y * 2.4) + vec2<f32>(3.1, 7.7));
}

fn cloud_shape(p0: vec2<f32>) -> f32 {
    let p1 = vec2<f32>(p0.x * 1.6 - p0.y * 1.2, p0.x * 1.2 + p0.y * 1.6) + vec2<f32>(3.1, 7.7);
    let p2 = vec2<f32>(p1.x * 1.6 - p1.y * 1.2, p1.x * 1.2 + p1.y * 1.6) + vec2<f32>(3.1, 7.7);
    return 0.56 * cloud_vnoise(p0) + 0.28 * cloud_vnoise(p1) + 0.16 * cloud_vnoise(p2);
}

// Nubis3-inspired 3D volumetric cloud density at altitude `h` (0..1 within slab) for all 5 cloud types:
// 0 = CUMULUS, 1 = STRATUS, 2 = ANVIL, 3 = CIRRUS, 4 = VALLEY_MIST.
// Shared between `sky.wgsl` and `cloud_shade()` so ground shadows match visible 3D clouds.
fn cloud_vol_density(pos: vec3<f32>, h: f32, detailed: bool) -> f32 {
    let coverage = clamp(scene.cloud_params.x, 0.0, 1.0);
    if (coverage <= 0.005) {
        return 0.0;
    }
    let ctype = u32(round(clamp(scene.cloud_params.w, 0.0, 4.0)));
    let wind = scene.mist_params.zw;
    let wind_dir = select(vec2<f32>(1.0, 0.4), wind, dot(wind, wind) > 0.01);
    let drift = scene.camera_pos.w * 0.008 * wind_dir;

    var scale = 0.00185;
    var p = pos.xz * scale + drift;
    var height_grad = smoothstep(0.0, 0.15, h) * (1.0 - smoothstep(0.38, 1.0, h));
    var lo_thresh = mix(0.66, 0.34, coverage);
    var hi_thresh = lo_thresh + 0.24;
    var erode_amp = 0.38;

    if (ctype == 1u) {
        // STRATUS: broad flat overcast blanket.
        scale = 0.0011;
        p = pos.xz * scale + drift * 0.7;
        height_grad = smoothstep(0.0, 0.18, h) * (1.0 - smoothstep(0.55, 1.0, h));
        lo_thresh = mix(0.62, 0.24, coverage);
        hi_thresh = lo_thresh + 0.22;
        erode_amp = 0.18;
    } else if (ctype == 2u) {
        // ANVIL: towering cumulonimbus with dense dark base, tall core, and wide spreading anvil cap.
        scale = 0.00145;
        p = pos.xz * scale + drift * 1.15;
        let base_lobe = smoothstep(0.0, 0.12, h) * (1.0 - smoothstep(0.28, 0.55, h));
        let tower_core = smoothstep(0.18, 0.36, h) * (1.0 - smoothstep(0.75, 0.92, h)) * 0.85;
        let anvil_cap = smoothstep(0.68, 0.84, h) * (1.0 - smoothstep(0.90, 1.0, h)) * 1.15;
        height_grad = max(base_lobe, max(tower_core, anvil_cap));
        lo_thresh = mix(0.64, 0.30, coverage);
        hi_thresh = lo_thresh + 0.20;
        erode_amp = 0.42;
    } else if (ctype == 3u) {
        // CIRRUS: high wispy wind-sheared streaks.
        let w_len = max(length(wind_dir), 1e-4);
        let fwd = wind_dir / w_len;
        let side = vec2<f32>(-fwd.y, fwd.x);
        let uv = vec2<f32>(dot(pos.xz, fwd) * 0.00055, dot(pos.xz, side) * 0.0028);
        p = uv + vec2<f32>(scene.camera_pos.w * 0.012, 0.0);
        height_grad = smoothstep(0.0, 0.35, h) * (1.0 - smoothstep(0.65, 1.0, h));
        lo_thresh = mix(0.70, 0.44, coverage);
        hi_thresh = lo_thresh + 0.22;
        erode_amp = 0.50;
    } else if (ctype == 4u) {
        // VALLEY_MIST: Skyrim-style low-altitude volumetric mountain/valley cloud banks.
        scale = 0.0042;
        p = pos.xz * scale + drift * 0.55;
        height_grad = smoothstep(0.0, 0.22, h) * (1.0 - smoothstep(0.45, 1.0, h));
        lo_thresh = mix(0.62, 0.26, coverage);
        hi_thresh = lo_thresh + 0.26;
        erode_amp = 0.26;
    }

    let shape = select(cloud_fbm2(p), cloud_shape(p), detailed);
    let base_cover = smoothstep(lo_thresh, hi_thresh, shape * (0.82 + 0.32 * height_grad) * height_grad);
    if (base_cover <= 0.004) {
        return 0.0;
    }
    if (!detailed) {
        return base_cover;
    }
    let erode = cloud_vnoise(p * 5.6 + vec2<f32>(h * 2.6, -h * 1.9));
    return max(base_cover - erode * erode_amp * (1.0 - base_cover * 0.55), 0.0);
}

// Sunlight left under the clouds that drift by.
fn cloud_shade(p: vec3<f32>) -> f32 {
    if (scene.fx[2].y == 0.0) {
        return 1.0;
    }
    let l = scene.sun_dir.xyz;
    if (FX && scene.fx[8].w >= 1.5) {
        // Synchronized directly with 3D volumetric clouds (`cloud_vol_density` at mid-slab altitude).
        let t_cloud = (820.0 - p.y) / max(l.y, 0.22);
        let cloud_pos = p + l * t_cloud;
        let d = cloud_vol_density(cloud_pos, 0.30, false);
        return 1.0 - scene.fx[2].y * clamp(d * 1.45, 0.0, 1.0);
    }
    if (FX && scene.fx[6].x > 0.0) {
        // Synchronized with the sky cloud deck heading and scale.
        let drift = scene.camera_pos.w * 0.006;
        let q = (p.xz + l.xz / max(l.y, 0.22) * (180.0 - p.y)) * 0.0052 + vec2<f32>(drift, drift * 0.4) * 1.65;
        let d = air_noise(q) * 0.55 + air_noise(q * 2.1 + 3.1) * 0.30 + air_noise(q * 4.3 + 7.7) * 0.15;
        return 1.0 - scene.fx[2].y * smoothstep(0.455, 0.675, d);
    }
    let q = (p.xz + l.xz / max(l.y, 0.2) * (60.0 - p.y)) * 0.017 + scene.camera_pos.w * vec2<f32>(0.030, 0.012);
    let d = air_noise(q) * 0.68 + air_noise(q * 2.7 + 9.0) * 0.32;
    return 1.0 - scene.fx[2].y * smoothstep(0.46, 0.68, d);
}

// Air between the camera and `p`: its color, and how much of the surface it hides. `t` is the fog of
// the map and `fog` its color.
fn air(p: vec3<f32>, v: vec3<f32>, t: f32, fog: vec3<f32>) -> vec4<f32> {
    if (!FX || scene.fx[2].x == 0.0) {
        return vec4<f32>(fog, t);
    }
    // Haze that halves every 5 m of height, summed along the ray.
    let to_p = p - scene.camera_pos.xyz;
    let dist = length(to_p);
    let k = 0.14;
    let rise = to_p.y * k;
    let along = select((1.0 - exp(-rise)) / rise, 1.0 - 0.5 * rise, abs(rise) < 1e-3);
    let depth = scene.fx[2].x * exp(-max(scene.camera_pos.y, -4.0) * k) * dist * along;
    let hide = 1.0 - (1.0 - t) * exp(-min(depth, 1.2));
    var color = fog;
    if (scene.fx[1].w > 0.0) {
        // The horizon of the sky and the fog of the map are the same color.
        // In ultra-dense 1 m..40 m fog, keep the near soup cohesive and blend horizon sky gently.
        let level = normalize(vec3<f32>(-v.x, max(-v.y, 0.03), -v.z));
        let horizon_mix = 0.35 * smoothstep(8.0, 48.0, scene.fog_color.w);
        color = mix(fog, sky_blurred(level, 0.75), horizon_mix);
    }
    if (scene.fx[6].x > 0.0) {
        // Physical Rayleigh + Mie aerial perspective: distant mountains/skylines pick up
        // sky-blue Rayleigh in-scattering and warm forward Mie sun scatter.
        let view_dir = -v;
        let mu = max(dot(view_dir, scene.sun_dir.xyz), 0.0);
        let mie = 0.18 / pow(1.28 - 1.12 * mu, 1.5);
        let rayleigh_tint = mix(color, scene.sky_color.rgb * 1.15, smoothstep(40.0, 420.0, dist) * 0.38);
        let sun_scatter = scene.sun_color.rgb * (mie * smoothstep(25.0, 260.0, dist) * 0.16 * max(scene.sun_dir.y + 0.15, 0.0));
        color = rayleigh_tint + sun_scatter;
    }
    return vec4<f32>(color, hide);
}

// ---------------------------------------------------------------- rooms behind windows
// Interior mapping: the pixel follows the eye through the glass to the wall, floor or ceiling of a
// box that does not exist. No texture and no geometry. Must match `Vertex::room_part`.
const ROOM: vec2<f32> = vec2<f32>(4.0, 3.0);
const ROOM_COLUMNS: f32 = 9.0;
// Meters from which a window starts to turn into a flat pane, and where it is one.
const ROOM_FADE: vec2<f32> = vec2<f32>(70.0, 130.0);

// Place in its room of a corner of a window, from the negative part id.
fn room_corner(code: f32) -> vec2<f32> {
    let c = code - 1.0;
    let row = floor(c / ROOM_COLUMNS);
    return vec2<f32>((c - row * ROOM_COLUMNS) * 0.5, row * 0.25);
}

fn room_hash(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1130, 0.1377));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Color inside the room. `p` is where the eye enters it, `d` the direction (z into the room), and
// `seed` changes what it looks like. `w` is how much of it is a lamp.
fn room_color(p: vec2<f32>, d: vec3<f32>, seed: f32) -> vec4<f32> {
    let h = fract(seed * vec4<f32>(1.0, 7.13, 23.7, 61.3));
    let depth = 3.0 + 2.5 * h.x;
    let dir = select(d, vec3<f32>(1e-4), abs(d) < vec3<f32>(1e-4));
    let far = vec3<f32>(select(0.0, ROOM.x, dir.x > 0.0), select(0.0, ROOM.y, dir.y > 0.0), depth);
    let t3 = (far - vec3<f32>(p, 0.0)) / dir;
    let t = min(t3.x, min(t3.y, t3.z));
    let q = vec3<f32>(p, 0.0) + dir * t;
    let paint = mix(vec3<f32>(0.52, 0.47, 0.38), vec3<f32>(0.34, 0.42, 0.46), step(0.5, h.y)) * (0.75 + 0.45 * h.z);
    let wood = mix(vec3<f32>(0.20, 0.125, 0.07), vec3<f32>(0.17, 0.17, 0.18), step(0.55, h.w));

    var col = paint;
    var lamp = 0.0;
    if (t == t3.y) {
        if (dir.y > 0.0) {
            col = vec3<f32>(0.46, 0.45, 0.43);
            let l = abs(q.xz - vec2<f32>(ROOM.x * 0.5, depth * 0.5));
            lamp = step(l.x, 0.55) * step(l.y, 0.16);
        } else {
            col = wood;
            let rug = abs(q.xz - vec2<f32>(ROOM.x * 0.5, depth * 0.55));
            col = mix(col, paint.zxy * 0.7, step(rug.x, 1.1) * step(rug.y, 0.8) * step(0.4, h.z));
        }
    } else if (t == t3.z) {
        // Door on one side, and a picture or shelves on the other
        let door_x = 0.5 + 0.5 * h.w;
        let other = 2.0 + 0.6 * h.x;
        let door = step(abs(q.x - door_x - 0.1), 0.45) * step(q.y, 2.1);
        col = mix(col, wood * 0.8, door);
        if (h.y < 0.45) {
            let frame = step(abs(q.x - other - 0.4), 0.55) * step(abs(q.y - 1.65), 0.36);
            col = mix(col, vec3<f32>(h.z, h.x, h.w) * 0.45 + 0.05, frame);
        } else {
            let shelf = step(abs(q.x - other - 0.4), 0.8) * step(q.y, 1.95);
            let book = fract(sin(floor(q.x * 9.0) * 12.9 + floor(q.y * 2.6) * 78.2 + h.x * 40.0) * 437.5);
            let rows = step(0.16, fract(q.y * 2.6));
            col = mix(col, mix(wood * 0.6, vec3<f32>(book, 0.35, 1.0 - book) * 0.38 + 0.05, rows), shelf);
        }
        // Table or bed in front of it
        let low = step(abs(q.x - 1.6 - h.z * 1.2), 0.9) * step(q.y, 0.5 + 0.35 * h.w);
        col = mix(col, paint.yzx * 0.42, low);
    } else {
        col = col * 0.82;
    }
    // Skirting board, and the corners in the shade
    let side = min(q.x, ROOM.x - q.x);
    let up = min(q.y, ROOM.y - q.y);
    let back = depth - q.z;
    let near = side + up + back - max(side, max(up, back));
    col = col * (0.55 + 0.45 * smoothstep(0.0, 0.9, near));
    return vec4<f32>(col, lamp);
}

struct RoomLight {
    // Light that comes from the room, and how much of the flat pane shows instead.
    color: vec3<f32>,
    flat_pane: f32,
    // Share of the reflection of the sky.
    mirror: f32,
};

// `tint` is the color of the pane: that of the lamp with the light on. `mat_params` = seed, light on.
fn room_light(in: VertexOutput, n: vec3<f32>, v: vec3<f32>, dist: f32) -> RoomLight {
    let u = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-6, 0.0, 0.0));
    let facing = max(dot(n, v), 0.0);
    let d = vec3<f32>(-dot(v, u), -v.y, facing);
    let seed = room_hash(vec3<f32>(in.mat_params.x, in.tint.r * 911.0 + in.tint.g * 373.0, in.tint.b * 677.0 + dot(n.xz, vec2<f32>(3.0, 7.0))));
    let room = room_color(in.obj_pos.xy, d, seed);
    let daylight = scene.sky_color.rgb * scene.sun_dir.w + scene.sun_color.rgb * (0.10 * max(scene.sun_dir.y, 0.0));
    let on = in.mat_params.y;
    // With the light on, the walls take the color of the pane; without it, what comes in from the street.
    let lit = in.tint.rgb / max(max(in.tint.r, max(in.tint.g, in.tint.b)), 1e-3);
    var out: RoomLight;
    out.color = room.rgb * mix(daylight * 0.17, lit * 1.15 + daylight * 0.15, on) + lit * (room.w * on * 1.6);
    out.flat_pane = smoothstep(ROOM_FADE.x, ROOM_FADE.y, dist);
    let f = 1.0 - facing;
    let f2 = f * f;
    out.mirror = 0.09 + 0.75 * f2 * f2;
    return out;
}

// ---------------------------------------------------------------- water
// The surface is y = 0 where scene.light_count.y is 1 (clear sea). What lies below fades by the
// meters of water in front of it (`submerge`), so the surface only blends its reflection on top
// and no copy of the depth buffer is needed. Rivers use the same surface, opaque.

// Funnel and spiral arms of a whirlpool (`Whirlpool::height` in sea.rs). `w` = center, radius, depth.
fn whirlpool(p: vec2<f32>, w: vec4<f32>, turn: f32, saturation: f32) -> f32 {
    let q = p - w.xy;
    let s = length(q) / w.z;
    if (w.w == 0.0 || s >= 5.0) {
        return 0.0;
    }
    // The angle is undefined at the very center.
    let angle = atan2(q.y, q.x + select(0.0, 1e-5, abs(q.x) < 1e-5));
    let arms = 0.06 * sin(3.0 * angle + 3.77 * s - turn) * smoothstep(0.15, 1.0, s);
    return w.w * (arms - (1.0 + saturation) / (1.0 + saturation + pow(max(s, 1e-4), 1.65))) * (1.0 - smoothstep(2.5, 5.0, s));
}

// Foam drawn out along the arms.
fn whirlpool_foam(p: vec2<f32>, w: vec4<f32>, turn: f32) -> f32 {
    let q = p - w.xy;
    let s = length(q) / w.z;
    if (w.w == 0.0 || s >= 3.2) {
        return 0.0;
    }
    let arm = 0.5 + 0.5 * sin(3.0 * atan2(q.y, q.x + select(0.0, 1e-5, abs(q.x) < 1e-5)) + 3.77 * s - turn);
    return smoothstep(0.45, 1.0, arm) * smoothstep(0.12, 0.5, s) * (1.0 - smoothstep(1.2, 3.2, s)) * clamp(w.w, 0.0, 1.0);
}

fn whirlpools(p: vec2<f32>) -> f32 {
    return whirlpool(p, scene.sea[8], scene.sea[10].x, scene.sea[14].x) + whirlpool(p, scene.sea[9], scene.sea[10].y, scene.sea[14].y);
}

// Heights and derivatives of four waves at `phase` (`profile` in sea.rs).
struct Crests { h: vec4<f32>, d: vec4<f32> };
fn crests(phase: vec4<f32>, pressure: vec4<f32>) -> Crests {
    let s = sin(phase);
    let c = cos(phase);
    let shape = scene.sea[13];
    if (shape.x == 0.0 && shape.y == 0.0) {
        return Crests(s, c);
    }
    let u = max(1.0 - abs(s), vec4<f32>(1e-4));
    let steep = pow(u, pressure - 1.0);
    let sharp = (steep * u - 0.45) * 2.15;
    let d_sharp = -2.15 * pressure * steep * sign(s) * c;
    let smoothed = s + shape.y * 0.8 * cos(phase * 2.0);
    let d_smooth = c - shape.y * 1.6 * sin(phase * 2.0);
    return Crests(mix(smoothed, sharp, shape.x), mix(d_smooth, d_sharp, shape.x));
}

// x = height, yz = slope: `Sea::surface` in sea.rs. Far away the triangles are larger than the
// waves, so they fade out.
fn waves(p: vec2<f32>) -> vec3<f32> {
    if (scene.light_count.w == 0.0) {
        return vec3<f32>(0.0);
    }
    let fade = 1.0 - smoothstep(120.0, 360.0, distance(p, scene.camera_pos.xz));
    let phase = p.x * scene.sea[0] + p.y * scene.sea[2] - scene.sea[4];
    let height = scene.sea[6] * fade;
    let first = crests(phase, scene.sea[11]);
    let c = first.d * height;
    var out = vec3<f32>(dot(first.h, height), dot(c, scene.sea[0]), dot(c, scene.sea[2]));
    if (scene.sea[10].w > 0.0) {
        let phase2 = p.x * scene.sea[1] + p.y * scene.sea[3] - scene.sea[5];
        let height2 = scene.sea[7] * fade;
        let second = crests(phase2, scene.sea[12]);
        let c2 = second.d * height2;
        out = out + vec3<f32>(dot(second.h, height2), dot(c2, scene.sea[1]), dot(c2, scene.sea[3]));
    }
    if (scene.sea[10].z > 0.0) {
        let h = whirlpools(p);
        if (h != 0.0) {
            out = out + vec3<f32>(h, (whirlpools(p + vec2<f32>(0.1, 0.0)) - h) * 10.0, (whirlpools(p + vec2<f32>(0.0, 0.1)) - h) * 10.0) * fade;
        }
    }
    return out;
}

fn sea_scatter_color() -> vec3<f32> {
    return scene.water_scatter.rgb;
}

// Shadows on the water fade out at the edge of the shadow map instead of ending in a straight line.
fn water_shadow(shadow: f32, coord: vec2<f32>) -> f32 {
    let e = abs(coord - 0.5) * 2.0;
    return mix(shadow, 1.0, smoothstep(0.70, 0.98, max(e.x, e.y)));
}

fn water_light(shadow: f32) -> vec3<f32> {
    return scene.sun_color.rgb * (max(scene.sun_dir.y, 0.0) * shadow) + scene.sky_color.rgb * scene.sun_dir.w;
}

// Long swell, too large for the texture: slope at `p`.
fn swell(p: vec2<f32>, t: f32) -> vec2<f32> {
    let a = cos(dot(p, vec2<f32>(0.115, 0.062)) + t * 0.75);
    let b = cos(dot(p, vec2<f32>(-0.071, 0.153)) + t * 0.95 + a * 0.6);
    return vec2<f32>(0.88, 0.47) * (a * 0.035) + vec2<f32>(-0.42, 0.91) * (b * 0.035);
}

// How far the waves shift what is seen `depth` meters below them.
fn refraction(p: vec3<f32>) -> vec2<f32> {
    if (p.y >= 0.0 || scene.light_count.y == 0.0) {
        return vec2<f32>(0.0);
    }
    let t = scene.camera_pos.w;
    let to_cam = scene.camera_pos.xyz - p;
    // Where the line of sight crosses the surface.
    let s = p.xz + to_cam.xz * (-p.y / max(to_cam.y, 0.1));
    let w = vec2<f32>(sin(s.y * 1.9 + t * 1.7) + sin(s.x * 0.9 - t * 1.1), sin(s.x * 1.7 - t * 1.5) + sin(s.y * 0.8 + t * 1.2));
    return (swell(s, t) * 2.0 + w * 0.045) * min(-p.y, 6.0);
}

// Bright web that the waves focus on whatever is under them.
fn caustics(p: vec2<f32>, t: f32) -> f32 {
    let q = p * 0.62;
    let a = sin(q.x * 1.9 + 1.5 * sin(q.y * 1.3 + t * 0.8)) + sin(q.y * 2.1 + 1.5 * sin(q.x * 1.1 - t * 0.7));
    let b = sin(q.x * 1.3 - q.y * 1.6 + 1.3 * sin(q.x * 1.7 + t * 0.9)) + sin(q.x * 1.8 + q.y * 1.1 - t * 0.6);
    let k = clamp(1.0 - 0.75 * min(abs(a), abs(b)), 0.0, 1.0);
    return k * k * k * k;
}

// Chromatic RGB dispersed underwater caustics projected along the refracted solar ray (Snell RGB dispersion).
fn caustics_rgb(p: vec2<f32>, depth: f32, t: f32) -> vec3<f32> {
    let l = scene.sun_dir.xyz;
    let sun_shift = l.xz / max(l.y, 0.25);
    let base = p + sun_shift * (depth * 0.55);
    let disp = clamp(depth * 0.045, 0.015, 0.22);
    let dir = normalize(sun_shift + vec2<f32>(0.37, 0.23));
    let r = caustics(base - dir * disp, t);
    let g = caustics(base, t);
    let b = caustics(base + dir * disp, t);
    return vec3<f32>(r, g, b);
}

// ---- Agustin Diaz-Cano's optics (`Optics::Golden` and `Optics::Sapito` in sea.rs), from the
// shader of his ocean demo with its default numbers. Names as in his register of techniques.
const PHI: f32 = 1.6180339887;
const PHI_SQ: f32 = 2.6180339887;

fn golden_optics() -> bool {
    return scene.sea[13].z > 0.0;
}

// Ripples of four octaves, each turned by the golden angle and scaled by phi ("micro").
fn golden_ripples(uv: vec2<f32>, t: f32) -> f32 {
    var p = uv * 0.42;
    var h = 0.0;
    var amp = 0.5;
    var pressure = 1.2;
    for (var i = 0; i < 4; i = i + 1) {
        let wx = 1.0 - abs(sin(p.x + sin(p.y + t * 2.1)));
        let wy = 1.0 - abs(cos(p.y + cos(p.x - t * 1.7)));
        let sharp = pow(max(wx * wy, 1e-5), pressure);
        let soft = sin(p.x + t * 2.0) * cos(p.y - t * 1.6) * 0.5 + 0.5;
        h = h + amp * mix(soft, sharp, scene.sea[13].x);
        p = vec2<f32>(-0.7373688 * p.x + 0.6754903 * p.y, -0.6754903 * p.x - 0.7373688 * p.y) * PHI + vec2<f32>(t * 0.35, -t * 0.25);
        amp = amp / PHI;
        pressure = pressure * 1.1;
    }
    return clamp(h, 0.0, 1.0);
}

// "Light brake by saturation": light left `v = 1 - (S / 0.25)^phi` after `depth` meters. The red
// dies first, as he describes it; his demo has the exponents the other way round.
fn light_brake(lit: vec3<f32>, p: vec3<f32>, depth: f32, shadow: f32) -> vec3<f32> {
    let t = scene.camera_pos.w;
    let s = clamp(min(depth, 26.0) * 0.0085, 0.001, 0.2492);
    let v = 1.0 - pow(s / 0.25, PHI);
    let absorb = mix(vec3<f32>(1.0), vec3<f32>(PHI_SQ, PHI, 1.0), 0.55);
    // His (0.14, 0.90, 0.96) and (0.25, 0.95, 0.85) in linear light.
    var body = vec3<f32>(0.018, 0.787, 0.913) * pow(vec3<f32>(v), absorb);
    let near = 1.0 - smoothstep(70.0, 160.0, distance(p, scene.camera_pos.xyz));
    var ripple = 0.5;
    if (near > 0.0) {
        ripple = golden_ripples(p.xz, t);
        let web = pow(golden_ripples(p.xz * 1.35 + t * 0.38, t), PHI_SQ) * 2.8;
        body = body + vec3<f32>(0.051, 0.888, 0.694) * (web * v * smoothstep(-0.1, 1.2, depth) * 0.85 * near);
    }
    let light = water_light(0.35 + 0.65 * shadow) * 0.36;
    let cover = (0.48 + (1.0 - v) * 0.48) * smoothstep(-0.15, 0.85, depth);
    let foam = smoothstep(0.24, 0.76, (1.0 - smoothstep(0.0, 0.35, depth)) * 0.9 + (ripple - 0.5) * 0.24);
    // His demo blends display colors: mixing the square roots comes close.
    let seen = mix(sqrt(max(lit, vec3<f32>(0.0))), sqrt(body * light), cover);
    return mix(seen * seen, water_light(shadow) * 0.90, foam * 0.88);
}

// Ring of foam round the wall of the funnel.
fn golden_ring(p: vec2<f32>, w: vec4<f32>) -> f32 {
    let k = (length(p - w.xy) / w.z * 14.5 - 12.5) * 0.18;
    return exp(-k * k) * w.w * 0.0625 * 1.35;
}

fn golden_surface(p: vec3<f32>, shadow: f32, pixel: vec2<f32>) -> vec4<f32> {
    let to_cam = scene.camera_pos.xyz - p;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let t = scene.camera_pos.w;
    let wave = waves(p.xz);
    let contact = water_contact_normal(p, dist, 0u);
    var n = normalize(vec3<f32>(contact.x - wave.y, 1.0, contact.y - wave.z));
    // Smaller than a pixel far away.
    let near = 1.0 - smoothstep(60.0, 180.0, dist);
    var h0 = 0.5;
    if (near > 0.0) {
        h0 = golden_ripples(p.xz, t);
        let hx = golden_ripples(p.xz + vec2<f32>(0.18, 0.0), t);
        let hz = golden_ripples(p.xz + vec2<f32>(0.0, 0.18), t);
        n = normalize(n + vec3<f32>(h0 - hx, 0.0, h0 - hz) * (0.42 * 4.5 * near));
    }
    var r = reflect(-v, n);
    r.y = abs(r.y);

    // "Impedance": ((0.145 - 0.082) / (0.145 + 0.082))^2
    let r0 = 0.0770;
    let cos_t = clamp(dot(n, v), 0.001, 1.0);
    var curve = pow(1.0 - cos_t, PHI_SQ);
    if (scene.sea[13].z > 1.5) {
        let quarter = PI * 0.5;
        let theta = max(acos(cos_t), 0.01);
        curve = pow(PHI, -(quarter / theta) * ((quarter - theta) / quarter) * 2.2);
    }
    let fres = clamp(r0 + (1.0 - r0) * curve, 0.0, 1.0) * 0.86 * 0.95;

    let ndh = max(dot(n, normalize(scene.sun_dir.xyz + v)), 0.0);
    let glint = (pow(ndh, 220.0) * 4.2 + pow(ndh, 30.0) * 0.45) * shadow;
    var col = mirrored(p, r, 0.05, pixel) * fres + scene.sun_color.rgb * glint;
    var a = max(fres, clamp(glint, 0.0, 1.0));

    var crest = wave.x * 0.9;
    if (scene.sea[10].z > 0.0) {
        crest = crest + (golden_ring(p.xz, scene.sea[8]) + golden_ring(p.xz, scene.sea[9])) * 0.7;
    }
    let foam = smoothstep(0.24, 0.76, clamp(crest, 0.0, 1.0) + (h0 - 0.5) * 0.24) * 0.88;
    col = mix(col, water_light(shadow) * 0.90, foam);
    a = mix(a, 1.0, foam);
    let fog = fog_factor(dist);
    return vec4<f32>(mix(col, scene.fog_color.rgb, fog), mix(a, 1.0, fog));
}

// Highest surface above the hit that the view ray crosses within its footprint.
fn local_water_at(p: vec3<f32>) -> u32 {
    if (p.y >= scene.water_bodies.y) {
        return 0u;
    }
    let eye = scene.camera_pos.xyz;
    var best = 0u;
    var level = select(p.y, max(p.y, 0.0), scene.light_count.y > 0.5);
    for (var i = 0u; i < u32(scene.water_bodies.x); i++) {
        let bounds = water_interaction.bodies[i].bounds;
        if (bounds.y < level || bounds.y <= p.y || !body_contains(bounds, p.xz)) {
            continue;
        }
        let q = (bounds.y - p.y) / max(eye.y - p.y, 1e-4);
        if (body_contains(bounds, mix(p.xz, eye.xz, min(q, 1.0)))) {
            best = i + 1u;
            level = bounds.y;
        }
    }
    return best;
}

// Wet sediment darkens and becomes smoother along the waterline and after retreat.
fn shore_wetness(p: vec3<f32>, material: u32) -> f32 {
    if (material != MAT_GROUND && material != MAT_TERRAIN && material != MAT_SEABED && material != MAT_SAND) {
        return 0.0;
    }
    var wet = 0.0;
    // Organic low-frequency variation breaks up a uniform contour band along the shore.
    let jitter = 0.055 * sin(p.x * 0.43 + p.z * 0.31) + 0.035 * cos(p.x * 0.91 - p.z * 0.67);
    if (scene.light_count.y > 0.5 && p.y >= -0.14 && p.y < 0.38) {
        let sea_y = waves(p.xz).x;
        let above = p.y - sea_y;
        let sea_edge = (1.0 - smoothstep(-0.04, 0.28 + jitter, above)) * smoothstep(-0.14, -0.02, above);
        wet = max(wet, sea_edge * 0.85);
    }
    if (p.y < scene.water_bodies.y) {
        for (var i = 0u; i < u32(scene.water_bodies.x); i++) {
            let body = water_interaction.bodies[i];
            let reach = max(body.shore.x, body.bounds.y) + 0.32 + jitter;
            if (p.y >= body.bounds.y - 0.14 && p.y < reach && body_contains(body.bounds, p.xz)) {
                let live_edge = 1.0 - smoothstep(-0.06, 0.22 + jitter, p.y - body.bounds.y);
                wet = max(wet, live_edge * 0.82);
                if (body.shore.y > 0.0 && body.shore.x > body.bounds.y + 0.01) {
                    let peak_edge = 1.0 - smoothstep(-0.08, 0.24 + jitter, p.y - body.shore.x);
                    wet = max(wet, peak_edge * body.shore.y);
                }
            }
        }
    }
    return wet;
}

fn water_transmittance(optics: WaterOptics, path: f32) -> vec3<f32> {
    return exp(-max(path, 0.0) * optics.extinction.rgb);
}

fn water_scatter_lit(optics: WaterOptics, light: vec3<f32>, path: f32) -> vec3<f32> {
    let sediment = optics.scatter.rgb * vec3<f32>(1.45, 1.18, 0.78);
    let tint = mix(optics.scatter.rgb, sediment, optics.extinction.w * exp(-path * 0.35));
    return tint * light;
}

fn defers_water_view(optics: WaterOptics, level: f32) -> bool {
    return scene.water_bodies.z > 0.5 && optics.scatter.w > 0.0 && scene.camera_pos.y > level;
}

// Color of a surface seen through the water above it.
fn submerge(lit: vec3<f32>, p: vec3<f32>, shadow: f32) -> vec3<f32> {
    let local_id = local_water_at(p);
    var optics = ocean_optics();
    var depth = 0.0;
    var level = 0.0;
    if (local_id > 0u) {
        let body = water_interaction.bodies[local_id - 1u];
        optics = body.optics;
        level = body.bounds.y;
        depth = level - p.y;
    } else if (p.y < scene.light_count.w && scene.light_count.y > 0.0) {
        depth = waves(p.xz).x - p.y;
    } else {
        return lit;
    }
    if (depth <= 0.0) {
        return lit;
    }
    if (local_id == 0u && golden_optics()) {
        return light_brake(lit, p, depth, shadow);
    }
    let t = scene.camera_pos.w;
    let vy = normalize(scene.camera_pos.xyz - p).y;
    // Down for the light, up along the refracted ray for the eye.
    let view_factor = inverseSqrt(1.0 - 0.565 * (1.0 - vy * vy));
    let path = depth * (1.0 + view_factor);
    let defer_view = defers_water_view(optics, level);
    let clear = water_transmittance(optics, select(path, depth, defer_view));
    let env_atten = (1.0 - exp(-depth * 1.6)) * exp(-depth * 0.16) * shadow;
    var caustic_col = vec3<f32>(caustics(p.xz, t)) * env_atten;
    if (FX && (local_lights.extra.z & 4u) != 0u) {
        caustic_col = caustics_rgb(p.xz, depth, t) * (env_atten * 1.35);
    }
    caustic_col *= 1.0 - optics.extinction.w;
    var col = lit * clear * (vec3<f32>(0.86) + caustic_col * (1.25 * max(scene.sun_dir.y, 0.0)));
    if (defer_view) {
        return col;
    }
    col += water_scatter_lit(optics, water_light(0.35 + 0.65 * shadow), path) * (1.0 - clear);
    // Organic patchy foam where shallow water laps the bank, fading cleanly at zero depth.
    let run = 0.24 + 0.09 * sin(t * 0.9 + p.x * 0.21 + p.z * 0.17) + 0.05 * sin(p.x * 0.85 + p.z * 1.15 + t * 1.2);
    if (depth < run) {
        let near = 2.0 + clamp(log2(length(scene.camera_pos.xyz - p) * 0.03), -2.0, 5.0);
        let a = textureSampleLevel(mat_normal_height, mat_sampler, p.xz * 0.14 + t * 0.011, i32(MAT_RIPPLE), near).a;
        let b = textureSampleLevel(mat_normal_height, mat_sampler, p.zx * 0.33 - t * 0.015, i32(MAT_RIPPLE), near).a;
        let patch_n = 0.5 + 0.5 * sin(p.x * 0.47 + p.z * 0.33 + a * 2.2) * cos(p.x * 0.23 - p.z * 0.59 + t * 0.35);
        let contact = smoothstep(0.025, 0.09, depth) * (1.0 - smoothstep(0.09, run, depth));
        let lace = smoothstep(0.54, 0.86, (a + b) * 0.5 + patch_n * 0.22 - 0.18 * depth / run);
        let foam = contact * lace * smoothstep(0.52, 0.86, patch_n);
        col = mix(col, water_light(shadow) * optics.foam.rgb * 0.80, foam * 0.36);
    }
    return col;
}

// Bottom of the open sea, fog included: the mesh is a coarse plane.
fn seabed_color(p: vec3<f32>, shadow: f32) -> vec3<f32> {
    let dist = length(scene.camera_pos.xyz - p);
    var col = sea_scatter_color() * water_light(1.0);
    if (golden_optics()) {
        col = light_brake(vec3<f32>(0.0), p, -p.y, 1.0);
    }
    if (dist < 320.0) {
        let q = p.xz + refraction(p);
        let lod = clamp(log2(dist * 0.045) + scene.fx[9].y, 0.0, 9.0);
        let grain = textureSampleLevel(mat_albedo_rough, mat_sampler, q * 0.09, i32(MAT_TERRAIN), lod).g * 2.0;
        let patches = textureSampleLevel(mat_albedo_rough, mat_sampler, q * 0.011, i32(MAT_ROCK), max(lod - 3.0, 4.5)).g * 2.0;
        let sand = mix(vec3<f32>(0.10, 0.13, 0.09), vec3<f32>(0.58, 0.52, 0.38), smoothstep(0.55, 1.05, patches)) * grain;
        let near = submerge(sand * water_light(shadow), p, shadow);
        col = mix(near, col, smoothstep(180.0, 320.0, dist));
    }
    return mix(col, scene.fog_color.rgb, fog_factor(dist));
}

// Pane of glass: premultiplied color and coverage. It covers little seen from the front and mirrors the
// sky at grazing angles; `body` is the color of the glass.
fn glass_surface(p: vec3<f32>, side: vec3<f32>, body: vec3<f32>, shadow: f32, pixel: vec2<f32>) -> vec4<f32> {
    let to_cam = scene.camera_pos.xyz - p;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let n = side * select(-1.0, 1.0, dot(side, v) >= 0.0);
    let f = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let f2 = f * f;
    // Two surfaces: twice the reflection of one.
    let fres = 0.08 + 0.82 * f2 * f2 * f;
    let r = reflect(-v, n);
    let light = water_light(0.35 + 0.65 * shadow);
    let dust = 0.10;
    var col = mirrored(p, r, 0.02, pixel) * fres + body * light * dust;
    var a = clamp(fres + dust + (1.0 - fres) * 0.10, 0.0, 1.0);
    let s = max(dot(r, scene.sun_dir.xyz), 0.0);
    let glint = (pow(s, 1400.0) * 5.0 + pow(s, 90.0) * 0.10) * shadow;
    col = col + scene.sun_color.rgb * glint;
    a = max(a, clamp(glint, 0.0, 1.0));
    let fog = fog_factor(dist);
    return vec4<f32>(mix(col, scene.fog_color.rgb * a, fog), a);
}

// Deterministic, world-space rain impacts. Neighboring cells fade to zero before
// their boundaries, so camera motion cannot drag the pattern across the surface.
fn water_rain_normal(xz: vec2<f32>, time: f32, rain: f32) -> vec2<f32> {
    let grid = xz * 2.8;
    let cell = floor(grid);
    let seed = fract(dot(fract(cell * vec2<f32>(0.1031, 0.11369)), vec2<f32>(17.31, 43.97)));
    let phase = fract(time * 1.8 + seed);
    let offset = vec2<f32>(fract(seed * 13.17), fract(seed * 29.41));
    let delta = fract(grid) - mix(vec2<f32>(0.42), vec2<f32>(0.58), offset);
    let d = length(delta);
    let band = (d - (0.025 + 0.27 * phase)) / 0.06;
    let strength = smoothstep(0.0, 0.12, phase) * (1.0 - phase)
        * (1.0 - smoothstep(0.0, 1.0, abs(band)));
    return delta / max(d, 0.001) * sin(band * 3.14159) * strength * rain * 0.42;
}

fn water_contact_normal(p: vec3<f32>, dist: f32, local_id: u32) -> vec2<f32> {
    let rain = scene.water_bodies.w;
    var bend = vec2<f32>(0.0);
    if (rain > 0.0 && dist < 30.0) {
        bend = water_rain_normal(p.xz, scene.camera_pos.w, rain) * (1.0 - smoothstep(10.0, 30.0, dist));
    }
    if (dist >= 90.0) {
        return bend;
    }
    for (var i = 0u; i < u32(water_interaction.counts.x); i++) {
        let stamp = water_interaction.ripples[i];
        let delta = p.xz - stamp.ring.xy;
        let reach = stamp.ring.z + stamp.ring.w;
        let d2 = dot(delta, delta);
        if (u32(stamp.effect.y) != local_id || d2 >= reach * reach) {
            continue;
        }
        let course = stamp.effect.zw;
        if (dot(course, course) > 0.5) {
            let across = vec2<f32>(-course.y, course.x);
            let aft = -dot(delta, course);
            let side = dot(delta, across);
            let wing = (abs(side) - aft * 0.36) / stamp.ring.w;
            let tail = smoothstep(0.0, 0.85, aft) * (1.0 - smoothstep(stamp.ring.z * 0.55, stamp.ring.z, aft));
            let edge = 1.0 - smoothstep(0.0, 1.0, abs(wing));
            bend += (across * sign(side) + course * 0.36) * sin(wing * 3.14159) * tail * edge * stamp.effect.x;
            continue;
        }
        let d = sqrt(d2);
        let band = (d - stamp.ring.z) / stamp.ring.w;
        let envelope = 1.0 - smoothstep(0.0, 1.0, abs(band));
        bend += delta / max(d, 0.001) * sin(band * 3.14159) * envelope * stamp.effect.x;
    }
    return clamp(bend, vec2<f32>(-0.45), vec2<f32>(0.45));
}

struct WaterSurface {
    layer: vec4<f32>, // premultiplied reflection, glints and foam
    normal: vec3<f32>,
    foam_noise: f32,
};

fn water_surface(p: vec3<f32>, body: vec3<f32>, shadow: f32, pixel: vec2<f32>, local_id: u32) -> vec4<f32> {
    if (local_id == 0u && golden_optics()) {
        return golden_surface(p, shadow, pixel);
    }
    return analytic_water(p, body, shadow, pixel, local_id).layer;
}

fn analytic_water(p: vec3<f32>, body: vec3<f32>, shadow: f32, pixel: vec2<f32>, local_id: u32) -> WaterSurface {
    let to_cam = scene.camera_pos.xyz - p;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let t = scene.camera_pos.w;
    let local = local_id > 0u;
    let clear = select(scene.light_count.y, 1.0, local);
    var optics = ocean_optics();
    if (local) {
        optics = water_interaction.bodies[local_id - 1u].optics;
    }

    // Three layers of wind waves of different size and heading. The mips flatten them far away.
    let r1 = textureSample(mat_normal_height, mat_sampler, p.xz * 0.017 + t * vec2<f32>(0.0070, 0.0045), i32(MAT_RIPPLE));
    let q2 = vec2<f32>(p.x * 0.80 - p.z * 0.60, p.x * 0.60 + p.z * 0.80);
    let r2 = textureSample(mat_normal_height, mat_sampler, q2 * 0.061 + t * vec2<f32>(-0.014, 0.017), i32(MAT_RIPPLE));
    let q3 = vec2<f32>(p.x * 0.34 + p.z * 0.94, p.z * 0.34 - p.x * 0.94);
    let r3 = textureSample(mat_normal_height, mat_sampler, q3 * 0.213 + t * vec2<f32>(0.050, 0.022), i32(MAT_RIPPLE));
    let s2 = (r2.xy - 0.5) * 2.0;
    let s3 = (r3.xy - 0.5) * 2.0;
    let body_waves = select(1.0, select(1.0, water_interaction.bodies[local_id - 1u].shore.z, water_interaction.bodies[local_id - 1u].shore.w > 0.5), local);
    let slope = ((r1.xy - 0.5) * 0.62
        + vec2<f32>(s2.x * 0.80 + s2.y * 0.60, s2.y * 0.80 - s2.x * 0.60) * 0.20
        + vec2<f32>(s3.x * 0.34 - s3.y * 0.94, s3.x * 0.94 + s3.y * 0.34) * 0.12) * body_waves;
    let wave = select(waves(p.xz).yz, vec2<f32>(0.0), local);
    let bend = slope - swell(p.xz, t) * select(clear, 0.0, local) - wave + water_contact_normal(p, dist, local_id);
    let n = normalize(vec3<f32>(bend.x, 1.0, bend.y)) * select(1.0, -1.0, local && v.y < 0.0);

    let l = scene.sun_dir.xyz;
    var r = reflect(-v, n);
    r.y = abs(r.y);
    // Crests seen edge-on would shine as thin lines.
    let f = 1.0 - clamp(dot(n, v), select(min(scene.light_count.w, 0.16), 0.04, local), 1.0);
    let f2 = f * f;
    // A rough sea mirrors less than flat water at grazing angles.
    let refl_scale = select(1.0, optics.foam.w, optics.sss.w > 0.5);
    let fres = clamp((0.022 + 0.72 * f2 * f2 * f) * refl_scale, 0.0, 0.96);
    let light = water_light(shadow);

    var a = mix(1.0, fres, clear);
    let mirror_sky = mirrored(p, r, 0.05, pixel);
    var col = mix(body * light, mirror_sky, fres);
    // Light through the crests that lean toward the viewer (wave-crest subsurface scattering).
    let crest = max(r1.a * 0.65 + r2.a * 0.35 - 0.55, 0.0);
    var crest_sss = optics.sss.rgb * light * crest;
    if (FX) {
        let back_sun = pow(max(dot(-v, l), 0.0), 3.0);
        let thin_glow = select(optics.scatter.rgb * vec3<f32>(0.6, 2.2, 1.9), optics.sss.rgb, optics.sss.w > 0.5);
        crest_sss = crest_sss + thin_glow * scene.sun_color.rgb * (crest * (0.35 + 1.45 * back_sun) * shadow);
    }
    col = mix(col, mirror_sky * fres + crest_sss, clear);
    // The shadow of a ship darkens the water, not only what is under it.
    let dim = (1.0 - shadow) * 0.30 * clear;
    a = a + (1.0 - a) * dim;

    // Sun: sparkles close by, a wide road of light far away.
    let s = max(dot(r, l), 0.0);
    let far = clamp(dist / 420.0, 0.0, 1.0);
    let glint = (pow(s, mix(900.0, 160.0, far)) * mix(3.2, 0.9, far) + pow(s, 48.0) * 0.07) * shadow;
    col = col + scene.sun_color.rgb * glint;
    a = max(a, clamp(glint, 0.0, 1.0));

    // Whitecaps, only where the big and the small waves add up.
    let cap = smoothstep(0.80, 0.92, r1.a * 0.60 + r2.a * 0.40) * smoothstep(0.50, 0.85, r3.a) * clear;
    // Steep water breaks.
    let breaking = smoothstep(0.45, 1.0, length(wave)) * smoothstep(0.30, 0.62, r3.a * 0.6 + r2.a * 0.4) * clear;
    var foam = max(cap, breaking);
    if (!local && scene.sea[10].z > 0.0) {
        let arms = whirlpool_foam(p.xz, scene.sea[8], scene.sea[10].x) + whirlpool_foam(p.xz, scene.sea[9], scene.sea[10].y);
        foam = max(foam, arms * smoothstep(0.22, 0.60, r3.a * 0.5 + r2.a * 0.5) * clear);
    }
    col = mix(col, light * optics.foam.rgb * 0.90, foam * 0.60);
    a = mix(a, 1.0, foam * 0.60);
    col = col + mix(body, vec3<f32>(0.05), clear) * eval_point_lights(p, n);
    if (scene.light_count.w > 0.0) {
        let mirror = light_mirrors(p, r);
        col = col + mirror;
        a = max(a, clamp(mirror.r + mirror.g + mirror.b, 0.0, 1.0));
    }

    let fog = fog_factor(dist);
    return WaterSurface(vec4<f32>(mix(col, scene.fog_color.rgb, fog), mix(a, 1.0, fog)), n, (r2.a + r3.a) * 0.5);
}

// The loops over the point lights are written out in groups of four, with constant indices: some
// integrated GPUs read a uniform with a computed index from memory, for every light of every pixel.
// Slots without a light have radius 0 and stop at the first comparison.

// What one light adds to a point: diffuse, wrapped, with a smooth window (zero at its radius).
fn point_light(pr: vec4<f32>, ci: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let to_l = pr.xyz - p;
    let d2 = dot(to_l, to_l);
    let r2 = pr.w * pr.w;
    if (d2 >= r2) {
        return vec3<f32>(0.0);
    }
    let q = d2 / r2;
    let win = 1.0 - q;
    let wrap = clamp((dot(n, to_l) * inverseSqrt(max(d2, 1e-8)) + 0.25) / 1.25, 0.0, 1.0);
    return ci.rgb * (ci.w * win * win * wrap / (1.0 + 10.0 * q));
}

fn eval_point_lights(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let count = scene.light_count.x;
    var acc = vec3<f32>(0.0);
    if (count > 0.0) {
        acc += point_light(scene.point_lights[0], scene.point_lights[1], p, n);
        acc += point_light(scene.point_lights[2], scene.point_lights[3], p, n);
        acc += point_light(scene.point_lights[4], scene.point_lights[5], p, n);
        acc += point_light(scene.point_lights[6], scene.point_lights[7], p, n);
    }
    if (count > 4.0) {
        acc += point_light(scene.point_lights[8], scene.point_lights[9], p, n);
        acc += point_light(scene.point_lights[10], scene.point_lights[11], p, n);
        acc += point_light(scene.point_lights[12], scene.point_lights[13], p, n);
        acc += point_light(scene.point_lights[14], scene.point_lights[15], p, n);
    }
    if (count > 8.0) {
        acc += point_light(scene.point_lights[16], scene.point_lights[17], p, n);
        acc += point_light(scene.point_lights[18], scene.point_lights[19], p, n);
        acc += point_light(scene.point_lights[20], scene.point_lights[21], p, n);
        acc += point_light(scene.point_lights[22], scene.point_lights[23], p, n);
    }
    return acc;
}

// Physical GGX point light contribution for the advanced renderer, energy-matched to classic
// `point_light` so indoor ceiling lamps, sirens, fires, and squad flashlights keep full brightness.
fn point_light_pbr(
    pr: vec4<f32>,
    ci: vec4<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
    ao: f32,
) -> vec3<f32> {
    let to_l = pr.xyz - p;
    let d2 = dot(to_l, to_l);
    let r2 = pr.w * pr.w;
    if (d2 >= r2 || r2 <= 1e-6) {
        return vec3<f32>(0.0);
    }
    let inv_d = inverseSqrt(max(d2, 1e-6));
    let l = to_l * inv_d;
    let n_dot_l = max(dot(n, l), 0.0);
    let q = d2 / r2;
    let win = 1.0 - q;
    let atten = ci.w * 2.4 * win * win / (1.0 + 10.0 * q);
    let wrap = clamp((dot(n, l) + 0.25) / 1.25, 0.0, 1.0);
    var res = albedo * (ao * wrap) + f0 * (0.35 * wrap * ao);
    if (n_dot_l > 0.001) {
        let h = normalize(v + l);
        let n_dot_h = max(dot(n, h), 0.0);
        let h_dot_v = max(dot(h, v), 0.0);
        let a = roughness * roughness;
        let a2 = a * a;
        let dn = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
        let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
        let smith = (n_dot_v * (1.0 - k) + k) * (n_dot_l * (1.0 - k) + k);
        let m = clamp(1.0 - h_dot_v, 0.0, 1.0);
        let m2 = m * m;
        let fres = f0 + (vec3<f32>(1.0) - f0) * (m2 * m2 * m);
        let spec = fres * (a2 / max(4.0 * PI * dn * dn * smith, 1e-5));
        res = res + spec * (n_dot_l * 0.65);
    }
    return ci.rgb * res * atten;
}

fn eval_point_lights_pbr(
    p: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
    ao: f32,
) -> vec3<f32> {
    let count = scene.light_count.x;
    var acc = vec3<f32>(0.0);
    if (count > 0.0) {
        acc += point_light_pbr(scene.point_lights[0], scene.point_lights[1], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[2], scene.point_lights[3], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[4], scene.point_lights[5], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[6], scene.point_lights[7], p, n, v, albedo, roughness, f0, n_dot_v, ao);
    }
    if (count > 4.0) {
        acc += point_light_pbr(scene.point_lights[8], scene.point_lights[9], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[10], scene.point_lights[11], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[12], scene.point_lights[13], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[14], scene.point_lights[15], p, n, v, albedo, roughness, f0, n_dot_v, ao);
    }
    if (count > 8.0) {
        acc += point_light_pbr(scene.point_lights[16], scene.point_lights[17], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[18], scene.point_lights[19], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[20], scene.point_lights[21], p, n, v, albedo, roughness, f0, n_dot_v, ao);
        acc += point_light_pbr(scene.point_lights[22], scene.point_lights[23], p, n, v, albedo, roughness, f0, n_dot_v, ao);
    }
    return acc;
}

// Analytical soft grounding shadow occlusion from nearby unit & vehicle capsules.
fn capsule_occlude(cap: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let r = cap.w;
    if (r <= 0.01) {
        return 1.0;
    }
    let to_c = cap.xyz - p;
    let d2 = dot(to_c, to_c);
    let max_r = r * 4.5;
    if (d2 >= max_r * max_r || d2 < 1e-4) {
        return 1.0;
    }
    let inv_d = inverseSqrt(d2);
    let dir = to_c * inv_d;
    let facing = max(dot(n, dir), 0.0);
    if (facing <= 0.01) {
        return 1.0;
    }
    let sin_a = clamp(r * inv_d, 0.0, 0.99);
    // Soft solid-angle ambient occlusion under feet, bodies, and vehicle undersides.
    let occ = sin_a * sin_a * facing * smoothstep(max_r, r * 0.8, d2 * inv_d);
    return clamp(1.0 - occ * 0.85, 0.25, 1.0);
}

fn eval_capsule_shadows(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let count = scene.fx[9].x;
    if (count <= 0.0) {
        return 1.0;
    }
    var vis = 1.0;
    if (count > 0.0) {
        vis *= capsule_occlude(scene.capsules[0], p, n);
        vis *= capsule_occlude(scene.capsules[1], p, n);
        vis *= capsule_occlude(scene.capsules[2], p, n);
        vis *= capsule_occlude(scene.capsules[3], p, n);
    }
    if (count > 4.0) {
        vis *= capsule_occlude(scene.capsules[4], p, n);
        vis *= capsule_occlude(scene.capsules[5], p, n);
        vis *= capsule_occlude(scene.capsules[6], p, n);
        vis *= capsule_occlude(scene.capsules[7], p, n);
    }
    if (count > 8.0) {
        vis *= capsule_occlude(scene.capsules[8], p, n);
        vis *= capsule_occlude(scene.capsules[9], p, n);
        vis *= capsule_occlude(scene.capsules[10], p, n);
        vis *= capsule_occlude(scene.capsules[11], p, n);
    }
    if (count > 12.0) {
        vis *= capsule_occlude(scene.capsules[12], p, n);
        vis *= capsule_occlude(scene.capsules[13], p, n);
        vis *= capsule_occlude(scene.capsules[14], p, n);
        vis *= capsule_occlude(scene.capsules[15], p, n);
    }
    return clamp(vis, 0.22, 1.0);
}

// Mirror image of one light on moving water, along the reflection `r`. One dot product rules out
// most lights, since each one shines on few pixels.
fn light_mirror(pr: vec4<f32>, ci: vec4<f32>, p: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    let to_l = pr.xyz - p;
    let d2 = dot(to_l, to_l);
    let along = dot(r, to_l);
    if (along <= 0.0 || along * along <= 0.93 * d2) {
        return vec3<f32>(0.0);
    }
    // cos^180
    return ci.rgb * (ci.w * pow(along * along / d2, 90.0) / (1.0 + d2 * 0.004));
}

fn light_mirrors(p: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    let count = scene.light_count.x;
    var acc = vec3<f32>(0.0);
    if (count > 0.0) {
        acc += light_mirror(scene.point_lights[0], scene.point_lights[1], p, r);
        acc += light_mirror(scene.point_lights[2], scene.point_lights[3], p, r);
        acc += light_mirror(scene.point_lights[4], scene.point_lights[5], p, r);
        acc += light_mirror(scene.point_lights[6], scene.point_lights[7], p, r);
    }
    if (count > 4.0) {
        acc += light_mirror(scene.point_lights[8], scene.point_lights[9], p, r);
        acc += light_mirror(scene.point_lights[10], scene.point_lights[11], p, r);
        acc += light_mirror(scene.point_lights[12], scene.point_lights[13], p, r);
        acc += light_mirror(scene.point_lights[14], scene.point_lights[15], p, r);
    }
    if (count > 8.0) {
        acc += light_mirror(scene.point_lights[16], scene.point_lights[17], p, r);
        acc += light_mirror(scene.point_lights[18], scene.point_lights[19], p, r);
        acc += light_mirror(scene.point_lights[20], scene.point_lights[21], p, r);
        acc += light_mirror(scene.point_lights[22], scene.point_lights[23], p, r);
    }
    return acc;
}

// ---------------------------------------------------------------- scalable local lighting (SRS + LTC + Spot + Froxel)

// 16x16 Stochastic Tile-Based Lighting (SRS): exact up to `budget` lights per tile,
// stratified 4-reservoir weighted importance sampling above `budget` (O(1) BRDFs up to 128 lights).
fn eval_srs_point_lights(
    pixel: vec2<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
    ao: f32,
) -> vec3<f32> {
    let budget = local_lights.counts.w;
    if (budget == 0u || local_lights.grid.y == 0u) {
        return eval_point_lights_pbr(p, n, v, albedo, roughness, f0, n_dot_v, ao);
    }
    let tile_max = vec2<i32>(i32(max(local_lights.tiles.x, 1u)) - 1, i32(max(local_lights.tiles.y, 1u)) - 1);
    let tile = clamp(vec2<i32>(pixel) / 16, vec2<i32>(0), tile_max);
    let mask = textureLoad(tile_lights, tile, 0, 0);
    let tile_meta = textureLoad(tile_lights, tile, 1, 0);
    let p_in_tile = tile_meta.z;
    if (p_in_tile == 0u) {
        return vec3<f32>(0.0);
    }
    var acc = vec3<f32>(0.0);
    if (p_in_tile <= budget) {
        for (var w = 0u; w < 4u; w = w + 1u) {
            var bits = mask[w];
            let base = w * 32u;
            while (bits != 0u) {
                let b = countTrailingZeros(bits);
                bits &= bits - 1u;
                let idx = i32((base + b) * 2u);
                let pr = textureLoad(light_data, vec2<i32>(idx, 0), 0);
                let ci = textureLoad(light_data, vec2<i32>(idx + 1, 0), 0);
                acc += point_light_pbr(pr, ci, p, n, v, albedo, roughness, f0, n_dot_v, ao);
            }
        }
        return acc;
    }

    // Stratified 4-reservoir SRS using scalar registers (zero local arrays -> zero iGPU scratch spills).
    var r_idx0 = 0u; var r_idx1 = 0u; var r_idx2 = 0u; var r_idx3 = 0u;
    var r_w0 = 0.0;  var r_w1 = 0.0;  var r_w2 = 0.0;  var r_w3 = 0.0;
    var r_s0 = 0.0;  var r_s1 = 0.0;  var r_s2 = 0.0;  var r_s3 = 0.0;
    let base_rng = screen_noise(pixel);
    var seen = 0u;

    for (var w = 0u; w < 4u; w = w + 1u) {
        var bits = mask[w];
        let base = w * 32u;
        while (bits != 0u) {
            let b = countTrailingZeros(bits);
            bits &= bits - 1u;
            let idx = base + b;
            let tx = i32(idx * 2u);
            let pr = textureLoad(light_data, vec2<i32>(tx, 0), 0);
            let to_l = pr.xyz - p;
            let d2 = dot(to_l, to_l);
            let r2 = pr.w * pr.w;
            if (d2 >= r2 || r2 <= 1e-6) {
                continue;
            }
            let ci = textureLoad(light_data, vec2<i32>(tx + 1, 0), 0);
            let q = d2 / r2;
            let win = 1.0 - q;
            let luma_c = dot(ci.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let weight = max(ci.w * luma_c * win * win / (1.0 + 10.0 * q), 0.0);
            if (weight > 1e-5) {
                let slot = seen & 3u;
                seen = seen + 1u;
                let rng = fract(base_rng + f32(idx) * 0.6180339887 + f32(slot) * 0.25);
                switch slot {
                    case 0u: {
                        r_s0 += weight;
                        if (rng * r_s0 < weight) { r_idx0 = idx; r_w0 = weight; }
                    }
                    case 1u: {
                        r_s1 += weight;
                        if (rng * r_s1 < weight) { r_idx1 = idx; r_w1 = weight; }
                    }
                    case 2u: {
                        r_s2 += weight;
                        if (rng * r_s2 < weight) { r_idx2 = idx; r_w2 = weight; }
                    }
                    default: {
                        r_s3 += weight;
                        if (rng * r_s3 < weight) { r_idx3 = idx; r_w3 = weight; }
                    }
                }
            }
        }
    }
    if (r_w0 > 0.0) {
        let tx = i32(r_idx0 * 2u);
        acc += point_light_pbr(textureLoad(light_data, vec2<i32>(tx, 0), 0), textureLoad(light_data, vec2<i32>(tx + 1, 0), 0), p, n, v, albedo, roughness, f0, n_dot_v, ao) * min(r_s0 / r_w0, 16.0);
    }
    if (r_w1 > 0.0) {
        let tx = i32(r_idx1 * 2u);
        acc += point_light_pbr(textureLoad(light_data, vec2<i32>(tx, 0), 0), textureLoad(light_data, vec2<i32>(tx + 1, 0), 0), p, n, v, albedo, roughness, f0, n_dot_v, ao) * min(r_s1 / r_w1, 16.0);
    }
    if (r_w2 > 0.0) {
        let tx = i32(r_idx2 * 2u);
        acc += point_light_pbr(textureLoad(light_data, vec2<i32>(tx, 0), 0), textureLoad(light_data, vec2<i32>(tx + 1, 0), 0), p, n, v, albedo, roughness, f0, n_dot_v, ao) * min(r_s2 / r_w2, 16.0);
    }
    if (r_w3 > 0.0) {
        let tx = i32(r_idx3 * 2u);
        acc += point_light_pbr(textureLoad(light_data, vec2<i32>(tx, 0), 0), textureLoad(light_data, vec2<i32>(tx + 1, 0), 0), p, n, v, albedo, roughness, f0, n_dot_v, ao) * min(r_s3 / r_w3, 16.0);
    }
    return acc;
}

// Heitz et al. 2016 rational edge integral for Linearly Transformed Cosines (LTC).
fn ltc_edge_vec(v1: vec3<f32>, v2: vec3<f32>) -> vec3<f32> {
    let x = dot(v1, v2);
    let y = abs(x);
    let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
    let b = 3.4175940 + (4.1616724 + y) * y;
    let v = a / b;
    let theta_sintheta = select(0.5 * inverseSqrt(max(1.0 - x * x, 1e-7)) - v, v, x > 0.0);
    return cross(v1, v2) * theta_sintheta;
}

// Branchless C1-continuous horizon-clamped sphere-proxy LTC form factor (Heitz/Hill 2016).
// Zero local arrays and zero polygon-clipping branches -> optimal SIMD occupancy on iGPUs.
fn ltc_eval_quad(l0: vec3<f32>, l1: vec3<f32>, l2: vec3<f32>, l3: vec3<f32>, minv: mat3x3<f32>, wind: f32) -> f32 {
    let p0 = normalize(minv * l0);
    let p1 = normalize(minv * l1);
    let p2 = normalize(minv * l2);
    let p3 = normalize(minv * l3);
    let vsum = (ltc_edge_vec(p0, p1) + ltc_edge_vec(p1, p2) + ltc_edge_vec(p2, p3) + ltc_edge_vec(p3, p0)) * wind;
    let l_len = length(vsum);
    if (l_len <= 1e-6) {
        return 0.0;
    }
    let z = vsum.z / l_len;
    let s = sqrt(min(l_len, 1.0));
    let hz = select((z + s) * (z + s) / max(4.0 * s, 1e-4), max(z, 0.0), abs(z) >= s);
    return l_len * select(0.0, hz, z > -s);
}

// Physically based LTC rectangular/tube area lights (neon billboards, window strips, ceiling tubes).
fn eval_ltc_area_lights(
    pixel: vec2<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
    ao: f32,
) -> vec3<f32> {
    let count = local_lights.counts.y;
    if (count == 0u || local_lights.grid.z == 0u) {
        return vec3<f32>(0.0);
    }
    var mask: u32;
    if (local_lights.grid.y > 0u) {
        let tile_max = vec2<i32>(i32(max(local_lights.tiles.x, 1u)) - 1, i32(max(local_lights.tiles.y, 1u)) - 1);
        let tile = clamp(vec2<i32>(pixel) / 16, vec2<i32>(0), tile_max);
        mask = textureLoad(tile_lights, tile, 1, 0).x;
    } else {
        mask = select((1u << count) - 1u, 0x00ffffffu, count >= 24u);
    }
    if (mask == 0u) {
        return vec3<f32>(0.0);
    }

    let v_proj = v - n * dot(v, n);
    let vp_len2 = dot(v_proj, v_proj);
    let fallback_t = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.x) > 0.9);
    let t1 = select(normalize(cross(fallback_t, n)), v_proj * inverseSqrt(max(vp_len2, 1e-8)), vp_len2 > 1e-6);
    let t2 = cross(n, t1);
    let to_tan = mat3x3<f32>(
        vec3<f32>(t1.x, t2.x, n.x),
        vec3<f32>(t1.y, t2.y, n.y),
        vec3<f32>(t1.z, t2.z, n.z),
    );

    let lut_u = sqrt(clamp(1.0 - n_dot_v, 0.0, 1.0)) * (63.0 / 64.0) + (0.5 / 64.0);
    let lut_v = clamp(roughness, 0.04, 1.0) * (63.0 / 64.0) + (0.5 / 64.0);
    let m_tex = textureSampleLevel(ltc_lut, clamp_sampler, vec2<f32>(lut_u, lut_v), 0, 0.0);
    let nf_tex = textureSampleLevel(ltc_lut, clamp_sampler, vec2<f32>(lut_u, lut_v), 1, 0.0);
    let minv = mat3x3<f32>(
        vec3<f32>(m_tex.x, 0.0, m_tex.z),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(m_tex.y, 0.0, m_tex.w),
    );
    let ident = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
    let spec_tint = f0 * nf_tex.x + (vec3<f32>(1.0) - f0) * nf_tex.y;

    var acc = vec3<f32>(0.0);
    var bits = mask;
    while (bits != 0u) {
        let idx = countTrailingZeros(bits);
        bits &= bits - 1u;
        let bx = i32(idx * 4u);
        let a0 = textureLoad(light_data, vec2<i32>(bx, 1), 0);
        let a2 = textureLoad(light_data, vec2<i32>(bx + 2, 1), 0);
        let center = a0.xyz;
        let radius = a2.w;
        let to_c = center - p;
        let d2 = dot(to_c, to_c);
        let r2 = radius * radius;
        if (d2 >= r2 || r2 <= 1e-4) {
            continue;
        }
        let a1 = textureLoad(light_data, vec2<i32>(bx + 1, 1), 0);
        let a3 = textureLoad(light_data, vec2<i32>(bx + 3, 1), 0);
        let two_sided = a3.w < 0.0;
        let intensity = abs(a3.w);
        let l_norm = cross(a1.xyz, a2.xyz);
        if (!two_sided && dot(p - center, l_norm) < -0.05) {
            continue;
        }
        let dx = a1.xyz * a0.w;
        let dy = a2.xyz * a1.w;
        let l0 = to_tan * (center - dx - dy - p);
        let l1 = to_tan * (center + dx - dy - p);
        let l2 = to_tan * (center + dx + dy - p);
        let l3 = to_tan * (center - dx + dy - p);
        let l_c = to_tan * to_c;
        let wind = select(-1.0, 1.0, dot(cross(l1 - l0, l3 - l0), l_c) >= 0.0);

        let diff = ltc_eval_quad(l0, l1, l2, l3, ident, wind);
        let spec = ltc_eval_quad(l0, l1, l2, l3, minv, wind);
        let q = d2 / r2;
        let win = 1.0 - q;
        let atten = intensity * win * win;
        acc += a3.rgb * (albedo * (diff * ao * 0.42) + spec_tint * (spec * 0.65)) * atten;
    }
    return acc;
}

// Local directional GGX spotlights (vehicle headlights, helicopter searchlights, tactical spots).
fn eval_spot_lights_pbr(
    pixel: vec2<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
    ao: f32,
) -> vec3<f32> {
    let count = local_lights.counts.z;
    if (count == 0u || local_lights.grid.w == 0u) {
        return vec3<f32>(0.0);
    }
    var mask: u32;
    if (local_lights.grid.y > 0u) {
        let tile_max = vec2<i32>(i32(max(local_lights.tiles.x, 1u)) - 1, i32(max(local_lights.tiles.y, 1u)) - 1);
        let tile = clamp(vec2<i32>(pixel) / 16, vec2<i32>(0), tile_max);
        mask = textureLoad(tile_lights, tile, 1, 0).y;
    } else {
        mask = select((1u << count) - 1u, 0xffffu, count >= 16u);
    }
    if (mask == 0u) {
        return vec3<f32>(0.0);
    }
    var acc = vec3<f32>(0.0);
    var bits = mask;
    while (bits != 0u) {
        let idx = countTrailingZeros(bits);
        bits &= bits - 1u;
        let bx = i32(96u + idx * 4u);
        let pr = textureLoad(light_data, vec2<i32>(bx, 1), 0);
        let to_p = p - pr.xyz;
        let d2 = dot(to_p, to_p);
        let r2 = pr.w * pr.w;
        if (d2 >= r2 || d2 < 1e-4) {
            continue;
        }
        let dc = textureLoad(light_data, vec2<i32>(bx + 1, 1), 0);
        let inv_d = inverseSqrt(d2);
        let d = d2 * inv_d;
        let light_to_p = to_p * inv_d;
        let along = dot(light_to_p, dc.xyz);
        if (along <= dc.w) {
            continue;
        }
        let ci = textureLoad(light_data, vec2<i32>(bx + 2, 1), 0);
        let iv = textureLoad(light_data, vec2<i32>(bx + 3, 1), 0);
        let cone = smoothstep(dc.w, max(iv.x, dc.w + 0.01), along);
        let q = d / pr.w;
        let win = 1.0 - q * q;
        let atten = ci.w * cone * win * win / (1.0 + 0.04 * d + 0.015 * d2);
        let l = -light_to_p;
        let n_dot_l = max(dot(n, l), 0.0);
        if (n_dot_l > 0.001) {
            let h = normalize(v + l);
            let n_dot_h = max(dot(n, h), 0.0);
            let h_dot_v = max(dot(h, v), 0.0);
            let a = roughness * roughness;
            let a2 = a * a;
            let dn = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
            let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
            let smith = (n_dot_v * (1.0 - k) + k) * (n_dot_l * (1.0 - k) + k);
            let m = clamp(1.0 - h_dot_v, 0.0, 1.0);
            let m2 = m * m;
            let fres = f0 + (vec3<f32>(1.0) - f0) * (m2 * m2 * m);
            let spec = fres * (a2 / max(4.0 * PI * dn * dn * smith, 1e-5));
            acc += ci.rgb * (albedo * (ao / PI) + spec * 0.85) * (n_dot_l * atten * 3.0);
        }
    }
    return acc;
}

// Single hardware trilinear lookup into the integrated 3D froxel volumetric fog & spotlight volume.
fn eval_froxel_volumetrics(color: vec3<f32>, world_pos: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    if (!FX || local_lights.params.w < 0.5) {
        return color;
    }
    let clip_w = (scene.view_proj * vec4<f32>(world_pos, 1.0)).w;
    let near = local_lights.params.x;
    let far = local_lights.params.y;
    if (clip_w <= near) {
        return color;
    }
    let screen_uv = clamp(pixel / max(scene.fx[3].xy, vec2<f32>(1.0)), vec2<f32>(0.0), vec2<f32>(1.0));
    let slice_u = clamp(log2(clip_w / near) / max(log2(far / near), 1e-4), 0.0, 1.0);
    let frox = textureSampleLevel(froxel_vol, clamp_sampler, vec3<f32>(screen_uv, slice_u), 0.0);
    // Smooth near guard keeps close weapons, walls, and interiors crisp with zero milky washout.
    let guard = smoothstep(0.7, 2.4, clip_w);
    let trans = mix(1.0, clamp(frox.a, 0.35, 1.0), guard);
    return color * trans + frox.rgb * guard;
}

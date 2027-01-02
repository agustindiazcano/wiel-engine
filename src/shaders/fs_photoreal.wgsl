// PHOTOREAL fragment stage: GGX metal/rough PBR, parallax occlusion mapping, 9-fetch PCF,
// analytic sky reflections. Linear HDR output (bloom.wgsl tonemaps).
// Shared by static meshes, creatures and characters.

// Tent-filtered 5x5 PCF in 9 bilinear comparison fetches (Castano, "Shadow Mapping Summary").
// The per-axis weights add to 12. `coord` is shadow map uv + depth.
fn sample_shadow_pcf(coord: vec3<f32>, n_dot_l: f32) -> f32 {
    let uv = coord.xy;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || coord.z < 0.0 || coord.z > 1.0) {
        return 1.0;
    }

    let depth_ref = coord.z - max(0.0016 * (1.0 - n_dot_l), 0.0003);
    var size = SHADOW_SIZE;
    if (FX) {
        size = scene.fx[0].x;
    }
    let texels = uv * size;
    let nearest = floor(texels + 0.5);
    let f = texels + 0.5 - nearest;
    let base = (nearest - 0.5) / size;

    let w = array<vec2<f32>, 3>(4.0 - 3.0 * f, vec2<f32>(7.0), 1.0 + 3.0 * f);
    let p = array<vec2<f32>, 3>(
        base + ((3.0 - 2.0 * f) / w[0] - 2.0) / size,
        base + ((3.0 + f) / w[1]) / size,
        base + (f / w[2] + 2.0) / size,
    );

    var sum = w[0].x * w[0].y * textureSampleCompareLevel(shadow_map, shadow_sampler, p[0], depth_ref);
    sum += w[1].x * w[0].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[1].x, p[0].y), depth_ref);
    sum += w[2].x * w[0].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[2].x, p[0].y), depth_ref);
    sum += w[0].x * w[1].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[0].x, p[1].y), depth_ref);
    sum += w[1].x * w[1].y * textureSampleCompareLevel(shadow_map, shadow_sampler, p[1], depth_ref);
    sum += w[2].x * w[1].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[2].x, p[1].y), depth_ref);
    sum += w[0].x * w[2].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[0].x, p[2].y), depth_ref);
    sum += w[1].x * w[2].y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p[1].x, p[2].y), depth_ref);
    sum += w[2].x * w[2].y * textureSampleCompareLevel(shadow_map, shadow_sampler, p[2], depth_ref);
    return sum * (1.0 / 144.0);
}

// Percentage closer soft shadows: sharp where the caster touches the ground, soft farther away.
fn sample_shadow_soft(coord: vec3<f32>, n_dot_l: f32, pixel: vec2<f32>) -> f32 {
    let size = scene.fx[0].x;
    // Meters across the map are 84, and 139 along its depth.
    let texel = 1.0 / size;
    let bias = max(0.0012 * (1.0 - n_dot_l), 0.0003);
    let turn = screen_noise(pixel) * 2.0 * PI;
    var blockers = 0.0;
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let k = (f32(i) + 0.5) / 8.0;
        let a = f32(i) * 2.399963 + turn;
        let at = coord.xy + vec2<f32>(cos(a), sin(a)) * sqrt(k) * 0.0065;
        let d = textureLoad(shadow_depth, vec2<i32>(clamp(at, vec2<f32>(0.0), vec2<f32>(0.9999)) * size), 0).r;
        let hit = step(d, coord.z - bias * 2.0);
        blockers += hit;
        depth += d * hit;
    }
    if (blockers == 0.0) {
        return 1.0;
    }
    // The sun is wider here than the real one, or nobody would notice.
    let gap = (coord.z - depth / blockers) * 139.0;
    let radius = clamp(gap * 0.030 / 84.0, 1.1 * texel, 0.0065);
    var lit = 0.0;
    for (var i = 0; i < 12; i = i + 1) {
        let k = (f32(i) + 0.5) / 12.0;
        let a = f32(i) * 2.399963 + turn;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, coord.xy + vec2<f32>(cos(a), sin(a)) * sqrt(k) * radius, coord.z - bias - radius * 0.10);
    }
    return lit / 12.0;
}

// Sunlight that reaches `world`: the shadow map around the target, the far one and the clouds.
fn sunlight(coord: vec3<f32>, n_dot_l: f32, world: vec3<f32>, pixel: vec2<f32>) -> f32 {
    if (!FX) {
        return sample_shadow_pcf(coord, n_dot_l);
    }
    let edge = max(abs(coord.x - 0.5), abs(coord.y - 0.5)) * 2.0;
    var lit = 1.0;
    if (edge < 0.99 && coord.z > 0.0 && coord.z < 1.0) {
        if (FAR || scene.fx[0].z == 0.0) {
            lit = textureSampleCompareLevel(shadow_map, shadow_sampler, coord.xy, coord.z - max(0.0016 * (1.0 - n_dot_l), 0.0003));
        } else if (scene.fx[0].z == 1.0) {
            lit = sample_shadow_pcf(coord, n_dot_l);
        } else {
            lit = sample_shadow_soft(coord, n_dot_l, pixel);
        }
    }
    let leave = smoothstep(0.86, 0.98, edge);
    if (leave > 0.0) {
        var beyond = 1.0;
        if (scene.fx[0].y > 0.0) {
            let c = (scene.far_light_view_proj * vec4<f32>(world, 1.0)).xyz;
            let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
            let e = max(abs(c.x), abs(c.y));
            if (e < 1.0 && c.z > 0.0 && c.z < 1.0) {
                let d_ref = c.z - max(0.0014 * (1.0 - n_dot_l), 0.0005);
                let step = 0.5 / scene.fx[0].y;
                let far = (
                    textureSampleCompareLevel(far_shadow_map, shadow_sampler, uv + vec2<f32>(-step, -step), d_ref)
                    + textureSampleCompareLevel(far_shadow_map, shadow_sampler, uv + vec2<f32>( step, -step), d_ref)
                    + textureSampleCompareLevel(far_shadow_map, shadow_sampler, uv + vec2<f32>(-step,  step), d_ref)
                    + textureSampleCompareLevel(far_shadow_map, shadow_sampler, uv + vec2<f32>( step,  step), d_ref)
                ) * 0.25;
                beyond = mix(far, 1.0, smoothstep(0.85, 1.0, e));
            }
        }
        lit = mix(lit, beyond, leave);
    }
    return lit * cloud_shade(world);
}

// `shift` is the uv offset of a ray that reaches full depth.
fn parallax_occlusion_uv(base_uv: vec2<f32>, shift: vec2<f32>, layer: i32, lod: f32, max_steps: i32) -> vec2<f32> {
    let steps = clamp(max_steps, 4, 24);
    let num_layers = f32(steps);
    let layer_depth = 1.0 / num_layers;
    let delta_uv = shift / num_layers;

    var cur_uv = base_uv;
    var cur_depth = 0.0;
    var cur_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, cur_uv, layer, lod).a;

    for (var i = 0; i < steps; i = i + 1) {
        if (cur_depth >= cur_height_depth) {
            break;
        }
        cur_uv = cur_uv - delta_uv;
        cur_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, cur_uv, layer, lod).a;
        cur_depth = cur_depth + layer_depth;
    }

    // Linear refinement between last two depth layers.
    let prev_uv = cur_uv + delta_uv;
    let after_depth = cur_height_depth - cur_depth;
    let before_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, prev_uv, layer, lod).a;
    let before_depth = before_height_depth - (cur_depth - layer_depth);
    let denom = after_depth - before_depth;
    let weight = select(0.0, clamp(after_depth / denom, 0.0, 1.0), abs(denom) > 1e-5);
    return mix(cur_uv, prev_uv, weight);
}

// Self-shadowing raymarch through the heightfield toward the sun in tangent space (POM self-shadow).
fn parallax_self_shadow(uv: vec2<f32>, light_shift: vec2<f32>, layer: i32, lod: f32) -> f32 {
    let base_h = textureSampleLevel(mat_normal_height, mat_sampler, uv, layer, lod).a;
    if (base_h >= 0.96) {
        return 1.0;
    }
    var max_occ = 0.0;
    let step_uv = light_shift * 0.2;
    for (var i = 1; i <= 5; i = i + 1) {
        let f = f32(i) * 0.2;
        let sample_h = textureSampleLevel(mat_normal_height, mat_sampler, uv + step_uv * f32(i), layer, lod).a;
        let ray_h = base_h + (1.0 - base_h) * f;
        max_occ = max(max_occ, (sample_h - ray_h) * (1.0 - f * 0.65));
    }
    return clamp(1.0 - max_occ * 2.6, 0.22, 1.0);
}

// Texture layer of the leaves: must match CUTICLE_LAYER in textures.rs.
const CUTICLE_LAYER: u32 = 19u;

// Must match SNOW_LAYER and ICE_LAYER in textures.rs.
const SNOW_LAYER: i32 = 20;
const ICE_LAYER: i32 = 21;
// For `shade`: x = how much of the pixel is snow, y = its glints.
var<private> snow_lit: vec2<f32> = vec2<f32>(0.0);

const SPOT_RANGE: f32 = 30.0;
const MUZZLE_RANGE: f32 = 16.0;

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let m = clamp(1.0 - cos_theta, 0.0, 1.0);
    let m2 = m * m;
    return f0 + (vec3<f32>(1.0) - f0) * (m2 * m2 * m);
}

fn eval_ggx_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
) -> vec3<f32> {
    let n_dot_l = max(dot(n, l), 0.0);
    if (n_dot_l <= 0.0001) {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let n_dot_h = max(dot(n, h), 0.0);
    let h_dot_v = max(dot(h, v), 0.0);

    // GGX * Smith (Schlick) * Fresnel / (4 n.v n.l). The n.v n.l of the geometry term cancels the
    // denominator, which leaves a single division.
    let a = roughness * roughness;
    let a2 = a * a;
    let dn = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
    let smith = (n_dot_v * (1.0 - k) + k) * (n_dot_l * (1.0 - k) + k);
    let fres = fresnel_schlick(h_dot_v, f0);
    let spec = fres * (a2 / max(4.0 * PI * dn * dn * smith, 1e-6));
    let kd = vec3<f32>(1.0) - fres;
    let diffuse = kd * albedo * (1.0 / PI);

    return (diffuse + spec) * radiance * n_dot_l;
}

// Fog color with the sun glare. `v` points to the camera.
fn glare_fog(v: vec3<f32>) -> vec3<f32> {
    let glare = max(dot(-v, scene.sun_dir.xyz), 0.0);
    let glare2 = glare * glare;
    let glare4 = glare2 * glare2;
    return scene.fog_color.rgb + glare4 * glare4 * 0.32 * scene.sun_color.rgb;
}

// Concentric animated raindrop ripples on puddles (`wet_ripples`).
fn puddle_ripples(xz: vec2<f32>, t: f32) -> vec2<f32> {
    var grad = vec2<f32>(0.0);
    for (var k = 0; k < 2; k = k + 1) {
        let scale = select(1.85, 3.10, k == 1);
        let p = xz * scale + vec2<f32>(f32(k) * 13.7, f32(k) * 7.3);
        let cell = floor(p);
        let f = fract(p) - 0.5;
        let h = air_hash(cell + f32(k) * 41.0);
        let age = fract(t * (0.95 + 0.4 * h) + h * 7.13);
        let d = length(f);
        let ring = sin((d - age * 0.45) * 42.0) * exp(-d * 7.0) * (1.0 - age) * smoothstep(0.01, 0.06, d);
        let dir = f / max(d, 0.01);
        grad += dir * ring * 0.16;
    }
    return grad;
}

// Tokuyoshi/Kaplanyan geometric specular anti-aliasing: widens GGX roughness analytically
// from screen-space normal variance to suppress sub-pixel specular fireflies (~3 ALU ops).
fn specular_aa_roughness(roughness: f32, dndx: vec3<f32>, dndy: vec3<f32>) -> f32 {
    let variance = clamp(0.25 * (dot(dndx, dndx) + dot(dndy, dndy)), 0.0, 0.18);
    let r2 = roughness * roughness;
    return sqrt(clamp(r2 + variance, 0.01, 0.96));
}

// Two copies of a texture moved at random, and how much there is of the second one. Which copies they are
// changes along bands that wander, so no tile has the same neighbors twice and nothing repeats, with
// two reads instead of the three of a hexagonal grid.
struct Copies {
    a: vec2<f32>,
    b: vec2<f32>,
    t: f32,
};

fn copies(uv: vec2<f32>) -> Copies {
    let k = air_noise(uv * 0.37) * 8.0;
    let i = floor(k);
    let move_a = vec2<f32>(air_hash(vec2<f32>(i, 3.1)), air_hash(vec2<f32>(i, 17.7)));
    let move_b = vec2<f32>(air_hash(vec2<f32>(i + 1.0, 3.1)), air_hash(vec2<f32>(i + 1.0, 17.7)));
    return Copies(move_a, move_b, smoothstep(0.4, 0.6, k - i));
}

struct Texels {
    ar: vec4<f32>,
    nh: vec4<f32>,
};

fn texels(uv: vec2<f32>, layer: i32, suv: SurfaceUv) -> Texels {
    if (FX && !FAR && scene.fx[4].w > 1.0) {
        let sharp = exp2(scene.fx[5].x);
        return Texels(
            textureSampleGrad(mat_albedo_rough, mat_sampler, uv, layer, suv.ddx_uv * sharp, suv.ddy_uv * sharp),
            textureSampleGrad(mat_normal_height, mat_sampler, uv, layer, suv.ddx_uv * sharp, suv.ddy_uv * sharp),
        );
    }
    return Texels(textureSampleLevel(mat_albedo_rough, mat_sampler, uv, layer, suv.lod), textureSampleLevel(mat_normal_height, mat_sampler, uv, layer, suv.lod));
}

// The mix of both copies, with the contrast that averaging takes away.
fn texels_apart(uv: vec2<f32>, layer: i32, suv: SurfaceUv, c: Copies) -> Texels {
    if (c.t <= 0.01) {
        return texels(uv + c.a, layer, suv);
    }
    if (c.t >= 0.99) {
        return texels(uv + c.b, layer, suv);
    }
    let a = texels(uv + c.a, layer, suv);
    let b = texels(uv + c.b, layer, suv);
    let gain = inverseSqrt(c.t * c.t + (1.0 - c.t) * (1.0 - c.t));
    let ar = mix(a.ar, b.ar, c.t);
    let nh = mix(a.nh, b.nh, c.t);
    return Texels(vec4<f32>(max((ar.rgb - 0.5) * gain + 0.5, vec3<f32>(0.0)), ar.a), vec4<f32>((nh.rg - 0.5) * gain + 0.5, nh.ba));
}

// For `surface`: the material that shows through the first one along the borders of the ground, and how much.
var<private> under: vec2<f32> = vec2<f32>(0.0);
// Whether this pixel is of a ground that mixes: its slabs repeat as much as its grass.
var<private> on_ground: bool = false;

// Distance-attenuated WGSL Shader Twin micro-detail (< 8 m * zoom). Returns (dSlope.xy, dRough, dAlbedo).
// Preserves the authored texture palette while adding subtle close-up micro-relief.
fn shader_twin_detail(p: vec3<f32>, uv: vec2<f32>, mat_id: u32, luma_base: f32) -> vec4<f32> {
    if (mat_id == MAT_TERRAIN || mat_id == MAT_ROCK || mat_id == MAT_STONE || mat_id == MAT_SAND) {
        let f1 = air_noise(uv * 22.0);
        let f2 = air_noise(uv * 54.0 + 13.1);
        let gx = (air_noise(uv * 22.0 + vec2<f32>(0.12, 0.0)) - f1) + 0.5 * (air_noise(uv * 54.0 + vec2<f32>(13.3, 0.0)) - f2);
        let gy = (air_noise(uv * 22.0 + vec2<f32>(0.0, 0.12)) - f1) + 0.5 * (air_noise(uv * 54.0 + vec2<f32>(13.1, 0.2)) - f2);
        // Snow/ice/quartz crystal micro-glints on bright cold or sandy surfaces.
        let glint = select(0.0, step(0.965, air_hash(floor(p.xz * 48.0 + p.y * 12.0))) * -0.45, (luma_base > 0.58 && mat_id == MAT_TERRAIN) || mat_id == MAT_SAND);
        return vec4<f32>(gx * 1.1, gy * 1.1, glint + (f2 - 0.5) * 0.07, (f1 - 0.5) * 0.06);
    }
    if (mat_id == MAT_CONCRETE || mat_id == MAT_ASPHALT) {
        let f1 = air_noise(uv * 26.0);
        let gx = air_noise(uv * 26.0 + vec2<f32>(0.14, 0.0)) - f1;
        let gy = air_noise(uv * 26.0 + vec2<f32>(0.0, 0.14)) - f1;
        return vec4<f32>(gx * 0.45, gy * 0.45, (f1 - 0.5) * 0.04, 0.0);
    }
    if (mat_id == MAT_WOOD || mat_id == MAT_BARK) {
        let fiber = sin(uv.x * 110.0 + air_noise(uv * 16.0) * 5.0);
        return vec4<f32>(fiber * 0.16, (air_noise(uv * 28.0) - 0.5) * 0.12, fiber * 0.03, fiber * 0.02);
    }
    if (mat_id == MAT_POLISHED_FLOOR) {
        let sheen = air_noise(uv * 14.0) - 0.5;
        return vec4<f32>(0.0, 0.0, sheen * 0.015, 0.0);
    }
    if (mat_id == MAT_WOOD_FINE) {
        let fiber = sin(uv.y * 96.0 + air_noise(uv * 10.0) * 3.0);
        return vec4<f32>(fiber * 0.04, 0.0, fiber * 0.015, fiber * 0.01);
    }
    if (mat_id == MAT_MOLDED || mat_id == MAT_ANODIZED || mat_id == MAT_GUNMETAL) {
        // Subtle roughness-only micro-variation so smooth anodized/painted industrial panels stay crisp.
        let grain = air_noise(vec2<f32>(p.x + p.z, p.y) * 19.0) - 0.5;
        return vec4<f32>(0.0, 0.0, grain * 0.025, 0.0);
    }
    if (mat_id == MAT_RESIN || mat_id == MAT_CHITIN) {
        let v1 = air_noise(uv * 28.0);
        let vein = pow(1.0 - abs(v1 * 2.0 - 1.0), 4.0);
        return vec4<f32>((v1 - 0.5) * 0.55, (vein - 0.3) * 0.40, -vein * 0.14, vein * 0.05);
    }
    let fine = air_noise(p.xz * 18.0 + p.y * 14.0) - 0.5;
    return vec4<f32>(fine * 0.10, fine * 0.10, fine * 0.02, 0.0);
}

// Lighting shared with characters. `ar` = albedo (0.5 neutral) and roughness, `v` points to the
// camera, `mp` = material_params.
fn shade(in: VertexOutput, ar: vec4<f32>, texture_ao: f32, geo_n: vec3<f32>, texture_n: vec3<f32>, mp: vec4<f32>, v: vec3<f32>, fog_col: vec3<f32>) -> vec4<f32> {
    let l = scene.sun_dir.xyz;
    let wet = shore_wetness(in.world_pos.xyz, in.mat_id);
    var roughness = mix(clamp(ar.a, 0.08, 0.98), 0.36, wet);
    var base = clamp(in.tint.rgb * ar.rgb * mix(2.0, 1.08, wet), vec3<f32>(0.0), vec3<f32>(1.25));
    var n = texture_n;
    var ao = texture_ao;
    var contact = 1.0;
    var sky_vis = 1.0;
    var gi_bounce = vec3<f32>(0.0);
    if (FX) {
        let screen_uv = in.clip_pos.xy * scene.fx[4].xy;
        if (scene.fx[1].x + scene.fx[1].y + scene.fx[8].y > 0.0) {
            let s = textureSampleLevel(screen_light, clamp_sampler, screen_uv, 0.0);
            ao = ao * mix(1.0, s.r, scene.fx[1].x);
            contact = mix(1.0, s.g, scene.fx[1].y);
            sky_vis = mix(1.0, s.b, scene.fx[8].y);
        }
        if ((scene.fx[8].x >= 1.5 || (local_lights.extra.z & 2u) != 0u) && !FAR) {
            gi_bounce = textureSampleLevel(screen_gi, clamp_sampler, screen_uv, 0.0).rgb;
        }
        if (scene.fx[8].z > 0.0 && !FAR) {
            let cap = eval_capsule_shadows(in.world_pos.xyz, geo_n);
            ao = ao * cap;
            contact = contact * mix(1.0, cap, 0.55);
        }
        // Rain darkens what soaks it up, leaves puddles with ripples on level ground, and adds wet sheen on painted/metallic surfaces.
        // Skylighting keeps roofed interiors dry!
        let rain_wet = scene.fx[2].w * smoothstep(0.32, 0.72, sky_vis);
        if (rain_wet > 0.0) {
            if (geo_n.y > 0.6 && (in.mat_id <= MAT_WOOD || in.mat_id == MAT_CONCRETE || in.mat_id == MAT_ROCK || in.mat_id == MAT_RESIN || in.mat_id == MAT_SAND || in.mat_id == MAT_ASPHALT)) {
                let level = smoothstep(0.90, 0.99, geo_n.y);
                let pool = smoothstep(0.42, 0.56, air_noise(in.world_pos.xz * 0.33) * 0.7 + air_noise(in.world_pos.xz * 1.31) * 0.3 + (0.5 - texture_ao) * 0.10) * level * rain_wet;
                base = base * mix(1.0, 0.55, max(pool, rain_wet * 0.55));
                roughness = mix(mix(roughness, 0.36, rain_wet * 0.85), 0.10, pool);
                var flat_n = geo_n;
                if (scene.fx[6].w > 0.0 && pool > 0.12 && !FAR) {
                    let rip = puddle_ripples(in.world_pos.xz, scene.camera_pos.w) * pool;
                    flat_n = normalize(geo_n + vec3<f32>(rip.x, 0.0, rip.y));
                }
                n = normalize(mix(n, flat_n, pool * 0.94));
            } else if (scene.fx[6].w > 0.0 && geo_n.y > 0.15) {
                // Wet sheen on vehicles, armor, crates and characters exposed to rain.
                let exposed = smoothstep(0.15, 0.75, geo_n.y) * rain_wet;
                base = base * mix(1.0, 0.78, exposed * 0.45);
                roughness = mix(roughness, 0.18, exposed * 0.65);
            }
        }
    }
    let metallic = mp.z;
    let albedo = base * (1.0 - metallic);
    let f0 = mix(vec3<f32>(mp.w), base * 2.2 + vec3<f32>(0.06), metallic);

    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001 && dot(geo_n, l) > 0.0) {
        shadow = sunlight(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), n_dot_l, in.world_pos.xyz, in.clip_pos.xy) * contact;
        if (FX) {
            // Frostbite/Hable cavity micro-shadowing (~2 ALU ops).
            let micro = clamp(n_dot_l + 2.0 * texture_ao * texture_ao - 1.0, 0.0, 1.0);
            shadow = shadow * mix(1.0, micro, 0.65);
            if (!FAR && local_lights.extra.y > 0u) {
                shadow = shadow * eval_smoke_shadows(in.world_pos.xyz, l);
            }
        }
    }

    // Split-sum analytic env BRDF (Karis) + Turquin multi-scattering energy compensation.
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r4 = roughness * c0 + c1;
    let a004 = min(r4.x * r4.x, exp2(-9.28 * n_dot_v)) * r4.x + r4.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r4.zw;
    var multi_scatter = vec3<f32>(1.0);
    if (FX) {
        let ess = clamp(ab.x + ab.y, 0.08, 1.0);
        multi_scatter = vec3<f32>(1.0) + f0 * (1.0 / ess - 1.0);
    }

    var color = eval_ggx_light(n, v, l, scene.sun_color.rgb * (3.0 * shadow), albedo, roughness, f0 * multi_scatter, n_dot_v);

    if (FX && snow_lit.x > 0.0) {
        // Light travels inside the snow: it goes past the edge of the shade of each ripple, and what
        // comes out from deeper is bluer.
        let past = max((dot(n, l) + 0.4) / 1.4, 0.0) - n_dot_l;
        color += albedo * scene.sun_color.rgb * vec3<f32>(0.42, 0.62, 0.85) * (past * shadow * snow_lit.x * (3.0 / PI));
        color += scene.sun_color.rgb * (snow_lit.y * shadow);
    }

    // Direct thin-leaf transmission. A single bilinear visibility query is
    // needed only on the back-lit side, where direct GGX skipped PCF.
    // Beer-Lambert relative optical path; normal-incidence RGB coefficients
    // match the previous artist calibration, not measurements of a species.
    if (in.mat_id == MAT_FOLIAGE) {
        let mu = max(dot(-geo_n, l), 0.0);
        if (mu > 0.015) {
            let coord = vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w);
            var visibility = 1.0;
            if (all(coord.xy >= vec2<f32>(0.0)) && all(coord.xy <= vec2<f32>(1.0)) && coord.z >= 0.0 && coord.z <= 1.0) {
                let depth_ref = coord.z - max(0.0016 * (1.0 - mu), 0.0003);
                visibility = textureSampleCompareLevel(shadow_map, shadow_sampler, coord.xy, depth_ref);
            }
            // -log2(vec3(.85,1,.35)*.22); the path grows at grazing incidence.
            let optical_depth = vec3<f32>(0.60472, 0.54610, 0.92475);
            // Snell-limited path through an illustrative effective slab (n=1.40).
            // The material is uncalibrated; no species-specific optical constants.
            let inside_cos = sqrt(1.0 - (1.0 - mu * mu) / (1.4 * 1.4));
            let trans = exp2(-optical_depth / inside_cos);
            color += albedo * trans * scene.sun_color.rgb * (mu * visibility * (3.0 / PI));
        }
    } else if (in.mat_id == MAT_SKIN) {
        let wrap = clamp((dot(-geo_n, l) + 0.45) / 1.45, 0.0, 1.0);
        color = color + albedo * vec3<f32>(1.0, 0.36, 0.22) * scene.sun_color.rgb * (wrap * 0.22);
    }

    // Hemisphere irradiance + split-sum approximated sky reflection (Karis analytic BRDF).
    let ambient_strength = scene.sun_dir.w;
    let hemi = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    var irrad = hemi * ambient_strength;
    let r_dir = reflect(-v, n);
    var env = hemi;
    var bounce = vec3<f32>(ao);
    var spec_ao = ao;
    if (FX) {
        // Skylighting attenuates open-sky fill & reflections under roofs/bridges on outdoor maps,
        // without crushing underground maps (sun_color == 0, e.g. HOLLOW STATION / THE VAULT).
        let outdoor = clamp(max(scene.sun_color.r, max(scene.sun_color.g, scene.sun_color.b)) * 1.1, 0.0, 1.0);
        let eff_sky = mix(1.0, sky_vis, outdoor);
        irrad = mix(scene.ground_color.rgb * ambient_strength * 0.75, irrad, eff_sky);
        // Sunlight that the ground throws back at whatever looks down on it.
        let ground = scene.ground_color.rgb / max(max(scene.ground_color.r, max(scene.ground_color.g, scene.ground_color.b)), 0.05);
        irrad += scene.sun_color.rgb * ground * (max(l.y, 0.0) * 0.11 * (0.55 - 0.45 * n.y) * eff_sky);
        // The snow in the sun lights the one in the shade.
        irrad += scene.sun_color.rgb * vec3<f32>(0.70, 0.85, 1.0) * (max(l.y, 0.0) * 0.12 * (1.0 - shadow) * snow_lit.x * eff_sky);
        if (!FAR && local_lights.extra.x > 0u) {
            let p_diff = eval_local_probes(in.world_pos.xyz, n, 0.95);
            irrad = mix(irrad, irrad * 0.55 + p_diff.rgb * 0.45, p_diff.a * 0.65);
        }
        env = mix(mirrored(in.world_pos.xyz, r_dir, roughness, in.clip_pos.xy) * mix(0.42, 1.0, eff_sky), hemi * mix(0.42, 1.0, eff_sky), roughness * roughness);
        // Light that bounces inside a corner takes its color (Jimenez et al. 2016).
        bounce = max(vec3<f32>(ao), ((ao * (2.0404 * albedo - 0.3324) + (0.6417 - 4.7951 * albedo)) * ao + (2.7552 * albedo + 0.6903)) * ao);
        spec_ao = clamp(pow(n_dot_v + ao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ao, 0.0, 1.0);
    } else {
        env = mix(sky_env(r_dir), hemi, roughness * roughness);
    }
    color = color + albedo * (irrad * bounce + gi_bounce) + env * ((f0 * ab.x + ab.y) * multi_scatter) * (min(ambient_strength * 1.8, 1.0) * spec_ao);
    if (in.mat_id == MAT_FOLIAGE) {
        // Opposite-side diffuse sky/ground transmission through a thin slab.
        // Coefficients integrate 2*mu*exp2(-tau/cos(theta_t)) over mu=[0,1]
        // for the same reference slab used above. A hemispherical approximation
        // to indirect light, not an extra direct sun or a ray-traced GI pass.
        let reverse_hemi = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(-geo_n.y * 0.5 + 0.5, 0.0, 1.0));
        color += albedo * reverse_hemi * vec3<f32>(0.611467, 0.641257, 0.471806) * ambient_strength * ao;
    }


    // Tactical flashlight + warm muzzle flash share the same origin.
    // Both shine along the same direction, so one BRDF evaluation serves the sum.
    let to_frag = in.world_pos.xyz - scene.flash_pos.xyz;
    let d2 = dot(to_frag, to_frag);
    // cos(angle) > 0.75 without the square root: most pixels are outside the cone.
    let along = dot(to_frag, scene.flash_dir.xyz);
    let in_cone = scene.flash_dir.w > 0.01 && d2 < SPOT_RANGE * SPOT_RANGE && along > 0.0 && along * along > 0.5625 * d2;
    let in_muzzle = scene.flash_pos.w > 0.01 && d2 < MUZZLE_RANGE * MUZZLE_RANGE;
    if (in_cone || in_muzzle) {
        let inv_d = inverseSqrt(max(d2, 1e-8));
        let d = d2 * inv_d;
        var radiance = vec3<f32>(0.0);
        if (in_cone) {
            let cone = smoothstep(0.75, 0.94, along * inv_d);
            let range_fade = 1.0 - d / SPOT_RANGE;
            let atten = scene.flash_dir.w * cone * (range_fade * range_fade) / (1.0 + 0.032 * d + 0.007 * d2);
            radiance = vec3<f32>(4.6, 4.3, 3.7) * atten;
            // Soft bounce inside the cone (including metallic floor sheen) so corridors & terrain read clearly in the dark.
            color = color + (albedo * vec3<f32>(0.44, 0.42, 0.36) + f0 * vec3<f32>(0.24, 0.23, 0.20)) * (atten * mix(0.65, 1.0, ao));
        }
        if (in_muzzle) {
            let range_fade = 1.0 - d / MUZZLE_RANGE;
            let atten = scene.flash_pos.w * (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d2);
            radiance = radiance + vec3<f32>(6.5, 3.6, 1.25) * atten;
        }
        color = color + eval_ggx_light(n, v, to_frag * -inv_d, radiance, albedo, roughness, f0, n_dot_v);
    }

    // Sirens, neon spill, area panels, spotlights and fires: SRS tiled GGX + LTC in advanced presets.
    if (FX && !FAR) {
        let f0_ms = f0 * multi_scatter;
        color = color + eval_srs_point_lights(in.clip_pos.xy, in.world_pos.xyz, n, v, albedo, roughness, f0_ms, n_dot_v, ao);
        color = color + eval_ltc_area_lights(in.clip_pos.xy, in.world_pos.xyz, n, v, albedo, roughness, f0_ms, n_dot_v, ao);
        color = color + eval_spot_lights_pbr(in.clip_pos.xy, in.world_pos.xyz, n, v, albedo, roughness, f0_ms, n_dot_v, ao);
    } else {
        let spill = eval_point_lights(in.world_pos.xyz, n) * 2.4;
        color = color + (albedo * ao + f0 * 0.5) * spill;
    }

    // Subtle rim silhouette separation + hit flash (acid green on chitin).
    let rim = pow(max(1.0 - n_dot_v, 0.0), 3.2) * (0.28 + 0.72 * n_dot_l);
    color = color + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (rim * 0.12 * ao);
    let flash_col = select(vec3<f32>(2.0, 0.85, 0.55), vec3<f32>(0.35, 2.0, 0.25), in.mat_id == MAT_CHITIN);
    color = color + flash_col * (max(-in.world_pos.w, 0.0) * (0.08 + 0.30 * rim));

    color = submerge(color, in.world_pos.xyz, max(shadow, step(n_dot_l, 0.001)));
    let haze = air(in.world_pos.xyz, v, in.world_normal.w, fog_col);
    var final_col = mix(color, haze.rgb, haze.a);
    if (FX && !FAR) {
        final_col = eval_froxel_volumetrics(final_col, in.world_pos.xyz, in.clip_pos.xy);
    }
    return vec4<f32>(view_filter(final_col), 1.0);
}

// ---------------------------------------------------------------- snow and ice
const SNOW_COLOR: vec3<f32> = vec3<f32>(0.60, 0.65, 0.72);

fn cold_on() -> bool {
    return FX && (local_lights.extra.z & 16u) != 0u;
}

// How much of a rock is under the snow that settles on what looks up. `height` is its relief.
fn snow_cap(in: VertexOutput, n: vec3<f32>, height: f32) -> f32 {
    if (!FX || in.mat_id != MAT_ROCK || local_lights.extra.w == 0u) {
        return 0.0;
    }
    return smoothstep(0.52, 0.70, n.y + (0.5 - height) * 0.45) * bitcast<f32>(local_lights.extra.w);
}

// Crystals that face the sun. The cells grow with the pixel (`foot` = log2 of its meters), so that
// each one always covers some pixels and does not flicker.
fn snow_glints(p: vec2<f32>, foot: f32, v: vec3<f32>) -> f32 {
    let level = max(foot, -9.5) + 2.0;
    let turn = dot(v, vec3<f32>(7.9, 4.7, 7.1));
    var sum = 0.0;
    for (var k = 0; k < 2; k = k + 1) {
        let l = floor(level) + f32(k);
        let q = p * exp2(-l) + l * 17.0;
        let cell = floor(q);
        let h = air_hash(cell);
        let at = vec2<f32>(h, fract(h * 57.31)) * 0.5 + 0.25;
        let spot = 1.0 - smoothstep(0.05, 0.25, length(q - cell - at));
        let share = select(1.0 - fract(level), fract(level), k == 1);
        sum += spot * share * smoothstep(0.93, 1.0, fract(h * 131.7 + turn));
    }
    return sum;
}

struct Cold {
    color: vec3<f32>,
    rough: f32,
    n: vec3<f32>,
    ao: f32,
    lit: vec2<f32>,
};

// Snow and ice. The relief of the snow is one texture at three sizes. Each size melts into its
// average as the pixel grows, and then it is not read. The pixel already counts the zoom of a scope.
fn cold_surface(in: VertexOutput, dpx: vec3<f32>, dpy: vec3<f32>, dp1: vec3<f32>, dp2: vec3<f32>, geo_n: vec3<f32>, v: vec3<f32>) -> Cold {
    // In meters.
    let suv = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, 1.0);
    let p = suv.uv + 0.9 * sin(suv.uv.yx * 0.21 + vec2<f32>(0.0, 1.7));
    let foot = 0.25 * log2(max(dot(suv.ddx_uv, suv.ddx_uv) * dot(suv.ddy_uv, suv.ddy_uv), 1e-24));
    let lod = foot + LOG2_TEX_SIZE + scene.fx[9].y + scene.fx[5].x;

    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t_raw = dp2perp * suv.ddx_uv.x + dp1perp * suv.ddy_uv.x;
    let b_raw = dp2perp * suv.ddx_uv.y + dp1perp * suv.ddy_uv.y;
    let inv = inverseSqrt(max(max(dot(t_raw, t_raw), dot(b_raw, b_raw)), 1e-20));
    let t_vec = t_raw * inv;
    let b_vec = b_raw * inv;

    // Dunes of 37 m, tongues of 5.9 m and ripples of 1.3 m.
    let dunes = textureSampleLevel(mat_normal_height, mat_sampler, p.yx * 0.027 + 0.31, SNOW_LAYER, max(lod - 5.21, 0.0));
    var slope = (dunes.gr * 2.0 - 1.0) * 0.30;
    var height = dunes.a;
    var ao = 1.0;
    let mid = 1.0 - smoothstep(4.0, 6.0, lod - 2.56);
    if (mid > 0.0) {
        let s = textureSampleLevel(mat_normal_height, mat_sampler, p * 0.17, SNOW_LAYER, max(lod - 2.56, 0.0));
        slope += (s.rg * 2.0 - 1.0) * (0.55 * mid);
        height += (s.a - 0.5) * 0.8 * mid;
        ao = mix(1.0, s.b, mid);
    }
    let small = 1.0 - smoothstep(2.5, 4.5, lod - 0.38);
    if (!FAR && small > 0.0) {
        let s = textureSampleLevel(mat_normal_height, mat_sampler, p * vec2<f32>(0.77, 0.79) + 0.17, SNOW_LAYER, max(lod - 0.38, 0.0));
        slope += (s.rg * 2.0 - 1.0) * (0.35 * small);
        ao = ao * mix(1.0, s.b, 0.6 * small);
    }

    var cover = 1.0;
    if (in.mat_id == MAT_ICE) {
        // The color of the mesh says where the ice is bare.
        cover = clamp((in.tint.r - 0.19) / 0.15, 0.0, 1.0);
        cover = smoothstep(0.30, 0.70, cover + (height - 0.5) * 3.0 * cover * (1.0 - cover)) * smoothstep(0.35, 0.65, geo_n.y);
    }

    var c: Cold;
    c.color = in.tint.rgb * 0.85 * mix(vec3<f32>(0.80, 0.90, 1.0), vec3<f32>(1.0), ao) * (0.92 + 0.16 * height);
    // The crust that the wind has polished shines a little.
    c.rough = mix(0.86, 0.55, smoothstep(0.55, 0.80, height));
    c.ao = ao;
    if (cover < 1.0) {
        let q = p * 0.31;
        let ice_lod = max(lod - 1.69, 0.0);
        var top = textureSampleLevel(mat_albedo_rough, mat_sampler, q, ICE_LAYER, ice_lod).rgb;
        // From afar the cracks would show how the texture repeats: they melt into their average.
        top = mix(top, vec3<f32>(0.13, 0.02, 0.45), 0.85 * smoothstep(1.8, 4.2, ice_lod));
        var body = in.tint.rgb * (0.42 + 0.40 * dunes.a);
        if (!FAR) {
            // What is inside moves with the eye, by how deep it is and how the ice bends the view.
            let bent = vec2<f32>(dot(v, t_vec), dot(v, b_vec)) / 1.31;
            let ray = bent / sqrt(max(1.0 - dot(bent, bent), 0.1));
            let near = textureSampleLevel(mat_albedo_rough, mat_sampler, (p - ray * 0.12) * 0.31 + 0.37, ICE_LAYER, ice_lod).rgb;
            let deep = textureSampleLevel(mat_albedo_rough, mat_sampler, (p.yx - ray.yx * 0.55) * 0.19 + 0.71, ICE_LAYER, max(lod - 2.40, 0.0)).rgb;
            let inside = clamp(near.r * 0.38 + near.g * 0.42 + deep.r * 0.26 + deep.g * 0.16, 0.0, 1.0);
            body = mix(body * (0.75 + 0.5 * deep.b), vec3<f32>(0.42, 0.62, 0.70), inside);
        } else {
            body = mix(body, vec3<f32>(0.42, 0.62, 0.70), 0.12);
        }
        let frost = top.b * 0.50 * smoothstep(0.30, 0.70, dunes.a);
        body = mix(body, vec3<f32>(0.40, 0.56, 0.68), frost);
        body = mix(body, vec3<f32>(0.66, 0.74, 0.79), top.r * 0.65);
        c.color = mix(body, c.color, cover);
        c.rough = mix(clamp(0.12 + 0.75 * frost + 0.45 * top.r, 0.0, 0.7), c.rough, cover);
        c.ao = mix(1.0, ao, cover);
        slope = slope * mix(0.10, 1.0, cover);
    }
    c.n = normalize(geo_n + t_vec * slope.x + b_vec * slope.y);
    c.lit = vec2<f32>(cover, 0.0);
    let seen = 1.0 - smoothstep(-7.0, -4.5, foot);
    if (!FAR && cover > 0.0 && seen > 0.0) {
        c.lit.y = snow_glints(p, foot, v) * seen * cover * 2.5;
    }
    return c;
}

// What `shade` needs to know. `fs_main` calls it once, whatever the material is: the driver copies its
// body into each call, and the first start would take much longer.
struct Surface {
    color: vec3<f32>,
    ar: vec4<f32>,
    ao: f32,
    n: vec3<f32>,
    mp: vec4<f32>,
};

// `s` under the snow. It fills the joints, so little is left of the relief below.
fn settle(s: Surface, geo_n: vec3<f32>, cap: f32) -> Surface {
    if (cap <= 0.0) {
        return s;
    }
    snow_lit = vec2<f32>(cap, 0.0);
    return Surface(
        mix(s.color * s.ar.rgb * 2.0, SNOW_COLOR, cap),
        vec4<f32>(0.5, 0.5, 0.5, mix(s.ar.a, 0.8, cap)),
        mix(s.ao, 1.0, cap * 0.8),
        normalize(mix(s.n, geo_n, cap * 0.75)),
        s.mp,
    );
}

// What is left of the tiles of the ground fades with the distance.
fn quiet(c: vec3<f32>, id: u32, dist: f32) -> vec3<f32> {
    if (id != MAT_TERRAIN && id != MAT_ROCK && id != MAT_SAND) {
        if (on_ground || id == MAT_ASPHALT) {
            return mix(c, vec3<f32>(0.5), smoothstep(20.0, 90.0, dist) * 0.75);
        }
        return c;
    }
    return mix(c, vec3<f32>(0.5), smoothstep(30.0, 110.0, dist) * 0.85);
}

fn surface(in: VertexOutput, dpx: vec3<f32>, dpy: vec3<f32>, dp1: vec3<f32>, dp2: vec3<f32>, dndx: vec3<f32>, dndy: vec3<f32>, geo_n: vec3<f32>, v: vec3<f32>, dist: f32) -> Surface {
    let mp = in.mat_params;
    let world_pos = in.world_pos.xyz;
    // Plain opaque porcelain glaze: zero metallicity, no microtexture, bounded smooth dielectric lobe.
    if (in.mat_id == MAT_GLAZED_CERAMIC) {
        let r = select(0.20, specular_aa_roughness(0.20, dndx, dndy), FX);
        return Surface(in.tint.rgb, vec4<f32>(0.5, 0.5, 0.5, r), 1.0, geo_n, mp);
    }
    if (cold_on() && (in.mat_id == MAT_SNOW || in.mat_id == MAT_ICE)) {
        let c = cold_surface(in, dpx, dpy, dp1, dp2, geo_n, v);
        snow_lit = c.lit;
        // F0 of ice, n = 1.31.
        return Surface(c.color, vec4<f32>(0.5, 0.5, 0.5, specular_aa_roughness(c.rough, dndx, dndy)), c.ao, c.n, vec4<f32>(mp.xyz, 0.02));
    }
    var suv = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, mp.x);
    let layer = i32(select(plain_layer(in.mat_id), CUTICLE_LAYER, in.mat_id == MAT_FOLIAGE));
    // A second, much larger copy of the texture hides that the ground repeats.
    var large = vec3<f32>(1.0);
    if (FX) {
        suv.lod = clamp(suv.lod + scene.fx[5].x, 0.0, 9.0);
        if (scene.fx[5].y > 0.0 && (in.mat_id == MAT_TERRAIN || in.mat_id == MAT_ROCK || in.mat_id == MAT_STONE || in.mat_id == MAT_SAND)) {
            large = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv.yx * 0.117 + 0.37, layer, max(suv.lod - 3.1, 1.0)).rgb;
            large = clamp(0.35 + 1.30 * large, vec3<f32>(0.6), vec3<f32>(1.4));
        }
    }
    // Far away: the color of the texture on the plain shape.
    if (FAR) {
        var ar = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv + refraction(world_pos) * mp.x, layer, suv.lod);
        if (under.y > 0.03) {
            let id = u32(under.x);
            let suv2 = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, material_params(id).x);
            ar = mix(ar, textureSampleLevel(mat_albedo_rough, mat_sampler, suv2.uv, i32(id), suv2.lod), under.y);
        }
        ar = vec4<f32>(quiet(ar.rgb, in.mat_id, dist) * large, ar.a);
        return settle(Surface(in.tint.rgb, ar, 0.92, geo_n, mp), geo_n, snow_cap(in, geo_n, 0.5));
    }

    // Christian Schuler cotangent frame from screen-space derivatives.
    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t_raw = dp2perp * suv.ddx_uv.x + dp1perp * suv.ddy_uv.x;
    let b_raw = dp2perp * suv.ddx_uv.y + dp1perp * suv.ddy_uv.y;
    let invmax_sq = max(dot(t_raw, t_raw), dot(b_raw, b_raw));
    let has_tbn = invmax_sq > 1e-20;
    let invmax = select(0.0, inverseSqrt(max(invmax_sq, 1e-20)), has_tbn);
    let t_vec = t_raw * invmax;
    let b_vec = b_raw * invmax;

    // POM only on materials with depth, faded with distance, minification and grazing angles,
    // and skipped when the shift is under half a texel of the sampled mip.
    var uv = suv.uv + refraction(world_pos) * mp.x;
    let facing = dot(v, geo_n);
    // Full detail ends before the far shader takes over, so the change does not show.
    var fine = 1.0;
    if (FX) {
        fine = 1.0 - smoothstep(scene.fx[0].w * 0.70, scene.fx[0].w * 0.98, dist);
    }
    var pom_shadow = 1.0;
    let natural = FX && scene.fx[6].y > 0.0 && (in.mat_id == MAT_TERRAIN || in.mat_id == MAT_ROCK || in.mat_id == MAT_SAND);
    var apart = Copies(vec2<f32>(0.0), vec2<f32>(0.0), 0.0);
    var near_copy = vec2<f32>(0.0);
    if (natural) {
        apart = copies(uv);
        near_copy = select(apart.a, apart.b, apart.t > 0.5);
    }
    // On a border the relief would jump from one material to the other.
    let pom_fade = (1.0 - 2.0 * under.y) * fine * (1.0 - smoothstep(12.0, 34.0, dist)) * (1.0 - smoothstep(1.0, 3.0, suv.lod)) * smoothstep(0.08, 0.2, facing);
    if (has_tbn && mp.y > 0.0 && pom_fade > 0.01 && (!FX || scene.fx[2].z > 0.0)) {
        let shift = vec2<f32>(dot(v, t_vec), dot(v, b_vec)) / max(facing, 0.28) * (mp.y * pom_fade);
        if (length(shift) * TEX_SIZE > 0.5 * exp2(suv.lod - scene.fx[9].y)) {
            let pom_steps = select(8, i32(clamp(scene.fx[2].z, 4.0, 24.0)), FX);
            uv = parallax_occlusion_uv(uv + near_copy, shift, layer, suv.lod, pom_steps) - near_copy;
            if (FX && (local_lights.extra.z & 8u) != 0u) {
                let l_sun = scene.sun_dir.xyz;
                let l_face = dot(l_sun, geo_n);
                if (l_face > 0.06) {
                    let l_shift = vec2<f32>(dot(l_sun, t_vec), dot(l_sun, b_vec)) / max(l_face, 0.28) * (mp.y * pom_fade * 1.15);
                    pom_shadow = mix(1.0, parallax_self_shadow(uv + near_copy, l_shift, layer, suv.lod), pom_fade);
                }
            }
        }
    }

    var ar: vec4<f32>;
    var nh: vec4<f32>;
    if (natural) {
        let t = texels_apart(uv, layer, suv, apart);
        ar = t.ar;
        nh = t.nh;
    } else {
        let t = texels(uv, layer, suv);
        ar = t.ar;
        nh = t.nh;
    }
    if (under.y > 0.03) {
        let id = u32(under.x);
        let suv2 = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, material_params(id).x);
        let t = texels(suv2.uv, i32(id), suv2);
        // What stands higher covers the other one first: grass in the cracks, sand between the stones.
        let k = clamp(under.y + (t.nh.a - nh.a) * under.y * 1.6, 0.0, 1.0);
        ar = mix(ar, t.ar, k);
        nh = mix(nh, t.nh, k);
    }
    // The polished patches of the soil draw the tile under the sun, better than its color does.
    let matte = select(ar.a, mix(ar.a, max(ar.a, 0.92), smoothstep(8.0, 30.0, dist)), in.mat_id == MAT_TERRAIN);
    ar = vec4<f32>(quiet(ar.rgb, in.mat_id, dist), matte);

    var normal_strength = mix(0.45, 1.0, 1.0 - smoothstep(22.0, 62.0, dist));
    var slope = nh.rg * 2.0 - 1.0;
    if (FX) {
        ar = vec4<f32>(ar.rgb * large, specular_aa_roughness(ar.a, dndx, dndy));
        normal_strength = normal_strength * fine;
        nh.b = mix(0.92, nh.b, fine);
        let zoom = scene.fx[7].w;
        // Distance-attenuated WGSL Shader Twins (< 8 m * zoom): infinite close-up detail, 0% ALU beyond 8 m.
        if (scene.fx[6].z > 0.0 && dist < 8.0 * zoom) {
            let near = 1.0 - smoothstep(1.8 * zoom, 8.0 * zoom, dist);
            let base_luma = dot(in.tint.rgb * ar.rgb * 2.0, vec3<f32>(0.2126, 0.7152, 0.0722));
            let twin = shader_twin_detail(world_pos, uv, in.mat_id, base_luma);
            slope = slope + twin.xy * (0.75 * near);
            ar = vec4<f32>(ar.rgb * (1.0 + twin.w * near), clamp(ar.a + twin.z * near, 0.08, 0.98));
        } else if (scene.fx[5].y > 0.0 && dist < 7.0 && mp.x < 1.0) {
            // Legacy close-range grain when Shader Twins are toggled off.
            let near = 1.0 - smoothstep(3.0, 7.0, dist);
            let grain = textureSampleLevel(mat_normal_height, mat_sampler, uv.yx * 5.3, layer, suv.lod + 2.4);
            slope = slope + (grain.rg * 2.0 - 1.0) * (0.55 * near);
            ar = vec4<f32>(ar.rgb * mix(1.0, 0.72 + 0.56 * grain.a, 0.6 * near), ar.a);
        }
        // Subtle seam softening where vertical rock/wall props meet flat ground (`terrain_blend`).
        if (scene.fx[6].y > 0.0 && in.mat_id != MAT_TERRAIN && abs(geo_n.y) < 0.7 && dist < 45.0) {
            let seam = smoothstep(0.45, 0.0, abs(in.obj_pos.y)) * (1.0 - smoothstep(25.0, 45.0, dist));
            nh.b = nh.b * mix(1.0, 0.78, seam);
        }
    }
    let nx = slope.x * normal_strength;
    let ny = slope.y * normal_strength;
    let nz = sqrt(max(1.0 - nx * nx - ny * ny, 0.01));
    let n = select(geo_n, normalize(t_vec * nx + b_vec * ny + geo_n * nz), has_tbn);
    // Native BC5 (RGTC2) textures return b=0; guard cavity AO so BC5 normal arrays stay un-darkened.
    let tex_ao = select(nh.b, 1.0, nh.b < 0.01);

    return settle(Surface(in.tint.rgb, ar, tex_ao * pom_shadow, n, mp), geo_n, snow_cap(in, n, nh.a));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Derivatives need uniform control flow: take them before the emissive return.
    let dpx = dpdx(in.obj_pos.xyz);
    let dpy = dpdy(in.obj_pos.xyz);
    let world_pos = in.world_pos.xyz;
    let dp1 = dpdx(world_pos);
    let dp2 = dpdy(world_pos);
    let dndx = dpdx(in.world_normal.xyz);
    let dndy = dpdy(in.world_normal.xyz);
    let fx = in.world_pos.w;

    let to_cam = scene.camera_pos.xyz - world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let fog_t = in.world_normal.w;
    let fog_col = glare_fog(v);

    if (in.mat_id == MAT_ROOM) {
        let n = normalize(in.world_normal.xyz);
        let room = room_light(in, n, v, dist);
        let on = in.mat_params.y;
        let pane = in.tint.rgb * mix(scene.sky_color.rgb * scene.sun_dir.w, vec3<f32>(GLOW_STRENGTH * 2.2), on);
        let r = reflect(-v, n);
        let sun = pow(max(dot(r, scene.sun_dir.xyz), 0.0), 600.0) * 6.0;
        let sky = mirrored(world_pos, r, 0.06, in.clip_pos.xy) * (room.mirror * min(scene.sun_dir.w * 1.8, 1.0)) + scene.sun_color.rgb * sun;
        let spill = eval_point_lights(world_pos, n) * 0.12;
        let col = mix(room.color * mix(1.0, 1.5, on), pane, room.flat_pane) + sky + spill;
        let haze = air(world_pos, v, fog_t, fog_col);
        return vec4<f32>(view_filter(mix(col, haze.rgb, haze.a)), 1.0);
    }

    // Emissive HDR fast-path (tracers, muzzle flashes, sparks trigger bloom)
    if (fx > 0.5) {
        let emissive = in.tint.rgb * (fx * 2.2);
        return vec4<f32>(view_filter(mix(emissive, fog_col, fog_t * 0.25)), 1.0);
    }

    if (in.mat_id == MAT_SEABED) {
        let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
        return vec4<f32>(view_filter(seabed_color(world_pos, shadow)), 1.0);
    }

    let nominal_n = normalize(in.world_normal.xyz);
    // Both windings of a leaf share one shading normal, which is not that of the triangle. The
    // plane of the triangle says which side of the leaf the camera sees.
    let plane = cross(dp1, dp2);
    let underside = in.mat_id == MAT_FOLIAGE && dot(plane, v) * dot(plane, nominal_n) < 0.0;
    let geo_n = select(nominal_n, -nominal_n, underside);
    var lit = in;
    if (in.mat_id == MAT_GROUND) {
        let g = ground_mix(in.ground, world_pos.xz);
        lit.mat_id = g.main;
        lit.mat_params = material_params(g.main);
        on_ground = true;
        under = vec2<f32>(f32(g.other), g.share);
    }
    let s = surface(lit, dpx, dpy, dp1, dp2, dndx, dndy, geo_n, v, dist);
    lit.tint = vec4<f32>(s.color, in.tint.w);
    return shade(lit, s.ar, s.ao, geo_n, s.n, s.mp, v, fog_col);
}

// Water and glass, blended over the finished opaque scene.
@fragment
fn fs_water(in: VertexOutput) -> @location(0) vec4<f32> {
    let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
    // Outside the condition: its texture reads need derivatives.
    var w = water_surface(in.world_pos.xyz, in.tint.rgb, shadow, in.clip_pos.xy, u32(in.mat_params.w));
    if (in.mat_id == MAT_GLASS) {
        w = glass_surface(in.world_pos.xyz, normalize(in.world_normal.xyz), in.tint.rgb, shadow, in.clip_pos.xy);
    }
    return vec4<f32>(view_filter(w.rgb), w.a);
}

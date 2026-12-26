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
                let far = textureSampleCompareLevel(far_shadow_map, shadow_sampler, uv, c.z - max(0.0014 * (1.0 - n_dot_l), 0.0005));
                beyond = mix(far, 1.0, smoothstep(0.85, 1.0, e));
            }
        }
        lit = mix(lit, beyond, leave);
    }
    return lit * cloud_shade(world);
}

// `shift` is the uv offset of a ray that reaches full depth.
fn parallax_occlusion_uv(base_uv: vec2<f32>, shift: vec2<f32>, layer: i32, lod: f32) -> vec2<f32> {
    let num_layers = 8.0;
    let layer_depth = 1.0 / num_layers;
    let delta_uv = shift / num_layers;

    var cur_uv = base_uv;
    var cur_depth = 0.0;
    var cur_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, cur_uv, layer, lod).a;

    for (var i = 0; i < 8; i = i + 1) {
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

// Texture layer of the leaves: must match CUTICLE_LAYER in textures.rs.
const CUTICLE_LAYER: u32 = 19u;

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

// Lighting shared with characters. `ar` = albedo (0.5 neutral) and roughness, `v` points to the
// camera, `mp` = material_params.
fn shade(in: VertexOutput, ar: vec4<f32>, texture_ao: f32, geo_n: vec3<f32>, texture_n: vec3<f32>, mp: vec4<f32>, v: vec3<f32>, fog_col: vec3<f32>) -> vec4<f32> {
    let l = scene.sun_dir.xyz;
    var roughness = clamp(ar.a, 0.10, 0.98);
    var base = clamp(in.tint.rgb * ar.rgb * 2.0, vec3<f32>(0.0), vec3<f32>(1.25));
    var n = texture_n;
    var ao = texture_ao;
    var contact = 1.0;
    if (FX) {
        if (scene.fx[1].x + scene.fx[1].y > 0.0) {
            let s = textureSampleLevel(screen_light, clamp_sampler, in.clip_pos.xy * scene.fx[4].xy, 0.0);
            ao = ao * mix(1.0, s.r, scene.fx[1].x);
            contact = mix(1.0, s.g, scene.fx[1].y);
        }
        // Rain darkens what soaks it up and leaves puddles on level ground.
        if (scene.fx[2].w > 0.0 && geo_n.y > 0.6 && (in.mat_id <= MAT_WOOD || in.mat_id == MAT_CONCRETE || in.mat_id == MAT_ROCK || in.mat_id == MAT_RESIN)) {
            let level = smoothstep(0.90, 0.99, geo_n.y);
            let pool = smoothstep(0.42, 0.56, air_noise(in.world_pos.xz * 0.33) * 0.7 + air_noise(in.world_pos.xz * 1.31) * 0.3 + (0.5 - texture_ao) * 0.10) * level * scene.fx[2].w;
            base = base * mix(1.0, 0.55, max(pool, scene.fx[2].w * 0.55));
            roughness = mix(mix(roughness, 0.36, scene.fx[2].w * 0.85), 0.10, pool);
            n = normalize(mix(n, geo_n, pool * 0.94));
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
    }

    var color = eval_ggx_light(n, v, l, scene.sun_color.rgb * (3.0 * shadow), albedo, roughness, f0, n_dot_v);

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
        // Sunlight that the ground throws back at whatever looks down on it.
        let ground = scene.ground_color.rgb / max(max(scene.ground_color.r, max(scene.ground_color.g, scene.ground_color.b)), 0.05);
        irrad += scene.sun_color.rgb * ground * (max(l.y, 0.0) * 0.11 * (0.55 - 0.45 * n.y));
        env = mix(mirrored(in.world_pos.xyz, r_dir, roughness, in.clip_pos.xy), hemi, roughness * roughness);
        // Light that bounces inside a corner takes its color (Jimenez et al. 2016).
        bounce = max(vec3<f32>(ao), ((ao * (2.0404 * albedo - 0.3324) + (0.6417 - 4.7951 * albedo)) * ao + (2.7552 * albedo + 0.6903)) * ao);
        spec_ao = clamp(pow(n_dot_v + ao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ao, 0.0, 1.0);
    } else {
        env = mix(sky_env(r_dir), hemi, roughness * roughness);
    }
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r4 = roughness * c0 + c1;
    let a004 = min(r4.x * r4.x, exp2(-9.28 * n_dot_v)) * r4.x + r4.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r4.zw;
    color = color + albedo * irrad * bounce + env * (f0 * ab.x + ab.y) * (min(ambient_strength * 1.8, 1.0) * spec_ao);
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
            let atten = scene.flash_dir.w * cone * (range_fade * range_fade) / (1.0 + 0.040 * d + 0.009 * d2);
            radiance = vec3<f32>(3.8, 3.5, 2.95) * atten;
            // Soft ground bounce inside the cone so low-angle mud reads clearly at night.
            color = color + albedo * vec3<f32>(0.36, 0.34, 0.28) * (atten * ao);
        }
        if (in_muzzle) {
            let range_fade = 1.0 - d / MUZZLE_RANGE;
            let atten = scene.flash_pos.w * (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d2);
            radiance = radiance + vec3<f32>(6.5, 3.6, 1.25) * atten;
        }
        color = color + eval_ggx_light(n, v, to_frag * -inv_d, radiance, albedo, roughness, f0, n_dot_v);
    }

    // Sirens, neon spill and fires, scaled to the photoreal radiance range.
    let spill = eval_point_lights(in.world_pos.xyz, n) * 2.4;
    color = color + (albedo * ao + f0 * 0.5) * spill;

    // Subtle rim silhouette separation + hit flash (acid green on chitin).
    let rim = pow(max(1.0 - n_dot_v, 0.0), 3.2) * (0.28 + 0.72 * n_dot_l);
    color = color + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (rim * 0.12 * ao);
    let flash_col = select(vec3<f32>(2.0, 0.85, 0.55), vec3<f32>(0.35, 2.0, 0.25), in.mat_id == MAT_CHITIN);
    color = color + flash_col * (max(-in.world_pos.w, 0.0) * (0.08 + 0.30 * rim));

    color = submerge(color, in.world_pos.xyz, max(shadow, step(n_dot_l, 0.001)));
    let haze = air(in.world_pos.xyz, v, in.world_normal.w, fog_col);
    return vec4<f32>(view_filter(mix(color, haze.rgb, haze.a)), 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Derivatives need uniform control flow: take them before the emissive return.
    let dpx = dpdx(in.obj_pos.xyz);
    let dpy = dpdy(in.obj_pos.xyz);
    let world_pos = in.world_pos.xyz;
    let dp1 = dpdx(world_pos);
    let dp2 = dpdy(world_pos);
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
    let mp = in.mat_params;
    // Plain white opaque porcelain glaze: zero metallicity, no fabricated
    // displacement or microtexture, and a bounded smooth dielectric lobe.
    if (in.mat_id == MAT_GLAZED_CERAMIC) {
        return shade(in, vec4<f32>(0.5, 0.5, 0.5, 0.20), 1.0, geo_n, geo_n, mp, v, fog_col);
    }
    var suv = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, mp.x);
    let layer = i32(select(in.mat_id, CUTICLE_LAYER, in.mat_id == MAT_FOLIAGE));
    // A second, much larger copy of the texture hides that the ground repeats.
    var large = vec3<f32>(1.0);
    if (FX) {
        suv.lod = clamp(suv.lod + scene.fx[5].x, 0.0, 9.0);
        if (scene.fx[5].y > 0.0 && mp.x < 0.72) {
            large = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv.yx * 0.117 + 0.37, layer, max(suv.lod - 3.1, 1.0)).rgb;
            large = clamp(0.35 + 1.30 * large, vec3<f32>(0.6), vec3<f32>(1.4));
        }
    }
    // Far away: the color of the texture on the plain shape.
    if (FAR) {
        var ar = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv + refraction(world_pos) * mp.x, layer, suv.lod);
        ar = vec4<f32>(ar.rgb * large, ar.a);
        return shade(in, ar, 0.92, geo_n, geo_n, mp, v, fog_col);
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
    let pom_fade = fine * (1.0 - smoothstep(12.0, 34.0, dist)) * (1.0 - smoothstep(1.0, 3.0, suv.lod)) * smoothstep(0.08, 0.2, facing);
    if (has_tbn && mp.y > 0.0 && pom_fade > 0.01 && (!FX || scene.fx[2].z > 0.0)) {
        let shift = vec2<f32>(dot(v, t_vec), dot(v, b_vec)) / max(facing, 0.28) * (mp.y * pom_fade);
        if (length(shift) * TEX_SIZE > 0.5 * exp2(suv.lod)) {
            uv = parallax_occlusion_uv(uv, shift, layer, suv.lod);
        }
    }

    var ar: vec4<f32>;
    var nh: vec4<f32>;
    if (FX && scene.fx[4].w > 1.0) {
        let sharp = exp2(scene.fx[5].x);
        ar = textureSampleGrad(mat_albedo_rough, mat_sampler, uv, layer, suv.ddx_uv * sharp, suv.ddy_uv * sharp);
        nh = textureSampleGrad(mat_normal_height, mat_sampler, uv, layer, suv.ddx_uv * sharp, suv.ddy_uv * sharp);
    } else {
        ar = textureSampleLevel(mat_albedo_rough, mat_sampler, uv, layer, suv.lod);
        nh = textureSampleLevel(mat_normal_height, mat_sampler, uv, layer, suv.lod);
    }

    var normal_strength = mix(0.45, 1.0, 1.0 - smoothstep(22.0, 62.0, dist));
    var slope = nh.rg * 2.0 - 1.0;
    if (FX) {
        ar = vec4<f32>(ar.rgb * large, ar.a);
        normal_strength = normal_strength * fine;
        nh.b = mix(0.92, nh.b, fine);
        // Grain finer than the texture, a few steps away from the eye.
        if (scene.fx[5].y > 0.0 && dist < 7.0 && mp.x < 1.0) {
            let near = 1.0 - smoothstep(3.0, 7.0, dist);
            let grain = textureSampleLevel(mat_normal_height, mat_sampler, uv.yx * 5.3, layer, suv.lod + 2.4);
            slope = slope + (grain.rg * 2.0 - 1.0) * (0.55 * near);
            ar = vec4<f32>(ar.rgb * mix(1.0, 0.72 + 0.56 * grain.a, 0.6 * near), ar.a);
        }
    }
    let nx = slope.x * normal_strength;
    let ny = slope.y * normal_strength;
    let nz = sqrt(max(1.0 - nx * nx - ny * ny, 0.01));
    let n = select(geo_n, normalize(t_vec * nx + b_vec * ny + geo_n * nz), has_tbn);

    return shade(in, ar, nh.b, geo_n, n, mp, v, fog_col);
}

// Water, blended over the finished opaque scene.
@fragment
fn fs_water(in: VertexOutput) -> @location(0) vec4<f32> {
    let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
    let w = water_surface(in.world_pos.xyz, in.tint.rgb, shadow, in.clip_pos.xy);
    return vec4<f32>(view_filter(w.rgb), w.a);
}

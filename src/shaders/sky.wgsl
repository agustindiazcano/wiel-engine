// Procedural sky drawn at the far plane after all opaque geometry (only uncovered pixels shade).

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

// Two octaves, rescaled to the mean and spread of the 5-octave version.
fn fbm2(p: vec2<f32>) -> f32 {
    return 0.60 * vnoise(p) + 0.36 * vnoise(vec2<f32>(p.x * 2.4 - p.y * 1.8, p.x * 1.8 + p.y * 2.4) + vec2<f32>(3.1, 7.7));
}

fn fbm(p0: vec2<f32>) -> f32 {
    if (is_toaster()) {
        return fbm2(p0);
    }
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < 5; i = i + 1) {
        s = s + a * vnoise(p);
        p = vec2<f32>(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + vec2<f32>(3.1, 7.7);
        a = a * 0.5;
    }
    return s;
}

// Five existing noise taps with weight redistributed toward shorter scales.
fn billow_density(p0: vec2<f32>) -> f32 {
    var p = p0;
    var sum = 0.0;
    let weights = array<f32, 5>(0.46, 0.25, 0.14, 0.09, 0.06);
    for (var i = 0; i < 5; i = i + 1) {
        sum = sum + weights[i] * vnoise(p);
        p = vec2<f32>(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + vec2<f32>(3.1, 7.7);
    }
    return sum;
}

// Beer-Lambert transmission through artist-defined optical columns.
// dSun-d0 is a finite difference toward the sun, not a 3D density integral.
// Return (view opacity, direct transmission, bounded forward highlight).
fn cloud_optical_coefficients(cover: f32, delta: f32, up: f32, sun_y: f32, sun_dot: f32) -> vec3<f32> {
    let view_depth = 2.6 * cover * (1.0 + 0.55 * (1.0 - up));
    let sun_depth = max(0.0, 3.8 * cover + 11.0 * delta) * (1.15 - 0.35 * max(sun_y, 0.0));
    let direct = exp(-sun_depth);
    let rim = 0.39 * pow(sun_dot, 10.0) * exp(-0.75 * sun_depth);
    let opacity = (1.0 - exp(-view_depth)) * smoothstep(0.015, 0.22, up);
    return vec3<f32>(opacity, direct, rim);
}

struct SkyOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) far_pos: vec4<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    let xy = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - vec2<f32>(1.0);
    var out: SkyOut;
    out.clip_pos = vec4<f32>(xy, 1.0, 1.0);
    out.far_pos = scene.inv_view_proj * vec4<f32>(xy, 1.0, 1.0);
    return out;
}

// `cloud_shape` and `cloud_vol_density` are defined in `common.wgsl` so ground shadows stay synced.

// Nubis3-style 3D volumetric raymarched clouds with dual-lobe HG + powder multi-scattering,
// internal cloud lightning single-scattering, and temporal amortization for UHD 620.
fn volumetric_clouds(dir: vec3<f32>, col: vec3<f32>, up: f32, sun: f32, l: vec3<f32>, high: bool, pixel: vec2<f32>, allow_temporal: bool) -> vec3<f32> {
    let ctype = u32(round(clamp(scene.cloud_params.w, 0.0, 4.0)));
    let min_up = select(0.025, 0.004, ctype == 4u);
    if (up < min_up || scene.cloud_params.x <= 0.005) {
        return col;
    }
    let thick = clamp(scene.cloud_params.y, 0.2, 2.5);
    var y_bot = max(scene.cloud_params.z, 120.0);
    var slab_h = 660.0 * thick;
    if (ctype == 1u) {
        slab_h = 320.0 * thick;
    } else if (ctype == 2u) {
        slab_h = 1120.0 * thick;
    } else if (ctype == 3u) {
        y_bot = max(y_bot, 1350.0);
        slab_h = 180.0 * thick;
    } else if (ctype == 4u) {
        y_bot = min(scene.cloud_params.z, 95.0);
        slab_h = 150.0 * thick;
    }
    let y_top = y_bot + slab_h;
    let dy = max(dir.y, select(0.085, 0.035, ctype == 4u));
    let t0 = y_bot / dy;
    let t1 = y_top / dy;
    // Amortized step count when TAA temporal history is valid to keep UHD 620 frame times steady.
    let temporal_on = allow_temporal && FX && scene.fx[5].w > 0.5;
    let steps = select(select(8, 14, high), select(6, 10, high), temporal_on);
    let dt = (t1 - t0) / f32(steps);
    let dt_ext = min(dt, 175.0);
    let jitter = screen_noise(pixel);
    var t = t0 + dt * jitter;
    var trans = 1.0;
    var light_acc = vec3<f32>(0.0);
    // Dual-lobe Henyey-Greenstein phase (forward silver lining + back-scatter).
    let hg_fwd = 0.32 / pow(1.42 - 1.32 * sun, 1.5);
    let hg_back = 0.22 / pow(1.09 + 0.60 * sun, 1.5);
    let phase = mix(hg_back, hg_fwd, 0.74);
    let neutral = dot(scene.sky_color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let ambient_sky = mix(vec3<f32>(neutral), sky_zenith() * 1.35, 0.50);
    let flash_int = scene.cloud_flash.w;
    let flash_pos = scene.cloud_flash.xyz;
    let ext_scale = select(0.0072, 0.0036, ctype == 3u);

    for (var i = 0; i < steps; i = i + 1) {
        if (trans < 0.03) {
            break;
        }
        let pos = dir * t;
        let h = clamp((pos.y - y_bot) / max(slab_h, 1.0), 0.0, 1.0);
        let d = cloud_vol_density(pos, h, true);
        if (d > 0.004) {
            // Fast 2-octave sun self-shadowing + powder effect (Nubis multi-scatter approximation).
            let d_sun1 = cloud_vol_density(pos + l * 110.0, clamp(h + l.y * 0.18, 0.0, 1.0), false);
            var optical = (d + d_sun1 * 2.4) * 1.85;
            if (high) {
                let d_sun2 = cloud_vol_density(pos + l * 250.0, clamp(h + l.y * 0.40, 0.0, 1.0), false);
                optical = (d + d_sun1 * 1.5 + d_sun2 * 1.9) * 1.85;
            }
            let beer = max(exp(-optical), 0.22 * exp(-optical * 0.26));
            let powder = 1.0 - 0.58 * exp(-d * 7.5);
            // Anvil storm bases are darker below and brighter on the upper cap.
            let base_shade = select(mix(0.70, 1.32, h), mix(0.32, 1.40, h), ctype == 2u);
            let direct = scene.sun_color.rgb * (beer * powder * (0.62 + 1.45 * phase) * base_shade);
            let amb = ambient_sky * mix(select(0.24, 0.12, ctype == 2u), 0.76, h);
            var flash_glow = vec3<f32>(0.0);
            if (flash_int > 0.005) {
                let world_p = scene.camera_pos.xyz + pos;
                let df = world_p - flash_pos;
                let atten = 1.0 / (1.0 + dot(df, df) * 0.0000022);
                flash_glow = vec3<f32>(0.68, 0.82, 1.0) * (flash_int * atten * (0.45 + 1.85 * d));
            }
            let step_ext = exp(-d * dt_ext * ext_scale);
            let scatter = (direct + amb + flash_glow) * (1.0 - step_ext);
            light_acc += trans * scatter;
            trans *= step_ext;
        }
        t += dt;
    }
    let horizon_fade = smoothstep(min_up, select(0.20, 0.09, ctype == 4u), up);
    let opacity = (1.0 - trans) * horizon_fade;
    let curr = col * (1.0 - opacity) + light_acc * horizon_fade;

    // Conservative temporal reprojection blend for volumetric clouds (clamped to prevent foreground ghosting).
    if (temporal_on && opacity > 0.02) {
        let far_w = scene.camera_pos.xyz + dir * 2400.0;
        let old_clip = scene.prev_view_proj * vec4<f32>(far_w, 1.0);
        if (old_clip.w > 0.1) {
            let old_uv = vec2<f32>(old_clip.x / old_clip.w * 0.5 + 0.5, 0.5 - old_clip.y / old_clip.w * 0.5);
            if (all(old_uv > vec2<f32>(0.01)) && all(old_uv < vec2<f32>(0.99))) {
                let prev = textureSampleLevel(last_frame, clamp_sampler, old_uv, 0.0).rgb;
                let diff = length(prev - curr) / max(length(curr), 0.15);
                let trust = (1.0 - smoothstep(0.18, 0.55, diff)) * 0.65;
                return mix(curr, prev, trust);
            }
        }
    }
    return curr;
}

fn earth_sky(dir: vec3<f32>, base: vec3<f32>, up: f32, pixel: vec2<f32>, allow_temporal: bool) -> vec3<f32> {
    let l = scene.sun_dir.xyz;
    let sun = max(dot(dir, l), 0.0);
    let night = step(1.5, scene.ground_color.w);
    var col = base;

    if (FX && scene.fx[6].x > 0.0 && night < 0.5 && scene.map_params.y < 0.25) {
        // Physical Rayleigh + Mie + Ozone atmospheric scattering approximation (Hillaire-style):
        // deep Rayleigh zenith, warm ozone twilight horizon band, and forward Mie solar aureole.
        let air_mass = 1.0 / (max(up, 0.025) + 0.14);
        let sun_elev = clamp(l.y, 0.0, 1.0);
        let rayleigh_zenith = sky_zenith() * vec3<f32>(0.82, 0.96, 1.24);
        let rayleigh_horizon = mix(scene.fog_color.rgb, scene.sun_color.rgb * vec3<f32>(1.05, 0.76, 0.54), (1.0 - sun_elev) * 0.48);
        let rayleigh = mix(rayleigh_horizon, rayleigh_zenith, exp(-0.22 * air_mass));
        let ozone_band = exp(-pow((up - 0.16) * 6.5, 2.0)) * (1.0 - sun_elev) * vec3<f32>(0.10, 0.05, 0.16);
        let mie_phase = 0.28 / pow(1.42 - 1.32 * sun, 1.5);
        let mie = scene.sun_color.rgb * (mie_phase * 0.11 * (1.0 - 0.55 * up));
        col = mix(base, rayleigh + ozone_band + mie, 0.72 * (1.0 - scene.map_params.y * 4.0));
    }

    if (night > 0.5) {
        let g = dir.xz / (abs(dir.y) + 0.35) * 90.0;
        let star = step(0.9965, hash21(floor(g))) * smoothstep(0.5, 0.1, length(fract(g) - 0.5));
        col = col + vec3<f32>(0.75, 0.82, 1.0) * star * up * (1.0 - scene.map_params.y);
    }
    col = col + scene.sun_color.rgb * (pow(sun, 10.0) * 0.16 + pow(sun, 900.0) * 5.0);

    if (FX && scene.fx[8].w < 0.5) {
        return col;
    }
    let optical = !is_toaster() && night < 0.5 && scene.light_count.z == 0.0 && scene.map_params.z < 0.5 && scene.map_params.y < 0.01;
    let wants_vol = FX && scene.fx[8].w >= 1.5 && scene.light_count.z == 0.0 && scene.map_params.z < 0.5
        && (optical || scene.cloud_params.w >= 1.5 || scene.cloud_flash.w > 0.01);
    if (wants_vol) {
        return volumetric_clouds(dir, col, up, sun, l, scene.fx[8].w >= 2.5, pixel, allow_temporal);
    }

    // Two sun-shaded cloud samples on a plane; density difference toward the sun fakes thickness.
    let drift = scene.camera_pos.w * 0.006;
    let p = dir.xz / (dir.y + 0.16) * 1.15 + vec2<f32>(drift, drift * 0.4);
    var d0: f32;
    var cover: f32;
    if (optical) {
        d0 = billow_density(p * 1.65);
        cover = smoothstep(0.455, 0.675, d0);
    } else {
        d0 = fbm(p * 1.35);
        cover = smoothstep(0.46, 0.74, d0);
    }
    if (cover <= 0.0) {
        return col;
    }
    // Daylight visual background only: preserve TOASTER, night, and alternate
    // views. Two planar density values, not an actual volumetric raymarch.
    if (!optical) {
        var light = 1.05 - cover * 0.35;
        if (!is_toaster()) {
            light = clamp(0.62 + (d0 - fbm(p * 1.35 + l.xz * 0.22)) * 2.6, 0.25, 1.15);
        }
        let cloud = mix(scene.sky_color.rgb * 0.55, scene.sun_color.rgb * 0.95 + scene.sky_color.rgb * 0.15, light);
        return mix(col, cloud, cover * smoothstep(0.015, 0.22, dir.y) * 0.85);
    }
    let toward_sun = billow_density(p * 1.65 + l.xz * 0.24);
    let optics = cloud_optical_coefficients(cover, toward_sun - d0, up, l.y, sun);
    // Cloud droplets are approximately achromatic in visible light.
    // Use a neutral diffuse bounce mixed with independently derived
    // zenith radiance, rather than reusing ground-biased hemisphere tint.
    let neutral = dot(scene.sky_color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let ambient_sky = mix(vec3<f32>(neutral), sky_zenith() * 1.45, 0.55);
    let cloud = ambient_sky * (0.25 + 0.24 * cover)
             + scene.sun_color.rgb * (0.11 + 1.19 * optics.y + optics.z)
             + vec3<f32>(0.65, 0.80, 1.0) * (scene.cloud_flash.w * cover * 0.85);
    return mix(col, cloud, optics.x);
}

fn alien_sky(dir: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    var col = base;
    // Ringed gas giant low over the horizon.
    let c = normalize(vec3<f32>(0.42, 0.34, 0.84));
    let u = normalize(cross(vec3<f32>(0.25, 1.0, 0.0), c));
    let w = cross(c, u);
    let q = vec2<f32>(dot(dir, u), dot(dir, w)) / 0.26;
    let facing = step(0.0, dot(dir, c));
    let r2 = dot(q, q);
    if (r2 < 1.0) {
        let n = u * q.x + w * q.y - c * sqrt(1.0 - r2);
        let lit = clamp(dot(n, normalize(scene.sun_dir.xyz - c * 0.6)) * 0.9 + 0.12, 0.02, 1.0);
        let band = fbm(vec2<f32>(q.y * 7.0 + vnoise(q * 3.0) * 0.7, 2.0));
        let body = mix(vec3<f32>(0.30, 0.36, 0.36), vec3<f32>(0.62, 0.58, 0.46), band);
        col = mix(col, body * lit * 0.9 + base * 0.35, facing * smoothstep(1.0, 0.96, r2) * 0.85);
    }
    let ring = length(vec2<f32>(q.x, q.y * 4.2 + q.x * 0.5));
    let ring_mask = smoothstep(1.35, 1.42, ring) * smoothstep(2.15, 2.05, ring) * (0.55 + 0.45 * sin(ring * 42.0));
    let behind = step(1.0, r2) + step(q.y + q.x * 0.12, 0.0);
    col = col + vec3<f32>(0.30, 0.32, 0.28) * ring_mask * facing * min(behind, 1.0) * 0.35;

    // Fast storm deck with distant lightning.
    let t = scene.camera_pos.w;
    let p = dir.xz / (max(dir.y, 0.0) + 0.14) * 0.9 + vec2<f32>(t * 0.03, t * 0.012);
    let d = fbm(p * 1.6);
    let cover = smoothstep(0.34, 0.72, d);
    var strike = step(0.985, hash21(vec2<f32>(floor(t * 7.0), 3.0)));
    if (strike > 0.0) {
        strike = smoothstep(0.5, 0.8, fbm(p * 0.7));
    }
    let cloud = mix(scene.fog_color.rgb * 0.35, scene.sky_color.rgb * 0.95, d * d) + vec3<f32>(0.5, 0.65, 0.8) * strike;
    return mix(col, cloud, cover * smoothstep(0.0, 0.18, dir.y) * 0.8);
}

// From orbit: stars and a planet with land, clouds and a lit rim of air.
fn space_sky(dir: vec3<f32>) -> vec3<f32> {
    let g = dir.xz / (abs(dir.y) + 0.35) * 110.0 + vec2<f32>(0.0, step(0.0, dir.y) * 57.0);
    let id = floor(g);
    let glint = step(0.990, hash21(id)) * smoothstep(0.45, 0.05, length(fract(g) - 0.5));
    let dust = vnoise(dir.xy * 3.0 + dir.zz) * vnoise(dir.zy * 7.0 + 3.0);
    var col = vec3<f32>(0.80, 0.86, 1.0) * glint * (0.3 + 1.2 * hash21(id + 7.0)) + vec3<f32>(0.022, 0.018, 0.034) * dust;

    // Procedural cosmic nebula & aurora ion-storm ribbons (`space_params.x`: 1 = Nebula, 2 = IonStorm, 3 = SolarFlare).
    let storm_mode = scene.space_params.x;
    if (storm_mode > 0.05) {
        let t = scene.camera_pos.w;
        let swirl = vec2<f32>(atan2(dir.z, dir.x) * 1.4, dir.y * 2.8);
        let warp = vec2<f32>(fbm(swirl + vec2<f32>(t * 0.015, -t * 0.01)), fbm(swirl * 1.4 + vec2<f32>(-t * 0.012, 4.3)));
        let neb = fbm(swirl * 1.8 + warp * 1.6);
        let neb_mask = smoothstep(0.36, 0.78, neb);
        let neb_col = mix(vec3<f32>(0.06, 0.14, 0.34), vec3<f32>(0.42, 0.12, 0.48), smoothstep(0.40, 0.72, warp.x));
        col += neb_col * (neb_mask * 0.55 * min(storm_mode, 1.0));
        if (storm_mode > 1.25) {
            // Animated electric aurora ion-storm ribbons pulsing with cloud_flash.
            let ribbon_uv = vec2<f32>(swirl.x * 2.6 + warp.y * 2.2, dir.y * 6.0 + sin(swirl.x * 3.0 + t * 0.55) * 0.9);
            let band = exp(-pow(fract(ribbon_uv.y * 0.35 + t * 0.03) - 0.5, 2.0) * 38.0);
            let streak = smoothstep(0.42, 0.80, fbm(ribbon_uv + vec2<f32>(t * 0.09, 0.0)));
            let pulse = 0.75 + 0.25 * sin(t * 2.4 + warp.x * 6.0) + scene.cloud_flash.w * 1.6;
            let ion_col = select(
                vec3<f32>(0.18, 0.76, 1.0),
                vec3<f32>(1.0, 0.44, 0.14),
                storm_mode > 2.5,
            );
            col += ion_col * (band * streak * pulse * 0.72);
        }
    }
    let radius = scene.map_params.w;
    if (radius <= 0.0) {
        return col;
    }
    let c = normalize(vec3<f32>(-0.30, -0.34, 0.90));
    // The day side faces the ships; the sun itself stays where it lights the hangar.
    let l = normalize(vec3<f32>(0.72, 0.52, -0.46));
    let along = dot(dir, c);
    let miss2 = 1.0 - along * along;
    if (along <= 0.0) {
        return col;
    }
    let side = clamp(dot(normalize(dir - c * along + vec3<f32>(1e-5)), l) * 0.6 + 0.5, 0.0, 1.0);
    if (miss2 < radius * radius) {
        let n = (dir * (along - sqrt(radius * radius - miss2)) - c) / radius;
        let day = clamp(dot(n, l) * 1.3 + 0.18, 0.0, 1.0);
        let p = n.xy * 2.6 + n.z * vec2<f32>(1.7, -1.1);
        let land = fbm(p + fbm(p * 2.3) * 0.8);
        var ground = mix(vec3<f32>(0.10, 0.17, 0.22), vec3<f32>(0.46, 0.32, 0.19), smoothstep(0.42, 0.52, land));
        ground = mix(ground, vec3<f32>(0.62, 0.52, 0.40), smoothstep(0.58, 0.72, land));
        let cloud = smoothstep(0.50, 0.72, fbm(p * 1.7 + vec2<f32>(scene.camera_pos.w * 0.004, 5.0)));
        let rim = pow(1.0 - clamp(dot(n, -dir), 0.0, 1.0), 3.0);
        col = mix(ground, vec3<f32>(0.85, 0.82, 0.78), cloud * 0.8) * day + vec3<f32>(0.95, 0.62, 0.38) * rim * day * 0.9;
    } else {
        let haze = exp((radius - sqrt(miss2)) * 26.0);
        col = col + vec3<f32>(0.90, 0.55, 0.32) * haze * side * 0.7;
    }
    let sun = max(dot(dir, scene.sun_dir.xyz), 0.0);
    return col + vec3<f32>(1.0, 0.95, 0.88) * (pow(sun, 1800.0) * 12.0 + pow(sun, 60.0) * 0.10);
}

fn sky_color(dir: vec3<f32>, pixel: vec2<f32>, allow_temporal: bool) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    let base = mix(scene.fog_color.rgb, sky_zenith(), smoothstep(0.0, select(0.62, 0.40, FX), up));
    var col = base;
    if (dir.y > 0.0) {
        if (scene.map_params.x > 0.5) {
            col = alien_sky(dir, base);
        } else {
            col = earth_sky(dir, base, up, pixel, allow_temporal);
        }
    }
    if (scene.map_params.z > 0.5) {
        col = space_sky(dir);
    }
    // The nanite storm swallows the sky, leaving a hint of cloud structure.
    return mix(col, scene.fog_color.rgb, scene.map_params.y * 0.85);
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    var col = sky_color(normalize(in.far_pos.xyz / in.far_pos.w - scene.camera_pos.xyz), in.clip_pos.xy, true);
    if (is_toaster()) {
        col = tonemap_aces(col);
    }
    return vec4<f32>(view_filter(col), 1.0);
}

// Image of the sky for reflections: an octahedron with the horizon halfway out. The sun is left out,
// since surfaces already mirror it.
@fragment
fn fs_sky_image(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy / 128.0 * 2.0 - 1.0;
    var d = vec3<f32>(p.x, 1.0 - abs(p.x) - abs(p.y), p.y);
    if (d.y < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
        let q = (1.0 - abs(p.yx)) * s;
        d = vec3<f32>(q.x, d.y, q.y);
    }
    let dir = normalize(d);
    let sky = min(sky_color(normalize(vec3<f32>(dir.x, max(dir.y, 0.004), dir.z)), pos.xy, false), vec3<f32>(3.0));
    return vec4<f32>(mix(scene.ground_color.rgb * 0.6, sky, smoothstep(-0.12, 0.10, dir.y)), 1.0);
}

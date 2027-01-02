// SOTA 3-Cascade JONSWAP/TMA FFT Ocean + Jacobian Whitecaps + Depth-Buffer Shoreline Foam.
// Uses @group(0) scene_bgl (zero extra bindings in shared scene_bgl) + @group(1) ocean_bgl.

struct OceanRenderUniform {
    // xyz = patch sizes (L0, L1, L2), w = foam_scale
    patch_sizes: vec4<f32>,
    // x = choppiness, y = water_depth, z = caustic_strength, w = active
    params: vec4<f32>,
    optics: WaterOptics,
};

@group(1) @binding(0) var<uniform> ocean_r: OceanRenderUniform;
@group(1) @binding(1) var ocean_disp: texture_2d_array<f32>;
@group(1) @binding(2) var ocean_grad: texture_2d_array<f32>;
@group(1) @binding(3) var ocean_smp: sampler;

struct OceanInstIn {
    @location(3) row_0: vec4<f32>,
    @location(4) row_1: vec4<f32>,
    @location(5) row_2: vec4<f32>,
    @location(6) inst_color: vec4<f32>,
};

fn ocean_static_world(pos: vec3<f32>, inst: OceanInstIn) -> vec3<f32> {
    let p = vec4<f32>(pos, 1.0);
    return vec3<f32>(dot(inst.row_0, p), dot(inst.row_1, p), dot(inst.row_2, p));
}

fn ocean_static_normal(n: vec3<f32>, inst: OceanInstIn) -> vec3<f32> {
    let c0 = cross(inst.row_1.xyz, inst.row_2.xyz);
    let c1 = cross(inst.row_2.xyz, inst.row_0.xyz);
    let c2 = cross(inst.row_0.xyz, inst.row_1.xyz);
    let flip = select(1.0, -1.0, dot(inst.row_0.xyz, c0) < 0.0);
    return normalize(vec3<f32>(dot(c0, n), dot(c1, n), dot(c2, n)) * flip);
}

@vertex
fn vs_water_fft(vert: VertexInput, inst: OceanInstIn) -> VertexOutput {
    var world = ocean_static_world(vert.pos, inst);
    let mat_id = unpack_mat(vert.color.a);
    let local = mat_id == MAT_WATER && inst.inst_color.a < 0.0;
    if (!local && mat_id == MAT_WATER && scene.light_count.y > 0.5 && ocean_r.params.w > 0.5 && !golden_optics()) {
        let dist = distance(world.xz, scene.camera_pos.xz);
        let fade0 = 1.0 - smoothstep(140.0, 420.0, dist);
        let fade1 = 1.0 - smoothstep(70.0, 220.0, dist);
        let d0 = textureSampleLevel(ocean_disp, ocean_smp, world.xz / ocean_r.patch_sizes.x, 0, 0.0).xyz * fade0;
        let d1 = textureSampleLevel(ocean_disp, ocean_smp, world.xz / ocean_r.patch_sizes.y, 1, 0.0).xyz * fade1;
        // Blend FFT displacement smoothly with any explicit map wave height (e.g. whirlpools).
        let base_w = waves(world.xz).x;
        world = world + vec3<f32>(d0.x + d1.x, d0.y + d1.y + base_w * 0.35, d0.z + d1.z);
    } else if (!local && scene.light_count.w > 0.0 && mat_id == MAT_WATER) {
        world.y = world.y + waves(world.xz).x;
    }
    let obj_scale = sqrt(inst.row_0.xyz * inst.row_0.xyz + inst.row_1.xyz * inst.row_1.xyz + inst.row_2.xyz * inst.row_2.xyz);
    let glow = select(0.0, inst.inst_color.a, inst.inst_color.a > 1.0);
    var out = surface_output(world, ocean_static_normal(vert.normal.xyz, inst), vert.pos * obj_scale, vert, inst.inst_color.rgb, glow);
    out.mat_params.w = select(0.0, -inst.inst_color.a, local);
    return out;
}

@fragment
fn fs_water_fft(in: VertexOutput) -> @location(0) vec4<f32> {
    let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
    if (in.mat_id == MAT_GLASS) {
        let g = glass_surface(in.world_pos.xyz, normalize(in.world_normal.xyz), in.tint.rgb, shadow, in.clip_pos.xy);
        return vec4<f32>(view_filter(g.rgb), g.a);
    }
    if (in.mat_params.w > 0.0 || golden_optics() || ocean_r.params.w < 0.5 || scene.light_count.y < 0.5) {
        let w = water_surface(in.world_pos.xyz, in.tint.rgb, shadow, in.clip_pos.xy, u32(in.mat_params.w));
        return vec4<f32>(view_filter(w.rgb), w.a);
    }

    let w = fft_water(in, shadow, false).layer;
    return vec4<f32>(view_filter(w.rgb), w.a);
}

fn fft_water(in: VertexOutput, shadow: f32, current_foam: bool) -> WaterSurface {
    let p = in.world_pos.xyz;
    let to_cam = scene.camera_pos.xyz - p;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let t = scene.camera_pos.w;

    // 3-cascade JONSWAP/TMA FFT gradients + Jacobian folding foam (zero tiling repetition).
    let uv0 = p.xz / ocean_r.patch_sizes.x;
    let uv1 = p.xz / ocean_r.patch_sizes.y;
    let uv2 = p.xz / ocean_r.patch_sizes.z;
    let fade1 = 1.0 - smoothstep(90.0, 260.0, dist);
    let fade2 = 1.0 - smoothstep(32.0, 120.0, dist);

    let g0 = textureSample(ocean_grad, ocean_smp, uv0, 0);
    let g1 = textureSample(ocean_grad, ocean_smp, uv1, 1);
    let g2 = textureSample(ocean_grad, ocean_smp, uv2, 2);
    let d0 = textureSample(ocean_disp, ocean_smp, uv0, 0);
    let d1 = textureSample(ocean_disp, ocean_smp, uv1, 1);
    let d2 = textureSample(ocean_disp, ocean_smp, uv2, 2);

    // Subtle high-frequency wind micro-ripples so close-up water stays crisp.
    let rip = textureSample(mat_normal_height, mat_sampler, p.xz * 0.23 + t * vec2<f32>(0.042, 0.024), i32(MAT_RIPPLE));
    let micro_slope = (rip.xy - 0.5) * (0.14 * fade2);

    let slope = g0.xy + g1.xy * fade1 + g2.xy * fade2 + micro_slope;
    let bend = -slope + water_contact_normal(p, dist, 0u);
    let n = normalize(vec3<f32>(bend.x, 1.0, bend.y));

    let l = scene.sun_dir.xyz;
    var r = reflect(-v, n);
    r.y = abs(r.y);
    let ndotv = clamp(dot(n, v), 0.04, 1.0);
    let f = 1.0 - ndotv;
    let f2 = f * f;
    let refl_scale = select(1.0, ocean_r.optics.foam.w, ocean_r.optics.sss.w > 0.5);
    let fres = clamp((0.022 + 0.78 * f2 * f2 * f) * refl_scale, 0.0, 0.96);
    let light = water_light(shadow);

    // Depth-buffer water thickness (2x2 average cancels half_depth min/max checkerboard at grazing angles).
    var water_thickness = 10.0;
    if (scene.fx[5].z > 0.5) {
        let half_lim = max(vec2<i32>(scene.fx[3].xy * 0.5) - 1, vec2<i32>(0));
        let hp = clamp(vec2<i32>(in.clip_pos.xy * 0.5), vec2<i32>(0), half_lim);
        let z00 = textureLoad(screen_depth, hp, 0).r;
        let z10 = textureLoad(screen_depth, min(hp + vec2<i32>(1, 0), half_lim), 0).r;
        let z01 = textureLoad(screen_depth, min(hp + vec2<i32>(0, 1), half_lim), 0).r;
        let z11 = textureLoad(screen_depth, min(hp + vec2<i32>(1, 1), half_lim), 0).r;
        let scene_z = 0.25 * (z00 + z10 + z01 + z11);
        let water_z = 1.0 / max(in.clip_pos.w, 1e-4);
        if (scene_z > water_z && scene_z < 350.0) {
            water_thickness = max(scene_z - water_z, 0.0);
        }
    }

    let mirror_sky = mirrored(p, r, 0.04, in.clip_pos.xy);
    // Wave-crest subsurface scattering (emerald/teal backlit glow through thin FFT crests).
    let crest_h = clamp((d0.y + d1.y * 0.7) * 0.65 + (g1.w - 0.5) * 0.5, 0.0, 1.2);
    let back_sun = pow(max(dot(-v, l), 0.0), 3.0);
    let thin_glow = select(ocean_r.optics.scatter.rgb * vec3<f32>(0.65, 2.35, 2.05), ocean_r.optics.sss.rgb, ocean_r.optics.sss.w > 0.5);
    let crest_sss = thin_glow * scene.sun_color.rgb * (crest_h * (0.38 + 1.55 * back_sun) * shadow);

    var col = mirror_sky * fres + crest_sss;
    var a = fres;

    // Shallow water tint fade & patchy depth-buffer shoreline foam (breaks up uniform white collar).
    let shore_patch = smoothstep(0.20, 0.78, 0.5 + 0.5 * sin(p.x * 0.37 + p.z * 0.29) * cos(p.x * 0.19 - p.z * 0.51 + t * 0.28));
    let shore_band = smoothstep(0.015, 0.08, water_thickness) * (1.0 - smoothstep(0.10, 0.95, water_thickness));
    let shore_wave = 0.5 + 0.5 * sin(water_thickness * 8.5 - t * 3.2 + p.x * 0.35 + p.z * 0.25);
    let foam_tex = rip.a * 0.65 + textureSample(mat_normal_height, mat_sampler, p.zx * 0.09 - t * 0.015, i32(MAT_RIPPLE)).a * 0.35;
    let shore_foam = shore_band * shore_patch * smoothstep(0.38, 0.80, foam_tex + shore_wave * 0.32) * 0.62;

    // Jacobian folding whitecaps (det(J) < 0) + persistent foam streaks from FFT compute.
    let jacobian_foam = clamp(max(d0.a * 0.75, max(d1.a * fade1, d2.a * 0.85 * fade2)), 0.0, 1.0);
    let lacy_whitecap = jacobian_foam * smoothstep(0.28, 0.78, foam_tex + jacobian_foam * 0.45);
    let foam = clamp(max(lacy_whitecap, select(shore_foam, 0.0, current_foam)) * ocean_r.patch_sizes.w, 0.0, 1.0);

    // Shadow darkening on clear water.
    let dim = (1.0 - shadow) * 0.28;
    a = a + (1.0 - a) * dim;

    // Sun specular sparkles.
    let s = max(dot(r, l), 0.0);
    let far = clamp(dist / 420.0, 0.0, 1.0);
    let glint = (pow(s, mix(960.0, 180.0, far)) * mix(3.4, 0.95, far) + pow(s, 48.0) * 0.08) * shadow;
    col = col + scene.sun_color.rgb * glint;
    a = max(a, clamp(glint, 0.0, 1.0));

    // Blend crisp foam over water.
    let foam_lit = (light * 0.92 + scene.sky_color.rgb * (scene.sun_dir.w * 0.25)) * ocean_r.optics.foam.rgb;
    col = mix(col, foam_lit, foam * 0.78);
    a = mix(a, 1.0, foam * 0.78);

    // Dynamic point lights + reflections on waves.
    col = col + vec3<f32>(0.05) * eval_point_lights(p, n);
    let mirror_l = light_mirrors(p, r);
    col = col + mirror_l;
    a = max(a, clamp(mirror_l.r + mirror_l.g + mirror_l.b, 0.0, 1.0));

    let fog = fog_factor(dist);
    return WaterSurface(vec4<f32>(mix(col, scene.fog_color.rgb, fog), mix(a, 1.0, fog)), n, foam_tex);
}

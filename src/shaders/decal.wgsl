// Projected screen-space decals (bullet holes, scorch marks, craters, blood, acid).
// Renders oriented unit cubes back-face culled, reconstructs world position from `screen_depth`,
// and projects procedural surface markings onto terrain, walls, and vehicles with zero z-fighting.

struct DecalInstance {
    // xyz = world center, w = radius
    @location(1) pos_r: vec4<f32>,
    // xyz = projection normal (unit), w = rotation (rad)
    @location(2) norm_rot: vec4<f32>,
    // rgba = linear tint (a = opacity * fade)
    @location(3) color: vec4<f32>,
    // x = kind (0 bullet, 1 scorch, 2 crater, 3 blood, 4 acid, 5 footprint, 6 tire, 7 footprint_left, 8 footprint_right), y = thickness, zw = reserved
    @location(4) kind_thick: vec4<f32>,
};

struct DecalOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) @interpolate(flat) center_r: vec4<f32>,
    @location(1) @interpolate(flat) norm_rot: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) kind_thick: vec4<f32>,
};

fn decal_basis(n: vec3<f32>, rot: f32) -> mat3x3<f32> {
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.92);
    let t0 = normalize(cross(up, n));
    let b0 = cross(n, t0);
    let c = cos(rot);
    let s = sin(rot);
    let t = t0 * c + b0 * s;
    let b = b0 * c - t0 * s;
    return mat3x3<f32>(t, n, b);
}

@vertex
fn vs_decal(@location(0) corner: vec3<f32>, inst: DecalInstance) -> DecalOut {
    let basis = decal_basis(normalize(inst.norm_rot.xyz), inst.norm_rot.w);
    let r = inst.pos_r.w;
    let thick = inst.kind_thick.y;
    let local = vec3<f32>(corner.x * r, corner.y * thick, corner.z * r);
    let world = inst.pos_r.xyz + basis * local;
    var out: DecalOut;
    out.clip_pos = scene.view_proj * vec4<f32>(world, 1.0);
    out.center_r = inst.pos_r;
    out.norm_rot = vec4<f32>(normalize(inst.norm_rot.xyz), inst.norm_rot.w);
    out.color = inst.color;
    out.kind_thick = inst.kind_thick;
    return out;
}

@fragment
fn fs_decal(in: DecalOut) -> @location(0) vec4<f32> {
    if (!FX || scene.fx[5].z < 0.5) {
        discard;
    }
    let drawn = max(scene.fx[3].xy, vec2<f32>(1.0));
    let uv = in.clip_pos.xy / drawn;
    let half_px = clamp(vec2<i32>(in.clip_pos.xy * 0.5), vec2<i32>(0), vec2<i32>(drawn * 0.5) - 1);
    let z_linear = textureLoad(screen_depth, half_px, 0).r;
    if (z_linear <= 0.1 || z_linear > 160.0) {
        discard;
    }
    // Reconstruct world position on the opaque surface under this pixel.
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let far_p = scene.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let ray_dir = normalize(far_p.xyz / far_p.w - scene.camera_pos.xyz);
    let fwd = normalize(vec3<f32>(scene.view_proj[0].w, scene.view_proj[1].w, scene.view_proj[2].w));
    let cos_v = max(dot(ray_dir, fwd), 0.1);
    let world_p = scene.camera_pos.xyz + ray_dir * (z_linear / cos_v);

    let basis = decal_basis(in.norm_rot.xyz, in.norm_rot.w);
    let rel = world_p - in.center_r.xyz;
    let lx = dot(rel, basis[0]) / in.center_r.w;
    let ly = dot(rel, basis[1]) / max(in.kind_thick.y, 0.05);
    let lz = dot(rel, basis[2]) / in.center_r.w;
    if (abs(lx) > 1.0 || abs(ly) > 1.0 || abs(lz) > 1.0) {
        discard;
    }

    let p2 = vec2<f32>(lx, lz);
    let r = length(p2);
    if (r >= 1.0) {
        discard;
    }
    let kind = u32(in.kind_thick.x + 0.5);
    let is_foot = kind == 5u || kind == 7u || kind == 8u;
    let dist = distance(world_p, scene.camera_pos.xyz);
    if (is_foot && dist > 35.0) {
        discard;
    }
    let foot_fade = select(1.0, 1.0 - smoothstep(28.0, 35.0, dist), is_foot);
    let depth_fade = (1.0 - smoothstep(0.65, 1.0, abs(ly))) * foot_fade;
    let n1 = air_noise(p2 * 4.5 + in.center_r.xz * 1.7);
    let n2 = air_noise(p2 * 11.0 + in.center_r.zx * 3.1);
    let light = scene.sun_color.rgb * max(dot(in.norm_rot.xyz, scene.sun_dir.xyz), 0.0) + scene.sky_color.rgb * scene.sun_dir.w;

    var col = in.color.rgb;
    var alpha = 0.0;
    if (kind == 0u) {
        // Bullet impact: dark core + chipped bright dust ring.
        let core = 1.0 - smoothstep(0.18, 0.45, r + (n2 - 0.5) * 0.14);
        let ring = smoothstep(0.32, 0.55, r) * (1.0 - smoothstep(0.55, 0.92, r + (n1 - 0.5) * 0.25));
        col = mix(in.color.rgb * 0.18, in.color.rgb * 0.65, ring) * light;
        alpha = clamp(core * 0.92 + ring * 0.48, 0.0, 1.0);
    } else if (kind == 1u) {
        // Explosion scorch mark: radial soot rays.
        let ang = atan2(p2.y, p2.x);
        let rays = 0.72 + 0.28 * sin(ang * 9.0 + n1 * 4.0);
        let soot = 1.0 - smoothstep(0.15, 0.98, r / rays + (n1 - 0.5) * 0.22);
        col = in.color.rgb * mix(0.06, 0.22, n2) * light;
        alpha = soot * 0.85;
    } else if (kind == 2u) {
        // Blast crater: charred inner pit + upturned earth rim.
        let pit = 1.0 - smoothstep(0.38, 0.62, r + (n1 - 0.5) * 0.16);
        let rim = smoothstep(0.50, 0.72, r) * (1.0 - smoothstep(0.72, 0.98, r + (n2 - 0.5) * 0.18));
        let dirt = vec3<f32>(0.24, 0.19, 0.14) * (0.75 + 0.5 * n2);
        col = mix(dirt, vec3<f32>(0.03, 0.028, 0.025), pit) * light;
        alpha = clamp(pit * 0.92 + rim * 0.72, 0.0, 1.0);
    } else if (kind == 3u) {
        // Blood splatter: dark crimson wet stain with irregular droplets.
        let edge = r + (n1 - 0.5) * 0.35 + (n2 - 0.5) * 0.18;
        alpha = (1.0 - smoothstep(0.45, 0.92, edge)) * 0.86;
        col = in.color.rgb * (light * 0.55 + vec3<f32>(0.04, 0.0, 0.0));
    } else if (kind == 4u) {
        // Acid burn: glowing green xenomorph acid sizzle.
        let edge = r + (n1 - 0.5) * 0.30;
        let core = 1.0 - smoothstep(0.25, 0.85, edge);
        col = in.color.rgb * (1.25 + 1.4 * core * n2);
        alpha = core * 0.88;
    } else if (is_foot) {
        // Normal-mapped recessed boot tread (left/right mirrored arch) with cavity AO and raised rim lip.
        let mirror_x = select(p2.x, -p2.x, kind == 8u);
        let arch_shift = -0.06 * exp(-pow((p2.y + 0.08) * 3.4, 2.0));
        let mx = mirror_x - arch_shift;
        let ax = abs(mx);
        let arch = 1.0 - 0.30 * exp(-pow((p2.y + 0.08) * 3.8, 2.0));
        let half_w = 0.42 * arch * sqrt(max(1.0 - p2.y * p2.y * 1.16, 0.0));
        let sole = (1.0 - smoothstep(half_w * 0.68, half_w + 0.05, ax)) * (1.0 - smoothstep(0.84, 0.94, abs(p2.y)));
        let rim = smoothstep(half_w * 0.60, half_w + 0.02, ax) * (1.0 - smoothstep(half_w + 0.02, half_w + 0.14, ax)) * (1.0 - smoothstep(0.84, 0.96, abs(p2.y)));
        // Recessed horizontal lug tread pattern + heel divider.
        let heel_gap = 1.0 - 0.65 * exp(-pow((p2.y + 0.12) * 14.0, 2.0));
        let lug_phase = p2.y * 26.0;
        let lugs = 0.55 + 0.45 * smoothstep(-0.15, 0.40, sin(lug_phase));
        let lug_slope = cos(lug_phase) * 0.55 * sole;
        let rim_nx = sign(mx) * (rim * 0.9 - sole * smoothstep(half_w * 0.55, half_w, ax) * 0.7);
        let rim_nz = sign(p2.y) * smoothstep(0.70, 0.90, abs(p2.y)) * (rim - sole) * 0.5 + lug_slope;
        let boot_n = normalize(basis * vec3<f32>(rim_nx * 0.85, 1.0, rim_nz * 0.85));
        let ndl = max(dot(boot_n, scene.sun_dir.xyz), 0.0);
        let boot_light = scene.sun_color.rgb * ndl + scene.sky_color.rgb * scene.sun_dir.w;
        // Deep cavity AO in tread recesses + bright sunlit lip highlight.
        let cavity_ao = mix(0.56, 0.92, lugs * heel_gap);
        let shade_k = mix(cavity_ao, 1.18, rim);
        col = in.color.rgb * shade_k * boot_light;
        alpha = clamp(sole * (0.48 + 0.34 * lugs * heel_gap) + rim * 0.34, 0.0, 0.90);
    } else {
        // Normal-mapped tire tread track: parallel chevron lugs, center groove and smooth edge falloff.
        let ax = abs(p2.x);
        let ay = abs(p2.y);
        let tread_box = (1.0 - smoothstep(0.42, 0.64, ax)) * (1.0 - smoothstep(0.74, 0.96, ay));
        let chev_phase = p2.y * 18.0 + ax * 10.0;
        let chevron = 0.50 + 0.50 * smoothstep(-0.18, 0.42, sin(chev_phase));
        let center_groove = 1.0 - 0.42 * (1.0 - smoothstep(0.03, 0.11, ax));
        let shoulder = smoothstep(0.28, 0.40, ax) * (1.0 - smoothstep(0.42, 0.56, ax));
        let tread_n = normalize(basis * vec3<f32>(sign(p2.x) * (shoulder - 0.15) * 0.45, 1.0, cos(chev_phase) * 0.52 * tread_box));
        let tire_light = scene.sun_color.rgb * max(dot(tread_n, scene.sun_dir.xyz), 0.0) + scene.sky_color.rgb * scene.sun_dir.w;
        let cavity = mix(0.60, 1.05, chevron * center_groove);
        col = in.color.rgb * cavity * (0.86 + 0.14 * n1) * tire_light;
        alpha = tread_box * (0.42 + 0.34 * chevron * center_groove) * 0.85;
    }

    alpha = alpha * in.color.a * depth_fade;
    if (alpha < 0.01) {
        discard;
    }
    let fog = fog_factor(dist);
    col = mix(col, scene.fog_color.rgb, fog);
    return vec4<f32>(view_filter(col) * alpha, alpha);
}

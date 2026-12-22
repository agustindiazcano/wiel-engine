// Bench lighting: same math as engine/shaders/main.wgsl (hemispheric ambient + sun N.L * PCF3x3 shadow
// with early-out) but without rim, specular, fog, tactical lights and tone mapping: output is linear HDR
// so bloom runs before tone mapping. Both engines implement exactly this look (see web/common.js).
struct U {
    view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,     // xyz to-sun, w = ambient strength
    sun_color: vec4<f32>,
    sky: vec4<f32>,
    ground: vec4<f32>,
    misc: vec4<f32>,        // x = bias slope, y = bias min, z = shadows on
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

struct VIn { @location(0) pos: vec3<f32>, @location(1) normal: vec4<f32>, @location(2) color: vec4<f32> };
struct Inst {
    @location(3) m0: vec4<f32>, @location(4) m1: vec4<f32>, @location(5) m2: vec4<f32>, @location(6) m3: vec4<f32>,
    @location(7) color: vec4<f32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) wnorm: vec3<f32>,
    @location(2) vcol: vec3<f32>,
    @location(3) icol: vec4<f32>,
    @location(4) lpos: vec4<f32>,
};

fn nmat(m: mat4x4<f32>) -> mat3x3<f32> {
    let c0 = m[0].xyz; let c1 = m[1].xyz; let c2 = m[2].xyz;
    let r0 = cross(c1, c2); let r1 = cross(c2, c0); let r2 = cross(c0, c1);
    let det = dot(c0, r0);
    if (abs(det) < 1e-6) { return mat3x3<f32>(c0, c1, c2); }
    let inv = 1.0 / det;
    return mat3x3<f32>(r0 * inv, r1 * inv, r2 * inv);
}

@vertex
fn vs_main(v: VIn, i: Inst) -> VOut {
    let model = mat4x4<f32>(i.m0, i.m1, i.m2, i.m3);
    let wp = model * vec4<f32>(v.pos, 1.0);
    var o: VOut;
    o.clip = u.view_proj * wp;
    o.wpos = wp.xyz;
    o.wnorm = normalize(nmat(model) * v.normal.xyz);
    o.vcol = v.color.rgb;
    o.icol = i.color;
    o.lpos = u.light_vp * wp;
    return o;
}

// Dynamic float-vertex meshes (water surface, sea floor): pos3 nrm3 col3, already in world space.
struct DIn { @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec3<f32> };
@vertex
fn vs_dyn(v: DIn) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * vec4<f32>(v.pos, 1.0);
    o.wpos = v.pos;
    o.wnorm = v.normal;
    o.vcol = v.color;
    o.icol = vec4<f32>(1.0);
    o.lpos = u.light_vp * vec4<f32>(v.pos, 1.0);
    return o;
}

fn shadow_pcf(lp: vec4<f32>, ndl: f32) -> f32 {
    let proj = lp.xyz / max(lp.w, 1e-6);
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);
    if (!(uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0)) { return 1.0; }
    let bias = max(u.misc.x * (1.0 - max(ndl, 0.0)), u.misc.y);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    let dref = proj.z - bias;
    var corners = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<f32>(f32((i & 1) * 2 - 1), f32((i >> 1u) * 2 - 1)) * texel;
        corners = corners + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + o, vec2<f32>(0.0), vec2<f32>(1.0)), dref);
    }
    if (corners <= 0.0 || corners >= 4.0) { return corners * 0.25; }
    var sum = corners;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            if (x != 0 && y != 0) { continue; }
            sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + vec2<f32>(f32(x), f32(y)) * texel, vec2<f32>(0.0), vec2<f32>(1.0)), dref);
        }
    }
    return sum / 9.0;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    if (in.icol.a > 1.0) {
        return vec4<f32>(in.vcol * in.icol.rgb * in.icol.a, 1.0);
    }
    let n = normalize(in.wnorm);
    let l = normalize(u.sun_dir.xyz);
    let ndl = max(dot(n, l), 0.0);
    var sh = 0.0;
    if (ndl > 0.001) {
        sh = 1.0;
        if (u.misc.z > 0.5) { sh = shadow_pcf(in.lpos, ndl); }
    }
    let base = in.vcol * in.icol.rgb;
    let amb = mix(u.ground.rgb, u.sky.rgb, clamp(n.y * 0.5 + 0.5, 0.0, 1.0)) * u.sun_dir.w;
    return vec4<f32>(base * (amb + u.sun_color.rgb * ndl * sh), 1.0);
}

// Transparent sea surface. Reads the opaque scene (sea floor + orbs, resolved to scene_tex) with a
// normal-driven refraction offset, applies per-channel Beer-Lambert absorption over the slant path through
// the water column (depth comes from the sim), Fresnel mix with an analytic sky, sun/moon glint from the
// (wave-broken) normal, orb glow and foam. Output is linear HDR (bloom + ACES happen afterwards).
struct SeaU {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    zenith: vec4<f32>, horizon: vec4<f32>, absorb: vec4<f32>, scatter: vec4<f32>,
    light_dir: vec4<f32>,   // w = specular power
    light_color: vec4<f32>, // w = orb gain
    foam: vec4<f32>,
    screen: vec4<f32>,
    orbs: array<vec4<f32>, 6>,
    orb_col: array<vec4<f32>, 6>,
};
@group(0) @binding(0) var<uniform> u: SeaU;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var scene_samp: sampler;

struct VIn { @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) data: vec3<f32> };
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) wnorm: vec3<f32>,
    @location(2) data: vec3<f32>,
};
@vertex
fn vs_main(v: VIn) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * vec4<f32>(v.pos, 1.0);
    o.wpos = v.pos; o.wnorm = v.normal; o.data = v.data;
    return o;
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let t = pow(clamp(dir.y, 0.0, 1.0), 0.5);
    return mix(u.horizon.rgb, u.zenith.rgb, t);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let n = normalize(in.wnorm);
    let to_cam = u.camera_pos.xyz - in.wpos;
    let v = normalize(to_cam);
    let nv = max(dot(n, v), 0.0);
    let depth = in.data.x;
    let foam = in.data.y;

    // refraction: offset the screen lookup by the normal's horizontal tilt, scaled by water depth
    let uv = in.clip.xy / u.screen.xy;
    let off = n.xz * 0.05 * clamp(depth * 0.6, 0.0, 1.0);
    let ruv = clamp(uv + vec2<f32>(off.x, off.y), vec2<f32>(0.001), vec2<f32>(0.999));
    let refr = textureSampleLevel(scene_tex, scene_samp, ruv, 0.0).rgb;

    // absorption along the slant path through the water column
    let path = depth / max(v.y, 0.12);
    let trans = exp(-u.absorb.rgb * path);
    let ambient_light = mix(u.horizon.rgb, u.zenith.rgb, 0.5);
    let body = refr * trans + u.scatter.rgb * ambient_light * (vec3<f32>(1.0) - trans);

    // reflection
    let f0 = 0.02;
    let fres = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0);
    let rdir = reflect(-v, n);
    var refl = sky(vec3<f32>(rdir.x, abs(rdir.y), rdir.z));
    let l = normalize(u.light_dir.xyz);
    let glint = pow(max(dot(rdir, l), 0.0), u.light_dir.w);
    var col = mix(body, refl, fres) + u.light_color.rgb * glint * (0.15 + 0.85 * fres);

    // orb glow: inverse-square-ish falloff on the surface plus a reflected streak
    for (var i = 0; i < 6; i = i + 1) {
        let d = in.wpos - u.orbs[i].xyz;
        let d2 = dot(d, d);
        let glow = u.orb_col[i].rgb * (u.light_color.w * 0.9 / (1.0 + 2.2 * d2));
        let rd = normalize(u.orbs[i].xyz - in.wpos);
        let streak = pow(max(dot(rdir, rd), 0.0), 220.0) * 1.4;
        col = col + glow * (0.35 + 0.65 * (1.0 - trans.g)) + u.orb_col[i].rgb * streak * fres * u.light_color.w;
    }

    // foam
    let foam_lit = u.foam.rgb * (0.35 + 0.65 * max(dot(n, l), 0.0) * 0.5 + 0.2);
    col = mix(col, foam_lit * (0.6 + 0.4 * ambient_light.g), clamp(foam, 0.0, 1.0) * 0.85);
    return vec4<f32>(col, 1.0);
}

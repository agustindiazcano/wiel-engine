@group(0) @binding(0)
var src_tex: texture_2d<f32>;
@group(0) @binding(1)
var src_sampler: sampler;
@group(0) @binding(2)
var bloom_tex: texture_2d<f32>;

struct FsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> FsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    let p = pos[idx];
    var out: FsOut;
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    // Top-left UV origin (0..1, 0..1)
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_bright(in: FsOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(src_tex));
    let off = texel;

    // 4-tap box downsample with Karis weighting to suppress specular fireflies.
    let c0 = textureSampleLevel(src_tex, src_sampler, in.uv + vec2<f32>(-off.x, -off.y), 0.0).rgb;
    let c1 = textureSampleLevel(src_tex, src_sampler, in.uv + vec2<f32>( off.x, -off.y), 0.0).rgb;
    let c2 = textureSampleLevel(src_tex, src_sampler, in.uv + vec2<f32>(-off.x,  off.y), 0.0).rgb;
    let c3 = textureSampleLevel(src_tex, src_sampler, in.uv + vec2<f32>( off.x,  off.y), 0.0).rgb;

    let w0 = 1.0 / (1.0 + luminance(c0));
    let w1 = 1.0 / (1.0 + luminance(c1));
    let w2 = 1.0 / (1.0 + luminance(c2));
    let w3 = 1.0 / (1.0 + luminance(c3));
    let color = (c0 * w0 + c1 * w1 + c2 * w2 + c3 * w3) / max(w0 + w1 + w2 + w3, 1e-4);

    // Soft-knee threshold extraction
    let threshold = 1.05;
    let knee = 0.35;
    let luma = luminance(color);
    let soft = clamp(luma - threshold + knee, 0.0, 2.0 * knee);
    let soft_contrib = (soft * soft) / (4.0 * knee + 1e-4);
    let contrib = max(soft_contrib, luma - threshold) / max(luma, 1e-4);
    let bright = min(color * max(contrib, 0.0), vec3<f32>(8.0));

    return vec4<f32>(bright, 1.0);
}

fn gaussian_blur_9(uv: vec2<f32>, dir: vec2<f32>) -> vec3<f32> {
    var sum = textureSampleLevel(src_tex, src_sampler, uv, 0.0).rgb * 0.22702703;
    let d1 = dir * 1.0;
    let d2 = dir * 2.0;
    let d3 = dir * 3.0;
    let d4 = dir * 4.0;
    sum = sum + (textureSampleLevel(src_tex, src_sampler, uv + d1, 0.0).rgb
               + textureSampleLevel(src_tex, src_sampler, uv - d1, 0.0).rgb) * 0.19459459;
    sum = sum + (textureSampleLevel(src_tex, src_sampler, uv + d2, 0.0).rgb
               + textureSampleLevel(src_tex, src_sampler, uv - d2, 0.0).rgb) * 0.12162162;
    sum = sum + (textureSampleLevel(src_tex, src_sampler, uv + d3, 0.0).rgb
               + textureSampleLevel(src_tex, src_sampler, uv - d3, 0.0).rgb) * 0.05405405;
    sum = sum + (textureSampleLevel(src_tex, src_sampler, uv + d4, 0.0).rgb
               + textureSampleLevel(src_tex, src_sampler, uv - d4, 0.0).rgb) * 0.01621622;
    return sum;
}

@fragment
fn fs_blur_h(in: FsOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(src_tex));
    return vec4<f32>(gaussian_blur_9(in.uv, vec2<f32>(texel.x * 1.25, 0.0)), 1.0);
}

@fragment
fn fs_blur_v(in: FsOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(src_tex));
    return vec4<f32>(gaussian_blur_9(in.uv, vec2<f32>(0.0, texel.y * 1.25)), 1.0);
}

fn tonemap_aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_composite(in: FsOut) -> @location(0) vec4<f32> {
    let src = textureSampleLevel(src_tex, src_sampler, in.uv, 0.0).rgb;
    let bloom = textureSampleLevel(bloom_tex, src_sampler, in.uv, 0.0).rgb;
    let hdr = src + bloom * 0.65;

    // Subtle cinematic vignette
    let centered = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.15, 1.0);
    let vignette = 1.0 - smoothstep(0.55, 1.15, length(centered)) * 0.22;

    return vec4<f32>(tonemap_aces(hdr * vignette), 1.0);
}

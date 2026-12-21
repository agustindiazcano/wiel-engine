
// Appended to engine/shaders/bloom.wgsl: composite without vignette, ACES + manual sRGB encode.
fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_composite_bench(in: FsOut) -> @location(0) vec4<f32> {
    let src = textureSampleLevel(src_tex, src_sampler, in.uv, 0.0).rgb;
    let bloom = textureSampleLevel(bloom_tex, src_sampler, in.uv, 0.0).rgb;
    let hdr = src + bloom * @BLOOM@;
    return vec4<f32>(srgb_encode(tonemap_aces(hdr * @EXPOSURE@)), 1.0);
}

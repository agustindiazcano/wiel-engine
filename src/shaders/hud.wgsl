struct HudVertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

struct HudVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
};

@group(0) @binding(0) var hud_atlas: texture_2d<f32>;
@group(0) @binding(1) var hud_sampler: sampler;

@vertex
fn vs_main(vert: HudVertexInput) -> HudVertexOutput {
    var out: HudVertexOutput;
    out.clip_pos = vec4<f32>(vert.pos, 0.0, 1.0);
    // Colors arrive as square roots, which leave more steps for dark tones.
    out.color = vec4<f32>(vert.color.rgb * vert.color.rgb, vert.color.a);
    out.uv = vert.uv;
    return out;
}

@fragment
fn fs_main(in: HudVertexOutput) -> @location(0) vec4<f32> {
    let t = textureSample(hud_atlas, hud_sampler, in.uv).rg;
    // Distance to the edge in pixels of the screen: one pixel of smoothing at any size.
    let slope = max(length(vec2<f32>(dpdx(t.r), dpdy(t.r))), 0.0001);
    let edge = clamp((t.r - 0.5) / slope + 0.5, 0.0, 1.0);
    return vec4<f32>(in.color.rgb, in.color.a * max(edge, t.g));
}

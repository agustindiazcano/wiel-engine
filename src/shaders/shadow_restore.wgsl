// Starts the shadow map of a frame from the cached depth of the static casters.

@group(0) @binding(0)
var cached: texture_depth_2d;

@vertex
fn vs_restore(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_restore(@builtin(position) pos: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(cached, vec2<i32>(pos.xy), 0);
}

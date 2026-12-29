// Pyramid of the farthest depths. See hiz.rs.

@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var level: texture_2d<f32>;
@group(0) @binding(2) var target_level: texture_storage_2d<r32float, write>;
// Pixels of the depth that were drawn
@group(0) @binding(3) var<uniform> drawn: vec4<u32>;

// First level: every pixel that each texel touches.
@compute @workgroup_size(8, 8)
fn cs_first(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(target_level);
    if (any(id.xy >= size)) {
        return;
    }
    let from_pixel = id.xy * drawn.xy / size;
    let to_pixel = min(((id.xy + 1u) * drawn.xy + size - 1u) / size, drawn.xy);
    var far = 0.0;
    for (var y = from_pixel.y; y < to_pixel.y; y++) {
        for (var x = from_pixel.x; x < to_pixel.x; x++) {
            far = max(far, textureLoad(depth, vec2<u32>(x, y), 0));
        }
    }
    textureStore(target_level, id.xy, vec4<f32>(far));
}

// The others, whose sides are powers of two.
@compute @workgroup_size(8, 8)
fn cs_next(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(target_level);
    if (any(id.xy >= size)) {
        return;
    }
    let edge = textureDimensions(level) - 1u;
    let at = id.xy * 2u;
    let a = max(textureLoad(level, min(at, edge), 0).r, textureLoad(level, min(at + vec2<u32>(1u, 0u), edge), 0).r);
    let b = max(textureLoad(level, min(at + vec2<u32>(0u, 1u), edge), 0).r, textureLoad(level, min(at + 1u, edge), 0).r);
    textureStore(target_level, id.xy, vec4<f32>(max(a, b)));
}

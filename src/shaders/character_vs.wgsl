// Vertex stages and bindings for textured, skinned characters (`characters.rs`).
// The fragment stage lives in fs_character_*.wgsl and reuses `shade` from the scene shaders.

struct CharacterUniform {
    bones: array<mat4x4<f32>, 13>,
    tint: vec4<f32>,
    prev_bones: array<mat4x4<f32>, 13>,
};

@group(1) @binding(0)
var<uniform> character: CharacterUniform;
@group(1) @binding(1)
var char_color: texture_2d_array<f32>;
@group(1) @binding(2)
var char_detail: texture_2d_array<f32>; // a, g = normal xy, r = roughness
@group(1) @binding(3)
var char_sampler: sampler;

struct SkinnedInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>, // w = texture layer / 127
    @location(3) uv: vec2<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
};

fn skin_matrix(v: SkinnedInput) -> mat4x4<f32> {
    return character.bones[v.joints.x] * v.weights.x
        + character.bones[v.joints.y] * v.weights.y
        + character.bones[v.joints.z] * v.weights.z
        + character.bones[v.joints.w] * v.weights.w;
}

@vertex
fn vs_character(v: SkinnedInput) -> VertexOutput {
    let m = skin_matrix(v);
    let world = m * vec4<f32>(v.pos, 1.0);
    let n = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * v.normal.xyz);
    // The light projection is orthographic (w = 1): map straight to shadow map uv + depth.
    let light = (scene.light_view_proj * world).xyz;
    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world;
    out.world_pos = vec4<f32>(world.xyz, 0.0);
    out.world_normal = vec4<f32>(n, fog_factor(length(scene.camera_pos.xyz - world.xyz)));
    out.tint = vec4<f32>(character.tint.rgb, light.x * 0.5 + 0.5);
    // Texture coordinates travel in the object position.
    out.obj_pos = vec4<f32>(v.uv, 0.0, light.y * -0.5 + 0.5);
    out.obj_n = vec4<f32>(v.normal.xyz, light.z);
    out.mat_params = vec4<f32>(0.0, 0.0, 0.0, 0.04);
    out.mat_id = u32(v.normal.w * 127.0 + 0.5);
    return out;
}

@vertex
fn vs_character_shadow(v: SkinnedInput) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * (skin_matrix(v) * vec4<f32>(v.pos, 1.0));
}

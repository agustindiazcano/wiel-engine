// Vertex stages and bindings for textured, skinned characters (`characters.rs`).
// The fragment stage lives in fs_character_*.wgsl and reuses `shade` from the scene shaders.

struct CharacterUniform {
    bones: array<mat4x4<f32>, 13>,
    tint: vec4<f32>,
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
    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world;
    out.world_pos = world.xyz;
    out.world_normal = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * v.normal.xyz);
    out.vert_color = vec3<f32>(1.0);
    out.inst_color = vec4<f32>(character.tint.rgb, 1.0);
    out.light_pos = scene.light_view_proj * world;
    out.mat_id = u32(v.normal.w * 127.0 + 0.5);
    out.uv_pos = vec4<f32>(v.uv, 0.0, 0.0);
    out.uv_n = v.normal.xyz;
    return out;
}

@vertex
fn vs_character_shadow(v: SkinnedInput) -> @builtin(position) vec4<f32> {
    return scene.light_view_proj * (skin_matrix(v) * vec4<f32>(v.pos, 1.0));
}

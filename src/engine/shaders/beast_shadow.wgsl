// Shadow depth pass for beast rigs. Prepended with beast_anim.wgsl.
struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
};

@vertex
fn vs_main(vert: VertexInput, inst: BeastInstanceInput) -> @builtin(position) vec4<f32> {
    let part = i32(round(vert.normal.w * 127.0));
    let posed = beast_world(animate_beast(part, vert.pos, vert.normal.xyz, inst.anim_params, scene.camera_pos.w), inst);
    return scene.light_view_proj * vec4<f32>(posed.p, 1.0);
}

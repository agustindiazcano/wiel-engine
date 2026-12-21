struct U { view_proj: mat4x4<f32>, light_vp: mat4x4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct VIn { @location(0) pos: vec3<f32> };
struct Inst { @location(3) m0: vec4<f32>, @location(4) m1: vec4<f32>, @location(5) m2: vec4<f32>, @location(6) m3: vec4<f32> };
@vertex
fn vs_main(v: VIn, i: Inst) -> @builtin(position) vec4<f32> {
    return u.light_vp * (mat4x4<f32>(i.m0, i.m1, i.m2, i.m3) * vec4<f32>(v.pos, 1.0));
}
struct DIn { @location(0) pos: vec3<f32> };
@vertex
fn vs_dyn(v: DIn) -> @builtin(position) vec4<f32> {
    return u.light_vp * vec4<f32>(v.pos, 1.0);
}

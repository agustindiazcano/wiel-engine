// Shared scene uniform + dynamic point lights. Prepended (concat!) to every lit shader that
// receives siren / neon spill. Shaders without lights keep their shorter local struct: the
// uniform buffer is bound with `min_binding_size: None`, so a prefix view stays valid.
const MAX_POINT_LIGHTS: u32 = 12u;
const MAT_GLOW_ID: u32 = 5u;

struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,   // xyz = camera world pos, w = elapsed time
    sun_dir: vec4<f32>,      // xyz = normalized direction TO sun/moon, w = ambient strength
    sun_color: vec4<f32>,    // rgb = sun/moon color, w = fog start
    fog_color: vec4<f32>,    // rgb = fog color, w = fog end
    sky_color: vec4<f32>,    // rgb = sky hemisphere ambient, w = graphics_mode
    ground_color: vec4<f32>, // rgb = ground bounce ambient, w = time_of_day
    flash_pos: vec4<f32>,    // xyz = player flashlight / muzzle world pos, w = muzzle flash intensity
    flash_dir: vec4<f32>,    // xyz = player aim dir normalized, w = flashlight strength
    light_count: vec4<f32>,  // x = active point lights
    point_lights: array<vec4<f32>, 24>, // per light: [pos.xyz, radius], [rgb, intensity]
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

// Diffuse-only wrapped point lights with a smooth window falloff (zero contribution at radius).
// The loop bound is uniform, so maps without lights (count = 0) pay a single compare.
fn eval_point_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    let count = min(u32(scene.light_count.x), MAX_POINT_LIGHTS);
    for (var i = 0u; i < count; i = i + 1u) {
        let pr = scene.point_lights[i * 2u];
        let ci = scene.point_lights[i * 2u + 1u];
        let to_l = pr.xyz - world_pos;
        let d2 = dot(to_l, to_l);
        let r2 = pr.w * pr.w;
        if (d2 >= r2) {
            continue;
        }
        let d = sqrt(d2);
        let l = to_l / max(d, 1e-4);
        let win = 1.0 - d2 / r2;
        let atten = win * win / (1.0 + 10.0 * d2 / r2);
        let wrap = clamp((dot(n, l) + 0.25) / 1.25, 0.0, 1.0);
        acc = acc + ci.rgb * (ci.w * atten * wrap);
    }
    return acc;
}

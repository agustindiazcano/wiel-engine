// GPU Particle Instanced Billboard Render Shader (reads @group(0) scene + @group(1) particles storage).

struct RenderParticle {
    pos_age: vec4<f32>,
    vel_life: vec4<f32>,
    color: vec4<f32>,
    props: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> render_particles: array<RenderParticle>;

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) dist: f32,
};

@vertex
fn vs_particle(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ParticleOut {
    let p = render_particles[ii];
    var out: ParticleOut;
    if (p.pos_age.w < 0.0 || p.pos_age.w >= p.vel_life.w) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = vec2<f32>(0.0);
        out.color = vec4<f32>(0.0);
        out.dist = 0.0;
        return out;
    }
    let life_t = clamp(p.pos_age.w / max(p.vel_life.w, 1e-4), 0.0, 1.0);
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let m = scene.view_proj;
    let right = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let up = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    let sz = p.props.x * mix(1.0, 0.35, life_t);
    let world = p.pos_age.xyz + (right * corner.x + up * corner.y) * sz;
    out.clip = m * vec4<f32>(world, 1.0);
    out.uv = corner;
    let fade = (1.0 - life_t) * (1.0 - life_t);
    out.color = vec4<f32>(p.color.rgb, p.color.a * fade);
    out.dist = distance(world, scene.camera_pos.xyz);
    return out;
}

@fragment
fn fs_particle(in: ParticleOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 >= 1.0 || in.color.a <= 0.004) {
        discard;
    }
    let soft = (1.0 - r2) * (1.0 - r2);
    let a = soft * in.color.a;
    let col = mix(in.color.rgb, scene.fog_color.rgb, fog_factor(in.dist) * 0.65);
    return vec4<f32>(view_filter(col) * a, a);
}

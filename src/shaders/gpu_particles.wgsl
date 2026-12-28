// GPU Compute Particles with Screen-Space Depth-Buffer Collision & Curl-Noise Turbulence.
// Spawns bursts, integrates physics + depth collisions on GPU, and renders soft HDR glowing/dust quads.

struct Particle {
    pos_age: vec4<f32>,   // xyz = world pos, w = age (s; < 0 = dead)
    vel_life: vec4<f32>,  // xyz = world vel, w = max lifetime (s)
    color: vec4<f32>,     // rgba = linear color & initial alpha
    props: vec4<f32>,     // x = size, y = gravity, z = bounce, w = drag
};

struct ParticleBurstGpu {
    pos_spread: vec4<f32>,  // xyz = origin, w = velocity spread
    vel_count: vec4<f32>,   // xyz = base velocity, w = count (as f32)
    color: vec4<f32>,       // rgba
    props: vec4<f32>,       // x = size, y = lifetime, z = gravity, w = bounce
};

struct ParticleSimParams {
    view_proj: mat4x4<f32>,
    eye_dt: vec4<f32>,      // xyz = camera pos, w = dt (s)
    screen_info: vec4<f32>, // xy = half_depth dims, z = frame, w = has_depth (0 or 1)
    counts: vec4<u32>,      // x = max_particles, y = burst_count, z = spawn_cursor, w = 0
};

@group(0) @binding(0) var<uniform> sim: ParticleSimParams;
@group(0) @binding(1) var<storage, read_write> particles: array<Particle>;
@group(0) @binding(2) var<storage, read> bursts: array<ParticleBurstGpu>;
@group(0) @binding(3) var half_depth: texture_2d<f32>;

fn p_hash(n: u32) -> f32 {
    var x = n ^ 61u ^ (n >> 16u);
    x = x + (x << 3u);
    x = x ^ (x >> 4u);
    x = x * 0x27d4eb2du;
    x = x ^ (x >> 15u);
    return f32(x & 0x00ffffffu) / 16777216.0;
}

fn rand_dir(seed: u32) -> vec3<f32> {
    let a = p_hash(seed) * 6.2831853;
    let z = p_hash(seed + 17u) * 2.0 - 1.0;
    let r = sqrt(max(1.0 - z * z, 0.0));
    return vec3<f32>(r * cos(a), z, r * sin(a));
}

// Pass 1: spawn bursts into ring buffer slots. Dispatched with up to 64 * 16 threads.
@compute @workgroup_size(64, 1, 1)
fn cs_particles_spawn(@builtin(global_invocation_id) id: vec3<u32>) {
    let tid = id.x;
    var cursor = 0u;
    let b_count = sim.counts.y;
    for (var b = 0u; b < b_count; b = b + 1u) {
        let burst = bursts[b];
        let n = u32(burst.vel_count.w);
        if (tid >= cursor && tid < cursor + n) {
            let local_i = tid - cursor;
            let slot = (sim.counts.z + tid) % sim.counts.x;
            let seed = slot * 73856093u ^ u32(sim.screen_info.z * 97.0) ^ (local_i * 19349663u);
            let jitter = rand_dir(seed);
            let spd = (0.35 + 0.65 * p_hash(seed + 53u)) * burst.pos_spread.w;
            var p: Particle;
            p.pos_age = vec4<f32>(burst.pos_spread.xyz + jitter * 0.08, 0.0);
            p.vel_life = vec4<f32>(burst.vel_count.xyz + jitter * spd, max(burst.props.y * (0.7 + 0.5 * p_hash(seed + 97u)), 0.08));
            p.color = burst.color;
            p.props = vec4<f32>(burst.props.x * (0.75 + 0.5 * p_hash(seed + 131u)), burst.props.z, burst.props.w, 0.85);
            particles[slot] = p;
            return;
        }
        cursor = cursor + n;
    }
}

// Pass 2: integrate physics, curl turbulence, and collide against screen_depth.
@compute @workgroup_size(64, 1, 1)
fn cs_particles_step(@builtin(global_invocation_id) id: vec3<u32>) {
    let idx = id.x;
    if (idx >= sim.counts.x) {
        return;
    }
    var p = particles[idx];
    if (p.pos_age.w < 0.0) {
        return;
    }
    let dt = clamp(sim.eye_dt.w, 0.0, 0.05);
    let age = p.pos_age.w + dt;
    if (age >= p.vel_life.w) {
        p.pos_age.w = -1.0;
        particles[idx] = p;
        return;
    }
    var vel = p.vel_life.xyz;
    // Gravity + subtle curl-like wind swirl.
    vel.y = vel.y - p.props.y * dt;
    let swirl = vec3<f32>(
        sin(p.pos_age.z * 1.3 + sim.screen_info.z * 0.05),
        0.2 * cos(p.pos_age.x * 1.1),
        cos(p.pos_age.x * 1.3 - sim.screen_info.z * 0.04),
    );
    vel = vel + swirl * (0.35 * dt);
    vel = vel * max(1.0 - p.props.w * dt, 0.2);

    var next_p = p.pos_age.xyz + vel * dt;

    // Depth-buffer collision against visible terrain, walls, and vehicles.
    if (sim.screen_info.w > 0.5) {
        let clip = sim.view_proj * vec4<f32>(next_p, 1.0);
        if (clip.w > 0.25) {
            let ndc = clip.xy / clip.w;
            if (abs(ndc.x) < 0.99 && abs(ndc.y) < 0.99) {
                let half_dims = sim.screen_info.xy;
                let px = clamp(vec2<i32>(vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * half_dims), vec2<i32>(0), vec2<i32>(half_dims) - 1);
                let scene_z = textureLoad(half_depth, px, 0).r;
                let pen = clip.w - scene_z;
                if (pen > 0.0 && pen < 0.85) {
                    // Bounce back along approximate surface up/back normal.
                    next_p = p.pos_age.xyz;
                    vel.y = abs(vel.y) * p.props.z + 0.35;
                    vel.x = vel.x * 0.65;
                    vel.z = vel.z * 0.65;
                }
            }
        }
    }
    if (next_p.y < -0.15) {
        next_p.y = -0.15;
        vel.y = abs(vel.y) * p.props.z;
        vel.x = vel.x * 0.72;
        vel.z = vel.z * 0.72;
    }

    p.pos_age = vec4<f32>(next_p, age);
    p.vel_life = vec4<f32>(vel, p.vel_life.w);
    particles[idx] = p;
}

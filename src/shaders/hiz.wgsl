// Occlusion culling of the instanced meshes against a pyramid of depths. See hiz.rs.

struct Cull {
    // Matrix that the pyramid was drawn with
    vp: mat4x4<f32>,
    // Side of its first level
    size: vec2<f32>,
    instances: u32,
    words: u32,
    batches: u32,
    phase: u32,
    // Whether there is a pyramid to look at
    ready: u32,
    levels: u32,
};

struct Batch {
    lo: vec3<f32>,
    start: u32,
    hi: vec3<f32>,
    // Meters that the wind may move it
    sway: f32,
};

const STRIDE: u32 = 14u;
const ARGS: u32 = 5u;

@group(0) @binding(0) var<uniform> cull: Cull;
@group(0) @binding(1) var<storage, read> batches: array<Batch>;
// Batch of each instance, or NONE for what is not culled here
@group(0) @binding(2) var<storage, read> owners: array<u32>;
@group(0) @binding(3) var<storage, read> instances: array<u32>;
// One bit per instance and phase: whether that phase draws it
@group(0) @binding(4) var<storage, read_write> flags: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> args: array<atomic<u32>>;
@group(0) @binding(6) var<storage, read_write> packed: array<u32>;
@group(0) @binding(7) var pyramid: texture_2d<f32>;

const NONE: u32 = 0xffffffffu;

fn row(i: u32, r: u32) -> vec4<f32> {
    let at = i * STRIDE + r * 4u;
    return vec4<f32>(bitcast<f32>(instances[at]), bitcast<f32>(instances[at + 1u]), bitcast<f32>(instances[at + 2u]), bitcast<f32>(instances[at + 3u]));
}

// Whether something nearer covers the whole box.
fn hidden(i: u32, b: Batch) -> bool {
    let r0 = row(i, 0u);
    let r1 = row(i, 1u);
    let r2 = row(i, 2u);
    var lo = vec2<f32>(1e9);
    var hi = vec2<f32>(-1e9);
    var near = 1e9;
    let middle = vec4<f32>((b.lo + b.hi) * 0.5, 1.0);
    let half_size = (b.hi - b.lo) * 0.5;
    let center = vec3<f32>(dot(r0, middle), dot(r1, middle), dot(r2, middle));
    // What moves grows as a box of the world; the rest is tested by its own corners.
    let reach = vec3<f32>(dot(abs(r0.xyz), half_size), dot(abs(r1.xyz), half_size), dot(abs(r2.xyz), half_size)) + b.sway;
    for (var c = 0u; c < 8u; c++) {
        let side = vec3<f32>(vec3<u32>(c, c >> 1u, c >> 2u) & vec3<u32>(1u)) * 2.0 - 1.0;
        let d = side * half_size;
        let own = vec3<f32>(dot(r0.xyz, d), dot(r1.xyz, d), dot(r2.xyz, d));
        let q = cull.vp * vec4<f32>(center + select(own, side * reach, b.sway > 0.0), 1.0);
        if (q.w <= 0.0 || q.z <= 0.0) {
            return false;
        }
        let p = q.xyz / q.w;
        lo = min(lo, p.xy);
        hi = max(hi, p.xy);
        near = min(near, p.z);
    }
    // Out of that view nothing is known.
    if (any(hi < vec2<f32>(-1.0)) || any(lo > vec2<f32>(1.0))) {
        return false;
    }
    // One texel more on each side, for the jitter and the rounding
    let a = vec2<f32>(lo.x * 0.5 + 0.5, 0.5 - hi.y * 0.5) * cull.size - 1.0;
    let z = vec2<f32>(hi.x * 0.5 + 0.5, 0.5 - lo.y * 0.5) * cull.size + 1.0;
    let first = vec2<u32>(clamp(a, vec2<f32>(0.0), cull.size - 1.0));
    let last = vec2<u32>(clamp(z, vec2<f32>(0.0), cull.size - 1.0));
    let span = max(last.x - first.x, last.y - first.y);
    // Four texels at most, or five where they do not line up
    var level = 0u;
    while ((span >> level) > 3u && level + 1u < cull.levels) {
        level++;
    }
    // Room for the rounding of the depths
    near -= 1e-6;
    let edge = max(vec2<u32>(cull.size) >> vec2<u32>(level), vec2<u32>(1u)) - 1u;
    let from_texel = min(first >> vec2<u32>(level), edge);
    let to_texel = min(last >> vec2<u32>(level), edge);
    for (var y = from_texel.y; y <= to_texel.y; y++) {
        for (var x = from_texel.x; x <= to_texel.x; x++) {
            if (textureLoad(pyramid, vec2<u32>(x, y), i32(level)).r >= near) {
                return false;
            }
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn cs_test(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= cull.instances || owners[i] == NONE) {
        return;
    }
    let bit = 1u << (i & 31u);
    let word = i >> 5u;
    if (cull.phase == 1u && (atomicLoad(&flags[word]) & bit) != 0u) {
        return;
    }
    if (cull.ready == 0u || !hidden(i, batches[owners[i]])) {
        atomicOr(&flags[cull.phase * cull.words + word], bit);
    }
}

// Puts together what is drawn, always in the order it was submitted in.
@compute @workgroup_size(64)
fn cs_pack(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= cull.instances || owners[i] == NONE) {
        return;
    }
    let base = cull.phase * cull.words;
    let word = i >> 5u;
    let bit = 1u << (i & 31u);
    let mine = atomicLoad(&flags[base + word]);
    if ((mine & bit) == 0u) {
        return;
    }
    let owner = owners[i];
    let start = batches[owner].start;
    var before = 0u;
    for (var w = start >> 5u; w <= word; w++) {
        var bits = atomicLoad(&flags[base + w]);
        if (w == start >> 5u) {
            bits &= ~((1u << (start & 31u)) - 1u);
        }
        if (w == word) {
            bits &= bit - 1u;
        }
        before += countOneBits(bits);
    }
    let at = (cull.phase * cull.instances + start + before) * STRIDE;
    for (var k = 0u; k < STRIDE; k++) {
        packed[at + k] = instances[i * STRIDE + k];
    }
    atomicMax(&args[(cull.phase * cull.batches + owner) * ARGS + 1u], before + 1u);
}

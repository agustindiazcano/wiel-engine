// Draws the frame exported by `dumpscene` with Three.js (WebGPURenderer), in two ways:
//   tuned    the engine's own draw list, detail levels, culling, shaders and cached shadow map.
//            Only the renderer differs.
//   typical  what a normal Three.js app does with the same assets: InstancedMesh at full detail,
//            Lambert material, DirectionalLight shadows redrawn every frame, built-in fog and ACES.
import * as THREE from 'three/webgpu';
import {
  attribute, cameraPosition, float, normalLocal, positionLocal, sampler, samplerComparison, texture, uniform,
  varying, vec4, wgsl, wgslFn, dFdx, dFdy, fog, rangeFogFactor, color as tslColor, instancedBufferAttribute,
} from 'three/tsl';

const q = new URLSearchParams(location.search);
const MODE = q.get('mode') || 'tuned';
const bin = async (n) => (await fetch('/scene/' + n)).arrayBuffer();
const text = async (n) => (await fetch('/shaders/' + n)).text();
const half = THREE.DataUtils.fromHalfFloat;

const spec = await (await fetch('/scene/scene.json')).json();
const [vb, ibuf, insts, tex, uni] = await Promise.all(['vertices.bin', 'indices.bin', 'instances.bin', 'textures.bin', 'uniform.bin'].map(bin));
const U = new Float32Array(uni);
const indices = new Uint16Array(ibuf);

// SceneUniform offsets in floats.
const v4 = (o) => new THREE.Vector4(U[o], U[o + 1], U[o + 2], U[o + 3]);
const m4 = (o) => new THREE.Matrix4().fromArray(U, o);
const u = {
  view_proj: m4(0), light_view_proj: m4(16), camera_pos: v4(32), sun_dir: v4(36), sun_color: v4(40), fog_color: v4(44),
  sky_color: v4(48), ground_color: v4(52), flash_pos: v4(56), flash_dir: v4(60), inv_view_proj: m4(64), map_params: v4(80),
};

const renderer = new THREE.WebGPURenderer({ antialias: false, alpha: false, powerPreference: 'high-performance' });
renderer.setPixelRatio(1);
renderer.setSize(spec.width, spec.height, false);
renderer.domElement.style.width = spec.width / devicePixelRatio + 'px';
renderer.domElement.style.height = spec.height / devicePixelRatio + 'px';
document.body.appendChild(renderer.domElement);
await renderer.init();

const map = new THREE.DataArrayTexture(new Uint8Array(tex), spec.texSize, spec.texSize, spec.layers);
map.wrapS = map.wrapT = THREE.RepeatWrapping;
map.magFilter = THREE.LinearFilter;
map.minFilter = THREE.LinearMipmapLinearFilter;
map.generateMipmaps = true;
map.needsUpdate = true;

// ---- geometry: one attribute set per mesh, shared by its detail levels -------------------------
const draws = spec.draws.map((d) => Object.fromEntries(spec.drawFields.map((k, i) => [k, d[i]])));
const meshes = new Map();
for (const d of draws) {
  let m = meshes.get(d.mesh);
  if (!m) meshes.set(d.mesh, (m = { base: d.baseVertex, lo: Infinity, hi: 0 }));
  m.lo = Math.min(m.lo, d.firstIndex);
  m.hi = Math.max(m.hi, d.firstIndex + d.indexCount);
}
for (const m of meshes.values()) {
  const ix = indices.slice(m.lo, m.hi);
  const n = ix.reduce((a, b) => Math.max(a, b), 0) + 1;
  const pos = new Float32Array(n * 3), nor = new Int8Array(n * 4), col = new Uint8Array(n * 4);
  const f = new Float32Array(vb), i8 = new Int8Array(vb), u8 = new Uint8Array(vb);
  for (let v = 0; v < n; v++) {
    const o = (m.base + v) * 20;
    pos.set(f.subarray(o / 4, o / 4 + 3), v * 3);
    nor.set(i8.subarray(o + 12, o + 16), v * 4);
    col.set(u8.subarray(o + 16, o + 20), v * 4);
  }
  m.index = new THREE.BufferAttribute(ix, 1);
  m.position = new THREE.BufferAttribute(pos, 3);
  m.normal4 = new THREE.BufferAttribute(nor, 4, true);
  m.color4 = new THREE.BufferAttribute(col, 4, true);
}
function geometryFor(d, geo) {
  const m = meshes.get(d.mesh);
  geo.setIndex(m.index);
  geo.setAttribute('position', m.position);
  geo.setAttribute('normal4', m.normal4);
  geo.setAttribute('color4', m.color4);
  geo.setDrawRange(d.firstIndex - m.lo, d.indexCount);
  return geo;
}
const instF = new Float32Array(insts), instH = new Uint16Array(insts);
const STRIDE = 56;
function instanceRows(d) {
  const rows = [0, 1, 2].map(() => new Float32Array(d.instanceCount * 4)), tint = new Float32Array(d.instanceCount * 4);
  for (let i = 0; i < d.instanceCount; i++) {
    const o = (d.firstInstance + i) * STRIDE;
    for (let r = 0; r < 3; r++) rows[r].set(instF.subarray(o / 4 + r * 4, o / 4 + r * 4 + 4), i * 4);
    for (let k = 0; k < 4; k++) tint[i * 4 + k] = half(instH[o / 2 + 24 + k]);
  }
  return { rows, tint };
}

// ---- the engine's WGSL, with bindings turned into parameters ---------------------------------------
function must(src, from, to) {
  if (!src.includes(from)) throw new Error('shader changed, not found: ' + from);
  return src.replace(from, to);
}
let common = (await text('common.wgsl')).replaceAll('\r\n', '\n');
common = common.slice(0, common.indexOf('@group(0) @binding(0)')) + 'var<private> scene: SceneUniform;\n' + common.slice(common.indexOf('const PI: f32'));
common = must(common, '    point_lights: array<vec4<f32>, 24>, // per light: [pos.xyz, radius], [rgb, intensity]\n', '');
common = common.replace(/fn eval_point_lights[\s\S]*?\n}\n/, 'fn eval_point_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }\n');
common += `
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(c, vec3<f32>(1e-5)), vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}
`;
let lit = (await text('fs_toaster.wgsl')).replaceAll('\r\n', '\n');
lit = lit.slice(0, lit.indexOf('@fragment'));
lit = must(lit, 'fn sample_shadow_pcf(', 'fn sample_shadow_pcf(shadow_map: texture_depth_2d, shadow_sampler: sampler_comparison, ');
lit = must(lit, 'fn shade(', 'fn shade(shadow_map: texture_depth_2d, shadow_sampler: sampler_comparison, ');
lit = must(lit, 'shadow = sample_shadow_pcf(', 'shadow = sample_shadow_pcf(shadow_map, shadow_sampler, ');
let sky = (await text('sky.wgsl')).replaceAll('\r\n', '\n');
sky = sky.replace(/@vertex[\s\S]*?\n}\n/, '');
sky = must(sky, '@fragment\nfn fs_sky(in: SkyOut) -> @location(0) vec4<f32>', 'fn sky_color_at(in: SkyOut) -> vec4<f32>');
const lib = wgsl(common), litLib = wgsl(lit, [lib]), skyLib = wgsl(sky, [lib]);

const g = (v) => uniform(v).setGroup(THREE.TSL.renderGroup);
const S = Object.fromEntries(Object.entries(u).map(([k, v]) => [k, g(v)]));
const SCENE_ARGS = 'camera_pos: vec4<f32>, sun_dir: vec4<f32>, sun_color: vec4<f32>, fog_color: vec4<f32>, sky_color: vec4<f32>, ground_color: vec4<f32>, flash_pos: vec4<f32>, flash_dir: vec4<f32>, map_params: vec4<f32>';
const SCENE_SET = 'scene.camera_pos = camera_pos; scene.sun_dir = sun_dir; scene.sun_color = sun_color; scene.fog_color = fog_color; scene.sky_color = sky_color; scene.ground_color = ground_color; scene.flash_pos = flash_pos; scene.flash_dir = flash_dir; scene.map_params = map_params;';
const sceneArgs = { camera_pos: S.camera_pos, sun_dir: S.sun_dir, sun_color: S.sun_color, fog_color: S.fog_color, sky_color: S.sky_color, ground_color: S.ground_color, flash_pos: S.flash_pos, flash_dir: S.flash_dir, map_params: S.map_params };

const worldFn = wgslFn(`fn wiel_world(p3: vec3<f32>, bend: f32, r0: vec4<f32>, r1: vec4<f32>, r2: vec4<f32>, t: f32) -> vec3<f32> {
  let p = vec4<f32>(p3, 1.0);
  let w = vec3<f32>(dot(r0, p), dot(r1, p), dot(r2, p));
  if (bend <= 0.0) { return w; }
  let phase = w.x * 0.35 + w.z * 0.27;
  let gust = sin(t * 1.3 + phase) * 0.6 + sin(t * 3.1 + phase * 2.3) * 0.25;
  return vec3<f32>(w.x + gust * bend * 0.22, w.y, w.z + gust * bend * 0.13);
}`);
const normalFn = wgslFn(`fn wiel_normal(n: vec3<f32>, r0: vec3<f32>, r1: vec3<f32>, r2: vec3<f32>) -> vec3<f32> {
  let c0 = cross(r1, r2); let c1 = cross(r2, r0); let c2 = cross(r0, r1);
  let flip = select(1.0, -1.0, dot(r0, c0) < 0.0);
  return normalize(vec3<f32>(dot(c0, n), dot(c1, n), dot(c2, n)) * flip);
}`);
const scaleFn = wgslFn('fn wiel_scale(r0: vec3<f32>, r1: vec3<f32>, r2: vec3<f32>) -> vec3<f32> { return sqrt(r0 * r0 + r1 * r1 + r2 * r2); }');
const lightFn = wgslFn('fn wiel_light(m: mat4x4<f32>, w: vec3<f32>) -> vec3<f32> { let l = (m * vec4<f32>(w, 1.0)).xyz; return vec3<f32>(l.x * 0.5 + 0.5, l.y * -0.5 + 0.5, l.z); }');
const fogFn = wgslFn('fn wiel_fog(d: f32, a: f32, b: f32) -> f32 { let t = clamp((d - a) / (max(b, a + 0.001) - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }');
const matIdFn = wgslFn('fn wiel_mat_id(a: f32) -> f32 { return f32(unpack_mat(a)); }', [lib]);
const matParamsFn = wgslFn('fn wiel_mat_params(id: f32) -> vec4<f32> { return material_params(u32(id)); }', [lib]);
const fxFn = wgslFn('fn wiel_fx(id: f32, a: f32) -> f32 { let fx = select(0.0, a, a > 1.0); return select(fx, GLOW_STRENGTH + abs(fx), u32(id) == MAT_GLOW); }', [lib]);

const fragFn = wgslFn(`fn wiel_frag(world_pos: vec4<f32>, world_normal: vec4<f32>, tint: vec4<f32>, obj_pos: vec4<f32>, obj_n: vec4<f32>, mat_params: vec4<f32>, mat_id: f32, ${SCENE_ARGS}, albedo: texture_2d_array<f32>, albedo_s: sampler, shadow_map: texture_depth_2d, shadow_sampler: sampler_comparison) -> vec4<f32> {
  let dpx = dpdx(obj_pos.xyz);
  let dpy = dpdy(obj_pos.xyz);
  ${SCENE_SET}
  let id = u32(mat_id + 0.5);
  if (world_pos.w > 0.5) {
    return vec4<f32>(to_srgb(tonemap_aces(mix(tint.rgb * world_pos.w, scene.fog_color.rgb, world_normal.w * 0.35))), 1.0);
  }
  let suv = surface_uv(obj_pos.xyz, dpx, dpy, obj_n.xyz, mat_params.x);
  let ar = textureSampleLevel(albedo, albedo_s, suv.uv, i32(id), round(suv.lod));
  var v: VertexOutput;
  v.world_pos = world_pos; v.world_normal = world_normal; v.tint = tint; v.obj_pos = obj_pos; v.obj_n = obj_n; v.mat_params = mat_params; v.mat_id = id;
  return vec4<f32>(to_srgb(shade(shadow_map, shadow_sampler, v, ar, mat_params).rgb), 1.0);
}`, [lib, litLib]);
const skyFn = wgslFn(`fn wiel_sky(far_pos: vec4<f32>, ${SCENE_ARGS}) -> vec4<f32> {
  ${SCENE_SET}
  var o: SkyOut; o.far_pos = far_pos;
  return vec4<f32>(to_srgb(sky_color_at(o).rgb), 1.0);
}`, [lib, skyLib]);

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(45, spec.width / spec.height, 0.5, 220);
let frame;
const ofList = (l) => draws.filter((d) => d.list === l);

function buildTuned() {
  renderer.outputColorSpace = THREE.LinearSRGBColorSpace; // the material encodes: no extra output pass
  renderer.toneMapping = THREE.NoToneMapping;
  renderer.sortObjects = false;
  scene.background = null;
  renderer.setClearColor(new THREE.Color().setRGB(...spec.clear.slice(0, 3), THREE.LinearSRGBColorSpace), 1);
  const depth = new THREE.DepthTexture(1024, 1024, THREE.UnsignedShortType);
  depth.compareFunction = THREE.LessEqualCompare;
  depth.minFilter = depth.magFilter = THREE.LinearFilter;
  const target = new THREE.RenderTarget(1024, 1024, { depthTexture: depth });

  const n4 = attribute('normal4', 'vec4'), c4 = attribute('color4', 'vec4'), pos = attribute('position', 'vec3');
  const rows = [0, 1, 2].map((i) => attribute('row' + i, 'vec4')), tint = attribute('tint', 'vec4');
  const world = worldFn({ p3: pos, bend: n4.w, r0: rows[0], r1: rows[1], r2: rows[2], t: S.camera_pos.w }).toVar();
  const light = lightFn({ m: S.light_view_proj, w: world }).toVar();
  const id = matIdFn({ a: c4.w }).toVar();
  const objPos = pos.mul(scaleFn({ r0: rows[0].xyz, r1: rows[1].xyz, r2: rows[2].xyz }));
  const fogT = fogFn({ d: S.camera_pos.xyz.sub(world).length(), a: S.sun_color.w, b: S.fog_color.w });
  const flat = (n) => varying(n).setInterpolation(THREE.InterpolationSamplingType.FLAT, THREE.InterpolationSamplingMode.EITHER);
  const shadowTex = texture(depth), albedo = texture(map);
  const mat = new THREE.NodeMaterial();
  mat.vertexNode = S.view_proj.mul(vec4(world, 1));
  mat.fragmentNode = fragFn({
    world_pos: varying(vec4(world, fxFn({ id, a: tint.w }))),
    world_normal: varying(vec4(normalFn({ n: n4.xyz, r0: rows[0].xyz, r1: rows[1].xyz, r2: rows[2].xyz }), fogT)),
    tint: varying(vec4(c4.xyz.mul(tint.xyz), light.x)),
    obj_pos: varying(vec4(objPos, light.y)),
    obj_n: varying(vec4(n4.xyz, light.z)),
    mat_params: flat(matParamsFn({ id })),
    mat_id: flat(id),
    ...sceneArgs,
    albedo, albedo_s: sampler(albedo), shadow_map: shadowTex, shadow_sampler: samplerComparison(shadowTex),
  });
  const shadowMat = new THREE.NodeMaterial();
  shadowMat.vertexNode = S.light_view_proj.mul(vec4(worldFn({ p3: pos, bend: float(0), r0: rows[0], r1: rows[1], r2: rows[2], t: float(0) }), 1));
  shadowMat.fragmentNode = vec4(0, 0, 0, 1);
  shadowMat.side = THREE.BackSide;
  shadowMat.polygonOffset = true;
  shadowMat.polygonOffsetFactor = 1;
  shadowMat.polygonOffsetUnits = 2;

  const add = (parent, d, material) => {
    const geo = geometryFor(d, new THREE.InstancedBufferGeometry());
    const { rows: r, tint: t } = instanceRows(d);
    r.forEach((a, i) => geo.setAttribute('row' + i, new THREE.InstancedBufferAttribute(a, 4)));
    geo.setAttribute('tint', new THREE.InstancedBufferAttribute(t, 4));
    geo.instanceCount = d.instanceCount;
    const mesh = new THREE.Mesh(geo, material);
    mesh.frustumCulled = false;
    mesh.matrixAutoUpdate = false;
    parent.add(mesh);
  };
  for (const d of ofList(0)) add(scene, d, mat);
  const casters = new THREE.Scene();
  for (const d of ofList(1)) add(casters, d, shadowMat);

  const skyGeo = new THREE.BufferGeometry();
  skyGeo.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 1, 3, -1, 1, -1, 3, 1]), 3));
  const skyMat = new THREE.NodeMaterial();
  skyMat.vertexNode = vec4(attribute('position', 'vec3'), 1);
  skyMat.fragmentNode = skyFn({ far_pos: varying(S.inv_view_proj.mul(vec4(attribute('position', 'vec3'), 1))), ...sceneArgs });
  skyMat.depthWrite = false;
  const skyMesh = new THREE.Mesh(skyGeo, skyMat);
  skyMesh.frustumCulled = false;
  scene.add(skyMesh);

  renderer.setRenderTarget(target);
  renderer.render(casters, camera);
  renderer.setRenderTarget(null);
  frame = () => renderer.render(scene, camera);
}

function buildTypical() {
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  const lin = (v) => new THREE.Color().setRGB(v.x, v.y, v.z, THREE.LinearSRGBColorSpace);
  scene.background = lin(u.fog_color);
  scene.fog = new THREE.Fog(lin(u.fog_color), u.sun_color.w, u.fog_color.w);
  scene.add(new THREE.HemisphereLight(lin(u.sky_color), lin(u.ground_color), u.sun_dir.w * Math.PI));
  const sun = new THREE.DirectionalLight(lin(u.sun_color), Math.PI);
  sun.position.set(u.sun_dir.x, u.sun_dir.y, u.sun_dir.z).multiplyScalar(65);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -42, right: 42, top: 42, bottom: -42, near: 1, far: 140 });
  sun.shadow.bias = -0.0006;
  scene.add(sun);
  const [ex, ey, ez, tx, ty, tz] = q.get('cam').split(',').map(Number);
  camera.position.set(ex, ey, ez);
  camera.lookAt(tx, ty, tz);

  const uvFn = wgslFn(`fn typ_albedo(p: vec3<f32>, n: vec3<f32>, a: f32, albedo: texture_2d_array<f32>, albedo_s: sampler) -> vec3<f32> {
    let dpx = dpdx(p); let dpy = dpdy(p);
    let id = u32(a + 0.5);
    let s = surface_uv(p, dpx, dpy, n, material_params(id).x);
    return textureSampleLevel(albedo, albedo_s, s.uv, i32(id), round(s.lod)).rgb * 2.0;
  }`, [lib]);
  const c4 = attribute('color4', 'vec4'), albedo = texture(map);
  const mat = new THREE.MeshLambertNodeMaterial();
  mat.colorNode = vec4(varying(c4.xyz).mul(uvFn({ p: varying(attribute('position', 'vec3')), n: varying(attribute('normal', 'vec3')), a: varying(c4.w.mul(255)), albedo, albedo_s: sampler(albedo) })), 1);
  const casters = new Set(ofList(1).map((d) => d.mesh));
  for (const d of ofList(2)) {
    const geo = geometryFor(d, new THREE.BufferGeometry());
    geo.deleteAttribute('normal4');
    const m = meshes.get(d.mesh);
    geo.setAttribute('normal', (m.normal3 ??= new THREE.BufferAttribute(Float32Array.from({ length: m.normal4.count * 3 }, (_, i) => m.normal4.array[((i / 3) | 0) * 4 + (i % 3)] / 127), 3)));
    const { rows: r, tint } = instanceRows(d);
    const mesh = new THREE.InstancedMesh(geo, mat, d.instanceCount);
    const M = new THREE.Matrix4(), c = new THREE.Color();
    for (let i = 0; i < d.instanceCount; i++) {
      const e = i * 4;
      M.set(r[0][e], r[0][e + 1], r[0][e + 2], r[0][e + 3], r[1][e], r[1][e + 1], r[1][e + 2], r[1][e + 3], r[2][e], r[2][e + 1], r[2][e + 2], r[2][e + 3], 0, 0, 0, 1);
      mesh.setMatrixAt(i, M);
      mesh.setColorAt(i, c.setRGB(tint[e], tint[e + 1], tint[e + 2], THREE.LinearSRGBColorSpace));
    }
    mesh.castShadow = casters.has(d.mesh);
    mesh.receiveShadow = true;
    scene.add(mesh);
  }
  frame = () => renderer.render(scene, camera);
}

(MODE === 'tuned' ? buildTuned : buildTypical)();
for (let i = 0; i < 5; i++) { frame(); await new Promise(requestAnimationFrame); }

// ---- measurement ---------------------------------------------------------------------------------------
// sync = false: unthrottled requestAnimationFrame, at most 2 frames in flight on the GPU (like the engine).
// sync = true: one frame at a time, each waiting for the GPU to finish.
// `done` counts frames the GPU completed, so frames that were only queued are never credited.
window.__run = async (seconds, sync) => {
  const queue = renderer.backend.device.queue;
  const ms = [], cpu = [];
  let inFlight = [], finished = 0, start = 0, last = 0;
  const warm = performance.now() + 700;
  for (;;) {
    if (!sync) await new Promise(requestAnimationFrame);
    const a = performance.now();
    if (!start && a >= warm) { start = last = a; finished = 0; }
    renderer.info.reset();
    frame();
    const b = performance.now();
    const done = queue.onSubmittedWorkDone().then(() => {
      const t = performance.now();
      if (!start) return;
      finished++;
      ms.push(t - last);
      last = t;
      cpu.push(b - a);
    });
    inFlight.push(done);
    if (inFlight.length >= (sync ? 1 : 2)) await inFlight.shift();
    if (start && performance.now() - start >= seconds * 1000) break;
  }
  await Promise.all(inFlight);
  return { fps: finished * 1000 / (last - start), ms, cpu, draws: renderer.info.render.drawCalls, tris: renderer.info.render.triangles };
};
window.__adapter = (() => { const i = renderer.backend.device.adapterInfo ?? {}; return `${i.vendor} ${i.architecture} ${i.description}`; })();
window.__ready = true;

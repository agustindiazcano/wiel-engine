// Three.js renderer for the benchmark scenes. Uses the shared WASM solver/replay (SimHandle) for state;
// Three.js only renders. Instancing via InstancedMesh, built-in PCF shadows, MSAA 4x pass, bloom node,
// custom ACES (same Narkowicz fit as Wiel) + manual sRGB encode in the output node.
import init, { SimHandle } from './pkg_sim/wiel_sim.js';
import * as THREE from 'three/webgpu';
import { pass, Fn, vec3, vec4, clamp, float, uv, uniform, positionWorld, normalWorld, cameraPosition, texture, viewportSharedTexture, screenUV, exp, pow, max, mix, normalize, dot, reflect, length, sRGBTransferOETF, attribute, select, vertexColor, instanceIndex, positionLocal, Loop, If } from 'three/tsl';
import { bloom } from 'three/addons/tsl/display/BloomNode.js';
import { seaMaterial } from './three_sea.js';
import { gpuWait } from './fence.js';

const LIN = THREE.LinearSRGBColorSpace;
const col = (a) => new THREE.Color().setRGB(a[0], a[1], a[2], LIN);

function decodeMesh(sim, i) {
  const vb = sim.mesh_vertices(i).slice(); // Uint8Array copy: 20 B/vertex
  const ib = sim.mesh_indices(i).slice();
  const dv = new DataView(vb.buffer, vb.byteOffset, vb.byteLength);
  const n = vb.byteLength / 20;
  const pos = new Float32Array(n * 3), nor = new Float32Array(n * 3), colr = new Float32Array(n * 3);
  for (let v = 0; v < n; v++) {
    const o = v * 20;
    pos[v * 3] = dv.getFloat32(o, true); pos[v * 3 + 1] = dv.getFloat32(o + 4, true); pos[v * 3 + 2] = dv.getFloat32(o + 8, true);
    // Snorm8 normals dequantised exactly as the GPU does (v/127) so both engines see identical values
    for (let k = 0; k < 3; k++) nor[v * 3 + k] = Math.max(dv.getInt8(o + 12 + k) / 127, -1);
    for (let k = 0; k < 3; k++) colr[v * 3 + k] = vb[o + 16 + k] / 255;
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  g.setAttribute('normal', new THREE.BufferAttribute(nor, 3));
  g.setAttribute('color', new THREE.BufferAttribute(colr, 3));
  g.setIndex(new THREE.BufferAttribute(ib, 1));
  return g;
}

export class ThreeEngine {
  constructor(backend) { this.backend = backend; }
  async init(cfg) {
    if (!ThreeEngine.ready) { await init(); ThreeEngine.ready = true; }
    this.cfg = cfg;
    this.sim = new SimHandle(cfg.scene, cfg.preset, cfg.n, 1);
    this.spec = JSON.parse(this.sim.spec_json());
    const spec = this.spec, look = spec.look;
    this.cullOn = cfg.opts.includes('cull');
    this.canvas = document.createElement('canvas');
    this.canvas.width = spec.width; this.canvas.height = spec.height;
    document.body.appendChild(this.canvas);
    const r = new THREE.WebGPURenderer({ canvas: this.canvas, antialias: true, forceWebGL: this.backend === 'webgl2', alpha: false });
    r.setPixelRatio(1); r.setSize(spec.width, spec.height, false);
    await r.init();
    this.renderer = r;
    r.shadowMap.enabled = look.shadows && cfg.opts.includes('shadows');
    r.shadowMap.type = THREE.PCFShadowMap;

    const scene = new THREE.Scene();
    scene.background = col(look.clear);
    this.scene = scene;
    this.camera = new THREE.PerspectiveCamera(50, spec.width / spec.height, 0.1, 200);

    // lights: x PI because three's Lambert uses albedo/PI * irradiance (Wiel: albedo * irradiance)
    const hemi = new THREE.HemisphereLight(col(look.sky), col(look.ground), look.ambient * Math.PI);
    scene.add(hemi);
    const sun = new THREE.DirectionalLight(col(look.sun_color), Math.PI);
    const sd = look.sun_dir, c = look.shadow_center;
    sun.position.set(c[0] + sd[0] * 60, c[1] + sd[1] * 60, c[2] + sd[2] * 60);
    sun.target.position.set(c[0], c[1], c[2]);
    scene.add(sun.target);
    sun.castShadow = r.shadowMap.enabled;
    const sc = sun.shadow.camera;
    sc.left = -look.shadow_half; sc.right = look.shadow_half; sc.top = look.shadow_half; sc.bottom = -look.shadow_half; sc.near = 1; sc.far = 140;
    sun.shadow.mapSize.set(spec.shadow_res, spec.shadow_res);
    sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.02;
    scene.add(sun);
    this.sun = sun;

    // ---- geometry / instanced meshes -------------------------------------------------------
    this.geoms = new Map();
    this.groups = [];
    const ng = this.sim.n_groups();
    for (let g = 0; g < ng; g++) {
      const meshId = this.sim.group_mesh(g);
      if (!this.geoms.has(meshId)) {
        const geo = decodeMesh(this.sim, meshId);
        const b = this.sim.mesh_bounds(meshId); // [cx,cy,cz,r]
        geo.boundingSphere = new THREE.Sphere(new THREE.Vector3(b[0], b[1], b[2]), b[3]);
        this.geoms.set(meshId, geo);
      }
      const count = this.sim.group_count(g);
      const colors = this.sim.group_colors(g).slice();
      const emissive = count > 0 && colors[3] > 1.0;
      const mat = emissive
        ? new THREE.MeshBasicNodeMaterial({ vertexColors: true })
        : new THREE.MeshLambertNodeMaterial({ vertexColors: true });
      if (emissive) mat.color.setScalar(colors[3]);
      const mesh = new THREE.InstancedMesh(this.geoms.get(meshId), mat, count);
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      const rgb = new Float32Array(count * 3);
      for (let i = 0; i < count; i++) { rgb[i * 3] = colors[i * 4]; rgb[i * 3 + 1] = colors[i * 4 + 1]; rgb[i * 3 + 2] = colors[i * 4 + 2]; }
      mesh.instanceColor = new THREE.InstancedBufferAttribute(rgb, 3);
      mesh.castShadow = !emissive && r.shadowMap.enabled;
      mesh.receiveShadow = !emissive;
      mesh.frustumCulled = true;
      // initial matrices, then bounding sphere from the real data (what an optimised app would do once)
      mesh.instanceMatrix.array.set(this.sim.group_mats(g));
      mesh.instanceMatrix.needsUpdate = true;
      scene.add(mesh);
      this.groups.push({ mesh, g, count, nStatic: this.sim.group_n_static(g), meshId, colors, rgb, emissive, bounds: this.sim.mesh_bounds(meshId) });
    }
    // ---- dynamic float mesh (water surface / sea) --------------------------------------------
    this.dyn = null;
    const dvv = this.sim.dynamic_vertices();
    const dv = dvv ? dvv.slice() : null;
    if (dv) {
      const n = Math.round(Math.sqrt(dv.length / 9)) - 1;
      const geo = new THREE.BufferGeometry();
      const ibuf = this.sim.grid_indices(n);
      geo.setIndex(new THREE.BufferAttribute(new Uint16Array(ibuf), 1));
      const ib = new THREE.InterleavedBuffer(new Float32Array(dv), 9);
      ib.setUsage(THREE.DynamicDrawUsage);
      geo.setAttribute('position', new THREE.InterleavedBufferAttribute(ib, 3, 0));
      geo.setAttribute('normal', new THREE.InterleavedBufferAttribute(ib, 3, 3));
      geo.setAttribute('color', new THREE.InterleavedBufferAttribute(ib, 3, 6));
      geo.boundingSphere = new THREE.Sphere(new THREE.Vector3(0, 0, 0), 40);
      const isSea = !!spec.sea;
      const mat = isSea ? seaMaterial(this, spec) : new THREE.MeshLambertNodeMaterial({ vertexColors: true, side: THREE.DoubleSide });
      const mesh = new THREE.Mesh(geo, mat);
      mesh.castShadow = !isSea && r.shadowMap.enabled; mesh.receiveShadow = !isSea;
      mesh.frustumCulled = false;
      if (isSea) mesh.renderOrder = 10;
      if (isSea && cfg.opts.includes('nowater')) mesh.visible = false;
      scene.add(mesh);
      this.dyn = { mesh, ib };
      const svv = this.sim.static_vertices();
      const sv = svv ? svv.slice() : null;
      if (sv) {
        const g2 = new THREE.BufferGeometry();
        g2.setIndex(new THREE.BufferAttribute(new Uint16Array(ibuf), 1));
        const ib2 = new THREE.InterleavedBuffer(new Float32Array(sv), 9);
        g2.setAttribute('position', new THREE.InterleavedBufferAttribute(ib2, 3, 0));
        g2.setAttribute('normal', new THREE.InterleavedBufferAttribute(ib2, 3, 3));
        g2.setAttribute('color', new THREE.InterleavedBufferAttribute(ib2, 3, 6));
        g2.boundingSphere = new THREE.Sphere(new THREE.Vector3(0, 0, 0), 40);
        const fm = new THREE.Mesh(g2, new THREE.MeshLambertNodeMaterial({ vertexColors: true, side: THREE.DoubleSide }));
        fm.frustumCulled = false; fm.receiveShadow = false;
        scene.add(fm);
      }
    }
    // ---- post: MSAA scene pass + bloom + ACES + sRGB ---------------------------------------------
    const rp = new THREE.RenderPipeline(r);
    rp.outputColorTransform = false;
    const scenePass = pass(scene, this.camera, { samples: spec.msaa });
    const sceneColor = scenePass.getTextureNode('output');
    let hdr = sceneColor;
    if (cfg.opts.includes('bloom')) {
      const b = bloom(sceneColor, look.bloom, 0.2, 1.05);
      hdr = sceneColor.add(b);
    }
    const aces = Fn(([x]) => {
      const v = x.mul(look.exposure);
      return clamp(v.mul(v.mul(2.51).add(0.03)).div(v.mul(v.mul(2.43).add(0.59)).add(0.14)), 0, 1);
    });
    rp.outputNode = vec4(sRGBTransferOETF(aces(hdr.rgb)), 1.0);
    this.pipeline = rp;
    this.scratchM = null;
    this.frustum = new THREE.Frustum();
    this.pm = new THREE.Matrix4();
    // warm compile
    this.camIdx = 0;
    await r.compileAsync?.(scene, this.camera).catch(() => {});
  }
  info() { try { const a = this.renderer.backend.adapter; return this.backend + ' ' + (a ? JSON.stringify({ vendor: a.info.vendor, arch: a.info.architecture, desc: a.info.description }) : 'webgl2'); } catch (e) { return this.backend; } }
  total_steps() { return this.sim.total_steps(); }
  plan_json() { return this.sim.plan_json(); }
  phases_json() { return this.sim.phases_json(); }
  capture_step() { return this.sim.capture_step ? this.sim.capture_step() : 200; }
  step() { this.sim.step(); }
  record(n) { this.sim.record(n); }
  useReplay(k) { this.sim.use_replay(k); }
  simStats() { return this.sim.stats(); }
  setCamera(i) {
    const c = this.spec.cameras[i];
    this.camera.fov = c.fov_y_deg; this.camera.near = c.near; this.camera.far = c.far; this.camera.updateProjectionMatrix();
    this.camera.position.set(...c.eye); this.camera.lookAt(...c.target); this.camera.updateMatrixWorld(true);
  }
  render(camIdx, time) {
    this.setCamera(camIdx);
    this.time = time;
    let upload = 0, visible = 0, total = 0;
    if (this.cullOn) {
      this.pm.multiplyMatrices(this.camera.projectionMatrix, this.camera.matrixWorldInverse);
      this.frustum.setFromProjectionMatrix(this.pm, this.renderer.coordinateSystem);
    }
    const planes = this.frustum.planes;
    for (const G of this.groups) {
      const mats = this.sim.group_mats(G.g);
      total += G.count;
      const m = G.mesh;
      if (!this.cullOn) {
        // baseline "well optimised" Three: copy only the dynamic range, upload only that range.
        const a = m.instanceMatrix.array;
        const s0 = G.nStatic * 16;
        if (s0 < mats.length) {
          a.set(mats.subarray(s0), s0);
          m.instanceMatrix.clearUpdateRanges();
          m.instanceMatrix.addUpdateRange(s0, mats.length - s0);
          m.instanceMatrix.needsUpdate = true;
          upload += (mats.length - s0) * 4;
        }
        visible += G.count;
      } else {
        // per-instance sphere culling (same test as Wiel's submit()), compacted into the instance buffers
        const a = m.instanceMatrix.array, ca = m.instanceColor.array;
        const [cx, cy, cz, rad] = G.bounds;
        let k = 0;
        for (let i = 0; i < G.count; i++) {
          const o = i * 16;
          const sx = Math.hypot(mats[o], mats[o + 1], mats[o + 2]), sy = Math.hypot(mats[o + 4], mats[o + 5], mats[o + 6]), sz = Math.hypot(mats[o + 8], mats[o + 9], mats[o + 10]);
          const R = rad * Math.max(sx, sy, sz);
          const X = mats[o] * cx + mats[o + 4] * cy + mats[o + 8] * cz + mats[o + 12];
          const Y = mats[o + 1] * cx + mats[o + 5] * cy + mats[o + 9] * cz + mats[o + 13];
          const Z = mats[o + 2] * cx + mats[o + 6] * cy + mats[o + 10] * cz + mats[o + 14];
          let inside = true;
          for (let p = 0; p < 6; p++) { const pl = planes[p]; if (pl.normal.x * X + pl.normal.y * Y + pl.normal.z * Z + pl.constant < -R) { inside = false; break; } }
          if (!inside) continue;
          a.set(mats.subarray(o, o + 16), k * 16);
          ca[k * 3] = G.rgb[i * 3]; ca[k * 3 + 1] = G.rgb[i * 3 + 1]; ca[k * 3 + 2] = G.rgb[i * 3 + 2];
          k++;
        }
        m.count = k;
        m.instanceMatrix.clearUpdateRanges(); m.instanceMatrix.addUpdateRange(0, k * 16); m.instanceMatrix.needsUpdate = true;
        m.instanceColor.clearUpdateRanges(); m.instanceColor.addUpdateRange(0, k * 3); m.instanceColor.needsUpdate = true;
        upload += k * 16 * 4 + k * 12;
        visible += k;
      }
    }
    if (this.dyn) {
      const dv = this.sim.dynamic_vertices();
      this.dyn.ib.array.set(dv);
      this.dyn.ib.needsUpdate = true;
      upload += dv.length * 4;
    }
    if (this.updateSeaUniforms) this.updateSeaUniforms(this, time);
    this.renderer.info.reset?.();
    this.pipeline.render();
    const info = this.renderer.info.render;
    return [info.drawCalls ?? info.calls ?? 0, 0, visible, total, total - visible, info.triangles ?? 0, upload];
  }
  async wait() {
    const b = this.renderer.backend;
    if (this.backend === 'webgl2') { b.gl.finish(); return; }
    await gpuWait();
  }
  dispose() { this.renderer.dispose(); this.canvas.remove(); this.sim.free(); }
}

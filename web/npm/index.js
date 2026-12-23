// wiel3d: 3D for the web on top of Wiel Engine (Rust + WebGPU, WebGL2 as fallback).
const STRIDE = 13;
const linear = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);

/** '#rrggbb', '#rgb', 0xrrggbb or [r, g, b] from 0 to 1, as sRGB numbers. */
function srgb(c = '#ffffff') {
  if (Array.isArray(c) || ArrayBuffer.isView(c)) return [c[0], c[1], c[2]];
  let n = c;
  if (typeof c === 'string') {
    let h = c.replace('#', '');
    if (h.length === 3) h = [...h].map((x) => x + x).join('');
    if (!/^[0-9a-f]{6}$/i.test(h)) throw new Error(`wiel3d: "${c}" is not a color like #ff8800`);
    n = parseInt(h, 16);
  }
  return [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255];
}
const toLinear = (c) => srgb(c).map(linear);
const vec = (v) => (Array.isArray(v) || ArrayBuffer.isView(v) ? v : [v, v, v]);

// Same numbers as WAVE_* in src/shaders/common.wgsl.
const WAVES = [[0.2271, 0.0827, 1.539, 0.42], [0.3674, -0.1713, 1.993, 0.24], [0.2886, 0.6190, 2.587, 0.13], [-0.3980, 1.0934, 3.377, 0.06]];

/** Height of a sea with waves of `height` meters at a point and time, and its slope: [y, dy/dx, dy/dz]. */
export function waveAt(x, z, time, height, out = [0, 0, 0]) {
  let y = 0, dx = 0, dz = 0;
  for (const [kx, kz, speed, share] of WAVES) {
    const phase = kx * x + kz * z - speed * time, c = Math.cos(phase) * share;
    y += Math.sin(phase) * share; dx += c * kx; dz += c * kz;
  }
  out[0] = y * height; out[1] = dx * height; out[2] = dz * height;
  return out;
}

/** A shape or a loaded file, ready to be placed with `scene.add`. */
class Model {
  constructor(meshes, extent) {
    this.meshes = meshes;
    this.center = [extent[0], extent[1], extent[2]];
    this.radius = extent[3];
  }
}

/** Copies of one model. All of them are drawn together. */
class Batch {
  constructor(scene, model, max, isStatic) {
    this._scene = scene;
    this.model = model;
    this.max = max;
    this._id = scene._core.add_batch(Uint32Array.from(model.meshes), max, isStatic);
    this._count = max;
    this._view = null;
    this._dirty = false;
  }

  /** Every copy as 13 numbers: x y z, quaternion x y z w, scale x y z, linear color r g b. */
  get data() {
    const memory = this._scene._memory.buffer;
    // Growing the memory of the module detaches the old views.
    if (!this._view || this._view.buffer !== memory) {
      this._view = new Float32Array(memory, this._scene._core.batch_ptr(this._id), this.max * STRIDE);
    }
    return this._view;
  }

  get count() { return this._count; }
  set count(n) {
    this._count = Math.max(0, Math.min(n | 0, this.max));
    this._dirty = true;
  }

  /** Call it after writing to `data` by hand. */
  update() { this._dirty = true; return this; }

  setPosition(i, x, y, z) {
    const d = this.data, o = i * STRIDE;
    d[o] = x; d[o + 1] = y; d[o + 2] = z;
    this._dirty = true;
    return this;
  }

  /** Angles in radians, applied as yaw (Y), then pitch (X), then roll (Z). */
  setRotation(i, x, y, z) {
    const d = this.data, o = i * STRIDE + 3;
    const cx = Math.cos(x / 2), sx = Math.sin(x / 2), cy = Math.cos(y / 2), sy = Math.sin(y / 2), cz = Math.cos(z / 2), sz = Math.sin(z / 2);
    d[o] = sx * cy * cz + cx * sy * sz;
    d[o + 1] = cx * sy * cz - sx * cy * sz;
    d[o + 2] = cx * cy * sz - sx * sy * cz;
    d[o + 3] = cx * cy * cz + sx * sy * sz;
    this._dirty = true;
    return this;
  }

  setQuaternion(i, x, y, z, w) {
    this.data.set([x, y, z, w], i * STRIDE + 3);
    this._dirty = true;
    return this;
  }

  setScale(i, x, y = x, z = x) {
    this.data.set([x, y, z], i * STRIDE + 7);
    this._dirty = true;
    return this;
  }

  setColor(i, color) {
    this.data.set(toLinear(color), i * STRIDE + 10);
    this._dirty = true;
    return this;
  }

  set(i, { position, rotation, quaternion, scale, color } = {}) {
    if (position) this.setPosition(i, position[0], position[1], position[2]);
    if (rotation) this.setRotation(i, rotation[0], rotation[1], rotation[2]);
    if (quaternion) this.setQuaternion(i, ...quaternion);
    if (scale !== undefined) this.setScale(i, ...vec(scale));
    if (color !== undefined) this.setColor(i, color);
    return this;
  }

  remove() {
    if (this._id === null) return;
    this._scene._core.remove_batch(this._id);
    this._scene._batches.delete(this);
    this._id = null;
  }

  _flush() {
    if (!this._dirty) return;
    this._dirty = false;
    this._scene._core.touch(this._id, this._count);
  }
}

class Scene {
  constructor(core, memory, canvas, options) {
    this._core = core;
    this._memory = memory;
    this._batches = new Set();
    this._frame = 0;
    this._callback = null;
    this._stats = { fps: 0, cpuMs: 0, drawCalls: 0, drawn: 0, culled: 0, triangles: 0 };
    this.canvas = canvas;
    this.pixelRatio = options.pixelRatio ?? Math.min(globalThis.devicePixelRatio || 1, 2);
    this.camera = { position: [8, 6, 10], target: [0, 0, 0], fov: 50, near: 0.1, far: 1000 };
    this.sun = { direction: [0.55, 0.7, 0.4], color: '#fff4e2', intensity: 1.05, ambient: 0.46, sky: '#bccbe2', ground: '#87806f' };
    this.fog = { color: '#cad6e1', start: 80, end: 400 };
    /** Point lights: { position, radius, color, intensity }. The 12 most relevant ones are used. */
    this.lights = [];
    this._quality = options.quality ?? 'fast';
    this._resize = () => {
      const w = Math.max(1, Math.round(canvas.clientWidth * this.pixelRatio)), h = Math.max(1, Math.round(canvas.clientHeight * this.pixelRatio));
      if (canvas.clientWidth && (canvas.width !== w || canvas.height !== h)) {
        canvas.width = w; canvas.height = h;
        core.resize(w, h);
      }
    };
    if (options.autoResize !== false && globalThis.ResizeObserver) {
      this._observer = new ResizeObserver(() => { this._mustResize = true; });
      this._observer.observe(canvas);
    }
  }

  /** 'fast' or 'high' (PBR, relief and bloom). */
  get quality() { return this._quality; }
  set quality(q) {
    if (q !== 'fast' && q !== 'high') throw new Error("wiel3d: quality is 'fast' or 'high'");
    this._quality = q;
    this._core.set_photoreal(q === 'high');
  }

  _model(meshes) { return new Model(meshes, this._core.extent(meshes)); }

  box({ size = 1, bevel = 0, material = 'plain', color } = {}) {
    const [x, y, z] = vec(size);
    return this._model(this._core.cuboid(x, y, z, bevel, material, srgb(color)));
  }
  sphere({ radius = 0.5, segments = 24, material = 'plain', color } = {}) {
    return this._model(this._core.sphere(radius, segments, material, srgb(color)));
  }
  cylinder({ radius = 0.5, top = radius, height = 1, sides = 24, material = 'plain', color } = {}) {
    return this._model(this._core.cylinder(radius, top, height, sides, material, srgb(color)));
  }
  cone({ radius = 0.5, height = 1, sides = 24, material = 'plain', color } = {}) {
    return this._model(this._core.cylinder(radius, 0, height, sides, material, srgb(color)));
  }
  plane({ size = 100, material = 'plain', color } = {}) {
    return this._model(this._core.plane(size, material, srgb(color)));
  }
  /** `height(x, z)` in meters. */
  terrain({ size = 200, height, detail = 161, material = 'terrain', color = '#7d8a55' }) {
    const heights = new Float32Array(detail * detail);
    for (let j = 0; j < detail; j++) for (let i = 0; i < detail; i++) heights[j * detail + i] = height((i / (detail - 1) - 0.5) * size, (j / (detail - 1) - 0.5) * size);
    return this._model(this._core.terrain(size, detail, heights, material, srgb(color)));
  }
  /** Your own triangles. `colors` are linear, three per vertex. */
  geometry({ positions, normals, colors, indices, material = 'plain' }) {
    const f = (a) => (a ? Float32Array.from(a) : new Float32Array());
    return this._model(this._core.geometry(f(positions), f(normals), f(colors), indices ? Uint32Array.from(indices) : new Uint32Array(), material));
  }
  /** A .glb from a URL or from its bytes. Shapes and base colors; images are not read yet. */
  async loadGLB(source, { material = 'plain' } = {}) {
    let bytes = source;
    if (typeof source === 'string' || source instanceof URL) {
      const r = await fetch(source);
      if (!r.ok) throw new Error(`wiel3d: ${source} answered ${r.status}`);
      bytes = await r.arrayBuffer();
    }
    return this._model(this._core.glb(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes), material));
  }

  /** Places `count` copies of a model. `static` ones cost less, if they never move. */
  add(model, { count = 1, static: isStatic = false, ...first } = {}) {
    const batch = new Batch(this, model, count, isStatic);
    this._batches.add(batch);
    if (Object.keys(first).length) for (let i = 0; i < count; i++) batch.set(i, first);
    return batch;
  }

  /** Soft smoke (heat 0) or fire (heat up to 1) for the next frame. */
  puff({ position, size = 1, color = '#888888', opacity = 0.8, turn = 0, heat = 0, fade = 0 }) {
    this._core.puff(position[0], position[1], position[2], size, ...srgb(color), opacity, turn, heat, fade);
  }
  /** Halo of light for the next frame. */
  glow({ position, size = 1, color = '#ffffff', strength = 1 }) {
    this._core.puff(position[0], position[1], position[2], size, ...srgb(color), 1, 0, -Math.max(strength, 0.001), 0);
  }

  /** Shows what is below y = 0 through clear water. Pair it with a plane of material 'water'. */
  set sea(on) { this._core.sea(!!on); }

  /** Height in meters of the waves that move the sea. 0 leaves it flat. `waveAt` tells where the surface is. */
  set waves(height) { this._core.waves(height); }

  /** Draws one frame. `start` calls it for you. */
  render(seconds = performance.now() / 1000) {
    const began = performance.now(), core = this._core;
    // Resizing clears the canvas, so it happens right before drawing.
    if (this._mustResize) { this._mustResize = false; this._resize(); }
    const { camera: c, sun: s, fog: f } = this;
    core.camera(Float32Array.from(c.position), Float32Array.from(c.target), c.fov, c.near, c.far);
    core.light(Float32Array.from(s.direction), Float32Array.from(toLinear(s.color).map((v) => v * s.intensity)), s.ambient, Float32Array.from(toLinear(s.sky)), Float32Array.from(toLinear(s.ground)));
    core.fog(Float32Array.from(toLinear(f.color)), f.start, f.end);
    for (const l of this.lights) core.point_light(l.position[0], l.position[1], l.position[2], l.radius ?? 10, ...toLinear(l.color), l.intensity ?? 2);
    for (const b of this._batches) b._flush();
    core.draw(seconds);
    this._stats.cpuMs += (performance.now() - began - this._stats.cpuMs) * 0.1;
  }

  /** Runs `callback(delta, time)` in seconds and draws, every frame. */
  start(callback) {
    this.stop();
    this._callback = callback;
    let last = performance.now();
    const tick = (now) => {
      this._frame = requestAnimationFrame(tick);
      const delta = Math.min(Math.max(now - last, 0) / 1000, 0.1);
      if (now > last) this._stats.fps += (1000 / (now - last) - this._stats.fps) * 0.05;
      last = now;
      this._callback?.(delta, now / 1000);
      this.render(now / 1000);
    };
    this._frame = requestAnimationFrame(tick);
    return this;
  }
  stop() {
    cancelAnimationFrame(this._frame);
    return this;
  }

  get stats() {
    const [drawCalls, drawn, culled, triangles] = this._core.stats();
    return { ...this._stats, drawCalls, drawn, culled, triangles };
  }

  dispose() {
    this.stop();
    this._observer?.disconnect();
    this._batches.clear();
    this._core.free();
  }
}

/** Only the core that this browser can use is downloaded. */
async function pick(backend = 'auto') {
  if (backend !== 'webgl') {
    const adapter = await globalThis.navigator?.gpu?.requestAdapter().catch(() => null);
    if (adapter) return import('./core/webgpu/load.js');
    if (backend === 'webgpu') throw new Error('wiel3d: this browser has no WebGPU');
  }
  return import('./core/webgl/load.js');
}

/** Opens a scene on a canvas, given as an element or a selector. */
export async function createScene(canvas, options = {}) {
  const el = typeof canvas === 'string' ? document.querySelector(canvas) : canvas;
  if (!el?.getContext) throw new Error('wiel3d: createScene needs a <canvas>');
  if (options.quality && options.quality !== 'fast' && options.quality !== 'high') throw new Error("wiel3d: quality is 'fast' or 'high'");
  const core = await pick(options.backend);
  const wasm = await core.load();
  const ratio = options.pixelRatio ?? Math.min(globalThis.devicePixelRatio || 1, 2);
  if (options.autoResize !== false && el.clientWidth) {
    el.width = Math.max(1, Math.round(el.clientWidth * ratio));
    el.height = Math.max(1, Math.round(el.clientHeight * ratio));
  }
  return new Scene(await core.open(el, options.quality === 'high'), wasm.memory, el, options);
}

export { Model, Batch, Scene };

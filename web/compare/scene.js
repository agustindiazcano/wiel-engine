// What both engines draw: look, meshes and the state of the world. Neither of them owns any of it.
import { waveAt } from '../../target/wiel3d/index.js';

export const MAX = 4000, ORBS = 8, BOX = 0, BALL = 1, HALF = 0.65;
export const LOOK = {
  waves: 1.5,
  sun: { direction: [-0.62, 0.30, -0.72], color: '#ffb27a', intensity: 1.7, ambient: 0.55, sky: '#8ea6d6', ground: '#4b4a52' },
  fog: { color: '#d9a58c', start: 90, end: 430 },
  fov: 50, near: 0.3, far: 1000,
  light: { radius: 24, intensity: 4 },
  halo: { size: 3.2, strength: 0.32 },
  seabed: -11,
};

export const ORB_COLORS = ['#ffd27a', '#7ad7ff', '#ff7ab0', '#9dff8a', '#ffa04d', '#b58cff', '#6dffe0', '#ff6a5a'];
const TINTS = {
  [BOX]: ['#d9a066', '#c98d55', '#e2b27c', '#b97c48'],
  [BALL]: ['#ff5a4d', '#ffd23f', '#3fa7ff', '#f4f4f4', '#4fd17a', '#ff8ad0'],
};
const linear = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
export const asIs = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
export const toLinear = (hex) => asIs(hex).map(linear);

// ------------------------------------------------------------------ meshes

/** Box with chamfered edges: 24 vertices, 44 triangles, smooth across the chamfer. */
export function boxMesh(h = HALF, bevel = 0.07) {
  const positions = [], normals = [], indices = [], at = {};
  for (let axis = 0; axis < 3; axis++) for (const s of [-1, 1]) for (const a of [-1, 1]) for (const b of [-1, 1]) {
    const p = [0, 0, 0], n = [0, 0, 0], u = (axis + 1) % 3, v = (axis + 2) % 3;
    p[axis] = s * h; p[u] = a * (h - bevel); p[v] = b * (h - bevel); n[axis] = s;
    const sign = [0, 0, 0]; sign[axis] = s; sign[u] = a; sign[v] = b;
    at[`${axis}${sign}`] = positions.length / 3;
    positions.push(...p); normals.push(...n);
  }
  const outward = (tri) => {
    const [a, b, c] = tri.map((i) => positions.slice(i * 3, i * 3 + 3));
    const e = b.map((x, k) => x - a[k]), f = c.map((x, k) => x - a[k]);
    const n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    indices.push(...(n[0] * a[0] + n[1] * a[1] + n[2] * a[2] + n[0] * b[0] + n[1] * b[1] + n[2] * b[2] > 0 ? tri : [tri[0], tri[2], tri[1]]));
  };
  const quad = (a, b, c, d) => { outward([a, b, c]); outward([a, c, d]); };
  for (let axis = 0; axis < 3; axis++) {
    const u = (axis + 1) % 3, v = (axis + 2) % 3;
    const id = (ax, s, a, b) => { const g = [0, 0, 0]; g[axis] = s; g[u] = a; g[v] = b; return at[`${ax}${g}`]; };
    for (const s of [-1, 1]) quad(id(axis, s, -1, -1), id(axis, s, 1, -1), id(axis, s, 1, 1), id(axis, s, -1, 1));
    // Edges that run along this axis
    for (const a of [-1, 1]) for (const b of [-1, 1]) quad(id(u, -1, a, b), id(u, 1, a, b), id(v, 1, a, b), id(v, -1, a, b));
  }
  for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) outward([0, 1, 2].map((ax) => at[`${ax}${[x, y, z]}`]));
  return { positions, normals, indices };
}

/** The box without its bevels, for the distance and for shadows. */
export function cubeMesh(h = HALF) {
  const positions = [], normals = [], indices = [];
  for (let axis = 0; axis < 3; axis++) for (const s of [-1, 1]) {
    const first = positions.length / 3, u = (axis + 1) % 3, v = (axis + 2) % 3;
    for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
      const p = [0, 0, 0], n = [0, 0, 0];
      p[axis] = s * h; p[u] = a * h; p[v] = b * h; n[axis] = s;
      positions.push(...p); normals.push(...n);
    }
    indices.push(...(s > 0 ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]).map((i) => first + i));
  }
  return { positions, normals, indices };
}

export function ballMesh(radius, around, down) {
  const positions = [], normals = [], indices = [];
  for (let j = 0; j <= down; j++) for (let i = 0; i <= around; i++) {
    const a = (i / around) * Math.PI * 2, b = (j / down) * Math.PI;
    const n = [Math.sin(b) * Math.cos(a), Math.cos(b), Math.sin(b) * Math.sin(a)];
    normals.push(...n); positions.push(...n.map((v) => v * radius));
  }
  const w = around + 1;
  for (let j = 0; j < down; j++) for (let i = 0; i < around; i++) {
    const a = j * w + i;
    if (j > 0) indices.push(a, a + 1, a + w + 1);
    if (j < down - 1) indices.push(a, a + w + 1, a + w);
  }
  return { positions, normals, indices };
}

/** Rings that widen with the distance: fine triangles where the waves are seen, few far away. */
export function seaMesh(around = 200, near = 95, far = 34) {
  const radii = [];
  for (let i = 1; i <= near; i++) radii.push(i * 0.75);
  for (let i = 1; i <= far; i++) radii.push(near * 0.75 * (820 / (near * 0.75)) ** (i / far));
  const positions = [0, 0, 0], indices = [];
  for (const r of radii) for (let i = 0; i < around; i++) {
    const a = (i / around) * Math.PI * 2;
    positions.push(Math.cos(a) * r, 0, Math.sin(a) * r);
  }
  for (let i = 0; i < around; i++) {
    const n = (i + 1) % around;
    indices.push(0, 1 + n, 1 + i);
    for (let j = 0; j + 1 < radii.length; j++) {
      const a = 1 + j * around;
      indices.push(a + i, a + n, a + around + n, a + i, a + around + n, a + around + i);
    }
  }
  return { positions, normals: positions.map((_, i) => +(i % 3 === 1)), indices };
}

export const seabedMesh = () => {
  const m = seaMesh(48, 2, 10);
  m.positions = m.positions.map((v, i) => (i % 3 === 1 ? LOOK.seabed : v));
  return m;
};

// ------------------------------------------------------------------ world

const STEP = 1 / 60, G = 9.8, CELL = 1.9;

/** Boxes and balls that fall, float and push each other, over the same waves that the engines draw. */
export class World {
  constructor() {
    this.pos = new Float32Array(MAX * 3); this.vel = new Float32Array(MAX * 3);
    this.rot = new Float32Array(MAX * 4); this.spin = new Float32Array(MAX * 3);
    this.kind = new Uint8Array(MAX); this.color = new Float32Array(MAX * 3);
    this.orbs = new Float32Array(ORBS * 3);
    this.next = new Int32Array(MAX); this.heads = new Int32Array(8192);
    this.count = 0; this.time = 0; this.rest = 0; this.version = 0;
    this.seed = 7; this.wave = [0, 0, 0];
    this.turnOrbs();
  }

  random() {
    this.seed = (this.seed + 0x6D2B79F5) | 0;
    let t = Math.imul(this.seed ^ (this.seed >>> 15), 1 | this.seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  /** `kind` null drops half of each. The more things, the wider and taller the cloud they fall from. */
  drop(kind, n) {
    const spread = Math.min(Math.max(this.reach(this.count + n) * 0.85, 10), 26), rise = 11 / (spread * spread);
    for (let k = 0; k < n && this.count < MAX; k++) {
      const i = this.count++, a = this.random() * 6.283, r = Math.sqrt(this.random()) * spread;
      this.pos.set([Math.cos(a) * r, 11 + k * rise + this.random() * 3, Math.sin(a) * r], i * 3);
      this.vel.fill(0, i * 3, i * 3 + 3);
      const q = [0, 1, 2, 3].map(() => this.random() - 0.5), l = Math.hypot(...q) || 1;
      this.rot.set(q.map((v) => v / l), i * 4);
      this.spin.set([0, 1, 2].map(() => (this.random() - 0.5) * 5), i * 3);
      const type = kind ?? k % 2, tints = TINTS[type];
      this.kind[i] = type;
      this.color.set(toLinear(tints[Math.floor(this.random() * tints.length)]), i * 3);
    }
    this.version++;
  }

  clear() { this.count = 0; this.version++; }

  /** Radius of the raft: things further out drift back. */
  reach(count = this.count) { return Math.max(16, Math.sqrt(count) * 1.05); }

  save() {
    const copy = { count: this.count, time: this.time, seed: this.seed };
    for (const k of ['pos', 'vel', 'rot', 'spin', 'kind', 'color']) copy[k] = this[k].slice();
    return copy;
  }
  load(copy) {
    for (const k of ['pos', 'vel', 'rot', 'spin', 'kind', 'color']) this[k].set(copy[k]);
    Object.assign(this, { count: copy.count, time: copy.time, seed: copy.seed });
    this.rest = 0; this.version++; this.turnOrbs();
  }

  /** Advances in fixed steps, so the result does not depend on the frame rate. */
  advance(seconds) {
    this.rest = Math.min(this.rest + seconds, STEP * 3);
    while (this.rest >= STEP) { this.rest -= STEP; this.step(); }
  }

  turnOrbs() {
    for (let i = 0; i < ORBS; i++) {
      const a = (i / ORBS) * Math.PI * 2 + this.time * 0.45, r = 13 + 5 * Math.sin(this.time * 0.3 + i * 1.7);
      this.orbs[i * 3] = Math.cos(a) * r;
      this.orbs[i * 3 + 1] = 3.6 + 1.3 * Math.sin(this.time * 0.9 + i * 2.1);
      this.orbs[i * 3 + 2] = Math.sin(a) * r;
    }
  }

  step() {
    const { pos, vel, rot, spin, kind, wave, count } = this, dt = STEP, reach = this.reach();
    this.time += dt;
    this.turnOrbs();
    for (let i = 0; i < count; i++) {
      const p = i * 3, q = i * 4, box = kind[i] === BOX;
      const x = pos[p], y = pos[p + 1], z = pos[p + 2];
      vel[p + 1] -= G * dt;
      let qx = rot[q], qy = rot[q + 1], qz = rot[q + 2], qw = rot[q + 3], under = 0;
      if (y < LOOK.waves + 1.2) {
        waveAt(x, z, this.time, LOOK.waves, wave);
        const h = wave[0], sx = wave[1], sz = wave[2];
        if (box) {
          // Each corner carries an eighth of the box and lifts by how deep it is.
          for (let c = 0; c < 8; c++) {
            const cx = (c & 1 ? HALF : -HALF), cy = (c & 2 ? HALF : -HALF), cz = (c & 4 ? HALF : -HALF);
            const tx = 2 * (qy * cz - qz * cy), ty = 2 * (qz * cx - qx * cz), tz = 2 * (qx * cy - qy * cx);
            const rx = cx + qw * tx + qy * tz - qz * ty, ry = cy + qw * ty + qz * tx - qx * tz, rz = cz + qw * tz + qx * ty - qy * tx;
            const wet = Math.min(Math.max((h + sx * rx + sz * rz - y - ry) / HALF + 0.5, 0), 1) / 8;
            under += wet;
            const lift = (G / 0.55) * wet * dt;
            vel[p] -= lift * sx; vel[p + 1] += lift; vel[p + 2] -= lift * sz;
            // Moment of inertia of a cube: m * side^2 / 6
            const k = lift * (6 / (4 * HALF * HALF));
            spin[p] -= rz * k; spin[p + 2] += rx * k;
          }
        } else {
          const s = Math.min(Math.max((h - y + HALF) / (2 * HALF), 0), 1);
          under = s * s * (3 - 2 * s);
          const lift = (G / 0.32) * under * dt;
          vel[p] -= lift * sx; vel[p + 1] += lift; vel[p + 2] -= lift * sz;
        }
        if (under > 0) {
          const drag = Math.min(under * 2.6 * dt, 1), turn = 1 - Math.min(under * 2.2 * dt, 1);
          vel[p] -= vel[p] * drag; vel[p + 1] -= vel[p + 1] * drag * 1.6; vel[p + 2] -= vel[p + 2] * drag;
          spin[p] *= turn; spin[p + 1] *= turn; spin[p + 2] *= turn;
        }
      }
      const far = Math.hypot(x, z);
      if (far > reach) {
        const pull = ((far - reach) * 0.8 * dt) / far;
        vel[p] -= x * pull; vel[p + 2] -= z * pull;
      }
      pos[p] += vel[p] * dt; pos[p + 1] += vel[p + 1] * dt; pos[p + 2] += vel[p + 2] * dt;
      const wx = spin[p] * dt * 0.5, wy = spin[p + 1] * dt * 0.5, wz = spin[p + 2] * dt * 0.5;
      const nx = qx + wx * qw + wy * qz - wz * qy, ny = qy + wy * qw + wz * qx - wx * qz, nz = qz + wz * qw + wx * qy - wy * qx, nw = qw - wx * qx - wy * qy - wz * qz;
      const l = 1 / Math.sqrt(nx * nx + ny * ny + nz * nz + nw * nw);
      rot[q] = nx * l; rot[q + 1] = ny * l; rot[q + 2] = nz * l; rot[q + 3] = nw * l;
    }
    this.collide();
  }

  collide() {
    const { pos, vel, spin, kind, next, heads, count } = this;
    const cell = (v) => Math.floor(v / CELL);
    const slot = (x, y, z) => ((x * 73856093) ^ (y * 19349663) ^ (z * 83492791)) & 8191;
    heads.fill(-1);
    for (let i = 0; i < count; i++) {
      const p = i * 3, x = pos[p], y = pos[p + 1], z = pos[p + 2], r = kind[i] === BOX ? 0.80 : HALF;
      const cx = cell(x), cy = cell(y), cz = cell(z);
      for (let a = -1; a <= 1; a++) for (let b = -1; b <= 1; b++) for (let c = -1; c <= 1; c++) {
        for (let j = heads[slot(cx + a, cy + b, cz + c)]; j >= 0; j = next[j]) {
          const o = j * 3, dx = x - pos[o], dy = y - pos[o + 1], dz = z - pos[o + 2];
          // A slot can hold other cells: only this one counts, or a pair would collide twice.
          if (cell(pos[o]) !== cx + a || cell(pos[o + 1]) !== cy + b || cell(pos[o + 2]) !== cz + c) continue;
          const reach = r + (kind[j] === BOX ? 0.80 : HALF), d2 = dx * dx + dy * dy + dz * dz;
          if (d2 >= reach * reach || d2 < 1e-8) continue;
          const d = Math.sqrt(d2), nx = dx / d, ny = dy / d, nz = dz / d, push = Math.min((reach - d) * 0.2, 0.05);
          pos[p] += nx * push; pos[p + 1] += ny * push; pos[p + 2] += nz * push;
          pos[o] -= nx * push; pos[o + 1] -= ny * push; pos[o + 2] -= nz * push;
          const vx = vel[p] - vel[o], vy = vel[p + 1] - vel[o + 1], vz = vel[p + 2] - vel[o + 2], along = vx * nx + vy * ny + vz * nz;
          if (along >= 0) continue;
          const hit = -along * (along < -1.5 ? 0.68 : 0.5);
          vel[p] += nx * hit; vel[p + 1] += ny * hit; vel[p + 2] += nz * hit;
          vel[o] -= nx * hit; vel[o + 1] -= ny * hit; vel[o + 2] -= nz * hit;
          // The slide between both turns them.
          const kx = (ny * vz - nz * vy) * 0.12, ky = (nz * vx - nx * vz) * 0.12, kz = (nx * vy - ny * vx) * 0.12;
          spin[p] -= kx; spin[p + 1] -= ky; spin[p + 2] -= kz; spin[o] -= kx; spin[o + 1] -= ky; spin[o + 2] -= kz;
        }
      }
      const s = slot(cx, cy, cz);
      next[i] = heads[s]; heads[s] = i;
    }
  }
}

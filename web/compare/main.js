// The page: one world, two engines, one button. `?n=600` starts with that many objects.
import { World, BOX, BALL, MAX } from './scene.js';

const $ = (id) => document.getElementById(id), q = new URLSearchParams(location.search);
const NAMES = { wiel: 'Wiel', three: 'Three.js' }, number = new Intl.NumberFormat('es-AR');
const world = new World(), engines = {}, devices = {};
let now = q.get('engine') === 'three' ? 'three' : 'wiel', busy = true;

// Keeps the GPU device of each engine, to know when its work is done.
let opened = null;
const request = globalThis.GPUAdapter?.prototype.requestDevice;
if (request) GPUAdapter.prototype.requestDevice = async function (...a) { return (opened = await request.apply(this, a)); };

// ------------------------------------------------------------------ camera
const orbit = { turn: 0.55, tilt: 0.33, far: 38, target: [0, 0.5, 0] };
function view() {
  const { turn, tilt, far, target } = orbit;
  return { target, eye: [target[0] + Math.sin(turn) * Math.cos(tilt) * far, target[1] + Math.sin(tilt) * far, target[2] + Math.cos(turn) * Math.cos(tilt) * far] };
}
const fingers = new Map();
for (const canvas of document.querySelectorAll('canvas')) {
  canvas.addEventListener('pointerdown', (e) => { fingers.set(e.pointerId, e); canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointermove', (e) => {
    const old = fingers.get(e.pointerId);
    if (!old || busy) return;
    if (fingers.size === 2) {
      const other = [...fingers.values()].find((f) => f.pointerId !== e.pointerId), gap = (f) => Math.hypot(f.clientX - other.clientX, f.clientY - other.clientY);
      zoom(gap(old) / Math.max(gap(e), 1));
    } else {
      orbit.turn -= (e.clientX - old.clientX) * 0.005;
      orbit.tilt = Math.min(Math.max(orbit.tilt + (e.clientY - old.clientY) * 0.004, 0.14), 1.4);
    }
    fingers.set(e.pointerId, e);
  });
  for (const end of ['pointerup', 'pointercancel']) canvas.addEventListener(end, (e) => fingers.delete(e.pointerId));
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); if (!busy) zoom(Math.exp(e.deltaY * 0.001)); }, { passive: false });
}
const zoom = (k) => { orbit.far = Math.min(Math.max(orbit.far * k, 16), 110); };

// ------------------------------------------------------------------ engines
function show(name) {
  now = name;
  document.body.className = name;
  $('wiel').classList.toggle('off', name !== 'wiel'); $('three').classList.toggle('off', name !== 'three');
  $('name').textContent = NAMES[name];
  $('swap').textContent = `Cambiar a ${NAMES[name === 'wiel' ? 'three' : 'wiel']}`;
  fresh();
}
const buttons = (on) => document.querySelectorAll('button').forEach((b) => { b.disabled = !on; });

const actions = {
  swap: () => show(now === 'wiel' ? 'three' : 'wiel'),
  boxes: () => world.drop(BOX, 50), balls: () => world.drop(BALL, 50),
  many: () => world.drop(null, 1000),
  clear: () => world.clear(), measure,
};
for (const id in actions) $(id).onclick = () => { if (!busy) actions[id](); };
const keys = { Space: 'swap', KeyC: 'boxes', KeyP: 'balls', KeyL: 'many', KeyM: 'measure' };
addEventListener('keydown', (e) => {
  if (!keys[e.code] || e.repeat || e.ctrlKey || e.metaKey || e.altKey) return;
  e.preventDefault();
  if (!busy) actions[keys[e.code]]();
});
addEventListener('resize', () => { for (const e of Object.values(engines)) e.resize(); });

// ------------------------------------------------------------------ frames
let last = 0, shown = 0;
const meter = { frames: 0, since: 0, cpu: 0, sim: 0 };
function fresh() { Object.assign(meter, { frames: 0, since: performance.now(), cpu: 0, sim: 0 }); }
function tick(at) {
  requestAnimationFrame(tick);
  if (busy) { last = at; return; }
  const a = performance.now();
  world.advance(Math.max(at - last, 0) / 1000);
  last = at;
  const b = performance.now();
  engines[now].draw(world, view());
  const c = performance.now();
  meter.frames++; meter.sim += b - a; meter.cpu += c - b;
  if (c - meter.since > 500) {
    const s = engines[now].stats(), ms = (v) => `${(v / meter.frames).toFixed(1)} ms`;
    $('fps').textContent = Math.round((meter.frames * 1000) / (c - meter.since));
    $('cpu').textContent = ms(meter.cpu); $('sim').textContent = ms(meter.sim);
    $('things').textContent = number.format(world.count) + (world.count === MAX ? ' (máx.)' : '');
    $('triangles').textContent = number.format(s.triangles); $('draws').textContent = s.draws;
    fresh();
  }
}

// ------------------------------------------------------------------ measuring
/** Resolves when the GPU finished everything sent so far. */
const finished = (name) => devices[name].queue.onSubmittedWorkDone();
const median = (list) => list.sort((a, b) => a - b)[list.length >> 1];

/** Time per frame without the limit of the screen. Both draw the same moments, taking turns. */
async function measure() {
  busy = true; buttons(false);
  const start = world.save(), before = now, camera = view(), got = { wiel: { all: [], cpu: [] }, three: { all: [], cpu: [] } };
  const size = `${innerWidth} × ${innerHeight}`;
  $('note').hidden = false;
  for (let round = 0; round < 6; round++) {
    // A-B-B-A-A-B, so that a computer that heats up does not favor one of them.
    const name = [0, 3, 4].includes(round) ? 'wiel' : 'three';
    $('note').textContent = `Midiendo ${NAMES[name]} (${round + 1} de 6)…`;
    show(name); world.load(start);
    const until = performance.now() + 2600;
    // The first four waits warm up; a slow computer still gets four to measure.
    for (let k = 0; k < 8 || performance.now() < until; k++) {
      // Four frames per wait: a wait has a cost of its own.
      let cpu = 0; const began = performance.now(); let sim = 0;
      for (let f = 0; f < 4; f++) {
        const a = performance.now(); world.step(); const b = performance.now();
        engines[name].draw(world, camera);
        sim += b - a; cpu += performance.now() - b;
      }
      await finished(name);
      if (k >= 4) { got[name].all.push((performance.now() - began - sim) / 4); got[name].cpu.push(cpu / 4); }
    }
    await new Promise((r) => requestAnimationFrame(r));
  }
  world.load(start); show(before);
  const res = {};
  for (const n of ['wiel', 'three']) { engines[n].draw(world, camera); res[n] = { ms: median(got[n].all), cpu: median(got[n].cpu), ...engines[n].stats() }; }
  report(res, start.count, size);
  $('note').hidden = true; busy = false; buttons(true); fresh();
  return { count: start.count, size, ...res };
}

function report({ wiel: w, three: t }, count, size) {
  const f = (v) => v.toFixed(2), row = (label, a, b) => `<tr><th scope="row">${label}</th><td>${a}</td><td>${b}</td></tr>`;
  const quick = w.ms < t.ms ? 'wiel' : 'three', gap = (Math.max(w.ms, t.ms) / Math.min(w.ms, t.ms) - 1) * 100;
  $('result').innerHTML = `<h2>${gap < 5 ? 'Empate: menos de 5% de diferencia' : `${NAMES[quick]} es ${gap.toFixed(0)}% más rápido`}</h2>
    <table><thead><tr><th></th><th class="w">Wiel</th><th class="t">Three.js</th></tr></thead><tbody>
    ${row('Cuadro completo (ms)', f(w.ms), f(t.ms))}${row('FPS sin límite de pantalla', Math.round(1000 / w.ms), Math.round(1000 / t.ms))}
    ${row('CPU del motor (ms)', f(w.cpu), f(t.cpu))}${row('Triángulos', number.format(w.triangles), number.format(t.triangles))}${row('Llamadas de dibujo', w.draws, t.draws)}
    </tbody></table><p>${number.format(count)} objetos, ${size} píxeles. Mediana de tres turnos de cada motor, sin contar la física.</p>`;
  $('result').hidden = false;
}

// ------------------------------------------------------------------ start
try {
  if (!(await navigator.gpu?.requestAdapter())) throw new Error('Esta comparación necesita WebGPU. Probá con una versión actual de Chrome o Edge.');
  buttons(false);
  const n = Math.min(+(q.get('n') ?? 160), MAX);
  world.drop(null, n);
  const core = await import('../../target/wiel3d/core/webgpu/load.js');
  engines.wiel = await (await import('./wiel.js')).open($('wiel'), q.get('quality') ?? 'fast');
  devices.wiel = opened;
  engines.wiel.draw(world, view());
  $('note').textContent = 'Abriendo Three.js…';
  await new Promise((r) => setTimeout(r, 30));
  engines.three = await (await import('./three.js')).open($('three'), core.material_pixels);
  devices.three = opened;
  engines.three.draw(world, view());
  await Promise.all([finished('wiel'), finished('three')]);
  show(now);
  $('note').hidden = true; busy = false; buttons(true);
  requestAnimationFrame(tick);
  Object.assign(window, { compare: { world, engines, orbit, measure, show, ready: true } });
} catch (e) {
  console.error(e);
  $('note').textContent = e.message;
}

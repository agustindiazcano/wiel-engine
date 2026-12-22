// Sim-only engine: the shared WASM solver driven from JS exactly as both renderers drive it (no renderer created).
import init, { SimHandle } from './pkg_sim/wiel_sim.js';
export class SimEngine {
  async init(cfg) { if (!SimEngine.ready) { await init(); SimEngine.ready = true; } this.sim = new SimHandle(cfg.scene, cfg.preset, cfg.n, 1); }
  info() { return 'sim-only wasm (shared solver)'; }
  total_steps() { return this.sim.total_steps(); }
  plan_json() { return this.sim.plan_json(); }
  phases_json() { return this.sim.phases_json(); }
  step() { this.sim.step(); }
  simStats() { return this.sim.stats(); }
  dispose() { this.sim.free(); }
}

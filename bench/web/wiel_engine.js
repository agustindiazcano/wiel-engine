import init, { WielApp } from './pkg/wiel_bench.js';
import { gpuWait } from './fence.js';
export class WielEngine {
  async init(cfg) {
    if (!WielEngine.ready) { await init(); WielEngine.ready = true; }
    this.canvas = document.createElement('canvas');
    this.canvas.width = cfg.width; this.canvas.height = cfg.height;
    document.body.appendChild(this.canvas);
    const opts = (cfg.opts.includes('bloom') ? 1 : 0) | (cfg.opts.includes('shadows') ? 2 : 0) | (cfg.opts.includes('dirty_upload') ? 4 : 0) | (cfg.opts.includes('tight_shadow_cull') ? 8 : 0) | (cfg.opts.includes('shadow_cache') ? 16 : 0) | (cfg.opts.includes('nowater') ? 32 : 0);
    this.app = await WielApp.create(this.canvas, cfg.scene, cfg.preset, cfg.n, 1, opts);
    this.adapter = this.app.adapter();
  }
  info() { return this.adapter; }
  total_steps() { return this.app.total_steps(); }
  plan_json() { return this.app.plan_json(); }
  phases_json() { return this.app.phases_json(); }
  capture_step() { return this.app.capture_step(); }
  step() { this.app.step(); }
  record(n) { this.app.record(n); }
  useReplay(k) { this.app.use_replay(k); }
  render(cam, t) { return this.app.render(cam, t); }
  wait() { return gpuWait(); }
  simStats() { return this.app.sim_stats(); }
  dispose() { this.app.free(); this.canvas.remove(); }
}

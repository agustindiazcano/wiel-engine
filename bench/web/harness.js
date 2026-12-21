// Engine-agnostic measurement loop: IDENTICAL for Wiel (WASM/WebGPU) and Three.js. Engines implement:
//   init(cfg), plan(), capture_step(), step(), record(n), useReplay(k), render(cam,time)->[draws,shadow,visible,total,culled,tris,upload],
//   wait(), simStats()->[bodies,active,contacts], phases(), canvas, dispose()
export const now = () => performance.now();

function pctl(sorted, p) { return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))]; }

export async function runCase(makeEngine, cfg) {
  const rows = [];
  let lastAdapter = '';
  let ttff = null, createMs = null;
  const pageStart = performance.timeOrigin; // ms epoch of navigation start
  for (let run = 0; run < cfg.runs; run++) {
    const tc = now();
    const eng = await makeEngine();
    await eng.init(cfg);
    const total = eng.total_steps();
    const plan = JSON.parse(eng.plan_json());
    const phases = JSON.parse(eng.phases_json());
    if (cfg.mode === 'render') eng.record(total);
    if (run === 0) createMs = now() - tc;
    for (let step = 0; step < total; step++) {
      const [doRender, record, ph] = plan[step];
      const t0 = now();
      let simMs = 0;
      if (cfg.mode === 'render') eng.useReplay(step);
      else { eng.step(); simMs = now() - t0; }
      if (cfg.mode === 'sim') {
        const p = phases.find((q) => step >= q.start && step < q.end);
        const s = eng.simStats();
        rows.push({ run, step, phase: p ? p.name : 'warmup', sim_ms: simMs, submit_ms: 0, wait_ms: 0, frame_ms: simMs, draws: 0, shadow_draws: 0, visible: 0, culled: 0, triangles: 0, upload_bytes: 0, bodies: s[0], active: s[1], contacts: s[2] });
        continue;
      }
      if (!doRender) continue;
      const t1 = now();
      const st = eng.render(cfg.cam, step / 60);
      const submitMs = now() - t1;
      const t2 = now();
      await eng.wait();
      const waitMs = now() - t2;
      const frameMs = now() - t0;
      if (ttff === null) ttff = now() + performance.timeOrigin - pageStart; // first completed frame, ms since navigation start
      if (record) {
        const s = eng.simStats();
        rows.push({ run, step, phase: ph, sim_ms: simMs, submit_ms: submitMs, wait_ms: waitMs, frame_ms: frameMs, draws: st[0], shadow_draws: st[1], visible: st[2], culled: st[4], triangles: st[5], upload_bytes: st[6], bodies: s[0], active: s[1], contacts: s[2] });
      }
    }
    lastAdapter = eng.info();
    eng.dispose();
  }
  return { rows, ttff_ms: ttff, create_ms: createMs, adapter: lastAdapter };
}

export async function captureCase(makeEngine, cfg) {
  const eng = await makeEngine();
  await eng.init(cfg);
  const n = eng.capture_step();
  for (let i = 0; i < n; i++) eng.step();
  eng.render(cfg.cam, n / 60);
  await eng.wait();
  eng.render(cfg.cam, n / 60); // second pass: pipelines/shadow maps fully warm, identical state
  await eng.wait();
  const url = eng.canvas.toDataURL('image/png'); // same task as the render: WebGPU/WebGL canvas still valid
  eng.dispose();
  return url;
}

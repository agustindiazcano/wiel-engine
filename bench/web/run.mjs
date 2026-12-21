// Playwright runner. Usage: node run.mjs <engine> <scene> <n> <mode> <runs> <outbase> [opts] [cam] [preset]
// engine: wiel | three-webgpu | three-webgl2 ; mode: sim | render | full | shot
import { createRequire } from 'node:module';
const { chromium } = createRequire(import.meta.url)('playwright');
import fs from 'node:fs';
import { serve } from './server.mjs';

// Flag set that makes WebGPU swapchain textures work on the CPU-only SwiftShader Vulkan stack of this sandbox
// (found by bisection: ANGLE-over-Vulkan(SwiftShader) is required for the swapchain SharedImage backing).
export const CHROME_ARGS = ['--no-sandbox', '--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--use-angle=vulkan', '--use-vulkan=swiftshader', '--enable-features=Vulkan,WebGPU,DefaultANGLEVulkan,VulkanFromANGLE', '--use-webgpu-adapter=swiftshader'];
const [engine, scene, n, mode, runs, outBase, opts = 'bloom,shadows', cam = '0', preset = 'day'] = process.argv.slice(2);
const { srv, log, port } = await serve(0);
const url = `http://127.0.0.1:${srv.address().port}/bench.html?engine=${engine}&scene=${scene}&n=${n}&mode=${mode}&runs=${runs}&opts=${opts}&cam=${cam}&preset=${preset}`;
const browser = await chromium.launch({ headless: true, args: CHROME_ARGS });
const page = await browser.newPage({ viewport: { width: 700, height: 420 }, deviceScaleFactor: 1 });
page.on('console', (m) => { if (['error', 'warning'].includes(m.type())) console.error('[page]', m.type(), m.text().slice(0, 300)); });
page.on('pageerror', (e) => console.error('[pageerror]', e.message.slice(0, 400)));
await page.goto(url);
await page.waitForFunction('window.__ready === true', null, { timeout: 60000 });
const t0 = Date.now();
const res = await page.evaluate(() => window.__run());
const wall = (Date.now() - t0) / 1000;
if (res.error) { console.error('RUN ERROR', res.error); await browser.close(); srv.close(); process.exit(2); }
if (res.shot) {
  fs.writeFileSync(outBase, Buffer.from(res.shot.split(',')[1], 'base64'));
  console.log('shot', outBase);
} else {
  const header = 'engine,backend,scene,n,mode,opts,cam,run,step,phase,sim_ms,submit_ms,wait_ms,frame_ms,draws,shadow_draws,visible,culled,triangles,upload_bytes,bodies,active,contacts';
  const be = mode === 'sim' ? 'wasm-sim-only' : engine === 'wiel' ? 'webgpu-wasm' : engine === 'three-webgpu' ? 'webgpu' : 'webgl2';
  const lines = res.rows.map((r) => [engine, be, scene, n, mode, opts.replace(/,/g, '+'), cam, r.run, r.step, r.phase, r.sim_ms.toFixed(4), r.submit_ms.toFixed(4), r.wait_ms.toFixed(4), r.frame_ms.toFixed(4), r.draws, r.shadow_draws, r.visible, r.culled, r.triangles, r.upload_bytes, r.bodies, r.active, r.contacts].join(','));
  fs.writeFileSync(outBase + '.csv', [header, ...lines].join('\n') + '\n');
  const sizes = {};
  for (const l of log) sizes[l.url] = l;
  fs.writeFileSync(outBase + '.meta.json', JSON.stringify({ engine, scene, n, mode, opts, cam, preset, runs: +runs, wall_s: wall, ttff_ms: res.ttff_ms, create_ms: res.create_ms, adapter: res.adapter, browser: browser.version(), resources: Object.values(sizes) }, null, 1));
  console.log(`${engine} ${scene} ${n} ${mode}: ${res.rows.length} rows in ${wall.toFixed(1)}s, ttff ${res.ttff_ms?.toFixed?.(0)} ms`);
}
await browser.close();
srv.close();

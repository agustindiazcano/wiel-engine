// Opens the package in the Chrome of this computer and checks that it draws.
// `node web/build.mjs`, then `npm install --no-save playwright-core` and `node web/test/smoke.mjs`.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const server = spawn(process.execPath, [path.join(web, 'serve.mjs'), '8124'], { stdio: 'ignore' });
let failed = 0;
try {
  const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--enable-gpu', '--ignore-gpu-blocklist'] });
  for (const entry of ['index.js', 'slim.js']) for (const backend of ['webgpu', 'webgl']) for (const quality of ['fast', 'high']) {
    const page = await browser.newPage({ viewport: { width: 640, height: 360 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => m.type() === 'error' && !m.location().url.endsWith('/favicon.ico') && errors.push(`${m.text()} ${m.location().url}`));
    for (let i = 0; i < 20; i++) if (await page.goto('http://localhost:8124/web/npm/package.json').then(() => true, () => new Promise((r) => setTimeout(r, 200)))) break;
    const result = await page.evaluate(async ({ entry, backend, quality }) => {
      document.body.innerHTML = '<canvas id="c" style="position:fixed;inset:0;width:100%;height:100%"></canvas>';
      const began = performance.now();
      const { createScene } = await import(`/target/wiel3d/${entry}`);
      const scene = await createScene('#c', { backend, quality });
      scene.render(0); // nothing in it yet
      const boxes = scene.add(scene.box({ bevel: 0.05, material: 'wood' }), { count: 300 });
      for (let i = 0; i < 300; i++) boxes.set(i, { position: [i % 20 - 10, 0, Math.floor(i / 20) - 7], rotation: [0, i, 0], scale: 0.7 });
      scene.add(scene.plane({ size: 200, material: 'water' }), { position: [0, -1, 0] });
      scene.add(scene.terrain({ size: 60, height: () => -0.5 }), { static: true });
      scene.lights.push({ position: [0, 3, 0], color: '#ffaa55' });
      scene.puff({ position: [0, 2, 0], heat: 0.8 });
      scene.render(1);
      const first = Math.round(performance.now() - began), full = scene.stats.drawn;
      boxes.count = 10; scene.render(2);
      const fewer = scene.stats.drawn;
      boxes.remove(); scene.render(3);
      const none = scene.stats.drawn;
      scene.dispose();
      return { first, full, fewer, none };
    }, { entry, backend, quality }).catch((e) => ({ error: String(e).slice(0, 400) }));
    const shape = result.full > 150 && result.fewer < result.full && result.none < result.fewer;
    const ok = shape && !errors.length;
    failed += !ok;
    console.log(ok ? 'ok  ' : 'FAIL', entry, backend, quality, JSON.stringify(result), errors.slice(0, 2).join(' | '));
    await page.close();
  }
  await browser.close();
} finally {
  server.kill();
}
process.exit(failed ? 1 : 0);

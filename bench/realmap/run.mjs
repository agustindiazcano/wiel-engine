// Engine vs Three.js on one exported frame of the real map, on the real GPU. See README.md.
//   node run.mjs WORK_DIR [ROUNDS] [ENGINE_EXE]      WORK_DIR holds node_modules (three, playwright-core)
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url)), REPO = path.resolve(HERE, '../..');
const WORK = path.resolve(process.argv[2]), ROUNDS = +(process.argv[3] || 5);
const EXE = path.resolve(process.argv[4] || path.join(REPO, 'target/release/toaster_engine.exe'));
const { chromium } = createRequire(path.join(WORK, 'x.js'))('playwright-core');
const SIZE = '1920x1009', CAM = [14, 13, 24, 0, 1, 0], SECONDS = 6;
const SETUP = `map earth\ngfx toaster\ntod day\nallies 0\nhud off\nwait 1\nfreeze on\nomit characters creatures\ncam pose ${CAM.join(' ')}\nframes 30\n`;

function engine(tail, ...args) {
  const script = path.join(WORK, 'engine.txt');
  fs.writeFileSync(script, SETUP + tail + '\nquit\n');
  const r = spawnSync(EXE, ['--script', script, '--size', SIZE, ...args], { encoding: 'utf8', timeout: 60000 });
  return r.stdout;
}
const num = (s, k) => +(s.match(new RegExp(k + '=([\\d.]+)'))?.[1] ?? NaN);

const types = { '.js': 'text/javascript', '.html': 'text/html', '.json': 'application/json' };
const srv = http.createServer((q, r) => {
  const p = decodeURIComponent(q.url.split('?')[0]);
  const root = /^\/(scene|node_modules)\//.test(p) ? WORK : p.startsWith('/shaders/') ? path.join(REPO, 'src/engine') : HERE;
  const f = path.join(root, p === '/' ? 'index.html' : p);
  if (!f.startsWith(root) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': types[path.extname(f)] || 'application/octet-stream' });
  fs.createReadStream(f).pipe(r);
});
await new Promise((k) => srv.listen(0, '127.0.0.1', k));

async function three(mode, shot) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'realmap-'));
  const b = await chromium.launchPersistentContext(dir, { channel: 'chrome', headless: false, viewport: null, args: ['--kiosk', '--no-first-run', '--disable-frame-rate-limit', '--disable-gpu-vsync'] });
  const p = b.pages()[0] ?? (await b.newPage());
  p.on('pageerror', (e) => console.log('[page]', e.message.slice(0, 500)));
  await p.goto(`http://127.0.0.1:${srv.address().port}/?mode=${mode}&cam=${CAM}`);
  await p.waitForFunction('window.__ready === true', null, { timeout: 45000 });
  const adapter = await p.evaluate('window.__adapter');
  const r = await p.evaluate(`window.__run(${SECONDS}, false)`);
  if (shot) await p.screenshot({ path: path.join(WORK, `three_${mode}.png`) });
  await b.close();
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  const s = [...r.ms].sort((x, y) => x - y), c = [...r.cpu].sort((x, y) => x - y);
  return { fps: r.fps, p50: s[s.length >> 1], p99: s[Math.floor(s.length * 0.99)], cpu: c[c.length >> 1], adapter };
}

console.log(engine(`dumpscene ${WORK}/scene\nframes 2\nscreenshot ${WORK}/engine.png\nframes 2\nstats`, '--headless').match(/\[renderer\].*|.*stats fps.*/g)?.join('\n'));
const cases = {
  engine: () => {
    const o = engine(`bench ${SECONDS}`, '--novsync');
    return { fps: num(o, 'avg_fps'), p50: num(o, 'p50_ms'), p99: num(o, 'p99_ms'), cpu: num(o, 'cpu_render_submit_ms') };
  },
  'three-tuned': () => three('tuned', true),
  'three-typical': () => three('typical', true),
};
const names = Object.keys(cases), rows = [];
for (let i = 0; i < ROUNDS; i++) {
  for (let k = 0; k < names.length; k++) {
    const name = names[(i + k) % names.length];
    const r = await cases[name]();
    rows.push({ round: i, name, ...r });
    console.log(i, name.padEnd(14), `fps ${r.fps.toFixed(1)}  p50 ${r.p50.toFixed(2)}  p99 ${r.p99.toFixed(1)}  cpu ${r.cpu.toFixed(2)}  ${r.adapter ?? ''}`);
  }
}
const med = (a) => a.sort((x, y) => x - y)[a.length >> 1];
console.log('\nmedian of rounds');
for (const n of names) {
  const of = (k) => rows.filter((r) => r.name === n).map((r) => r[k]);
  const f = of('fps');
  console.log(n.padEnd(14), `fps ${med(f).toFixed(1)} (${Math.min(...f).toFixed(1)}-${Math.max(...f).toFixed(1)})  p50 ${med(of('p50')).toFixed(2)}  p99 ${med(of('p99')).toFixed(1)}  cpu ${med(of('cpu')).toFixed(2)}`);
}
fs.writeFileSync(path.join(WORK, 'results.json'), JSON.stringify(rows, null, 1));
srv.close();

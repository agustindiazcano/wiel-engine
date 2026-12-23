// Builds the npm package: `node web/build.mjs` leaves it in target/wiel3d and packs target/wiel3d-<version>.tgz.
// `--skip-wasm` reuses the last compiled core.
import { execSync } from 'node:child_process';
import { gzipSync } from 'node:zlib';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const web = path.dirname(fileURLToPath(import.meta.url)), root = path.dirname(web);
const pkg = path.join(root, 'target/wiel3d-pkg'), out = path.join(root, 'target/wiel3d');
if (!process.argv.includes('--skip-wasm')) {
  // Flags of the native build, like target-cpu, make no sense here.
  for (const [name, features] of [['webgpu', ''], ['webgl', '-- --features webgl']]) {
    execSync(`wasm-pack build --release --target web --out-dir "${path.join(pkg, name)}" --out-name wiel3d ${features}`, { cwd: web, stdio: 'inherit', env: { ...process.env, RUSTFLAGS: '' } });
  }
}
fs.rmSync(out, { recursive: true, force: true });
const own = /module_or_path = new URL\('wiel3d_bg\.wasm', import\.meta\.url\);/;
const sizes = {};
const gz = (data) => gzipSync(data, { level: 9 }).length;
for (const name of ['webgpu', 'webgl']) {
  const dir = path.join(out, 'core', name);
  fs.mkdirSync(dir, { recursive: true });
  // The glue looks for the .wasm by itself; bundlers would then ship it twice.
  const glue = fs.readFileSync(path.join(pkg, name, 'wiel3d.js'), 'utf8');
  if (!own.test(glue)) throw new Error('the glue of wasm-bindgen changed: review build.mjs');
  const quiet = glue.replace(own, "throw new Error('wiel3d: the core was not given');");
  fs.writeFileSync(path.join(dir, 'wiel3d.js'), quiet);
  const wasm = fs.readFileSync(path.join(pkg, name, 'wiel3d_bg.wasm')), packed = gzipSync(wasm, { level: 9 });
  fs.writeFileSync(path.join(dir, 'wiel3d_bg.wasm'), wasm);
  const loader = (body) => `import init, { open, material_pixels } from './wiel3d.js';\n${body}\nlet once;\nexport const load = () => (once ??= source().then((bytes) => init({ module_or_path: bytes })));\nexport { open, material_pixels };\n`;
  const inline = loader(`// The core travels inside this file, compressed, so it works with any bundler and without one.
const DATA = '${packed.toString('base64')}';
const source = async () => {
  const zipped = Uint8Array.from(atob(DATA), (c) => c.charCodeAt(0));
  return new Response(new Blob([zipped]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
};`);
  const linked = loader(`// The core is a separate file, for bundlers that follow \`new URL\`.
const source = async () => new URL('./wiel3d_bg.wasm', import.meta.url);`);
  fs.writeFileSync(path.join(dir, 'load.js'), inline);
  fs.writeFileSync(path.join(dir, 'load-url.js'), linked);
  sizes[name] = [gz(quiet) + gz(inline), gz(quiet) + gz(linked) + packed.length, wasm.length];
}

const index = fs.readFileSync(path.join(web, 'npm/index.js'), 'utf8');
fs.writeFileSync(path.join(out, 'index.js'), index);
fs.writeFileSync(path.join(out, 'slim.js'), index.replaceAll('/load.js', '/load-url.js'));
for (const f of ['index.d.ts', 'package.json', 'README.md']) fs.copyFileSync(path.join(web, 'npm', f), path.join(out, f));
fs.copyFileSync(path.join(root, 'LICENSE'), path.join(out, 'LICENSE'));

const { version } = JSON.parse(fs.readFileSync(path.join(out, 'package.json'), 'utf8'));
const cargo = fs.readFileSync(path.join(web, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m)[1];
if (version !== cargo) throw new Error(`package.json says ${version} and Cargo.toml ${cargo}`);
execSync(`npm pack --silent --pack-destination "${path.join(root, 'target')}"`, { cwd: out, stdio: 'inherit' });
const kb = (n) => `${(n / 1024).toFixed(0)} KB`;
const api = gz(index);
console.log(`wiel3d ${version}, download in gzip:`);
for (const [name, [full, slim, raw]] of Object.entries(sizes)) console.log(`  ${name}: ${kb(api + full)}, slim ${kb(api + slim)} (core ${kb(raw)} unpacked)`);

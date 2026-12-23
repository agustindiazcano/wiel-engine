// Serves the pages of this folder: `node web/serve.mjs [port] [page]`, then open the address it prints.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const port = +(process.argv[2] ?? 8080), page = process.argv[3] ?? '/web/examples/';
http.createServer((q, r) => {
  let file = path.join(root, decodeURIComponent(q.url.split('?')[0]));
  if (!file.startsWith(root + path.sep)) { r.writeHead(403); return r.end(); }
  if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, 'index.html');
  if (!fs.existsSync(file)) { r.writeHead(404); return r.end('not found'); }
  r.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-store' });
  fs.createReadStream(file).pipe(r);
}).listen(port, '127.0.0.1', () => console.log(`http://localhost:${port}${page}`));

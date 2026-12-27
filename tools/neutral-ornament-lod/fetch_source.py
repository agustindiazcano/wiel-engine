"""Fetch only the pinned CC0 public source fixtures; preserve the manifest."""
from pathlib import Path
import hashlib, json, urllib.request, concurrent.futures, os, tempfile

P=Path(__file__).resolve().parent; S=P/'source'
PINNED=json.loads((S/'source-manifest.json').read_text())['files']
EXPECTED={'lion_head_2k.gltf','lion_head.bin','textures/lion_head_nor_gl_2k.jpg','textures/lion_head_diff_2k.jpg','textures/lion_head_arm_2k.jpg'}
if set(PINNED)!=EXPECTED: raise ValueError('unexpected source files')

def matches(data,record):
    return len(data)==record['bytes'] and hashlib.md5(data).hexdigest()==record['md5'] and hashlib.sha256(data).hexdigest()==record['sha256']

def get(item):
    name,record=item; target=(S/name).resolve()
    if not target.is_relative_to(S.resolve()): raise ValueError('source path escapes root')
    url=record['url']
    if not url.startswith('https://dl.polyhaven.org/file/ph-assets/'): raise ValueError('unexpected source origin')
    if target.is_file() and matches(target.read_bytes(),record): return name
    target.parent.mkdir(parents=True,exist_ok=True)
    with urllib.request.urlopen(url,timeout=45) as response:
        data=response.read(record['bytes']+1)
    if not matches(data,record): raise ValueError(f'source hash/length mismatch: {name}')
    with tempfile.NamedTemporaryFile(dir=target.parent,delete=False) as f:
        tmp=Path(f.name);f.write(data)
    try: os.replace(tmp,target)
    finally: tmp.unlink(missing_ok=True)
    return name

if __name__=='__main__':
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
        for name in ex.map(get,PINNED.items()):print('verified',name,flush=True)

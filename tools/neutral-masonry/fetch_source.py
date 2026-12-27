"""Fetch the public CC0 source maps, with pinned observed SHA-256."""
import hashlib, urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parent
EXPECTED={
 'diff':'8adfc8febcd3cc054f142fccd9b994bbf70ba11a82add29e4cc73e45b279dbdd',
 'disp':'2f5a5593ef0616d3457891a10919c98b83247e1e68291612eaaf9abc4b99aa61',
 'nor_gl':'64a6d3a64c36caa251e1982347e48ec8938109a2728e7fe9b5756fd38699c11b',
 'rough':'ab2b9b2c8b0ae6819b091a187cf3f21a754d13128d016d8ec840b7400dc6ff0c',
}
BASE='https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/slumped_mortar_brick/'
if __name__=='__main__':
 (ROOT/'source').mkdir(exist_ok=True);(ROOT/'results').mkdir(exist_ok=True)
 for kind,sha in EXPECTED.items():
  dst=ROOT/'source'/f'{kind}.jpg'
  if dst.exists():data=dst.read_bytes()
  else:
   url=BASE+f'slumped_mortar_brick_{kind}_1k.jpg'
   with urllib.request.urlopen(url,timeout=60) as r:data=r.read(8*1024*1024+1)
  if len(data)>8*1024*1024 or hashlib.sha256(data).hexdigest()!=sha:raise RuntimeError(f'Unpinned material bytes: {kind}')
  if not dst.exists():
   tmp=dst.with_suffix('.tmp');tmp.write_bytes(data);tmp.replace(dst)
  print(kind,sha)

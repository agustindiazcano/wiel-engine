"""Fetch only the two documented public CC0 Roof09 assets, with exact SHA pins."""
import hashlib,json,os,tempfile,urllib.request
from pathlib import Path
P=Path(__file__).resolve().parent.parent
manifest=json.loads((P/'source/texture-manifest.json').read_text())
for k in ('diff','rough'):
    url=f'https://dl.polyhaven.org/file/ph-assets/Textures/jpg/4k/roof_09/roof_09_{k}_4k.jpg'
    sha={'diff':'a6171897fe39105d29fcd8478e8e16bd2562f9125e04b62aafcaa0392cf58968','rough':'766adf51e5952bf008902cc1a16d626f3b9253b6ddc5b54eb6cfc0610432ea77'}[k]
    if manifest['download_urls'][k]!=url or manifest['source_sha256'][k]!=sha:raise ValueError('Unexpected source identity')
    dst=P/'source'/f'roof_09_{k}_4k.jpg'
    if dst.exists():
        data=dst.read_bytes()
    else:
        with urllib.request.urlopen(url,timeout=60) as res:data=res.read(12*1024*1024+1)
    if len(data)>12*1024*1024 or hashlib.sha256(data).hexdigest()!=sha:raise RuntimeError(f'Source {k} hash mismatch')
    if not dst.exists():
        try:
            with tempfile.NamedTemporaryFile(dir=dst.parent,prefix='.roof-',delete=False) as tmp:
                tmp.write(data);tmp.flush();os.fsync(tmp.fileno());name=tmp.name
            os.replace(name,dst)
        finally:
            if 'name' in locals() and Path(name).exists():Path(name).unlink()
    print(k,sha)

"""Optional coefficient-domain JPEG entropy recode; reject changed decoded pixels.
External jpegtran from libjpeg-turbo, Pillow only for independent pixel check.
No quality/resampling operation. Source remains untouched.
"""
from __future__ import annotations
import argparse, hashlib, json, subprocess, tempfile, time
from pathlib import Path
from PIL import Image


def optimize(source: Path, destination: Path, jpegtran: Path, progressive: bool) -> dict:
    source, destination = source.resolve(), destination.resolve()
    if source == destination:
        raise ValueError('must preserve original source')
    if destination.exists():
        raise FileExistsError(destination)
    jpegtran=jpegtran.resolve()
    destination.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as td:
        tmp=Path(td)/'candidate.jpg'
        t=time.perf_counter()
        subprocess.run([str(jpegtran),'-copy','all','-optimize',*(['-progressive'] if progressive else []),'-outfile',str(tmp),str(source)],check=True,timeout=90)
        dt=time.perf_counter()-t
        with Image.open(source) as a, Image.open(tmp) as b:
            if a.format!='JPEG' or b.format!='JPEG' or a.size!=b.size or a.mode!=b.mode or a.tobytes()!=b.tobytes():
                raise ValueError('decoded image changed')
            for tag in ('exif','icc_profile','dpi','adobe_transform'):
                if a.info.get(tag)!=b.info.get(tag):
                    raise ValueError(f'metadata changed: {tag}')
        before, after=source.stat().st_size,tmp.stat().st_size
        if after>=before:
            raise ValueError('no savings')
        result={'source':source.name,'source_bytes':before,'output_bytes':after,'progressive':progressive,'exact_decoded_pixels':True,'checked_metadata_equal':True,'wall_s':dt,'source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'output_sha256':hashlib.sha256(tmp.read_bytes()).hexdigest()}
        tmp.rename(destination)
        return result

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('source',type=Path);p.add_argument('destination',type=Path);p.add_argument('--jpegtran',type=Path,required=True);p.add_argument('--progressive',action='store_true');a=p.parse_args();print(json.dumps(optimize(a.source,a.destination,a.jpegtran,a.progressive),indent=2))

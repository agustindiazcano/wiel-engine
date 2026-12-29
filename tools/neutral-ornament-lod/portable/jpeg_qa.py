"""Compare decoded RGB bytes using FFmpeg as independent JPEG decoder."""
import argparse, hashlib, json, subprocess
from pathlib import Path

def verify(source: Path, optimized: Path):
    def decode(path):
        return subprocess.check_output(['ffmpeg','-v','error','-threads','1','-i',str(path),'-frames:v','1','-f','rawvideo','-pix_fmt','rgb24','-'])
    a,b=decode(source),decode(optimized)
    if len(a)!=len(b) or a!=b: raise ValueError('decoded RGB changed')
    return {'source':source.name,'source_bytes':source.stat().st_size,'optimized_bytes':optimized.stat().st_size,'decoded_rgb_bytes':len(a),'decoded_sha256':hashlib.sha256(a).hexdigest(),'exact':True}
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('source',type=Path);p.add_argument('optimized',type=Path);a=p.parse_args();print(json.dumps(verify(a.source,a.optimized),indent=2))

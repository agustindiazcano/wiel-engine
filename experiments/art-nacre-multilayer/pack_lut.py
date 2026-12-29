"""Pack linear RGB PFM grid into an aligned RGBA16Float payload; offline only.
The PFM row 0 is the low-thickness row; shader coordinate transform is explicit.
"""
import argparse,hashlib,json,math,struct
from pathlib import Path

def pack(path:Path):
    with path.open('rb') as f:
        if f.readline().strip()!=b'PF':raise ValueError('RGB PFM required')
        w,h=map(int,f.readline().split())
        if not(2<=w<=1024 and 2<=h<=1024) or f.readline().strip()!=b'-1.0':raise ValueError('bounded little-endian PFM required')
        data=f.read();expected=w*h*12
        if len(data)!=expected:raise ValueError('unexpected PFM size')
    colors=[];max_error=0.
    for r,g,b in struct.iter_unpack('<fff',data):
        if any(not math.isfinite(x) or not 0<=x<=1 for x in (r,g,b)):raise ValueError('invalid clamped linear RGB')
        rgba=struct.pack('<eeee',r,g,b,1.)
        max_error=max(max_error,*[abs(x-y) for x,y in zip((r,g,b),struct.unpack('<eeee',rgba))]);colors.append(rgba)
    # A portable aligned copy layout, not an allocated GPU texture.
    raw=b''.join(colors);row=w*8;stride=(row+255)//256*256
    packed=b''.join(raw[y*row:(y+1)*row]+bytes(stride-row) for y in range(h))
    meta={'width':w,'height':h,'format':'rgba16float','row_bytes':row,'aligned_bytes_per_row':stride,'row0':'tablet=300 nm','cosine_range':[0.,1.],'tablet_range_nm':[300.,450.],'sampler':'linear, clamp-to-edge; texel center u=(0.5+cos*(w-1))/w and v=(0.5+normalized_tablet*(h-1))/h','bytes':len(packed),'source_sha256':hashlib.sha256(data).hexdigest(),'sha256':hashlib.sha256(packed).hexdigest(),'max_abs_half_quantization':max_error}
    return packed,meta

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('pfm',type=Path);p.add_argument('output',type=Path);a=p.parse_args();d,m=pack(a.pfm)
    if a.output.exists() or a.output.with_suffix('.json').exists():raise SystemExit('refusing overwrite')
    a.output.write_bytes(d);a.output.with_suffix('.json').write_text(json.dumps(m,indent=2)+'\n');print(json.dumps(m,indent=2))

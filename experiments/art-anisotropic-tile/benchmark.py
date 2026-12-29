from filtering import *
from experiment import make_tile,camera_map
import numpy as np,time,statistics,json
from pathlib import Path
p=Path('/tmp/wiel-anisotropic-tile-proof');levels=mip_chain(make_tile());_,_,uv,dx,dy,*_=camera_map(600,360,.015)
a,n=anisotropic(levels,uv,dx,dy);b,q=anisotropic_grouped(levels,uv,dx,dy)
r={'max_abs_difference':float(np.max(abs(a-b))),'tap_counts_equal':bool(np.array_equal(n,q)),'timings':[]}
for i in range(7):
 times={}
 for method in ([anisotropic,anisotropic_grouped] if i%2==0 else [anisotropic_grouped,anisotropic]):
  t=time.perf_counter();method(levels,uv,dx,dy);times[method.__name__]=time.perf_counter()-t
 r['timings'].append(times)
r['old_median_s']=statistics.median(v['anisotropic'] for v in r['timings']);r['grouped_median_s']=statistics.median(v['anisotropic_grouped'] for v in r['timings']);r['speedup']=r['old_median_s']/r['grouped_median_s']
(p/'benchmark.json').write_text(json.dumps(r,indent=2));print(r)

import math,json,time,random,statistics
from pathlib import Path
from dataclasses import asdict
import numpy as np
from packing import *
p=Path('/tmp/wiel-pebble-distribution-proof');p.mkdir(exist_ok=True)
seed=3721;rs=random.Random(44);radii=tuple(sorted([rs.uniform(.028,.044) for _ in range(96)],reverse=True));W=1.18;H=.82;gap=.006
a=iid(radii,W,H,seed);b,stat=pack(radii,W,H,gap,seed);c,slow=pack(radii,W,H,gap,seed,grid=False);assert b==c
def score(items):
 x=np.array([[v.x,v.y] for v in items]);r=np.array([v.radius for v in items]);d=np.linalg.norm(x[:,None]-x[None,:],axis=2);clear=d-r[:,None]-r[None,:];mask=np.triu(np.ones_like(d,dtype=bool),1);nearest=np.min(np.where(np.eye(len(x),dtype=bool),np.inf,d),axis=1)
 # Boundary-aware empty areas: nearest disk edge distances on regular test set.
 yy,xx=np.mgrid[0:H:120j,0:W:172j];pts=np.column_stack([xx.ravel(),yy.ravel()]);dist=np.min(np.linalg.norm(pts[:,None]-x[None,:],axis=2)-r,axis=1)
 return {'overlap_pairs':int(np.count_nonzero(clear[mask]<0)),'min_clearance_m':float(clear[mask].min()),'nearest_cv':float(nearest.std()/nearest.mean()),'empty_space_p95_m':float(np.percentile(np.maximum(dist,0),95))}
# More demanding held-out equivalent benchmark at unchanged coverage (~48%).
rng=random.Random(91);r2=tuple(sorted([rng.uniform(.012,.02) for _ in range(1250)],reverse=True));T1=[];T2=[];ref=None
for i in range(7):
 for mode in ([False,True] if i%2==0 else [True,False]):
  t=time.perf_counter();res,metrics=pack(r2,1.9,1.5,.002,91,grid=mode,tries=8000);dt=time.perf_counter()-t
  if mode:T2.append(dt);fast_big=metrics
  else:T1.append(dt);slow_big=metrics
  if ref is None:ref=res
  assert res==ref
out={'count':len(a),'size':[W,H],'gap':gap,'radii':radii,'iid':score(a),'packed':score(b),'identical_naive':b==c,'small_fast':stat,'small_slow':slow,'benchmark_count':len(r2),'benchmark_fast':fast_big,'benchmark_slow':slow_big,'median_naive_s':statistics.median(T1),'median_grid_s':statistics.median(T2),'speedup':statistics.median(T1)/statistics.median(T2),'sets':{'iid':[asdict(v) for v in a],'packed':[asdict(v) for v in b]}}
(p/'states.json').write_text(json.dumps(out,indent=2));print({k:v for k,v in out.items() if k not in ('radii','sets')},flush=True)

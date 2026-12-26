"""Single-thread CPU lookup vs fresh quadrature. No GPU/FPS claim."""
import numpy as np,time,json
from fabric_sheen import *
t=load_table('table.npz');rng=np.random.default_rng(98731);n=96;r=rng.uniform(.1,1,n);v=rng.uniform(.001,1,n);l=rng.uniform(.001,1,n);c=rng.uniform(-1,1,n)
def timed(fn):
 fn();ts=[]
 for i in range(5):
  a=time.perf_counter();y=fn();ts.append(time.perf_counter()-a)
 return y,ts
res={}
for label,exact,approx in [
 ('varying_roughness',lambda:np.array([sheen_brdf(a,b,d,e) for a,b,d,e in zip(r,l,v,c)]),lambda:sheen_brdf(r,l,v,c,table=t)),
 ('fixed_roughness',lambda:sheen_brdf(.347,l,v,c),lambda:sheen_brdf(.347,l,v,c,table=t)),
 ('albedo_varying',lambda:np.array([sheen_directional_albedo(a,b) for a,b in zip(r,v)]),lambda:t.lookup(r,v)[1])]:
 a,ta=timed(exact);b,tb=timed(approx);res[label]={'exact_seconds':ta,'lookup_seconds':tb,'median_speedup':float(np.median(ta)/np.median(tb)),'relL2':float(np.linalg.norm(a-b)/np.linalg.norm(a)),'max_abs':float(np.max(abs(a-b)))}
res['table_bytes']=sum(x.nbytes for x in (t.roughness,t.mu,t.projected,t.specular,t.specular_average));open('benchmark.json','w').write(json.dumps(res,indent=2))
print(json.dumps(res,indent=2))

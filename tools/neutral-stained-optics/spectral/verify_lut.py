from pathlib import Path
import json,time
import numpy as np
from stained_lut import load_cie,profiles,slab,integrate_xyz,create_lut,lookup,lab

def main(source):
 wl,w=load_cie(source);white=w.sum(axis=1);rng=np.random.default_rng(2107)
 # held-out random pairs + deliberately stress endpoints and near grazing.
 d=np.r_[rng.uniform(.5,8,32768),np.repeat(np.linspace(.5,8,65),65)]
 c=np.r_[rng.uniform(0,1,32768),np.tile(np.r_[0.,np.geomspace(1e-7,1,64)],65)]
 results={'seed':2107,'uniform_random_pairs':32768,'stress_pairs':4225,'profiles':{}}
 for name,depth in profiles(wl).items():
  t=time.perf_counter();ref=integrate_xyz(depth,d,c,w);direct=time.perf_counter()-t
  rec={}
  for warp in (False,True):
   t=time.perf_counter();tab=create_lut(depth,w,65,129,warp=warp);tab=(tab[0].astype('float32'),*tab[1:]);build=time.perf_counter()-t
   times=[]
   for _ in range(7):
    t=time.perf_counter();q=lookup(tab,d,c);times.append(time.perf_counter()-t)
   t_err=np.linalg.norm(lab(q[:,0],white)-lab(ref[:,0],white),axis=-1);r_err=np.linalg.norm(lab(q[:,1],white)-lab(ref[:,1],white),axis=-1)
   med=float(np.median(times));rec['warped' if warp else 'uniform']={'bytes':tab[0].nbytes,'build_s':build,'direct_s':direct,'median_lookup_s':med,'speedup_direct_vs_lookup':direct/med,'break_even_queries_estimate':build/(direct-med)*len(d),'T_deltaE76_p95_random':np.quantile(t_err[:32768],.95,axis=0).tolist(),'T_deltaE76_max_all':t_err.max(axis=0).tolist(),'T_deltaE76_max_stress':t_err[32768:].max(axis=0).tolist(),'R_deltaE76_max_all':r_err.max(axis=0).tolist(),'XYZ_max_abs_error':float(np.max(np.abs(q-ref))),'XYZ_energy_closure_max_abs':float(np.max(np.abs(q.sum(axis=1)-white))),'XYZ_min':float(q.min())}
  results['profiles'][name]=rec
  print(name,rec['warped']['T_deltaE76_max_all'],flush=True)
 return results
if __name__=='__main__':
 import argparse
 p=argparse.ArgumentParser();p.add_argument('src',type=Path);p.add_argument('out',type=Path);a=p.parse_args();a.out.write_text(json.dumps(main(a.src),indent=2)+'\n')

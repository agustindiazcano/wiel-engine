"""Reproduce actual normal-map NDF fits with authored and stress roughness."""
from pathlib import Path
import argparse,json,time
from PIL import Image
import numpy as np
from slope_moments import slopes,moments,mips,gaussian_ndf,dense_ndf,mean_only

def fit_case(normal,roughness,stress=None,npatch=8):
 s=slopes(np.asarray(Image.open(normal).convert('RGB')))
 a=np.maximum(.02,(np.asarray(Image.open(roughness).convert('L'),dtype=float)/255)**2) if stress is None else np.full(s.shape[:2],stress)
 if a.shape!=s.shape[:2]: raise ValueError('map dimensions mismatch')
 q=np.stack(np.meshgrid(np.linspace(-2,2,41),np.linspace(-2,2,41)),axis=-1).reshape(-1,2)
 result={'shape':s.shape[:2],'alpha_range':[float(a.min()),float(a.max())],'alpha_mean':float(a.mean()),'slope_std':s.std((0,1)).tolist(),'patches':{}}
 for b in (16,64):
  rng=np.random.default_rng(741);errors=[];dense_t=[];fit_t=[]
  for _ in range(npatch):
   i=rng.integers(0,s.shape[0]-b);j=rng.integers(0,s.shape[1]-b)
   ss=s[i:i+b,j:j+b];aa=a[i:i+b,j:j+b];raw=moments(ss,aa).mean((0,1));t=time.perf_counter();ref=dense_ndf(ss,aa.ravel(),q);dense_t.append(time.perf_counter()-t)
   t=time.perf_counter();full=gaussian_ndf(raw,q);fit_t.append(time.perf_counter()-t)
   variants=(gaussian_ndf(mean_only(ss,aa),q),gaussian_ndf(raw,q,diagonal=True),full)
   errors.append([float(np.linalg.norm(v-ref)/np.linalg.norm(ref)) for v in variants])
  result['patches'][str(b)]={'mean_rel_l2':np.mean(errors,axis=0).tolist(),'max_rel_l2':np.max(errors,axis=0).tolist(),'dense_median_ms':1000*float(np.median(dense_t)),'fit_median_ms':1000*float(np.median(fit_t))}
 if stress is None:
  t=time.perf_counter();p=mips(moments(s,a));result['mip_ms']=(time.perf_counter()-t)*1000;result['mip_f32_bytes']=sum(x.size*4 for x in p);result['mip_mean_drift']=max(float(np.max(np.abs(x.mean((0,1))-p[0].mean((0,1))))) for x in p)
 return result
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--holdout-textile',type=Path);args=p.parse_args()
 cases={}
 for n in ('white_plaster_02','beige_wall_002'):
  cases[n]=(args.source/f'{n}_nor_gl_1k.jpg',args.source/f'{n}_rough_1k.jpg')
 if args.holdout_textile:cases['poly_wool_herringbone']=(args.holdout_textile/'poly_wool_herringbone_nor_gl_1k.jpg',args.holdout_textile/'poly_wool_herringbone_rough_1k.jpg')
 output={}
 for k,(normal,roughness) in cases.items():
  for stress in (None,.16):
   r=fit_case(normal,roughness,stress);output[k+('_authored' if stress is None else '_stress')]=r; print(k,stress,r['patches'],flush=True)
 args.out.write_text(json.dumps(output,indent=2))

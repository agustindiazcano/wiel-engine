"""One translating footprint and moving half-vector; evaluate NDF residual temporal change.
Not full frame shimmer or BRDF. Fixed training on left half, disjoint right half."""
from pathlib import Path
from PIL import Image
import argparse,json
import numpy as np
from slope_moments import *
from stratified import *
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--out',type=Path,required=True);args=p.parse_args();out={}
 for name in ('white_plaster_02','beige_wall_002'):
  s=slopes(np.asarray(Image.open(args.source/f'{name}_nor_gl_1k.jpg').convert('RGB')))
  a=np.maximum(.02,(np.asarray(Image.open(args.source/f'{name}_rough_1k.jpg').convert('L'),dtype=float)/255)**2)
  e=train_edges(a[:,:a.shape[1]//2],2);seq=[]
  # 61 exact integer-texel steps on held-out right half, rectangular footprint and moving q.
  for t in range(61):
   i=80 if s.shape[0]>200 else 0;j=s.shape[1]//2+8+t
   w=s[i:i+16,j:j+32];aa=a[i:i+16,j:j+32];q=np.array([[.15*np.cos(t*.04),.1*np.sin(t*.04)]])
   raw=moments(w,aa).mean((0,1));r2=component_raw(w,aa,e).mean((0,1))
   seq.append([dense_ndf(w,aa.ravel(),q)[0],gaussian_ndf(mean_only(w,aa),q)[0],gaussian_ndf(raw,q)[0],mixture_ndf(r2,q)[0]])
  r=np.asarray(seq);res=r[:,1:]-r[:,0,None];delta=np.diff(res,axis=0)
  out[name]={'sample_count':len(r),'rel_l2':(np.linalg.norm(res,axis=0)/np.linalg.norm(r[:,0])).tolist(),'residual_temporal_rms':np.sqrt(np.mean(delta**2,axis=0)).tolist(),'reference_delta_rms':float(np.sqrt(np.mean(np.diff(r[:,0])**2)))}
 print(out);args.out.write_text(json.dumps(out,indent=2))

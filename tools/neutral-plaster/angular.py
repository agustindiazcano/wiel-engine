"""Held-out angular probe; no BRDF, no visibility or light transport."""
import numpy as np
from PIL import Image
from pathlib import Path
from slope_moments import *
import argparse,json
def probe(s,aa,angle,dh,dw):
 theta=np.radians(angle);v=np.array([np.sin(theta),0,np.cos(theta)])
 u=np.radians(np.linspace(-min(85,angle+25),-max(-85,angle-25),121))
 qs=[]
 for phi in np.radians(np.linspace(-15,15,7)):
  l=np.stack((np.sin(u)*np.cos(phi),np.sin(u)*np.sin(phi),np.cos(u)),axis=-1)
  h=l+v;qs.append(h[:,:2]/h[:,2,None])
 q=np.concatenate(qs);rng=np.random.default_rng(912);errs=[]
 for _ in range(8):
  a=rng.integers(0,s.shape[0]-dh);b=rng.integers(0,s.shape[1]-dw)
  p=s[a:a+dh,b:b+dw];al=aa[a:a+dh,b:b+dw]
  raw=moments(p,al).mean((0,1));ref=dense_ndf(p,al.ravel(),q)
  pred=[gaussian_ndf(mean_only(p,al),q),gaussian_ndf(raw,q,True),gaussian_ndf(raw,q)]
  errs.append([float(np.linalg.norm(x-ref)/np.linalg.norm(ref)) for x in pred])
 return {'mean_rel_l2':np.mean(errs,axis=0).tolist(),'max_rel_l2':np.max(errs,axis=0).tolist(),'footprint':[dh,dw],'q_count':len(q)}
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--out',type=Path,required=True);args=p.parse_args()
 out={}
 for name in ('white_plaster_02','beige_wall_002'):
  s=slopes(np.asarray(Image.open(args.source/f'{name}_nor_gl_1k.jpg').convert('RGB')))
  aa=np.maximum(.02,(np.asarray(Image.open(args.source/f'{name}_rough_1k.jpg').convert('L'),dtype=float)/255)**2)
  out[name]={str(a):probe(s,aa,a,h,w) for a,h,w in ((20,16,17),(60,64,128))}
  print(name,out[name],flush=True)
 args.out.write_text(json.dumps(out,indent=2))

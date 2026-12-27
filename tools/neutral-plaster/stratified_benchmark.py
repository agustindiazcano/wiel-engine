from pathlib import Path
import argparse,json,time
import numpy as np
from PIL import Image
from slope_moments import *
from stratified import *
def qs(angle):
 if angle is None:return np.stack(np.meshgrid(np.linspace(-2,2,41),np.linspace(-2,2,41)),axis=-1).reshape(-1,2)
 theta=np.radians(angle);v=np.array([np.sin(theta),0,np.cos(theta)])
 u=np.radians(np.linspace(-min(85,angle+25),-max(-85,angle-25),121));q=[]
 for phi in np.radians(np.linspace(-15,15,7)):
  l=np.stack((np.sin(u)*np.cos(phi),np.sin(u)*np.sin(phi),np.cos(u)),axis=-1);h=l+v;q.append(h[:,:2]/h[:,2,None])
 return np.concatenate(q)
def evaluate(s,a,edges,angle,dh,dw,holdout=True):
 q=qs(angle);rng=np.random.default_rng(741 if angle is None else 912);errs=[];times=[]
 for _ in range(8):
  if holdout:i=rng.integers(0,s.shape[0]-dh+1);j=rng.integers(s.shape[1]//2,s.shape[1]-dw+1)
  else:i=rng.integers(0,s.shape[0]-dh);j=rng.integers(0,s.shape[1]-dw)
  w=s[i:i+dh,j:j+dw];al=a[i:i+dh,j:j+dw];raw=moments(w,al).mean((0,1));r2=component_raw(w,al,edges[2]).mean((0,1));r4=component_raw(w,al,edges[4]).mean((0,1))
  f=[lambda:dense_ndf(w,al.ravel(),q),lambda:gaussian_ndf(mean_only(w,al),q),lambda:gaussian_ndf(raw,q),lambda:mixture_ndf(r2,q),lambda:mixture_ndf(r4,q)]
  pred=[];dt=[]
  for fn in f:
   start=time.perf_counter();pred.append(fn());dt.append((time.perf_counter()-start)*1000)
  errs.append([float(np.linalg.norm(x-pred[0])/np.linalg.norm(pred[0])) for x in pred[1:]]);times.append(dt)
 return {'mean_rel_l2':np.mean(errs,axis=0).tolist(),'max_rel_l2':np.max(errs,axis=0).tolist(),'median_ms':np.median(times,axis=0).tolist(),'component2_worse_than_one_count':int(np.sum(np.asarray(errs)[:,2]>np.asarray(errs)[:,1]))}
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--out',type=Path,required=True);args=p.parse_args();out={}
 for name in ('white_plaster_02','beige_wall_002'):
  s=slopes(np.asarray(Image.open(args.source/f'{name}_nor_gl_1k.jpg').convert('RGB')))
  a=np.maximum(.02,(np.asarray(Image.open(args.source/f'{name}_rough_1k.jpg').convert('L'),dtype=float)/255)**2);e={k:train_edges(a[:,:a.shape[1]//2],k) for k in (2,4)}
  r={'edges':{k:v.tolist() for k,v in e.items()}}
  for tag,angle,h,w in [('grid16',None,16,16),('grid64',None,64,64),('near20',20,16,17),('near60',60,64,128)]:
   r[tag]=evaluate(s,a,e,angle,h,w)
   print(name,tag,r[tag],flush=True)
  if name=='white_plaster_02':
   for angle,h,w in ((20,16,17),(60,64,128)):r[f'original_regression_{angle}']=evaluate(s,a,e,angle,h,w,False)
  out[name]=r
 args.out.write_text(json.dumps(out,indent=2))

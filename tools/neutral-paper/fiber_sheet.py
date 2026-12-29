"""Synthetic periodic, mass-conserving line deposition; not calibrated paper."""
import argparse,json
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
from PIL import Image
from kubelka_munk import slab
def make(seed=1271):
 rng=np.random.default_rng(seed);h,w=600,1024;wx,wy=.30,.30*h/w
 N=90000;xc=rng.uniform(0,wx,N);yc=rng.uniform(0,wy,N);length=np.clip(rng.lognormal(np.log(.00125),.38,N),.00045,.0028);mix=rng.random(N)<.68;theta=np.where(mix,rng.normal(.3,.45,N),rng.uniform(0,np.pi,N));t=(np.arange(12)+.5)/12-.5
 x=((xc[:,None]+length[:,None]*np.cos(theta[:,None])*t)*w/wx)%w-.5;y=((yc[:,None]+length[:,None]*np.sin(theta[:,None])*t)*h/wy)%h-.5
 i=np.floor(x).astype(np.int32);j=np.floor(y).astype(np.int32);fx=x-i;fy=y-j;weight=np.broadcast_to(length[:,None]/12,x.shape);mass=np.zeros(h*w)
 for ox,oy in [(0,0),(1,0),(0,1),(1,1)]:
  v=weight*(fx if ox else 1-fx)*(fy if oy else 1-fy);idx=((j+oy)%h)*w+(i+ox)%w;mass+=np.bincount(idx.ravel(),v.ravel(),minlength=h*w)
 ledger=abs(mass.sum()-length.sum())/length.sum();assert ledger<1e-12
 def norm(x):return (x-x.mean())/max(x.std(),1e-15)
 fiber=norm(gaussian_filter(mass.reshape(h,w),.55,mode='wrap'));formation=norm(gaussian_filter(rng.standard_normal((h,w)),(27.,33.),mode='wrap'));d=.10+.012*np.tanh((.75*fiber+.45*formation)/1.8)
 return d,{'fiber_count':N,'repeat_m':[wx,wy],'deposition_relative_ledger':float(ledger),'K_per_mm':.5,'S_per_mm':15.,'seed':seed,'model':'Synthetic correlated thickness from periodic subpixel line-deposition; not measured paper fibers.'}
def save(out,seed=1271):
 d,m=make(seed);out.mkdir(parents=True,exist_ok=True)
 for label,d0 in [('sheet',d),('overlap',2*d)]:
  r,tt,a=slab(.5,15,d0);rq=np.round(r*65535).astype(np.uint16);tq=np.round(tt*65535).astype(np.uint16);assert np.max(rq.astype(np.uint32)+tq)<=65535
  for name,field in [('R',rq),('T',tq)]:Image.fromarray(field).save(out/f'{label}-{name}.png')
  m[label]={'thickness_mm':[float(d0.min()),float(d0.max()),float(d0.mean()),float(d0.std())],'R':[float(r.min()),float(r.max()),float(r.mean())],'T':[float(tt.min()),float(tt.max()),float(tt.mean())],'min_A':float(a.min()),'quant_max_error':float(max(abs(r-rq/65535).max(),abs(tt-tq/65535).max()))}
 (out/'metrics.json').write_text(json.dumps(m,indent=2));return m
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--out',type=Path,required=True);p.add_argument('--seed',type=int,default=1271);a=p.parse_args();print(json.dumps(save(a.out,a.seed),indent=2))

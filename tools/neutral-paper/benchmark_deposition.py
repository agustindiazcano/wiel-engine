"""Compare identical periodic CIC deposit corners; not render timing."""
import argparse,json,time
import numpy as np
def main():
 rng=np.random.default_rng(1271);h,w=600,1024;wx,wy=.30,.30*h/w
 N=90000;xc=rng.uniform(0,wx,N);yc=rng.uniform(0,wy,N);length=np.clip(rng.lognormal(np.log(.00125),.38,N),.00045,.0028);mix=rng.random(N)<.68;theta=np.where(mix,rng.normal(.3,.45,N),rng.uniform(0,np.pi,N));t=(np.arange(12)+.5)/12-.5
 x=((xc[:,None]+length[:,None]*np.cos(theta[:,None])*t)*w/wx)%w-.5;y=((yc[:,None]+length[:,None]*np.sin(theta[:,None])*t)*h/wy)%h-.5
 i=np.floor(x).astype(np.int32);j=np.floor(y).astype(np.int32);fx=x-i;fy=y-j;weight=np.broadcast_to(length[:,None]/12,x.shape)
 def deposit(mode):
  mass=np.zeros(h*w)
  for ox,oy in [(0,0),(1,0),(0,1),(1,1)]:
   v=weight*(fx if ox else 1-fx)*(fy if oy else 1-fy);idx=((j+oy)%h)*w+(i+ox)%w
   if mode=='bincount':mass+=np.bincount(idx.ravel(),v.ravel(),minlength=h*w)
   else:np.add.at(mass,idx.ravel(),v.ravel())
  return mass
 times={'bincount':[],'add.at':[]};ref=deposit('bincount');alt=deposit('add.at')
 for i0 in range(9):
  for mode in (('bincount','add.at') if i0%2==0 else ('add.at','bincount')):
   st=time.perf_counter();deposit(mode);times[mode].append(1000*(time.perf_counter()-st))
 return {'medians_ms':{k:float(np.median(v)) for k,v in times.items()},'cell_max_abs':float(np.max(np.abs(ref-alt))),'relative_l2':float(np.linalg.norm(ref-alt)/np.linalg.norm(ref)),'ledger_relative':[float(abs(x.sum()-length.sum())/length.sum()) for x in (ref,alt)]}
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--out',required=True);a=p.parse_args();out=main();print(json.dumps(out,indent=2));open(a.out,'w').write(json.dumps(out,indent=2))

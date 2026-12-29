"""Bounded polyline resampling preserving declared decorative junction anchors."""
import argparse,json,math
from pathlib import Path
import numpy as np
from test_came_union import panel_centerlines
from came_union import build

def dist(p,a,b):
 dx=b[0]-a[0];dy=b[1]-a[1];l=dx*dx+dy*dy;t=0 if l==0 else max(0,min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/l));return math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy)
def dp(path,eps,locks):
 path=list(path);locks=list(locks)
 if len(path)<2 or len(path)>4096 or any(len(q)!=2 or not all(math.isfinite(x) for x in q) for q in path):raise ValueError('invalid path')
 if not math.isfinite(eps) or eps<=0 or not locks or any(not isinstance(i,int) or isinstance(i,bool) or i<0 or i>=len(path) for i in locks) or locks[0]!=0 or locks[-1]!=len(path)-1 or sorted(set(locks))!=locks:raise ValueError('invalid tolerance/anchor sequence')
 keep=set(locks);stack=list(zip(locks,locks[1:]))
 while stack:
  a,b=stack.pop()
  if b-a<2:continue
  i=max(range(a+1,b),key=lambda i:dist(path[i],path[a],path[b]));d=dist(path[i],path[a],path[b])
  if d>eps:keep.add(i);stack.extend([(a,i),(i,b)])
 ids=sorted(keep);maxerr=max((dist(path[i],path[a],path[b]) for a,b in zip(ids,ids[1:]) for i in range(a,b+1)),default=0)
 if maxerr>eps+1e-14:raise ValueError('polyline chord error exceeded')
 return [path[i] for i in ids],maxerr

def simplify_panel(paths,eps=5e-5):
 ls=[];es=[]
 for k,p in enumerate(paths):
  locks=list(range(0,len(p),24 if k<2 else 12)) if k<5 else [0,len(p)-1];q,e=dp(p,eps,locks);ls.append(q);es.append(e)
 return ls,max(es)

def generate(output:Path, eps=5e-5, grid=5e-6, quad_segs=4):
 paths=panel_centerlines();ls,err=simplify_panel(paths,eps);v,f,m=build(ls,.0061,.0017,.0063,.00105,grid,quad_segs);m.update(max_chord_m=err,original_points=sum(map(len,paths)),retained_points=sum(map(len,ls)),quad_segs=quad_segs,epsilon_m=eps)
 np.savez(output/'medallion-resampled.npz',vertices=np.asarray(v),faces=np.asarray(f,dtype=np.int32));(output/'medallion-resampled-metrics.json').write_text(json.dumps(m,indent=2)+'\n');return m
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('output',type=Path);a=p.parse_args();a.output.mkdir(exist_ok=True);print(generate(a.output))

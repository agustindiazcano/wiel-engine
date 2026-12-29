"""Offline mixtures with globally frozen roughness-bin boundaries."""
import numpy as np
from slope_moments import moments,gaussian_ndf,_area_axis
def train_edges(alpha,K):
 a=np.asarray(alpha,np.float64)
 if a.ndim!=2 or min(a.shape)<1 or not np.isfinite(a).all() or np.min(a)<.02 or np.max(a)>2 or K not in (1,2,4):raise ValueError('invalid alpha or bin count')
 return np.quantile(a,np.arange(1,K)/K)
def _inputs(s,alpha,edges):
 a=np.broadcast_to(alpha,np.shape(s)[:2]);base=moments(s,a);e=np.asarray(edges,np.float64)
 if e.ndim!=1 or len(e) not in (0,1,3) or not np.isfinite(e).all() or np.any(np.diff(e)<0) or np.any((e<.02)|(e>2)):raise ValueError('invalid edges')
 return base,np.searchsorted(e,a,side='right'),len(e)+1
def component_raw(s,alpha,edges):
 base,k,n=_inputs(s,alpha,edges)
 if base.shape[0]*base.shape[1]*n>4_500_000:raise ValueError('use streamed component mips for large maps')
 return np.stack([np.concatenate(((k==i)[...,None].astype(float),base*(k==i)[...,None]),axis=-1) for i in range(n)],axis=-2)
def component_mips(s,alpha,edges):
 """Yield bin, level, weighted raw moments; consumer stores only desired levels."""
 base,k,n=_inputs(s,alpha,edges);h,w=k.shape
 for i in range(n):
  mask=(k==i)[...,None];b=np.concatenate((mask.astype(float),base*mask),axis=-1);level=0
  while True:
   dest=_area_axis(_area_axis(b,max(1,w//2**level),1),max(1,h//2**level),0)
   yield i,level,dest
   if max(dest.shape[:2])==1:break
   level+=1
def mixture_ndf(raw,q):
 raw=np.asarray(raw,np.float64)
 if raw.ndim!=2 or raw.shape[1]!=6 or raw.shape[0] not in (1,2,4) or not np.isfinite(raw).all() or np.any(raw[:,0]<0) or abs(raw[:,0].sum()-1)>1e-10:raise ValueError('invalid weighted moments')
 q=np.asarray(q,np.float64);out=np.zeros(q.shape[:-1],np.float64)
 for w,*m in raw:
  if w==0:
   if np.any(np.asarray(m)!=0):raise ValueError('inconsistent empty bin')
   continue
  out+=w*gaussian_ndf(np.asarray(m)/w,q)
 return out

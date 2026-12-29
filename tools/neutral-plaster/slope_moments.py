"""Projected-area Beckmann NDF fit, not a full BRDF or GGX convolution."""
import numpy as np

def slopes(rgb):
    n=np.asarray(rgb,dtype=float)/127.5-1
    if n.ndim!=3 or n.shape[-1]!=3 or not np.isfinite(n).all() or np.any(np.abs(n)>1) or (n[...,2]<=.1).any():
        raise ValueError('invalid tangent normals')
    return n[...,:2]/n[...,2,None]

def _area_axis(a,m,axis):
    a=np.moveaxis(a,axis,0);n=len(a)
    if n==m:return np.moveaxis(a,0,axis)
    e=np.arange(m+1,dtype=float)*n/m;e[-1]=n
    k=np.floor(e).astype(int);f=e-k
    p=np.concatenate((np.zeros((1,*a.shape[1:])),np.cumsum(a,axis=0)),axis=0)
    v=p[k]+f.reshape((-1,)+(1,)*(a.ndim-1))*a[np.minimum(k,n-1)]
    return np.moveaxis(np.diff(v,axis=0)/(n/m),0,axis)

def moments(s,alpha):
    s=np.asarray(s,float)
    if s.ndim!=3 or s.shape[-1]!=2 or not min(s.shape[:2]) or not np.isfinite(s).all() or np.any(np.abs(s)>10):raise ValueError('invalid slopes')
    a=np.broadcast_to(np.asarray(alpha,float),s.shape[:2])
    if not np.isfinite(a).all() or np.any((a<.02)|(a>2)):raise ValueError('roughness outside supported [0.02, 2]')
    x,y=np.moveaxis(s,-1,0)
    return np.stack((x,y,x*x+a*a/2,x*y,y*y+a*a/2),axis=-1)

def mips(base):
    base=np.asarray(base,float)
    if base.ndim!=3 or base.shape[-1]!=5 or not min(base.shape[:2]) or not np.isfinite(base).all(): raise ValueError('invalid raw moments')
    h,w=base.shape[:2];out=[base];i=1
    while max(out[-1].shape[:2])>1:
        out.append(_area_axis(_area_axis(base,max(1,w//2**i),1),max(1,h//2**i),0));i+=1
    return out

def covariance(raw):
    r=np.asarray(raw,float)
    if r.shape[-1]!=5 or not np.isfinite(r).all():raise ValueError('invalid moments')
    x,y,xx,xy,yy=np.moveaxis(r,-1,0);u=xx-x*x;v=yy-y*y;c=xy-x*y
    if np.any(u<=0) or np.any(v<=0) or np.any(u*v-c*c<=0):raise ValueError('nonpositive covariance')
    return np.stack((x,y),axis=-1),np.stack((u,c,v),axis=-1)

def gaussian_ndf(raw,q,diagonal=False):
    m,C=covariance(raw);q=np.asarray(q,float)
    if q.shape[-1]!=2 or not np.isfinite(q).all() or np.any(np.abs(q)>10):raise ValueError('invalid half-vector slopes')
    x,y=np.moveaxis(q-m,-1,0);u,c,v=np.moveaxis(C,-1,0)
    if diagonal:c=np.zeros_like(c)
    det=u*v-c*c
    return np.exp(-(v*x*x-2*c*x*y+u*y*y)/(2*det))/(2*np.pi*np.sqrt(det))*(1+np.sum(q*q,axis=-1))**2

def dense_ndf(s,alpha,q,chunk=128):
    s=np.asarray(s,float).reshape(-1,2);q=np.asarray(q,float);a=np.broadcast_to(alpha,(len(s),)).astype(float);out=[]
    if not len(s) or q.ndim!=2 or q.shape[-1]!=2 or not np.isfinite(s).all() or not np.isfinite(q).all() or not np.isfinite(a).all() or np.any((a<.02)|(a>2)) or np.any(np.abs(q)>10) or np.any(np.abs(s)>10) or not isinstance(chunk,int) or not 1<=chunk<=128 or len(q)*len(s)>200000000:raise ValueError('invalid or excessive mixture inputs')
    for start in range(0,len(q),chunk):
        z=q[start:start+chunk];d=z[:,None,:]-s[None,:,:]
        pdf=np.exp(-np.sum(d*d,axis=-1)/(a*a))/(np.pi*a*a)
        out.append(pdf.mean(axis=1)*(1+np.sum(z*z,axis=-1))**2)
    return np.concatenate(out)

def mean_only(s,alpha):
    x,y=np.mean(s.reshape(-1,2),axis=0);var=np.mean(np.asarray(alpha)**2)/2
    return np.array([x,y,x*x+var,x*y,y*y+var])

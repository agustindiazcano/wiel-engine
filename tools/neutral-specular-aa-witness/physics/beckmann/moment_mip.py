"""Artifact-side weighted raw slope moments, not a runtime shader implementation."""
import numpy as np

def raw_moments(slope,roughness):
    s=np.asarray(slope,np.float64);r=np.asarray(roughness,np.float64)
    if s.ndim!=3 or s.shape[-1]!=2 or s.size>16_777_216 or not np.isfinite(s).all() or np.max(abs(s),initial=0)>10 or not np.isfinite(r).all() or np.any((r<.03)|(r>1)):raise ValueError('invalid slope/roughness')
    r=np.broadcast_to(r,s.shape[:2]);x,y=s[...,0],s[...,1];c=r**4/2
    return np.stack((x,y,x*x+c,x*y,y*y+c),axis=-1)

def pyramid(raw):
    """Every level stores weighted mean of raw moments + exact number of native texels.
    Edge blocks (odd dimensions) are not treated as full blocks; float64 accumulation.
    """
    a=np.asarray(raw,np.float64)
    if a.ndim!=3 or a.shape[-1]!=5 or min(a.shape[:2])<1 or a.size>42_000_000 or not np.isfinite(a).all():raise ValueError('invalid raw moments')
    cnt=np.ones(a.shape[:2],np.uint32)
    levels=[]
    while True:
        levels.append((a,cnt))
        h,w=cnt.shape
        if h==1 and w==1:break
        hh=h+h%2;ww=w+w%2
        # Raw mean weighed by underlying native sample count before averaging again.
        ps=np.zeros((hh,ww,5),np.float64);pc=np.zeros((hh,ww),np.uint32)
        ps[:h,:w]=a*cnt[...,None];pc[:h,:w]=cnt
        ps=ps.reshape(hh//2,2,ww//2,2,5).sum(axis=(1,3))
        cnt=pc.reshape(hh//2,2,ww//2,2).sum(axis=(1,3),dtype=np.uint32)
        a=ps/cnt[...,None]
    return levels

def reconstruct(raw,roundoff=1e-10):
    a=np.asarray(raw,np.float64)
    if a.shape[-1:]!=(5,) or not np.isfinite(a).all() or not (0<=roundoff<=1e-3):raise ValueError('invalid reconstruction')
    x,y,xx,xy,yy=np.moveaxis(a,-1,0);C=np.stack((xx-x*x,xy-x*y,xy-x*y,yy-y*y),axis=-1).reshape(*a.shape[:-1],2,2)
    # Fail on substantive negative covariance. Tiny negatives reflect roundoff;
    # never hide a real non-PSD input behind silent roughness inflation.
    lam,U=np.linalg.eigh(C);scale=np.maximum(1.,np.max(abs(a[...,2:]),axis=-1))
    if np.any(lam[...,0]<-roundoff*scale):raise ValueError('indefinite covariance')
    lam=np.maximum(lam,0)
    repaired=np.einsum('...ij,...j,...kj->...ik',U,lam,U)
    return a[...,:2],repaired

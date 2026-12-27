"""Gaussian planar solid-vein footprint witness; units consistent (mm in fixtures)."""
import numpy as np, math
from scipy.special import roots_legendre

def filt(q,w,g,J,S):
    q,w,g,J,S=map(lambda x:np.asarray(x,dtype=float),(q,w,g,J,S))
    if g.shape[-1:]!=(3,) or J.shape[-2:]!=(3,2) or S.shape[-2:]!=(2,2):raise ValueError('shape')
    batch=np.broadcast_shapes(q.shape,w.shape,g.shape[:-1],J.shape[:-2],S.shape[:-2])
    if math.prod(batch)>200000 or not all(np.isfinite(a).all() for a in (q,w,g,J,S)) or np.any(w<=0) or np.any(abs(S-S.swapaxes(-1,-2))>1e-12*np.maximum(1,np.max(abs(S),axis=(-2,-1),keepdims=True))):raise ValueError('domain')
    if np.any(np.linalg.eigvalsh(S)<0):raise ValueError('non-PSD covariance')
    h=np.einsum('...ji,...j->...i',J,g)
    v=np.einsum('...i,...ij,...j->...',h,S,h)
    if not np.isfinite(v).all():raise ValueError('non-finite projected variance')
    v=np.maximum(v,0)
    z=np.hypot(w,np.sqrt(v))
    return w/z*np.exp(-.5*(q/z)**2)

def ref(q,w,v,n=128):
    """Independent quadrature oracle, use narrower Gaussian variable."""
    q,w,v=np.broadcast_arrays(np.asarray(q,float),np.asarray(w,float),np.asarray(v,float))
    if not (np.isfinite(q).all() and np.isfinite(w).all() and np.isfinite(v).all() and np.all(w>0) and np.all(v>=0) and isinstance(n,int) and 8<=n<=512) or q.size*n>10_000_000:raise ValueError('invalid reference inputs')
    s=np.sqrt(v);out=np.zeros_like(q)
    zero=s==0;out[zero]=np.exp(-.5*(q[zero]/w[zero])**2)
    z,ww=roots_legendre(n);z=z*10;ww=ww*10/np.sqrt(2*np.pi)*np.exp(-z*z/2)
    for a in (False,True):
        ids=((w<=s)==a)&~zero
        qi=q[ids,None];wi=w[ids,None];si=s[ids,None]
        if a:out[ids]=(wi[:,0]/si[:,0])*np.sum(ww*np.exp(-.5*((wi*z-qi)/si)**2),axis=1)
        else:out[ids]=np.sum(ww*np.exp(-.5*((qi+si*z)/wi)**2),axis=1)
    return out

def conditioned(xc,yc,w,A,k,S,order=512):
    """Test-only conditional quadrature for phase x+A sin(k y), positive y variance."""
    z,ww=roots_legendre(order);z*=10;ww*=10*np.exp(-.5*z*z)/np.sqrt(2*np.pi)
    vy=S[:,1,1];cov=S[:,0,1];vx=S[:,0,0];dy=np.sqrt(vy)[:,None]*z
    cond_x=xc[:,None]+(cov/vy)[:,None]*dy
    q=cond_x+A*np.sin(k*(yc[:,None]+dy))
    width=np.sqrt(w*w+np.maximum(0,vx-cov*cov/vy))[:,None]
    return np.sum(ww*w/width*np.exp(-.5*(q/width)**2),axis=1)

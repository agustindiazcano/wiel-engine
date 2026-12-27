"""Exact L2 of common-tangent Gaussian slope mixtures vs moments.

Each input slope is equally weighted with same isotropic intrinsic Gaussian
variance c. Closed Gaussian-overlap integrals, not visual or full BRDF metrics.
"""
import numpy as np,math

def l2(slope,base_variance):
    s=np.asarray(slope,np.float64);c=float(base_variance)
    if s.ndim!=3 or s.shape[-1]!=2 or not 1<=s.shape[1]<=128 or s.shape[0]*s.shape[1]**2>2_000_000 or not np.isfinite(s).all() or not (1e-12<=c<=1.) or np.max(abs(s),initial=0)>10:raise ValueError('invalid batch')
    mu=s.mean(axis=1);d=s-mu[:,None,:]
    cov=np.einsum('nki,nkj->nij',d,d)/s.shape[1]+c*np.eye(2)
    # Exact ∫phi_i phi_j = N(mu_i-mu_j;0,C_i+C_j).
    delta=s[:,:,None,:]-s[:,None,:,:]
    I0=np.mean(np.exp(-np.sum(delta*delta,axis=-1)/(4*c)),axis=(1,2))/(4*np.pi*c)
    iso=np.trace(cov,axis1=1,axis2=2)/2
    def fit(C):
        B=C+c*np.eye(2)
        precision=np.linalg.inv(B)
        cross=np.mean(np.exp(-.5*np.einsum('nki,nij,nkj->nk',d,precision,d)),axis=1)/(2*np.pi*np.sqrt(np.linalg.det(B)))
        I1=1/(4*np.pi*np.sqrt(np.linalg.det(C)))
        residual=I0+I1-2*cross
        if np.any(residual<-1e-11*np.maximum(I0,1)):raise ArithmeticError('negative L2 beyond roundoff')
        return np.sqrt(np.maximum(0,residual)/I0)
    return mu,cov,fit(cov),fit(iso[:,None,None]*np.eye(2))

def source_blocks(normal,block):
    a=np.asarray(normal,np.float64)
    if a.ndim!=3 or a.shape[2]!=3 or not np.isfinite(a).all() or np.any((a<0)|(a>255)) or not isinstance(block,int) or block<1 or block**2>128 or a.shape[0]%block or a.shape[1]%block:raise ValueError('invalid normal raster or block shape')
    q=a/255*2-1
    if np.any(q[...,2]<=0):raise ValueError('non-upper normal')
    slope=q[...,:2]/q[...,2,None]
    h,w=slope.shape[:2]
    return slope.reshape(h//block,block,w//block,block,2).transpose(0,2,1,3,4).reshape(-1,block*block,2)

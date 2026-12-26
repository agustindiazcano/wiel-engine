"""Standalone linear periodic diffuse microtexture precompute (NumPy only).

Rectangles [u0,v0,u1,v1]; repeated bilinear texel-center convention.
Global normalization preserves group area-weighted reflectance, not each patch.
"""
from dataclasses import dataclass
from numbers import Integral
import numpy as np
MAX_DIM=4096
MAX_PATCHES=4096

def _linear_rgb(texture):
    x=np.asarray(texture)
    if x.ndim!=3 or x.shape[2]!=3 or min(x.shape[:2])<1 or max(x.shape[:2])>MAX_DIM or x.dtype.kind!='f':
        raise ValueError('expected bounded HxWx3 floating-point linear RGB')
    x=np.asarray(x,dtype=np.float64)
    if not np.isfinite(x).all() or (x<0).any() or (x>1).any():raise ValueError('linear RGB outside finite [0,1]')
    return x

def linear_from_u8(texture):
    x=np.asarray(texture)
    if x.dtype!=np.uint8:raise ValueError('expected uint8 linear RGB (not sRGB)')
    return _linear_rgb(x.astype(np.float64)/255.)

def periodic_weights(lo,hi,n):
    """Normalized exact 1D integral weights for repeated linear interpolation."""
    if isinstance(n,bool) or not isinstance(n,Integral) or not 1<=n<=MAX_DIM:raise ValueError('invalid texture dimension')
    lo,hi=float(lo),float(hi)
    if not np.isfinite(lo) or not np.isfinite(hi) or hi<=lo:raise ValueError('invalid UV interval')
    span=(hi-lo)*n
    if not np.isfinite(span) or not 1e-15<=span<=2.**52:raise ValueError('UV interval outside numerically supported range')
    start=((lo%1.)*n-.5)%n;cycles=int(np.floor(span/n));w=np.full(n,float(cycles));remaining=span-cycles*n
    if remaining>0.:
        k=int(np.floor(start));frac=start-k;first=min(remaining,1.-frac)
        w[k%n]+=first*(1.-frac-.5*first);w[(k+1)%n]+=first*(frac+.5*first)
        remaining-=first;k+=1;whole=int(np.floor(remaining))
        if whole:
            indices=(k+np.arange(whole,dtype=np.int64))%n
            np.add.at(w,indices,.5);np.add.at(w,(indices+1)%n,.5);remaining-=whole;k+=whole
        if remaining>0.:
            w[k%n]+=remaining*(1.-.5*remaining);w[(k+1)%n]+=.5*remaining**2
    if (w<0).any() or not np.isclose(w.sum(),span,rtol=5e-14,atol=0.):raise RuntimeError('periodic weight closure failed')
    return w/w.sum()

def _rect_mean(x,rect):
    u0,v0,u1,v1=map(float,rect);wx=periodic_weights(u0,u1,x.shape[1]);wy=periodic_weights(v0,v1,x.shape[0])
    return np.einsum('i,ijc,j->c',wy,x,wx,optimize=True)

def rectangle_mean(texture,rect):
    x=_linear_rgb(texture);r=np.asarray(rect,dtype=np.float64)
    if r.shape!=(4,):raise ValueError('expected one [u0,v0,u1,v1] rectangle')
    return _rect_mean(x,r)

@dataclass(frozen=True)
class MaterialModulation:
    mu:np.ndarray
    beta:float
    patch_reflectance:np.ndarray
    texture_patch_mean:np.ndarray
    material_mean:np.ndarray
    peak_reflectance_bound:np.ndarray

def normalize_material(texture,rects,base_rgb,areas=None,*,strength=1.,cap=.98):
    """Constant base RGB per rectangle; optional physical areas, else UV area.
    Same mu/beta applies to all patches in group. A zero texture integral for
    nonzero base channel disables modulation. Output new constant patch rho.
    """
    x=_linear_rgb(texture);rects=np.asarray(rects,dtype=np.float64)
    if rects.ndim!=2 or rects.shape[1]!=4 or not 1<=len(rects)<=MAX_PATCHES or not np.isfinite(rects).all() or (rects[:,2:]<=rects[:,:2]).any():raise ValueError('invalid bounded UV rectangle list')
    n=len(rects);rho=np.asarray(base_rgb,dtype=np.float64)
    if rho.shape==(3,):rho=np.broadcast_to(rho,(n,3)).copy()
    if rho.shape!=(n,3) or not np.isfinite(rho).all() or (rho<0).any() or (rho>1).any():raise ValueError('invalid base reflectance')
    strength,cap=float(strength),float(cap)
    if not np.isfinite(strength) or not np.isfinite(cap) or not 0<=strength<=1 or not 0<cap<=1 or rho.max()>cap:raise ValueError('invalid contrast or reflectance cap')
    a=np.prod(rects[:,2:]-rects[:,:2],axis=1) if areas is None else np.asarray(areas,dtype=np.float64)
    if a.shape!=(n,) or not np.isfinite(a).all() or (a<=0).any() or not np.isfinite(a.sum()):raise ValueError('invalid positive patch areas')
    w=a/a.sum();pm=np.stack([_rect_mean(x,z) for z in rects]);base_mean=w@rho;weighted_tex=w@(rho*pm)
    mu=np.divide(weighted_tex,base_mean,out=np.ones(3),where=base_mean>0);active=base_mean>0;beta=strength
    if np.any(active & (mu<=np.finfo(np.float64).tiny)):
        beta=0.;mu=np.where(mu>np.finfo(np.float64).tiny,mu,1.)
    rmax=rho.max(axis=0);tmax=x.max(axis=(0,1))
    if beta>0.:
        denom=np.maximum(tmax-mu,0.);mask=(rmax>0)&(denom>0);bound=np.full(3,np.inf)
        bound[mask]=(cap-rmax[mask])*mu[mask]/(rmax[mask]*denom[mask]);beta=float(max(0.,min(beta,float(bound.min()))))
    if beta==0.:new=rho.copy();peak=rmax.copy()
    else:new=rho*(1.+beta*(pm-mu)/mu);peak=rmax*(1.+beta*(tmax-mu)/mu)
    if not np.isfinite(new).all() or not np.isfinite(peak).all() or new.min()<-2e-14 or new.max()>cap+2e-14 or peak.max()>cap+2e-14 or not np.allclose(w@new,base_mean,rtol=2e-12,atol=2e-14):raise RuntimeError('material mean/headroom guard failed')
    for arr in (mu,new,pm,base_mean,peak):arr.setflags(write=False)
    return MaterialModulation(mu,beta,new,pm,base_mean,peak)

def linear_box_mips(texture):
    """Float64 box averages directly from base; rectangular power-of-two maps."""
    x=_linear_rgb(texture);h,w=x.shape[:2]
    if h&(h-1) or w&(w-1):raise ValueError('power-of-two texture dimensions required')
    levels=[]
    for level in range(max(h,w).bit_length()):
        bh,bw=min(h,2**level),min(w,2**level);q=x.reshape(h//bh,bh,w//bw,bw,3).mean(axis=(1,3));q.setflags(write=False);levels.append(q)
    return tuple(levels)

def rgba8_mips(texture):
    """Quantize each independent linear mean once; never recurse on bytes."""
    return tuple(np.concatenate((np.rint(q*255.).astype(np.uint8),np.full((*q.shape[:2],1),255,np.uint8)),axis=-1) for q in linear_box_mips(texture))

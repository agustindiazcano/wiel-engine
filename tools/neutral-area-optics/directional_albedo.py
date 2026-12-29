"""Standalone air/dielectric GGX directional albedo (NumPy only).
IOR1.50, separable Smith, isotropic single-scattering. Perceptual r maps alpha=r².
A=1-E_spec; Abar exact cosine integral of piecewise-linear A.
Reduced reciprocal diffuse complement, not measured layered coating.
"""
from dataclasses import dataclass,field
from functools import lru_cache
from numbers import Integral
import numpy as np
IOR=1.5;ROUGH_MIN=.18;ROUGH_MAX=.98

def _finite_between(x,lo,hi,name):
    a=np.asarray(x,dtype=np.float64)
    if not np.isfinite(a).all() or (a<lo).any() or (a>hi).any():raise ValueError(f'{name} outside finite [{lo},{hi}]')
    return a

def _integer(x,lo,hi,name):
    if isinstance(x,bool) or not isinstance(x,Integral) or not lo<=x<=hi:raise ValueError(f'invalid {name}')
    return int(x)

def _fresnel(c):
    ct=np.sqrt(1.-(1.-c*c)/(IOR*IOR));rs=(c-IOR*ct)/(c+IOR*ct);rp=(IOR*c-ct)/(IOR*c+ct)
    return .5*(rs*rs+rp*rp)

def fresnel_dielectric(cosine):
    return _fresnel(_finite_between(cosine,0.,1.,'Fresnel cosine'))

@lru_cache(maxsize=8)
def _quadrature(n_mu,n_phi):
    # Cluster both elevation endpoints and mirror azimuth, use bilateral symmetry.
    g,w=np.polynomial.legendre.leggauss(n_mu);t=(g+1.)*.5;mu=np.sin(.5*np.pi*t)**2;wm=w*(np.pi*.25)*np.sin(np.pi*t)
    g,w=np.polynomial.legendre.leggauss(n_phi);u=(g+1.)*.5;cp=-np.cos(np.pi*u**3);wp=w*np.pi*3.*u*u
    for x in (mu,wm,cp,wp):x.setflags(write=False)
    return mu,wm,cp,wp

def specular_directional_albedo(roughness,view_cosine,*,order_mu=96,order_phi=192):
    """Integral f_spec(l,v)*mu_l dω_l; scalar roughness, bounded view array.
    mu=0 limit evaluated after exact Smith cosine cancellation.
    """
    r=_finite_between(roughness,ROUGH_MIN,ROUGH_MAX,'roughness')
    if r.ndim:raise ValueError('one scalar roughness required')
    views=_finite_between(view_cosine,0.,1.,'view cosine');shape=views.shape;v=views.reshape(-1)
    nm=_integer(order_mu,16,512,'polar order');np_=_integer(order_phi,32,2048,'azimuth order')
    if not 1<=len(v)<=4096 or len(v)*nm*np_>200_000_000:raise ValueError('directional quadrature work bound')
    mu,wm,cp,wp=_quadrature(nm,np_);a2=float(r)**4;lz=mu[None,:,None];sl=np.sqrt(1.-lz*lz)
    dl=lz+np.sqrt(a2+(1.-a2)*lz*lz);weight=lz*wm[None,:,None]*wp[None,None,:];out=np.empty(len(v),dtype=np.float64)
    # Bound temporary arrays by total sample count rather than a fixed view batch.
    chunk=max(1,min(24,524288//(nm*np_)))
    for k in range(0,len(v),chunk):
        vz=v[k:k+chunk,None,None];sv=np.sqrt(1.-vz*vz);dot=vz*lz+sv*sl*cp[None,None,:]
        vh=np.sqrt(np.maximum((1.+dot)*.5,1e-30));nh=np.clip((vz+lz)/(2.*vh),0.,1.);den=(1.-nh*nh)+a2*nh*nh
        D=a2/(np.pi*den*den);dv=vz+np.sqrt(a2+(1.-a2)*vz*vz)
        out[k:k+chunk]=np.sum(_fresnel(vh)*D/(dv*dl)*weight,axis=(1,2))
    if not np.isfinite(out).all() or (out<0).any() or (out>1).any():raise RuntimeError('directional albedo failed physical bounds')
    return out.reshape(shape)

def cosine_average(view_axis,remaining):
    """Exact 2*int A(mu)*mu dmu of piecewise-linear interpolant."""
    u=np.asarray(view_axis,dtype=np.float64);a=np.asarray(remaining,dtype=np.float64)
    if u.ndim!=1 or len(u)<2 or a.ndim<1 or a.shape[-1]!=len(u) or not np.isfinite(u).all() or u[0]!=0. or u[-1]!=1. or (np.diff(u)<=0).any():raise ValueError('invalid full view axis')
    _finite_between(a,0.,1.,'remaining albedo');lo=u[:-1];d=np.diff(u);q=a[...,:-1];r=a[...,1:]
    return np.sum(2.*d*(lo*(q+r)*.5+d*(q/6.+r/3.)),axis=-1)

@dataclass(frozen=True)
class DirectionalAlbedo:
    roughness:np.ndarray
    view_cosine:np.ndarray
    remaining:np.ndarray
    average:np.ndarray=field(init=False)
    def __post_init__(self):
        r=np.array(self.roughness,dtype=np.float64,copy=True);u=np.array(self.view_cosine,dtype=np.float64,copy=True);a=np.array(self.remaining,dtype=np.float64,copy=True)
        if r.ndim!=1 or u.ndim!=1 or not 2<=len(r)<=129 or not 2<=len(u)<=257 or a.shape!=(len(r),len(u)):raise ValueError('invalid table dimensions')
        _finite_between(r,ROUGH_MIN,ROUGH_MAX,'roughness axis')
        if (np.diff(r)<=0).any():raise ValueError('invalid roughness order')
        avg=cosine_average(u,a)
        if (avg<=0).any() or (avg>1.+1e-14).any():raise ValueError('invalid diffuse complement integral')
        for x in (r,u,a,avg):x.setflags(write=False)
        for key,val in (('roughness',r),('view_cosine',u),('remaining',a),('average',avg)):object.__setattr__(self,key,val)
    @property
    def abar(self):return self.average
    @property
    def mu(self):return self.view_cosine
    def lookup(self,roughness,view_cosine):
        r=_finite_between(roughness,self.roughness[0],self.roughness[-1],'table roughness');u=_finite_between(view_cosine,0.,1.,'view cosine');r,u=np.broadcast_arrays(r,u)
        ri=np.clip(np.searchsorted(self.roughness,r,side='right')-1,0,len(self.roughness)-2);ui=np.clip(np.searchsorted(self.view_cosine,u,side='right')-1,0,len(self.view_cosine)-2)
        tr=(r-self.roughness[ri])/(self.roughness[ri+1]-self.roughness[ri]);tu=(u-self.view_cosine[ui])/(self.view_cosine[ui+1]-self.view_cosine[ui])
        a0=(1.-tu)*self.remaining[ri,ui]+tu*self.remaining[ri,ui+1];a1=(1.-tu)*self.remaining[ri+1,ui]+tu*self.remaining[ri+1,ui+1]
        return (1.-tr)*a0+tr*a1,(1.-tr)*self.average[ri]+tr*self.average[ri+1]

def build_directional_albedo(*,rough_nodes=65,view_nodes=193,order_mu=96,order_phi=192):
    nr=_integer(rough_nodes,2,129,'roughness nodes');nv=_integer(view_nodes,2,257,'view nodes');nm=_integer(order_mu,16,512,'polar order');np_=_integer(order_phi,32,2048,'azimuth order')
    if nr*nv*nm*np_>600_000_000:raise ValueError('albedo table work bound')
    r=ROUGH_MIN+(ROUGH_MAX-ROUGH_MIN)*np.linspace(0.,1.,nr)**2;r[-1]=ROUGH_MAX;u=np.linspace(0.,1.,nv)**2
    a=np.stack([1.-specular_directional_albedo(x,u,order_mu=nm,order_phi=np_) for x in r]);return DirectionalAlbedo(r,u,a)

TABLE_VERSION='neutral-ggx-dielectric-albedo-v1'
def save_table(table,destination):
    if not isinstance(table,DirectionalAlbedo):raise ValueError('expected DirectionalAlbedo')
    np.savez_compressed(destination,version=np.array(TABLE_VERSION),ior=np.array(IOR),roughness=table.roughness,view_cosine=table.view_cosine,remaining=table.remaining,abar=table.abar)
def load_table(source):
    with np.load(source,allow_pickle=False) as data:
        if str(data['version'].item())!=TABLE_VERSION or float(data['ior'].item())!=IOR:raise ValueError('unsupported directional albedo model')
        t=DirectionalAlbedo(data['roughness'],data['view_cosine'],data['remaining']);ab=np.asarray(data['abar'],dtype=np.float64)
        if ab.shape!=t.abar.shape or not np.isfinite(ab).all() or not np.allclose(ab,t.abar,rtol=1e-13,atol=1e-15):raise ValueError('inconsistent cosine integral')
    return t

def main():
    import argparse
    from pathlib import Path
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('output',type=Path);p.add_argument('--rough-nodes',type=int,default=65);p.add_argument('--view-nodes',type=int,default=193);p.add_argument('--order-mu',type=int,default=96);p.add_argument('--order-phi',type=int,default=192);args=p.parse_args()
    if args.output.suffix!='.npz':raise ValueError('output must end in .npz')
    t=build_directional_albedo(rough_nodes=args.rough_nodes,view_nodes=args.view_nodes,order_mu=args.order_mu,order_phi=args.order_phi)
    save_table(t,args.output);print(f'saved {t.remaining.shape} IOR={IOR} E_spec range [{1-t.remaining.max():.9g}, {1-t.remaining.min():.9g}]')
if __name__=='__main__':main()

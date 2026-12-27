"""Radial dipole diffusion mass and exact mixture radial sampling.

Ideal homogeneous semi-infinite reduced scattering model; not a complete BSSRDF.
Distances mm, coefficients mm^-1. Independent of the decorative render.
"""
from __future__ import annotations
from dataclasses import dataclass
import math
import numpy as np
from numpy.polynomial.legendre import leggauss

@dataclass(frozen=True)
class Dipole:
    alpha: float
    kappa: float
    zr: float
    zv: float
    eta: float
    def __post_init__(self):
        if not (all(math.isfinite(x) for x in (self.alpha,self.kappa,self.zr,self.zv,self.eta)) and 0 < self.alpha <= 1 and 0 <= self.kappa <= math.sqrt(6)*1e4 and 1e-7<=self.zr<=self.zv<=1e7 and 1<=self.eta<=2.5):
            raise ValueError("invalid dipole")

def create(sigma_s_reduced:float,sigma_a:float,eta:float=1.5,order:int=128)->Dipole:
    if not (math.isfinite(sigma_s_reduced) and 1e-5<=sigma_s_reduced<=1e4 and math.isfinite(sigma_a) and 0<=sigma_a<=1e4 and math.isfinite(eta) and 1<=eta<=2.5 and isinstance(order,int) and not isinstance(order,bool) and 8<=order<=512):
        raise ValueError("invalid optical coefficients")
    st=sigma_s_reduced+sigma_a
    # Exact internal cosine-weighted dielectric escape under isotropic incidence,
    # evaluated using the external cosine change of variable; avoids TIR discontinuity.
    x,w=leggauss(order);u=(x+1)*.5;w=w*.5
    if eta==1: escape=1.
    else:
        ct=np.sqrt(u*u+(eta-1)*(eta+1))/eta
        rs=((u-eta*ct)/(u+eta*ct))**2;rp=((eta*u-ct)/(eta*u+ct))**2
        escape=2*np.sum(w*u*(1-.5*(rs+rp)))/(eta*eta)
    A=2/escape-1
    D=1/(3*st)
    return Dipole(sigma_s_reduced/st,math.sqrt(3*sigma_a*st),1/st,1/st+4*A*D,eta)

def _r(r,allow_inf=False):
    r=np.asarray(r,float)
    if np.any(r<0) or np.any(np.isnan(r)) or np.any(np.isneginf(r)) or (not allow_inf and not np.isfinite(r).all()) or np.any(r[np.isfinite(r)]>1e19):
        raise ValueError("radius out of range")
    return r

def density(m:Dipole,r):
    r=_r(r)
    ans=np.zeros_like(r)
    for z in (m.zr,m.zv):
        d=np.hypot(r,z);kd=m.kappa*d
        ans+=(z/d**3)*(1+kd)*np.exp(-kd)
    return ans*m.alpha/(4*np.pi)

def tail(m:Dipole,r):
    r=_r(r,True)
    ans=np.zeros_like(r)
    for z in (m.zr,m.zv):
        d=np.hypot(r,z)
        k=np.zeros_like(d)
        np.multiply(m.kappa,d,out=k,where=np.isfinite(d))
        ans+=z*np.exp(-k)/d
    return ans*m.alpha/2

def annulus(m:Dipole,lo,hi):
    lo,hi=np.broadcast_arrays(_r(lo),_r(hi,True))
    if np.any(hi<lo):raise ValueError("reversed interval")
    ans=np.zeros_like(lo)
    for z in (m.zr,m.zv):
        d0=np.hypot(lo,z);d1=np.hypot(hi,z)
        finite=np.isfinite(hi)
        dd=np.full_like(lo,np.inf)
        np.divide(np.where(finite,hi-lo,0.)*np.where(finite,hi+lo,0.),d0+d1,out=dd,where=finite)
        # Stable even when neighboring distances differ by less than one ULP.
        delta=np.full_like(dd,np.inf)
        delta[finite]=m.kappa*dd[finite]+np.log1p(dd[finite]/d0[finite])
        ans+=z*np.exp(-m.kappa*d0)/d0*(-np.expm1(-delta))
    return m.alpha*ans/2

def total(m:Dipole):
    return float(tail(m,0.))

def sample_radius(m:Dipole,u_component,u_survival):
    """Sample normalized radial mass; uniform azimuth independent.

    Two positive virtual-source terms mixed by integrated powers.
    Inverse in q=log(d/z): q + (kappa*z)*expm1(q) = -log(U).
    Fixed safeguarded vector Newton, bounds and convergence explicitly checked.
    """
    c,u=np.broadcast_arrays(np.asarray(u_component,float),np.asarray(u_survival,float))
    if c.size>2_000_000 or not(np.isfinite(c).all() and np.isfinite(u).all()) or np.any((c<0)|(c>=1)|(u<1e-12)|(u>1)):
        raise ValueError("invalid sampling uniforms")
    # Use relative weights even for extremely attenuated real depths.
    w=1/(1+math.exp(-min(745.,m.kappa*(m.zv-m.zr))))
    z=np.where(c<w,m.zr,m.zv);a=m.kappa*z;y=-np.log(u)
    # q <= y and q <= log1p(y/a) if a>0. Starting at upper bracket for convex f.
    div=np.full_like(y,np.inf);np.divide(y,a,out=div,where=a>0)
    q=np.minimum(y,np.log1p(div));q=np.where(y==0,0.,q)
    for _ in range(24):
        f=q+a*np.expm1(q)-y
        q=np.maximum(0.,q-f/(1+a*np.exp(q)))
    residual=np.abs(q+a*np.expm1(q)-y)
    if np.any(residual>2e-11*(1+y)):raise ArithmeticError("inverse not converged")
    r=z*np.sqrt(np.expm1(2*q))
    return r,z

def sample_cdf(m:Dipole,r):
    # Only meaningful if total diffuse power is representable.
    t=total(m)
    if t<=0: raise ValueError("zero representable diffuse power")
    return annulus(m,0.,r)/t

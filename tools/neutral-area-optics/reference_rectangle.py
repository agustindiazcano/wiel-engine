"""Standalone neutral art optics: finite unoccluded rectangular emitter.

Independent double-precision reference for the area-to-solid-angle conversion
and diffuse transfer. No scene visibility, shared renderer, or interactive code.
Uses direct quadrature + spherical polygon integral + adaptive SciPy quadrature.
"""
from dataclasses import dataclass
from pathlib import Path
import json, math, time
import numpy as np
from numpy.polynomial.legendre import leggauss
from scipy.integrate import dblquad

def unit(x):
    x=np.asarray(x,float)
    return x/np.linalg.norm(x)

@dataclass(frozen=True)
class Rectangle:
    center: np.ndarray
    u: np.ndarray # half-edge displacement, m
    v: np.ndarray # half-edge displacement, m
    radiance: np.ndarray # linear per-channel radiance
    def __post_init__(self):
        for attr in ('center','u','v','radiance'):
            q=np.asarray(getattr(self,attr),float)
            if q.shape!=(3,) or not np.isfinite(q).all(): raise ValueError(attr)
            object.__setattr__(self,attr,q)
        if np.linalg.norm(self.u)==0 or np.linalg.norm(self.v)==0 or abs(self.u@self.v)>1e-10*np.linalg.norm(self.u)*np.linalg.norm(self.v):raise ValueError('axes must be orthogonal')
        if (self.radiance<0).any():raise ValueError('radiance must be nonnegative')
    @property
    def area(self):return 4*np.linalg.norm(np.cross(self.u,self.v))
    @property
    def normal(self):return unit(np.cross(self.u,self.v))
    @property
    def corners(self):return np.array([self.center-self.u-self.v,self.center+self.u-self.v,self.center+self.u+self.v,self.center-self.u+self.v])

def evaluate_integrand(rect,p,n,s,t):
    """Irradiance integrand dE/(ds dt)/Le across [-1,1]^2."""
    q=rect.center+s[...,None]*rect.u+t[...,None]*rect.v
    ray=q-p;dist2=np.sum(ray*ray,axis=-1);direction=ray/np.sqrt(dist2)[...,None]
    return np.maximum(direction@n,0)*np.maximum(direction@(-rect.normal),0)*(rect.area/4)/dist2

def gauss(rect,p,n,k):
    p=np.asarray(p,float);n=unit(n)
    x,w=leggauss(k);s,t=np.meshgrid(x,x,indexing='ij')
    return float(np.sum(evaluate_integrand(rect,p,n,s,t)*w[:,None]*w[None,:]))*rect.radiance

def adaptive(rect,p,n):
    p=np.asarray(p,float);n=unit(n)
    # split each t integral analytically at receiver horizon if needed, rather
    # than rely on adaptive sampler discovering the piecewise cusp.
    def t_limits(s):
        A=(rect.center+s*rect.u-p)@n;B=rect.v@n
        if abs(B)<1e-15:return (-1.,1.) if A>0 else (0.,0.)
        cut=-A/B
        return (max(-1.,min(1.,cut)),1.) if B>0 else (-1.,min(1.,max(-1.,cut)))
    value,error=dblquad(lambda t,s: float(evaluate_integrand(rect,p,n,np.array(s),np.array(t))),-1,1,lambda s:t_limits(s)[0],lambda s:t_limits(s)[1],epsabs=1e-11,epsrel=1e-10)
    return value*rect.radiance,error

def polygon_formfactor(rect,p,n):
    """Exact clamped cosine integral of visible spherical rectangle polygon.

    For isolated unoccluded light only. Receiver normal clipping handles
    hemisphere support, not scene shadow or any occlusion query.
    """
    p=np.asarray(p,float);n=unit(n)
    if (p-rect.center)@rect.normal<=0:return np.zeros(3)
    corners=rect.corners
    # Clip polygon at receiver tangent plane, then normalize corner rays.
    clip=[]
    for a,b in zip(corners,np.roll(corners,-1,axis=0)):
        fa=(a-p)@n;fb=(b-p)@n
        if fa>=0:clip.append(a)
        if (fa>=0)!=(fb>=0):clip.append(a+(fa/(fa-fb))*(b-a))
    if len(clip)<3:return np.zeros(3)
    q=np.array([unit(a-p) for a in clip])
    W=np.zeros(3)
    for a,b in zip(q,np.roll(q,-1,axis=0)):
        c=np.cross(a,b);s=np.linalg.norm(c);theta=math.atan2(s,float(a@b))
        if s>1e-15:W+=theta*c/s
    return abs(.5*W@n)*rect.radiance

def axis_exact(a,b,h):
    """Exact irradiance / uniform radiance for parallel facing rectangles."""
    return 2*a/np.hypot(h,a)*np.arctan(b/np.hypot(h,a))+2*b/np.hypot(h,b)*np.arctan(a/np.hypot(h,b))

def rotation(axis,angle):
    x,y,z=unit(axis);c=math.cos(angle);s=math.sin(angle)
    K=np.array([[0,-z,y],[z,0,-x],[-y,x,0]])
    q=np.array([x,y,z])
    return c*np.eye(3)+(1-c)*np.outer(q,q)+s*K

def tests():
    Le=np.array([5.,4.625,4.])
    p=np.zeros(3);n=np.array([0.,0.,1.])
    rect=Rectangle([0,0,2.8],[.923076923,0,0],[0,-.72,0],Le)
    expected=axis_exact(.923076923,.72,2.8)*Le
    assert np.allclose(gauss(rect,p,n,48),expected,rtol=1e-12)
    assert np.allclose(polygon_formfactor(rect,p,n),expected,rtol=1e-12)
    # Rigid scene rotation and translation invariance.
    R=rotation([1.,2.,3.],1.23);shift=np.array([2.,-3.,.5])
    moved=Rectangle(R@rect.center+shift,R@rect.u,R@rect.v,Le)
    assert np.allclose(gauss(moved,R@p+shift,R@n,32),expected,rtol=1e-12)
    assert np.allclose(polygon_formfactor(moved,R@p+shift,R@n),expected,rtol=1e-12)
    # Emitted flux changes linearly with area for uniform radiance, irradiance
    # only approximately follows area at distant source; don't conflate them.
    far=Rectangle([0,0,500],rect.u,rect.v,Le)
    larger=Rectangle(far.center,2*far.u,far.v,Le)
    assert abs(larger.area/far.area-2)<1e-14
    diff_ratio=gauss(larger,p,n,24)/gauss(far,p,n,24)
    assert np.allclose(diff_ratio,2,rtol=1e-5)
    twice=Rectangle(rect.center,rect.u,rect.v,2*Le)
    assert np.allclose(gauss(twice,p,n,24),2*gauss(rect,p,n,24),rtol=1e-14)
    backwards=Rectangle(rect.center,rect.u,-rect.v,Le)
    assert np.allclose(gauss(backwards,p,n,24),0.)
    assert np.allclose(polygon_formfactor(backwards,p,n),0.)
    assert np.allclose(gauss(rect,p,-n,24),0.)
    # Hard crossed horizon, translated emitter, arbitrary receiver tangent.
    # Separate sample positions/normal angles rather than infer from a render.
    cases=[
      ('axis',rect,p,n),
      ('translated',Rectangle([.9,-.5,2.2],rect.u,rect.v,Le),p,n),
      ('tilted',Rectangle([.45,-.1,1.1],rotation([1,1,0],.55)@rect.u,rotation([1,1,0],.55)@rect.v,Le),p,unit([.2,.1,1.])),
      ('grazing',Rectangle([1.5,0,.4],rotation([0,1,0],1.0)@rect.u,rotation([0,1,0],1.0)@rect.v,Le),[0,0,0],unit([.6,.15,1.])),
      ('near',Rectangle([0,0,.35],rect.u,rect.v,Le),[0,0,0],n),
      ('horizon',Rectangle([1.2,0,.8],rect.u,rect.v,Le),[0,0,0],unit([-1,0,1.])),
    ]
    results={'axis_expected':expected.tolist(),'far_area_ratio':float(diff_ratio[0]),'cases':[]}
    for label,source,p0,n0 in cases:
      t=time.perf_counter();ref,err=adaptive(source,p0,n0);adaptive_s=time.perf_counter()-t
      poly=polygon_formfactor(source,p0,n0)
      assert np.allclose(poly,ref,rtol=3e-8,atol=1e-10),(label,poly,ref)
      row=dict(case=label,adaptive=ref.tolist(),adaptive_error_estimate=err,adaptive_seconds=adaptive_s,polygon=poly.tolist(),gauss={})
      for k in [4,8,12,16,32,64,128]:
        t=time.perf_counter();x=gauss(source,p0,n0,k);elapsed=time.perf_counter()-t
        row['gauss'][str(k)]={'seconds':elapsed,'absolute_max':float(np.max(np.abs(x-ref))),'relative_L2':float(np.linalg.norm(x-ref)/max(np.linalg.norm(ref),1e-15))}
      results['cases'].append(row)
    return results
if __name__=='__main__':
    import argparse
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--out',type=Path);args=p.parse_args()
    r=tests();text=json.dumps(r,indent=2)
    if args.out:args.out.write_text(text+'\n')
    print(text)

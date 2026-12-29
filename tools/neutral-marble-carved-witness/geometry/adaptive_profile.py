"""Certified chord approximation of a positive fluted surface of revolution.
Meters and radians. Independent decorative asset geometry; no runtime code.
"""
from __future__ import annotations
from dataclasses import dataclass
import math,numpy as np

def ss(t):
    t=np.clip(t,0.,1.)
    return t*t*(3-2*t)

@dataclass
class Profile:
    knots:np.ndarray
    bands:list[tuple[float,float,float,float,float]]
    flutes:int=12
    power:float=1.1
    def __post_init__(self):
        self.knots=np.asarray(self.knots,float)
        if self.knots.ndim!=2 or self.knots.shape[1]!=2 or not 2<=len(self.knots)<=1000 or not np.isfinite(self.knots).all() or not np.all(np.diff(self.knots[:,0])>0) or not np.all(self.knots[:,1]>0) or not isinstance(self.flutes,int) or not 1<=self.flutes<=64 or not 1<=self.power<=5:raise ValueError("invalid profile")
        self.z,self.r=self.knots.T
        self.h=np.diff(self.z);d=np.diff(self.r)/self.h
        self.m=np.zeros_like(self.z)
        for j in range(1,len(self.z)-1):
            if d[j-1]*d[j]>0:
                a=2*self.h[j]+self.h[j-1];b=self.h[j]+2*self.h[j-1]
                self.m[j]=(a+b)/(a/d[j-1]+b/d[j])
        self.breaks=list(self.z)
        for amp,start,rise,end,fall in self.bands:
            if not all(math.isfinite(x) for x in (amp,start,rise,end,fall)) or not (amp>=0 and self.z[0]<=start<end<=self.z[-1] and rise>0 and fall>0 and start+rise<=end-fall):raise ValueError("invalid band")
            self.breaks.extend([start,start+rise,end-fall,end])
        self.exact_breaks=np.unique(self.breaks)
        # Remove sub-picometer duplicates from sampled mesh rings. Exact breakpoints
        # remain in the derivative bound so tiny neighboring spans are not ignored.
        self.breaks=np.array([v for i,v in enumerate(self.exact_breaks) if i==0 or v-self.exact_breaks[i-1]>1e-12])
        self.breaks[-1]=self.z[-1]
        # Maximum sum of active band amplitudes, including overlapping supports.
        self.max_A=max((sum(amp for amp,start,rise,end,fall in self.bands if max(start,a)<min(end,b)) for a,b in zip(self.exact_breaks[:-1],self.exact_breaks[1:])),default=0.)
        self.max_R=float(max(self.r))
        if min(self.r)<=self.max_A:raise ValueError("radius not positive")
    def _idx(self,z):
        return np.clip(np.searchsorted(self.z,z,side='right')-1,0,len(self.z)-2)
    def R(self,z):
        z=np.asarray(z,float);j=self._idx(z);t=(z-self.z[j])/self.h[j]
        return (2*t**3-3*t*t+1)*self.r[j]+(-2*t**3+3*t*t)*self.r[j+1]+(t**3-2*t*t+t)*self.h[j]*self.m[j]+(t**3-t*t)*self.h[j]*self.m[j+1]
    def Rdd(self,z,j):
        t=(z-self.z[j])/self.h[j]
        return ((12*t-6)*(self.r[j]-self.r[j+1])+(6*t-4)*self.h[j]*self.m[j]+(6*t-2)*self.h[j]*self.m[j+1])/self.h[j]**2
    def A(self,z):
        z=np.asarray(z,float);out=np.zeros_like(z)
        for amp,start,rise,end,fall in self.bands:out+=amp*ss((z-start)/rise)*ss((end-z)/fall)
        return out
    def Rd(self,z):
        z=np.asarray(z,float);j=self._idx(z);t=(z-self.z[j])/self.h[j]
        return ((6*t*t-6*t)*(self.r[j]-self.r[j+1])+(3*t*t-4*t+1)*self.h[j]*self.m[j]+(3*t*t-2*t)*self.h[j]*self.m[j+1])/self.h[j]
    def Ad(self,z):
        z=np.asarray(z,float);out=np.zeros_like(z)
        for amp,start,rise,end,fall in self.bands:
            u=(z-start)/rise;v=(end-z)/fall
            U=np.clip(u,0.,1.);V=np.clip(v,0.,1.)
            out+=amp*(6*U*(1-U)/rise*ss(v)-ss(u)*6*V*(1-V)/fall)
        return out
    def normals(self,z,theta):
        z,theta=np.broadcast_arrays(z,theta);ph=.5+.5*np.cos(self.flutes*theta)
        f=ph**self.power;df=-.5*self.flutes*self.power*np.sin(self.flutes*theta)*ph**(self.power-1)
        r=self.R(z)-self.A(z)*f;rz=self.Rd(z)-self.Ad(z)*f;rt=-self.A(z)*df
        n=np.stack((r*np.cos(theta)+rt*np.sin(theta),r*np.sin(theta)-rt*np.cos(theta),-r*rz),axis=-1)
        return n/np.linalg.norm(n,axis=-1,keepdims=True)
    def z_bound(self,a,b):
        # Bound piecewise (including exact near-coincident knuckle/band breakpoints).
        cuts=np.r_[a,self.exact_breaks[(self.exact_breaks>a)&(self.exact_breaks<b)],b]
        M=0.
        for x,y in zip(cuts[:-1],cuts[1:]):
            j=self._idx(x)
            mr=max(abs(self.Rdd(x,j)),abs(self.Rdd(y,j)))
            ma=0.
            for amp,start,rise,end,fall in self.bands:
                # Check positive interval intersection, robust at adjacent binary floats.
                xx=max(x,start);yy=min(y,start+rise)
                if xx<yy:ma+=amp*max(abs(6-12*(xx-start)/rise),abs(6-12*(yy-start)/rise))/rise**2
                xx=max(x,end-fall);yy=min(y,end)
                if xx<yy:ma+=amp*max(abs(6-12*(end-xx)/fall),abs(6-12*(end-yy)/fall))/fall**2
            M=max(M,mr+ma)
        return float(M*(b-a)**2/8)
    def theta_bound(self,a,b):
        # a,b in first half-period; paired/repeated by symmetry.
        n,p=self.flutes,self.power
        hi=float(.5+.5*math.cos(n*a));lo=float(.5+.5*math.cos(n*b));lo=max(0.,lo);hi=min(1.,hi)
        def fp(t):return p*n*t**(p-.5)*math.sqrt(max(0.,1-t))
        def fpp(t):
            if t==0 and p==1:return .5*n*n
            return p*n*n*t**(p-1)*(p-.5-p*t)
        x=(2*p-1)/(2*p);x2=(p-1)*(p-.5)/p**2
        mf=max(fp(lo),fp(hi),fp(x) if lo<x<hi else 0.)
        mff=max(abs(fpp(lo)),abs(fpp(hi)),abs(fpp(x2)) if lo<x2<hi else 0.)
        M=math.hypot(self.max_R+self.max_A*mff,2*self.max_A*mf)
        return M*(b-a)**2/8
    def points(self,z,theta):
        z,theta=np.broadcast_arrays(z,theta)
        f=(.5+.5*np.cos(self.flutes*theta))**self.power
        r=self.R(z)-self.A(z)*f
        return np.stack((r*np.cos(theta),r*np.sin(theta),z),axis=-1)

def split(a,b,fn,tol,depth=0):
    if fn(a,b)<=tol:return [a,b]
    if depth>=20:raise ArithmeticError("subdivision budget")
    m=(a+b)/2
    return split(a,m,fn,tol,depth+1)[:-1]+split(m,b,fn,tol,depth+1)

def adaptive(profile:Profile,tol:float,angle_fraction=.6,z_fraction=.3):
    if not math.isfinite(tol) or not 1e-6<=tol<=.01:raise ValueError("invalid tolerance")
    if not (0<angle_fraction<1 and 0<z_fraction<1 and angle_fraction+z_fraction<=1):raise ValueError("invalid budget fractions")
    p=profile;n=p.flutes
    half=np.array(split(0.,math.pi/n,p.theta_bound,angle_fraction*tol))
    one=np.r_[half,2*math.pi/n-half[-2::-1]]
    one_e=np.array([p.theta_bound(a,b) for a,b in zip(half[:-1],half[1:])]);one_e=np.r_[one_e,one_e[::-1]]
    th=np.concatenate([one[:-1]+j*2*math.pi/n for j in range(n)])
    et=np.tile(one_e,n)
    z=np.array([v for a,b in zip(p.breaks[:-1],p.breaks[1:]) for v in split(a,b,p.z_bound,z_fraction*tol)[:-1]]+[p.breaks[-1]])
    # Triangular interpolation differs from tensor bilinear by B uv,
    # where B is the corner mixed difference. Max magnitude ||B||/4.
    for _ in range(20):
        pos=p.points(z[:,None],th[None,:])
        dx=np.roll(pos,-1,axis=1)-pos
        mixed=np.linalg.norm(dx[1:]-dx[:-1],axis=2)/4
        ez=np.array([p.z_bound(a,b) for a,b in zip(z[:-1],z[1:])])
        certificate=ez[:,None]+et[None,:]+mixed
        bad=np.max(certificate,axis=1)>tol
        if not np.any(bad):return z,th,float(certificate.max()),certificate
        z=np.sort(np.r_[z,(z[:-1][bad]+z[1:][bad])/2])
    raise ArithmeticError("mixed-error subdivision budget")

def mesh(p,z,th):
    v=p.points(z[:,None],th[None,:]).reshape(-1,3)
    n=len(th);k=len(z);b=len(v);idx=np.arange(n);next_idx=(idx+1)%n
    q=np.arange(k-1)[:,None]*n+idx
    h=np.arange(k-1)[:,None]*n+next_idx
    a=np.stack((q,h,h+n),axis=-1);c=np.stack((q,h+n,q+n),axis=-1)
    f=np.concatenate((a.reshape(-1,3),c.reshape(-1,3),np.stack((np.full(n,b),next_idx,idx),axis=1),np.stack((np.full(n,b+1),(k-1)*n+idx,(k-1)*n+next_idx),axis=1)))
    return np.vstack((v,[0,0,z[0]],[0,0,z[-1]])),f.astype(np.int32)

def dense_witness(p,z,th,steps=9):
    # Exact parameter samples vs actual triangle interpolant; independent of certificate.
    v=p.points(z[:,None],th[None,:]);q0=v[:-1];q1=np.roll(v,-1,axis=1)[:-1];q2=np.roll(v,-1,axis=1)[1:];q3=v[1:]
    next_th=np.r_[th[1:],2*math.pi]
    mx=0.;sq=0.;count=0
    for u in np.linspace(0,1,steps):
      for t in np.linspace(0,1,steps):
        # u horizontal angular coordinate, t vertical.
        x=p.points((z[:-1]+t*np.diff(z))[:,None],(th+u*(next_th-th))[None,:])
        approx=(1-u)*q0+(u-t)*q1+t*q2 if t<=u else (1-t)*q0+u*q2+(t-u)*q3
        err=np.linalg.norm(x-approx,axis=-1);mx=max(mx,float(err.max()));sq+=float((err*err).sum());count+=err.size
    return dict(max_error_m=mx,rmse_m=math.sqrt(sq/count),sample_count=count)

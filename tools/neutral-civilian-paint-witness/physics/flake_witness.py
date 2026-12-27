"""Illustrative stationary Poisson Boolean marked-coverage filtering, not a BRDF.
Coordinates and disk radius in micrometers; model assumes stationary equal-radius disks.
"""
from dataclasses import dataclass
import numpy as np, math, time, json
from scipy.special import roots_legendre

@dataclass(frozen=True)
class Flakes:
    radius_um:float=12.5
    coverage:float=.18
    active_probability:float=.10
    def __post_init__(self):
        if not (math.isfinite(self.radius_um) and 0<self.radius_um<=1000 and math.isfinite(self.coverage) and 0<=self.coverage<1 and math.isfinite(self.active_probability) and 0<=self.active_probability<=1):raise ValueError('invalid flake model')
    @property
    def density(self):return -math.log1p(-self.coverage)/(math.pi*self.radius_um**2)
    @property
    def active_density(self):return self.density*self.active_probability
    @property
    def mean(self):return -math.expm1(-self.active_density*math.pi*self.radius_um**2)
    def covariance(self,d):
        d=np.asarray(d,float)
        if not np.isfinite(d).all() or np.any(d<0):raise ValueError('distance out of range')
        r=self.radius_um;x=np.clip(d/(2*r),0,1);overlap=2*r*r*(np.arccos(x)-x*np.sqrt(1-x*x))
        return np.exp(-2*self.active_density*math.pi*r*r)*np.expm1(self.active_density*overlap)
    def variance(self,s,order=256):
        if not math.isfinite(s) or s<=0 or not isinstance(order,int) or not 8<=order<=512:raise ValueError('invalid footprint or quadrature order')
        x,w=roots_legendre(order);limit=min(s,2*self.radius_um);x=(x+1)*limit/2;w=w*limit/2
        return float(4*np.sum((w*(s-x))[:,None]*(w*(s-x))[None,:]*self.covariance(np.hypot(x[:,None],x[None,:])))/s**4)
    def discrete_variance(self,k,pitch):
        if not isinstance(k,int) or not 1<=k<=10000 or not math.isfinite(pitch) or pitch<=0 or 2*self.radius_um/pitch>1000:raise ValueError('invalid sampled footprint')
        l=np.arange(-min(k-1,int(2*self.radius_um/pitch)),min(k-1,int(2*self.radius_um/pitch))+1)
        return float(np.sum((k-abs(l))[:,None]*(k-abs(l))[None,:]*self.covariance(pitch*np.hypot(l[:,None],l[None,:])))/k**4)
    def moments(self,order=128):
        if not isinstance(order,int) or not 8<=order<=512:raise ValueError('invalid quadrature order')
        x,w=roots_legendre(order);x=self.radius_um*(x+1);w=self.radius_um*w;c=self.covariance(x)
        return np.array([2*np.pi*np.sum(w*x*c),-8*np.sum(w*x*x*c),2*np.sum(w*x**3*c)])
    def fast(self,s,coef):
        s=np.asarray(s,np.float64);coef=np.asarray(coef,np.float64)
        if not np.isfinite(s).all() or np.any(s<2*self.radius_um) or coef.shape!=(3,) or not np.isfinite(coef).all():raise ValueError('moment formula requires s >= diameter and valid coefficients')
        out=(coef[0]+coef[1]/s+coef[2]/s**2)/s**2
        if np.any(out<0):raise ValueError('invalid moments or cancellation')
        return out
    def field(self,N,pitch,rng):
        if not isinstance(N,int) or not 1<=N<=4096 or not math.isfinite(pitch) or pitch<=0 or N*pitch<=4*self.radius_um or self.radius_um/pitch>32:raise ValueError('invalid periodic field size')
        L=N*pitch;n=rng.poisson(self.active_density*L*L);R=math.ceil(self.radius_um/pitch)+1
        if n*(2*R+1)**2>10_000_000:raise ValueError('field budget')
        pos=rng.uniform(0,L,(n,2))/pitch;out=np.zeros((N,N),bool);grid=np.stack(np.meshgrid(np.arange(-R,R+1),np.arange(-R,R+1),indexing='ij'),-1).reshape(-1,2)
        ids=np.floor(pos).astype(int)[:,None,:]+grid;keep=np.sum(((ids+.5)-pos[:,None,:])**2,axis=-1)<=(self.radius_um/pitch)**2;pts=ids[keep]%N;out[pts[:,0],pts[:,1]]=True
        return out

def witness():
 m=Flakes();rng=np.random.default_rng(5731);pitch=2.5;N=2048;ks=[10,20,40,80,160];runs=24;means={k:[] for k in ks};t=time.perf_counter()
 for _ in range(runs):
  a=m.field(N,pitch,rng)
  for k in ks:
   n=N//k;x=a[:n*k,:n*k].reshape(n,k,n,k).mean(axis=(1,3)).ravel();means[k].append(x)
 elapsed=time.perf_counter()-t;stats=[]
 for k in ks:
  a=np.concatenate(means[k]);s=k*pitch;d=m.discrete_variance(k,pitch);v=m.variance(s);stats.append(dict(width_um=s,samples=len(a),expected_mean=m.mean,observed_mean=float(a.mean()),obs_sd=float(a.std()),expected_sd=d**.5,continuous_sd=v**.5,continuum_refinement=abs(m.variance(s,128)/v-1),relative_sd_error=float(a.std()/d**.5-1),point_naive_sd=(m.mean*(1-m.mean)/(k*k))**.5,point_naive_underestimate=((m.mean*(1-m.mean)/(k*k))/d)**.5))
 # Warm cached two-dimensional oracle vs exact moment reduction; same support domain.
 x,w=roots_legendre(128);x=m.radius_um*(x+1);w=m.radius_um*w;kernel=4*w[:,None]*w[None,:]*m.covariance(np.hypot(x[:,None],x[None,:]));coef=m.moments(128);fine=m.moments(256)
 sizes=np.exp(np.random.default_rng(820).uniform(np.log(25),np.log(6000),256))
 def direct(s):return np.array([np.sum(kernel*(a-x)[:,None]*(a-x)[None,:])/a**4 for a in s])
 def fast(s):return m.fast(s,coef)
 a=direct(sizes);b=fast(sizes);times=[[],[]]
 for k in range(15):
  for i,fn in enumerate([direct,fast] if k%2==0 else [fast,direct]):
   t=time.perf_counter();fn(sizes);times[i if k%2==0 else 1-i].append(time.perf_counter()-t)
 return {'scope':'Illustrative stationary Boolean marked coverage, not a measured BRDF or calibrated paint','parameters':m.__dict__,'rho_mm2_inverse':m.density*1e6,'active_rho_mm2_inverse':m.active_density*1e6,'mean':m.mean,'raster_seed':5731,'periodic_grid':[N,N],'pitch_um':pitch,'fields':runs,'reference_seconds':elapsed,'footprints':stats,'camera_examples':[{'physical_width_um':s,'sd':m.variance(s)**.5} for s in [42,780,6000]],'coefficients':coef.tolist(),'coefficient_refinement_relative_max':float(np.max(np.abs(coef/fine-1))), 'benchmark_seed':820,'benchmark_count':len(sizes),'relative_error_max':float(abs(b/a-1).max()),'direct_median_s':float(np.median(times[0])),'fast_median_s':float(np.median(times[1])),'speed_ratio':float(np.median(times[0])/np.median(times[1]))}
if __name__=='__main__': print(json.dumps(witness(),indent=2))

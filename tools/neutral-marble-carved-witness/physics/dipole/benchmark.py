"""Reproducible ideal-dipole reference measurements, not renderer speed."""
import json,time,math,numpy as np
from numpy.polynomial.legendre import leggauss
from scipy.integrate import quad
from scipy.optimize import brentq
from dipole import create,density,annulus,total,tail,sample_radius,sample_cdf

def witness():
    rng=np.random.default_rng(1701)
    rgb=[("R",2.19,.0021),("G",2.62,.0041),("B",3.00,.0071)]
    marble=[]
    for name,ss,sa in rgb:
        m=create(ss,sa,1.5);power=total(m)
        rads=[.1,.5,1.,2.,5.,10.,20.,50.]
        marble.append(dict(channel=name,reduced_scattering_per_mm=ss,absorption_per_mm=sa,eta=1.5,transport_length_mm=1/(ss+sa),diffusion_length_mm=1/m.kappa,diffuse_power=power,radii_mm=rads,cdf=sample_cdf(m,np.array(rads)).tolist(),radius_p50_mm=brentq(lambda r:float(sample_cdf(m,r))-.5,0,1000),radius_p90_mm=brentq(lambda r:float(sample_cdf(m,r))-.9,0,1000),radius_p99_mm=brentq(lambda r:float(sample_cdf(m,r))-.99,0,1000)))
    m=create(2.62,.0041,1.5)
    lo=rng.uniform(0,12.,4096);hi=lo+rng.uniform(.002,20.,4096)
    # Fixed cached independent quadrature across moderate intervals; actual tolerance checked separately.
    def direct(order):
        x,w=leggauss(order);return x,w
    x,w=direct(128);x2,w2=direct(256)
    def quad_many(x,w):
        mid=(lo+hi)/2;half=(hi-lo)/2
        r=mid[:,None]+half[:,None]*x
        return half*np.sum(w*2*np.pi*r*density(m,r),axis=1)
    def exact():return annulus(m,lo,hi)
    a=quad_many(x,w);b=quad_many(x2,w2);c=exact()
    times=[[],[]]
    for j in range(7):
        for k,f in ([ (0,lambda:quad_many(x,w)),(1,exact)] if j%2==0 else [(1,exact),(0,lambda:quad_many(x,w))]):
            t=time.perf_counter();f();times[k].append(time.perf_counter()-t)
    # Independent adaptive oracle across 48 randomized materials under varied optical thickness.
    held=[]
    for j in range(48):
        ss=10**rng.uniform(-1,1.3);sa=10**rng.uniform(-5,-.3);n=rng.uniform(1,2.3);z=create(ss,sa,n)
        low=float(rng.uniform(0,5)*z.zr);high=low+float(rng.uniform(.05,15)*z.zv)
        oracle=quad(lambda r:2*np.pi*r*float(density(z,r)),low,high,epsabs=2e-12,epsrel=1e-10)[0]
        got=float(annulus(z,low,high));held.append(abs(got-oracle))
    u=rng.uniform(1e-12,1,1_000_000);comp=rng.random(len(u));r,z=sample_radius(m,comp,u);d=np.hypot(r,z);survival=z/d*np.exp(-m.kappa*(d-z))
    empirical={str(x):dict(expected=float(sample_cdf(m,x)),observed=float(np.mean(r<=x))) for x in [.1,.5,1,2,5,10,20,50]}
    return dict(scope="Ideal semi-infinite homogeneous dipole diffusion only; no finite shape, heterogeneous veins, boundary angular radiance factor or single scattering. Material coefficients from Jensen2001 Fig5(b), empirical eta, exact hemispheric Fresnel diffuse return replaces fitted polynomial. No calibrated specimen or GPU benchmark.",marble=marble,interval_count=len(lo),interval_seed=1701,quad_abs_error=float(np.max(abs(a-c))),quad_refinement=float(np.max(abs(a-b))),heldout_material_count=len(held),heldout_adaptive_max_abs_error=float(max(held)),median_quadrature_s=float(np.median(times[0])),median_closed_s=float(np.median(times[1])),cpu_stage_ratio=float(np.median(times[0])/np.median(times[1])),quadrature_grid_bytes=int(len(lo)*len(x)*8),analytic_batch_width=len(lo),sample_count=len(u),inverse_survival_max_abs_error=float(np.max(abs(survival-u))),sample_cdf=empirical,worst_cdf_error=float(max(abs(x['expected']-x['observed']) for x in empirical.values())))

if __name__=='__main__':print(json.dumps(witness(),indent=2))

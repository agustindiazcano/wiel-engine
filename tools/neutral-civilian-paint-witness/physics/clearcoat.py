"""Exact scalar radiometric smooth dielectric coat over ideal Lambertian substrate.
Neutral automotive decorative material witness, not metallic BRDF or runtime integration.
"""
from __future__ import annotations
from dataclasses import dataclass
import math
import numpy as np
from numpy.polynomial.legendre import leggauss

def fresnel_external(mu,n):
    mu=np.asarray(mu,np.float64)
    if not math.isfinite(n) or not 1<=n<=2.5 or not np.isfinite(mu).all() or np.any((mu<0)|(mu>1)):raise ValueError('external cosine/IOR out of range')
    if n==1:return np.zeros_like(mu),mu.copy()
    ct=np.sqrt(mu*mu+(n-1)*(n+1))/n
    rs=((mu-n*ct)/(mu+n*ct))**2;rp=((n*mu-ct)/(n*mu+ct))**2
    return .5*(rs+rp),ct

def attenuation(depth,mu):
    if depth==0:return np.ones_like(mu)
    return np.exp(np.divide(-depth,mu,out=np.full_like(mu,-np.inf),where=mu>0))

@dataclass(frozen=True)
class Coat:
    n:float
    tau:float
    escape:float
    returned:float
    absorbed:float

def prepare(n=1.5,tau=0.,order=128):
    if not math.isfinite(n) or not 1<=n<=2.5 or not math.isfinite(tau) or not 0<=tau<=10 or not isinstance(order,int) or isinstance(order,bool) or not 8<=order<=512:raise ValueError('invalid coat parameters')
    # Split total-internal-reflection domain. External cosine variable gives
    # 2 mu_inside dmu_inside = 2 mu_out dmu_out / n² exactly.
    x,w=leggauss(order);u=(x+1)*.5;w=w*.5
    r,ct=fresnel_external(u,n);q=attenuation(tau,ct)
    esc=2*np.sum(w*u*(1-r)*q)/(n*n)
    returned_external=2*np.sum(w*u*r*q*q)/(n*n)
    critical=math.sqrt((n-1)*(n+1))/n;inside=u*critical
    returned_tir=2*critical*np.sum(w*inside*attenuation(2*tau,inside)) if critical>0 else 0.
    ret=returned_external+returned_tir;absorb=1-esc-ret
    if min(esc,ret,absorb)<-5e-12 or esc+ret>1+5e-12:raise ArithmeticError('quadrature energy closure')
    # remove only sub-machine epsilon negative residual due quadrature
    return Coat(n,tau,float(esc),float(ret),float(max(0,absorb)))

def check(coat,rho,mu):
    if not isinstance(coat,Coat) or not (1<=coat.n<=2.5 and 0<=coat.tau<=10) or not all(math.isfinite(x) and 0<=x<=1+5e-12 for x in (coat.escape,coat.returned,coat.absorbed)) or abs(coat.escape+coat.returned+coat.absorbed-1)>5e-12:raise ValueError('invalid prepared coat')
    rho,mu=np.broadcast_arrays(np.asarray(rho,np.float64),np.asarray(mu,np.float64))
    if rho.size>2_000_000 or not np.isfinite(rho).all() or np.any((rho<0)|(rho>1)) or not np.isfinite(mu).all() or np.any((mu<0)|(mu>1)):raise ValueError('invalid albedo/incidence')
    return rho,mu

def resolved(coat,rho,mu):
    """Components of incident unit power: specular R, diffuse escape, substrate absorption, coat absorption."""
    rho,mu=check(coat,rho,mu);F,ct=fresnel_external(mu,coat.n);q=attenuation(coat.tau,ct);S=(1-F)*q;den=1-rho*coat.returned
    if np.any(den<=0):raise ArithmeticError('invalid return loop')
    return np.stack((F,S*rho*coat.escape/den,S*(1-rho)/den,(1-F)*(1-q)+S*rho*coat.absorbed/den),axis=-1)

def diffuse_brdf(coat,rho,mu_i,mu_o):
    rho,mu_i,mu_o=np.broadcast_arrays(np.asarray(rho,float),np.asarray(mu_i,float),np.asarray(mu_o,float))
    rho,mu_i=check(coat,rho,mu_i);_,mu_o=check(coat,rho,mu_o)
    ri,ci=fresnel_external(mu_i,coat.n);ro,co=fresnel_external(mu_o,coat.n)
    qi=attenuation(coat.tau,ci);qo=attenuation(coat.tau,co)
    return (1-ri)*qi*(1-ro)*qo*rho/(math.pi*coat.n**2*(1-rho*coat.returned))

def explicit_bounces(coat,rho,mu,tol=1e-13,max_bounces=1024):
    rho,mu=check(coat,rho,mu);F,ct=fresnel_external(mu,coat.n);q=attenuation(coat.tau,ct);p=(1-F)*q;sub=np.zeros_like(p);esc=np.zeros_like(p);absorb=(1-F)*(1-q)
    for i in range(max_bounces):
        sub+=p*(1-rho);rr=p*rho;esc+=rr*coat.escape;absorb+=rr*coat.absorbed;p=rr*coat.returned
        if np.max(p,initial=0.)<tol:break
    else:raise ArithmeticError('bounce sum failed to converge')
    return np.stack((F,esc,sub,absorb),axis=-1),i+1

if __name__=='__main__':
    import argparse,json,time
    p=argparse.ArgumentParser();p.add_argument('output');a=p.parse_args();rng=np.random.default_rng(812);mu=rng.uniform(0,1,65536);rho=rng.uniform(0,1,65536)
    report=[]
    for n in (1.3,1.5,1.7,2.0):
     for tau in (0.,.03,.15):
      coat=prepare(n,tau);f=resolved(coat,rho,mu);b,steps=explicit_bounces(coat,rho,mu);t0=[];t1=[]
      for _ in range(5):
       t=time.perf_counter();resolved(coat,rho,mu);t0.append(time.perf_counter()-t);t=time.perf_counter();explicit_bounces(coat,rho,mu);t1.append(time.perf_counter()-t)
      naive=f[:,0]+rho;atten=f[:,0]+(1-f[:,0])*rho;dhr=f[:,0]+f[:,1]
      report.append({'ior':n,'tau':tau,'E':coat.escape,'C':coat.returned,'A':coat.absorbed,'sample_count':len(mu),'direct_vs_bounce_max':float(np.max(np.abs(f-b))),'max_closure':float(np.max(np.abs(f.sum(axis=-1)-1))),'min_component':float(f.min()),'bounces':steps,'closed_form_median_s':float(np.median(t0)),'explicit_bounces_median_s':float(np.median(t1)),'speed_ratio':float(np.median(t1)/np.median(t0)),'naive_add_nonpassive_fraction':float(np.mean(naive>1)), 'naive_add_DHR_rmse':float(np.sqrt(np.mean((naive-dhr)**2))), 'single_entry_attenuation_DHR_rmse':float(np.sqrt(np.mean((atten-dhr)**2)))})
    with open(a.output,'w') as o:json.dump(report,o,indent=2)

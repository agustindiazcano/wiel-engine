import json,numpy as np,time
from scipy.special import roots_hermitenorm
from scipy.integrate import quad
from numpy.polynomial.legendre import leggauss
from beckmann_moments import *
rng=np.random.default_rng(9741)
def cov(eigs,th):
 R=np.array([[np.cos(th),-np.sin(th)],[np.sin(th),np.cos(th)]])
 return (R*np.asarray(eigs))@R.T
errs=[]
for _ in range(48):
 m=rng.uniform(-.35,.35,2);b=rng.uniform(-.04,.04,2)
 M=cov(rng.uniform(.002,.015,2),rng.uniform(0,np.pi));B=cov(rng.uniform(.018,.06,2),rng.uniform(0,np.pi))
 s=rng.normal(size=(64,2))*.3+m+b;mu,C=exact_gauss(m,M,b,B)
 expect=pdf(prepare([1],[mu],[C]),s);base=prepare([1],[b],[B]);vals=[]
 for o in [24,48]:
  z,w=roots_hermitenorm(o);w/=np.sqrt(2*np.pi)
  pp=np.stack(np.meshgrid(z,z,indexing='ij'),axis=-1).reshape(-1,2)@np.linalg.cholesky(M).T+m
  vals.append(pdf(base,s[:,None,:]-pp[None,:,:])@(w[:,None]*w[None,:]).ravel())
 errs.append([np.max(abs(expect-vals[1])),np.max(abs(vals[0]-vals[1]))])
report={'scope':'Common tangent slope Gaussian composition, finite mixture moment-fit diagnostic, projected NDF probability not full BRDF energy; no runtime renderer claim','gaussian_truth_error_refinement':np.max(errs,axis=0).tolist()}
def gh_mixture(order,M,mu,B):
 z,w=roots_hermitenorm(order);w/=np.sqrt(2*np.pi)
 s=np.stack(np.meshgrid(z,z,indexing='ij'),axis=-1).reshape(-1,2)@np.linalg.cholesky(M).T+mu
 return (w[:,None]*w[None,:]).ravel(),s,np.broadcast_to(B,(len(s),2,2))
case={}
case['unimodal_quadrature']=gh_mixture(9,cov([.012,.035],.63),[.15,-.08],cov([.03,.04],.2))
case['bimodal']=(np.array([.5,.5]),np.array([[-.3,.02],[.3,.02]]),np.broadcast_to(np.eye(2)*.08**2/2,(2,2,2)))
case['large_bimodal']=(np.array([.45,.55]),np.array([[-1.2,-.65],[1.2,.65]]),np.stack([cov([.006,.018],.4),cov([.012,.004],1.1)]))
case['heteroscedastic']=(np.array([.8,.2]),np.array([[0.,0.],[0.,0.]]),np.stack([cov([.005,.009],.3),cov([.08,.15],1.)]))
trap=getattr(np,'trapezoid',None) or np.trapz
report['cases']={}
for name,(w,m,C) in case.items():
 M,V=moment_fit(w,m,C);exact=prepare(w,m,C);fit=prepare([1],[M],[V]);lim=np.max(abs(m))+8*np.sqrt(max(np.linalg.eigvalsh(V).max(),np.linalg.eigvalsh(C).max()))
 g=np.linspace(-lim,lim,1001);xx,yy=np.meshgrid(g,g,indexing='ij');s=np.stack([xx,yy],axis=-1).reshape(-1,2)
 bins=[]
 for p in (exact,fit):
  a=np.concatenate([pdf(p,s[i:i+16000]) for i in range(0,len(s),16000)]).reshape(len(g),len(g));bins.append(a)
 a,b=bins;inte=lambda v:float(trap(trap(v,x=g,axis=1),x=g))
 row=dict(exact_mass=inte(a),fit_mass=inte(b),L1=inte(abs(a-b)),relL2=float(np.sqrt(inte((a-b)**2)/inte(a*a))),peak_ratio=float(b.max()/a.max()),center_pdf_ratio=float(pdf(fit,M)/pdf(exact,M)),moments_mean=M.tolist(),moments_cov=V.tolist())
 k=rng.choice(len(w),size=100000,p=w);pts=m[k]+np.einsum('nij,nj->ni',np.linalg.cholesky(C[k]),rng.normal(size=(len(k),2)))
 row['sample_mean_abs_err']=float(abs(pts.mean(axis=0)-M).max());row['sample_cov_abs_err']=float(abs(np.cov(pts,rowvar=False,bias=True)-V).max());report['cases'][name]=row
w,m,C=case['unimodal_quadrature'];M,V=moment_fit(w,m,C);exact=prepare(w,m,C);fit=prepare([1],[M],[V]);s=rng.uniform(-1,1,(16000,2))
times=[[],[]]
for j in range(9):
 for i,p in ([(0,exact),(1,fit)] if j%2==0 else [(1,fit),(0,exact)]):
  t=time.perf_counter();out=pdf(p,s);times[i].append(time.perf_counter()-t)
report['unimodal_cpu']={'exact_s':float(np.median(times[0])),'fit_s':float(np.median(times[1])),'ratio':float(np.median(times[0])/np.median(times[1])),'max_error':float(abs(pdf(exact,s)-pdf(fit,s)).max())}
norm={}
for alpha in [1e-3,.005,.05,.5,2.]:
 pr=prepare([1],[[0,0]],[np.eye(2)*alpha**2/2]);bounds=sorted(set(np.clip([0,np.arctan(alpha*.1),np.arctan(alpha),np.arctan(alpha*4),np.arctan(alpha*10),np.pi/2],0,np.pi/2)))
 area=sum(quad(lambda th:float(ndf(pr,np.array([np.tan(th),0.])))*2*np.pi*np.cos(th)*np.sin(th),a,b,epsabs=1e-13,epsrel=1e-12)[0] for a,b in zip(bounds,bounds[1:]))
 norm[str(alpha)]=area
pr=prepare([1],[[.22,-.19]],[np.array([[.12,.05],[.05,.06]])])
x,w=leggauss(256);mu=(1+x)/2;w=w/2;phi=np.arange(1024)*2*np.pi/1024
r=np.sqrt(1-mu**2)/mu;s=np.stack([r[:,None]*np.cos(phi),r[:,None]*np.sin(phi)],axis=-1)
norm['offcenter']=float(np.sum(w*mu*np.sum(ndf(pr,s),axis=-1)*2*np.pi/len(phi)))
report['projected_ndf_mass']=norm
print(json.dumps(report,indent=2))

import json,numpy as np,time
from marble_filter import filt,ref,conditioned
rng=np.random.default_rng(9814);N=4096
w=np.exp(rng.uniform(np.log(.08),np.log(2),N))
g=rng.normal(size=(N,3));g/=np.linalg.norm(g,axis=1,keepdims=True)
J=np.linalg.qr(rng.normal(size=(N,3,2)))[0]
ang=rng.uniform(0,2*np.pi,N);U=np.stack([np.cos(ang),-np.sin(ang),np.sin(ang),np.cos(ang)],axis=-1).reshape(N,2,2)
sig=np.exp(rng.uniform(np.log(.003),np.log(6),(N,2)))
S=(U*sig[:,None,:]**2)@U.transpose(0,2,1)
h=np.sum(J*g[:,:,None],axis=1);v=np.sum((h[:,None,:]@S)[:,0,:]*h,axis=1)
q=rng.uniform(-5,5,N)*np.hypot(w,np.sqrt(v))
a=filt(q,w,g,J,S);b=ref(q,w,v);b2=ref(q,w,v,256)
report={'scope':'Independent illustrative 3D affine Gaussian field/anisotropic Gaussian footprint; curved local linearization, not a full material or renderer.', 'affine':{'N':N,'error':float(abs(a-b2).max()),'quadrature_refine':float(abs(b-b2).max()),'point_rmse':float(np.sqrt(np.mean((np.exp(-.5*(q/w)**2)-b2)**2))),'iso_rmse':float(np.sqrt(np.mean((filt(q,w,g,J,np.eye(2)*np.trace(S,axis1=1,axis2=2)[:,None,None]/2)-b2)**2)))}}
times=[[],[]]
for k in range(9):
 for i,fn in enumerate([lambda:filt(q,w,g,J,S),lambda:ref(q,w,v)] if k%2==0 else [lambda:ref(q,w,v),lambda:filt(q,w,g,J,S)]):
  t=time.perf_counter();fn();times[i if k%2==0 else 1-i].append(time.perf_counter()-t)
report['cpu_timing']={'analytic_s':float(np.median(times[0])),'quad_s':float(np.median(times[1])),'ratio':float(np.median(times[1])/np.median(times[0]))}
mass=[]
for wi,vi in [(0.08,36),(0.5,0.04),(1,0)]:
 z=np.hypot(wi,np.sqrt(vi));xx=np.linspace(-12*z,12*z,50001);trap=getattr(np,'trapezoid',None) or np.trapz
 I=trap(wi/z*np.exp(-.5*(xx/z)**2),x=xx);mass.append({'width':wi,'variance':vi,'relative_error':float(I/(np.sqrt(2*np.pi)*wi)-1)})
report['mass']=mass
w=.25;A=1.2;k=2*np.pi/25;N=512
rng=np.random.default_rng(8122);yc=rng.uniform(-12.5,12.5,N);xc=rng.uniform(-1.5,1.5,N)-A*np.sin(k*yc)
ang=rng.uniform(0,2*np.pi,N);U=np.stack([np.cos(ang),-np.sin(ang),np.sin(ang),np.cos(ang)],axis=-1).reshape(N,2,2)
q=xc+A*np.sin(k*yc);g=np.stack([np.ones(N),A*k*np.cos(k*yc),np.zeros(N)],axis=-1)
J=np.array([[1.,0],[0,1],[0,0]])
report['curved']=[]
for s in [.025,.1,.25,.5,1.,2.,4.]:
 S=(U*np.array([s,s/4])[None,None,:]**2)@U.transpose(0,2,1)
 a=filt(q,w,g,J,S);b=conditioned(xc,yc,w,A,k,S,256);b2=conditioned(xc,yc,w,A,k,S,512)
 bound=np.exp(-.5)/w*(A*k*k/2)*np.trace(S,axis1=1,axis2=2)
 report['curved'].append({'sigma_major_mm':s,'refine':float(abs(b-b2).max()),'rmse':float(np.sqrt(np.mean((a-b2)**2))), 'max_error':float(abs(a-b2).max()),'bound':float(max(bound)),'violations':int(np.sum(abs(a-b2)>bound+abs(b-b2)+1e-12)),'point_rmse':float(np.sqrt(np.mean((np.exp(-.5*(q/w)**2)-b2)**2)))})
print(json.dumps(report,indent=2))

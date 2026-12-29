"""Independent numerical controls and a measured rejected LUT alternative."""
import argparse,json,time
import numpy as np
from scipy.linalg import expm
from scipy.integrate import solve_ivp
from kubelka_munk import slab,layer,add,inverse
def main():
 rng=np.random.default_rng(981);p=np.exp(rng.uniform(-6,2,(256,3)));p[:,2]=np.minimum(p[:,2],4);err=[];ode=[]
 for k,s,d in p:
  M=np.array([[-k-s,s],[-s,k+s]]);E=expm(M*d);r,t,a=slab(k,s,d);err.append(max(abs(r+E[1,0]/E[1,1]),abs(t-1/E[1,1])))
  if d*np.sqrt(k*(k+2*s))<5:
   x=solve_ivp(lambda x,y:M@y,[0,d],[1,float(r)],rtol=1e-11,atol=1e-13);ode.append(np.max(np.abs(x.y[:,-1]-[t,0])))
 k=10**rng.uniform(-320,6,100000);s,d=10**rng.uniform(-10,6,(2,100000));r,t,a=slab(k,s,d);out={'expm_max_abs':float(max(err)),'ode_max_abs':float(max(ode)),'ode_count':len(ode),'stress_energy_closure':float(np.max(np.abs(r+t+a-1))),'stress_bounds':[float(np.min([r,t,a])),float(np.max([r,t,a]))]}
 k,s,d=p.T;f=rng.uniform(size=len(p));out['split_max_abs']=float(np.max(np.abs(np.asarray(add(layer(k,s,d*f),layer(k,s,d*(1-f))))-np.asarray(layer(k,s,d)))))
 arr=[]
 for _ in range(128):
  h=np.exp(rng.uniform(-4,1,(3,3)));a,b,c=[layer(*x) for x in h];v=add(add(a,b),c);w=add(a,add(b,c));rev=add(add(c,b),a);E=np.eye(2)
  for k,s,d in h:E=expm(np.array([[-k-s,s],[-s,k+s]])*d)@E
  arr.append([np.max(np.abs(np.asarray(v)-np.asarray(w))),np.max(np.abs(np.asarray(v)-[rev.back,rev.front,rev.transmit])),abs(v.front+E[1,0]/E[1,1]),abs(v.transmit-1/E[1,1])])
 out['heterogeneous_max_abs']=np.max(arr,axis=0).tolist()
 rng=np.random.default_rng(12);k,s=10**rng.uniform(-6,2,(2,30000));d=10**rng.uniform(-3,1,30000);r,t,a=slab(k,s,d);sel=t>=1e-12;k1,s1=inverse(r[sel],t[sel],d[sel]);r1,t1,_=slab(k1,s1,d[sel]);out['inverse']={'accepted':int(sel.sum()),'K_max_relative':float(np.max(np.abs(k1/k[sel]-1))),'S_max_relative':float(np.max(np.abs(s1/s[sel]-1))),'replay_max_abs':[float(np.max(np.abs(r1-r[sel]))),float(np.max(np.abs(t1-t[sel])))]}
 sensitivity={}
 for d in (.1,.4):
  r,t,a=slab(.5,15,d);cases=[]
  for dr,dt in ((.001,0),(-.001,0),(0,.001),(0,-.001)):
   k1,s1=inverse(r+dr,t+dt,d);cases.append([abs(k1/.5-1),abs(s1/15-1)])
  sensitivity[str(d)]=np.max(cases,axis=0).tolist()
 out['inverse_sensitivity_pm0.001_R_or_T']=sensitivity
 out['example']={str(d):[float(x) for x in slab(.5,15,d)] for d in (.05,.1,.2,.4,.8)}
 # Exact versus precomputed uniformly sampled R,T,A. Timings include interpolation/indexing only,
 # not offline table build. Guarded same held-out d distribution.
 rng=np.random.default_rng(773);d=rng.uniform(.05,.8,500000);ref=np.stack(slab(.5,15,d),axis=-1)
 def clock(fn):
  fn();values=[]
  for _ in range(7):
   start=time.perf_counter();fn();values.append(1000*(time.perf_counter()-start))
  return float(np.median(values))
 results={}
 for n in (128,256,512):
  tab=np.stack(slab(.5,15,np.linspace(.05,.8,n)),axis=-1)
  def lookup():
   u=(d-.05)*(n-1)/.75;i=np.minimum(u.astype(np.int32),n-2);alpha=(u-i)[:,None];return tab[i]*(1-alpha)+tab[i+1]*alpha
  pred=lookup();results[str(n)]={'bytes':int(tab.nbytes),'max_abs':np.max(np.abs(pred-ref),axis=0).tolist(),'max_relative_T':float(np.max(np.abs(pred[:,1]/ref[:,1]-1))),'closure':float(np.max(np.abs(pred.sum(1)-1))),'direct_ms':clock(lambda:np.stack(slab(.5,15,d),axis=-1)),'lut_ms':clock(lookup)}
 out['rejected_LUT']=results;return out
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--out',required=True);a=p.parse_args();result=main();print(json.dumps(result,indent=2));open(a.out,'w').write(json.dumps(result,indent=2))

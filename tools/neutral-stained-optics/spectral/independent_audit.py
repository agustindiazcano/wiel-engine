import sys,json,math
from pathlib import Path
import numpy as np
import stained_lut as m
src=Path(sys.argv[1])
wl,w=m.load_cie(src)
cm=np.loadtxt(src/'CIE_xyz_1931_2deg.csv',delimiter=',')
spds=[np.loadtxt(src/f,delimiter=',') for f in ['CIE_std_illum_D65.csv','CIE_std_illum_A_1nm.csv']]
basis=np.stack([np.interp(wl,s[:,0],s[:,1])[:,None]*cm[:,1:] for s in spds])
trap=getattr(np,'trapezoid',None) or np.trapz
norm=trap(basis[:,:,1],x=wl,axis=1)
white=trap(basis,x=wl,axis=1)/norm[:,None]
def explicit(depth,d,c,n=1.52):
    c=c[:,None]; d=d[:,None]
    ct=np.sqrt(1-(1-c*c)/n**2)
    qs=np.exp(-depth*d/(3*ct))
    rs=((c-n*ct)/(c+n*ct))**2
    rp=((n*c-ct)/(n*c+ct))**2
    out=[]
    for r in (rs,rp):
        den=(1-r*qs)*(1+r*qs)
        T=np.divide((1-r)**2*qs,den,out=np.zeros_like(qs),where=den>0)
        R=r+np.divide((1-r)**2*r*qs**2,den,out=np.zeros_like(qs),where=den>0)
        A=np.divide((1-r)*(1-qs),1-r*qs,out=np.zeros_like(qs),where=(1-r*qs)>0)
        out.append(np.stack([T,R,A],axis=1))
    return (out[0]+out[1])/2
def scalar(table,d,c):
    a,lo,hi,warp=table
    x,y=(d-lo)/(hi-lo),c
    if warp:x,y=math.sqrt(x),math.sqrt(y)
    x*=a.shape[0]-1;y*=a.shape[1]-1
    i=min(int(x),a.shape[0]-2);j=min(int(y),a.shape[1]-2)
    s=x-i;t=y-j
    return ((1-s)*(1-t)*a[i,j].astype(float)+s*(1-t)*a[i+1,j].astype(float)+(1-s)*t*a[i,j+1].astype(float)+s*t*a[i+1,j+1].astype(float))
rng=np.random.default_rng(5109); n=4096
ds=np.array([.5,.51,1,3,7.99,8]); cs=np.r_[0.,np.geomspace(1e-12,1,100)]
d=np.r_[rng.uniform(.5,8,n),np.repeat(ds,len(cs))]
c=np.r_[rng.uniform(0,1,n),np.tile(cs,len(ds))]
report={'seed':5109,'random_pairs':n,'stress_pairs':len(d)-n,'white_error':float(np.max(abs(white-w.sum(axis=1)))),'profiles':{}}
for name,dep in m.profiles(wl).items():
    exact=explicit(dep,d,c)
    primary=np.concatenate([m.slab(dep,d[s:s+512],c[s:s+512]) for s in range(0,len(d),512)])
    ref=np.empty((len(d),3,2,3))
    for a in range(0,len(d),256):
        v=exact[a:a+256]
        ref[a:a+256]=trap(v[:,:,None,:,None]*basis[None,None],x=wl,axis=-2)/norm[None,None,:,None]
    primary_xyz=m.integrate_xyz(dep,d,c,w)
    tab=m.create_lut(dep,w,65,129,warp=True);tab=(tab[0].astype(np.float32),*tab[1:])
    lut=m.lookup(tab,d,c);oracle=np.stack([scalar(tab,x,y) for x,y in zip(d,c)])
    delta=np.linalg.norm(m.lab(lut,white)-m.lab(ref,white),axis=-1)
    report['profiles'][name]={'spectral_abs_max':float(abs(exact-primary).max()),'xyz_direct_abs_max':float(abs(ref-primary_xyz).max()),'spectral_closure_max':float(abs(exact.sum(axis=1)-1).max()),'scalar_interp_abs_max':float(abs(lut-oracle).max()),'xyz_lut_abs_max':float(abs(lut-ref).max()),'deltaE76_T_max':delta[:,0].max(axis=0).tolist(),'deltaE76_R_max':delta[:,1].max(axis=0).tolist(),'xyz_lut_closure_max':float(abs(lut.sum(axis=1)-white).max()),'xyz_lut_min':float(lut.min())}
print(json.dumps(report,indent=2))

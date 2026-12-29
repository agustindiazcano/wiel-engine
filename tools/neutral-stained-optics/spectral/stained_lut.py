"""Independent decorative art-glass slab: spectral XYZ transport and bounded LUT.
Illustrative absorption profiles, NOT calibrated stained glass. No runtime integration.
"""
from __future__ import annotations
import hashlib, math
from pathlib import Path
import numpy as np

CIE = {
 'CIE_xyz_1931_2deg.csv': ('17cca777db64b17170f06f67ce9d3ab7','fa663e3535a7e0763a745993a1f0a192eb0275ac46ad2d1befd7626841e713c1'),
 'CIE_std_illum_D65.csv': ('03d4eb9b837c60671627c946fb534deb','e76f210bffff3d552ef7113025da5f325d5dfec200dd4b878b1a2f3a507032cb'),
 'CIE_std_illum_A_1nm.csv': ('ed0e4effb55d82b950c0912b6278a9d1','61ef23fe146b8b665c74706717ab28cec7db6c9022993490bdc71991f43cb59b'),
}

def load_cie(folder: Path):
    arr=[]
    for fname,(md5,sha) in CIE.items():
        p=folder/fname; raw=p.read_bytes()
        if hashlib.md5(raw).hexdigest()!=md5 or hashlib.sha256(raw).hexdigest()!=sha:
            raise ValueError(f'CIE source hash mismatch: {fname}')
        arr.append(np.loadtxt(p,delimiter=','))
    cm,d65,a=arr; wl=cm[:,0];assert np.array_equal(wl,np.arange(360.,831.))
    weights=[]
    for illum in [d65,a]:
        spd=np.interp(wl,illum[:,0],illum[:,1]);w=spd[:,None]*cm[:,1:];w[[0,-1]]*=.5;w/=w[:,1].sum();weights.append(w)
    return wl,np.stack(weights)

def profiles(wl):
    """Optical depth at d0=3mm. Smooth, deliberately illustrative, positive.
    Cobalt-like band locations from published Reims spectroscopy; strengths and widths invented.
    No identification with any historical or manufacturer glass.
    """
    wl=np.asarray(wl,float);g=lambda center,width:np.exp(-.5*((wl-center)/width)**2)
    return {
      'clear':np.zeros_like(wl),
      'amber':.08+5.4/(1+np.exp((wl-580)/20)),
      'cobalt_like':.16+1.8*g(534,32)+1.55*g(599,24)+1.25*g(647,33)+.55*g(750,95),
      'jade_like':.15+2.1*g(420,53)+2.0*g(667,58)+.4*g(800,90),
      'violet_like':.18+2.4*g(548,47)+.52*g(685,42),
    }

def slab(depth, thickness_mm, cos_i, n=1.52):
    depth=np.asarray(depth,float);d=np.asarray(thickness_mm,float);c=np.asarray(cos_i,float)
    if depth.ndim!=1 or not 1<=len(depth)<=5000 or math.prod(np.broadcast_shapes(d.shape,c.shape))*len(depth)>4_000_000:
        raise ValueError('invalid spectral shape or excessive slab batch')
    if not np.isfinite(depth).all() or np.any(depth<0) or not np.isfinite(d).all() or not np.isfinite(c).all() or np.any(d<0) or np.any((c<0)|(c>1)) or not math.isfinite(n) or n<=1:
        raise ValueError('invalid slab parameters (require outside air and n>1)')
    d,c=np.broadcast_arrays(d,c);ct=np.sqrt(1-(1-c*c)/n**2)
    rs=((c-n*ct)/(c+n*ct))**2;rp=((n*c-ct)/(n*c+ct))**2
    q=np.exp(-d[...,None]*depth/3/ct[...,None]);T=np.zeros_like(q);R=np.zeros_like(q);A=np.zeros_like(q)
    for r in (rs[...,None],rp[...,None]):
        den=1-(r*q)**2
        # At exactly grazing, r=1; return R=1,T=A=0, even if q=1.
        t=np.divide((1-r)**2*q,den,out=np.zeros_like(q),where=den>0)
        loss=np.divide((1-r)*(1-q),1-r*q,out=np.zeros_like(q),where=(1-r*q)>0)
        T+=.5*t;A+=.5*loss;R+=.5*(1-t-loss)
    return np.stack((T,R,A),axis=-2)

def integrate_xyz(depth,d,c,weights,chunk=512):
    depth=np.asarray(depth,float);weights=np.asarray(weights,float);d=np.asarray(d,float);c=np.asarray(c,float)
    if depth.ndim!=1 or not 1<=len(depth)<=5000 or weights.ndim!=3 or weights.shape[1:]!=(len(depth),3) or not 1<=weights.shape[0]<=8 or not np.isfinite(weights).all() or np.any(weights<0) or not isinstance(chunk,int) or isinstance(chunk,bool) or chunk<1 or chunk*len(depth)>4_000_000 or math.prod(np.broadcast_shapes(d.shape,c.shape))>262144:
        raise ValueError('invalid spectral integration shape or batch')
    d,c=np.broadcast_arrays(d,c);shape=d.shape;d=d.ravel();c=c.ravel()
    result=np.empty((len(d),3,weights.shape[0],3),np.float64)
    for start in range(0,len(d),chunk):
        s=slice(start,start+chunk);x=slab(depth,d[s],c[s]);result[s]=np.einsum('bkw,iwj->bkij',x,weights,optimize=True)
    return result.reshape(shape+(3,weights.shape[0],3))

def create_lut(depth,weights,nd,nc,dmin=.5,dmax=8.,warp=False):
    if not isinstance(nd,int) or not isinstance(nc,int) or min(nd,nc)<2 or max(nd,nc)>513 or not (0<dmin<dmax):raise ValueError('invalid LUT domain')
    u=np.linspace(0.,1.,nd);v=np.linspace(0.,1.,nc)
    if warp:u=u*u;v=v*v
    d=dmin+(dmax-dmin)*u;c=v;dd,cc=np.meshgrid(d,c,indexing='ij')
    return integrate_xyz(depth,dd,cc,weights),dmin,dmax,warp

def lookup(table,d,c):
    arr,lo,hi,warp=table;arr=np.asarray(arr);d=np.asarray(d,float);c=np.asarray(c,float)
    if arr.ndim!=5 or min(arr.shape[:2])<2 or max(arr.shape[:2])>513 or arr.shape[2]!=3 or not 1<=arr.shape[3]<=8 or arr.shape[4]!=3 or arr.dtype not in (np.float32,np.float64) or not np.isfinite(arr).all() or np.any(arr<0) or not isinstance(warp,bool) or not (math.isfinite(lo) and math.isfinite(hi) and 0<lo<hi) or math.prod(np.broadcast_shapes(d.shape,c.shape))>262144:
        raise ValueError('invalid LUT table or batch')
    d,c=np.broadcast_arrays(d,c)
    if not np.isfinite(d).all() or not np.isfinite(c).all() or np.any((d<lo)|(d>hi)|(c<0)|(c>1)):raise ValueError('outside LUT domain')
    x=(d-lo)/(hi-lo);y=c
    if warp:x=np.sqrt(x);y=np.sqrt(y)
    x=x*(arr.shape[0]-1);y=y*(arr.shape[1]-1)
    i=np.minimum(np.floor(x).astype(np.intp),arr.shape[0]-2);j=np.minimum(np.floor(y).astype(np.intp),arr.shape[1]-2)
    u=(x-i)[...,None,None,None];v=(y-j)[...,None,None,None]
    return (1-u)*(1-v)*arr[i,j]+u*(1-v)*arr[i+1,j]+(1-u)*v*arr[i,j+1]+u*v*arr[i+1,j+1]

def lab(xyz,white):
    p=np.maximum(0,np.asarray(xyz))/white;eps=(6/29)**3;f=np.where(p>eps,np.cbrt(p),p/(3*(6/29)**2)+4/29)
    return np.stack((116*f[...,1]-16,500*(f[...,0]-f[...,1]),200*(f[...,1]-f[...,2])),axis=-1)

if __name__=='__main__':
    import argparse,json,time
    pa=argparse.ArgumentParser();pa.add_argument('source',type=Path);pa.add_argument('--count',type=int,default=16384);pa.add_argument('--output',type=Path,required=True);a=pa.parse_args()
    if not 100<=a.count<=200000:raise ValueError('invalid sample count')
    wl,w=load_cie(a.source);white=w.sum(axis=1)
    rng=np.random.default_rng(907);d=rng.uniform(.5,8,a.count);c=rng.uniform(0,1,a.count)
    results={'seed':907,'samples':a.count,'illuminants':['CIE D65','CIE A'],'domain':{'thickness_mm':[.5,8],'cos_incidence':[0,1]},'reference_white_XYZ':white.tolist(),'profiles':{}}
    for name,dep in profiles(wl).items():
        start=time.perf_counter();ref=integrate_xyz(dep,d,c,w);direct=time.perf_counter()-start
        rec={'direct_seconds':direct,'passive_closure_max':float(np.max(np.abs(ref.sum(axis=1)-white))), 'grids':[]}
        for nd,nc,warp in [(17,33,False),(33,65,False),(65,129,False),(129,129,False),(33,65,True),(65,65,True),(65,129,True),(129,129,True)]:
            start=time.perf_counter();tab=create_lut(dep,w,nd,nc,warp=warp);build=time.perf_counter()-start
            times=[]
            for k in range(5):
                start=time.perf_counter();out=lookup(tab,d,c);times.append(time.perf_counter()-start)
            err=np.linalg.norm(lab(out[:,0],white)-lab(ref[:,0],white),axis=-1)
            rt=np.linalg.norm(lab(out[:,1],white)-lab(ref[:,1],white),axis=-1)
            rec['grids'].append({'grid':[nd,nc],'warp':warp,'bytes':tab[0].nbytes,'build_seconds':build,'lookup_median_seconds':float(np.median(times)),'speed_ratio_direct_over_lookup':direct/float(np.median(times)),'T_deltaE76_p95':np.quantile(err,.95,axis=0).tolist(),'T_deltaE76_max':err.max(axis=0).tolist(),'R_deltaE76_p95':np.quantile(rt,.95,axis=0).tolist(),'R_deltaE76_max':rt.max(axis=0).tolist(),'XYZ_max_abs_error':float(np.max(np.abs(ref-out))),'closure_max':float(np.max(np.abs(out.sum(axis=1)-white)))})
        results['profiles'][name]=rec
        print(name, 'done', flush=True)
    a.output.write_text(json.dumps(results,indent=2)+'\n')

"""Independent numerical distortion diagnostics on neutral carved sample.
UV values in physical meters; piecewise-affine finite triangle mapping.
"""
import numpy as np,json,pathlib,sys

def weighted_quantile(a,w,q):
    i=np.argsort(a);c=np.cumsum(w[i]);return np.interp(np.asarray(q)*c[-1],c,a[i]).tolist()
def stats(v,f,t):
    v=np.asarray(v,float);f=np.asarray(f);t=np.asarray(t,float)
    if v.ndim!=2 or v.shape[1]!=3 or f.ndim!=2 or f.shape[1]!=3 or f.dtype.kind not in "iu" or len(f)==0 or np.any(f<0) or np.any(f>=len(v)) or t.shape!=(len(f),3,2) or not np.isfinite(v).all() or not np.isfinite(t).all():raise ValueError("invalid mesh or coordinate arrays")
    e1=v[f[:,1]]-v[f[:,0]];e2=v[f[:,2]]-v[f[:,0]]
    L=np.linalg.norm(e1,axis=1)
    if np.any(L<=0):raise ValueError("degenerate edge")
    x=np.sum(e1*e2,axis=1)/L;y=np.linalg.norm(np.cross(e1,e2),axis=1)/L
    if np.any(y<=0):raise ValueError("degenerate triangle")
    d1=t[:,1]-t[:,0];d2=t[:,2]-t[:,0]
    J=np.stack((d1/L[:,None],(d2-d1*(x/L)[:,None])/y[:,None]),axis=-1)
    sv=np.linalg.svd(J,compute_uv=False);w=L*y/2
    return {'singular_min_quantiles':weighted_quantile(sv[:,1],w,[.01,.05,.5,.95,.99]),'singular_max_quantiles':weighted_quantile(sv[:,0],w,[.01,.05,.5,.95,.99]),'area_weighted_fraction_min_lt_0_25':float(w[sv[:,1]<.25].sum()/w.sum()),'area_weighted_fraction_max_gt_2':float(w[sv[:,0]>2].sum()/w.sum()),'area_weighted_fraction_anisotropy_gt4':float(w[sv[:,0]>4*sv[:,1]].sum()/w.sum()),'max_singular':float(sv[:,0].max()),'min_singular':float(sv[:,1].min()),'area_m2':float(w.sum())}
def run(path,meta):
    a=np.load(path,allow_pickle=False);r=json.load(open(meta));v=a['vertices'].astype(float);f=a['faces'];W,H=r['crop_dimensions_m'];uv=a['solid_uv']*np.array([W,H])
    t=v[f];th=np.mod(np.arctan2(t[:,:,1],t[:,:,0]),2*np.pi)
    th=th+np.where((th.max(1)-th.min(1)>np.pi)[:,None]&(th<np.pi),2*np.pi,0)
    cylindrical=np.stack((.082*th,t[:,:,2]-.015),axis=-1)
    cap=np.any(f>=len(v)-2,axis=1)
    cylindrical[cap]=t[cap,:,:2]
    return {'scope':'Piecewise affine triangle differential diagnostic, source positions and actual solid coordinates. Neither singular values nor this report measure material beauty; two-dimensional projection cannot avoid all tangent degeneracies. Caps handled by distinct cylindrical planar maps.','uv':stats(v,f,cylindrical),'solid':stats(v,f,uv[f]),'uv_body':stats(v,f[~cap],cylindrical[~cap]),'solid_body':stats(v,f[~cap],uv[f[~cap]])}
if __name__=='__main__':print(json.dumps(run(sys.argv[1],sys.argv[2]),indent=2))

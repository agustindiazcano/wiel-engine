"""Pure NumPy static triangle-index defect detectors; no game/runtime."""
import numpy as np
def validate_indices(ix):
    a=np.asarray(ix)
    if a.dtype.kind not in 'iu' or a.ndim!=1 or len(a)==0 or len(a)%3 or np.any(a<0):
        raise ValueError('expected nonnegative integer flat triangle array')
    return a
def strict_cancel(ix):
    ix=validate_indices(ix);t=ix.reshape(-1,3);st=np.sort(t,axis=1)
    u,inv,ct=np.unique(st,axis=0,return_inverse=True,return_counts=True)
    keep=np.ones(len(t),bool);removed=[]
    for j in np.flatnonzero(ct>1):
        ids=np.flatnonzero(inv==j)
        if len(ids)!=2:raise ValueError('duplicate multiplicity not two')
        a,b=t[ids]
        if len(set(a))!=3 or not any(np.array_equal(a[::-1],np.roll(b,k)) for k in range(3)):
            raise ValueError('not exact opposite cyclic winding')
        keep[ids]=False;removed.append({'source_vertex_indices':u[j].tolist(),'face_indices':ids.tolist()})
    if not np.any(keep):raise ValueError('cancellation would remove complete mesh')
    return t[keep].ravel().copy(),removed
def audit_welded(positions,ix,weld_m=1e-9):
    p=np.asarray(positions,dtype=np.float64);ix=validate_indices(ix)
    if p.ndim!=2 or p.shape[1]!=3 or not len(p) or not np.isfinite(p).all() or ix.max()>=len(p) or not np.isfinite(weld_m) or weld_m<=0 or np.max(np.abs(p/weld_m))>=np.iinfo(np.int64).max/2:
        raise ValueError('invalid finite positions, indices or weld scale')
    q=np.round(p/weld_m).astype(np.int64);_,w=np.unique(q,axis=0,return_inverse=True)
    tri=ix.reshape(-1,3);t=w[tri];st=np.sort(t,axis=1)
    _,inv,c=np.unique(st,axis=0,return_inverse=True,return_counts=True)
    bad_tri=np.flatnonzero(c[inv]>1);deg=np.flatnonzero((st[:,0]==st[:,1])|(st[:,1]==st[:,2]))
    edges=np.concatenate((t[:,[0,1]],t[:,[1,2]],t[:,[2,0]]),axis=0);se=np.sort(edges,axis=1)
    _,iv,counts=np.unique(se,axis=0,return_inverse=True,return_counts=True)
    be=np.flatnonzero(counts[iv]!=2)
    ti=np.unique(np.r_[bad_tri,deg,be%len(tri)])
    badverts=np.unique(tri[ti].ravel()) if len(ti) else np.array([],np.uint32)
    return {'triangles':len(tri),'duplicate_faces':int(np.sum(c-1)),'degenerate_faces':len(deg),'boundary_edges':int(np.sum(counts==1)),'nonmanifold_edges':int(np.sum(counts>2)),'bad_source_vertices':badverts.tolist()}

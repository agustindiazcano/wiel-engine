"""Independent actual decorative medallion NPZ topology and volume audit.
Oracle dimensions are this measured specimen; not arbitrary mesh self-intersection certification.
"""
import sys,json
from pathlib import Path
import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

def audit(path):
 x=np.load(path,allow_pickle=False);v=np.asarray(x['vertices'],np.float64);f=np.asarray(x['faces']);m=json.loads(path.with_name(path.stem+'-metrics.json').read_text())
 if v.ndim!=2 or v.shape[1]!=3 or not np.isfinite(v).all() or f.ndim!=2 or f.shape[1]!=3 or not np.issubdtype(f.dtype,np.integer) or f.min()<0 or f.max()>=len(v):raise ValueError('invalid arrays')
 vf=v[f];cross=np.cross(vf[:,1]-vf[:,0],vf[:,2]-vf[:,0]);area=np.linalg.norm(cross,axis=1)/2
 if np.any(area<=0):raise ValueError('degenerate triangle')
 edges=np.concatenate((f[:,[0,1]],f[:,[1,2]],f[:,[2,0]]));es=np.sort(edges,axis=1);ue,inv,cnt=np.unique(es,axis=0,return_inverse=True,return_counts=True);signs=np.bincount(inv,weights=np.where(edges[:,0]<edges[:,1],1,-1))
 comps=connected_components(coo_matrix((np.ones(len(ue)),(ue[:,0],ue[:,1])),shape=(len(v),len(v))).tocsr(),directed=False,return_labels=False)
 zmean=vf[:,:,2].mean(axis=1);volz=(cross[:,2]/2*zmean).sum();outer=(vf[:,:,2].min(axis=1)>=.0021-1e-12)&(cross[:,2]>0);xy_area=cross[outer,2]/2;removed=2*np.sum(xy_area*(.00315-zmean[outer]));vv=(vf[:,0]*np.cross(vf[:,1],vf[:,2])).sum()/6
 L=np.linalg.norm(vf-np.roll(vf,-1,axis=1),axis=2);quality=4*np.sqrt(3)*area/(L**2).sum(axis=1);ang=[]
 for i in range(3):
  a=vf[:,(i+1)%3]-vf[:,i];b=vf[:,(i+2)%3]-vf[:,i];ang.append(np.degrees(np.arctan2(np.linalg.norm(np.cross(a,b),axis=1),np.sum(a*b,axis=1))))
 mina=np.min(ang,axis=0)
 r=dict(file=path.name,nv=len(v),nf=len(f),edges=len(ue),components=int(comps),chi=len(v)-len(ue)+len(f),bad_edges=int(sum((cnt!=2)|(signs!=0))),dup=len(f)-len(np.unique(np.sort(f,axis=1),axis=0)),dup_v=len(v)-len(np.unique(v,axis=0)),vol=float(vv),volz=float(volz),removed=float(removed),removed_reported=m.get('chamfer_removed_volume',0),area_top=float(xy_area.sum()),area_F=m['area_flange'],area_quantile=np.quantile(area,[0,.01,.5]).tolist(),Q=np.quantile(quality,[0,.01,.5]).tolist(),minangle=np.quantile(mina,[0,.01,.5]).tolist(),tiny=int(sum(area<1e-10)),z_levels=np.unique(v[:,2]).tolist(),expected=m['expected_volume'])
 if r['bad_edges'] or r['dup'] or r['dup_v'] or r['components']!=1 or r['chi']!=-120 or abs(r['vol']-r['volz'])>1e-12 or abs(r['vol']-r['expected'])>1e-12 or abs(r['removed']-r['removed_reported'])>1e-12 or abs(r['area_top']-r['area_F'])>1e-12:raise ValueError('actual medallion invariant mismatch')
 return r
if __name__=='__main__':print(json.dumps([audit(path) for path in map(Path,sys.argv[1:])],indent=2))

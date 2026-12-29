"""Fail-closed cancellation of exact opposite-winding triangle pairs in an
index-only static decorative mesh. Never generic dedup, hole filling or remesh."""
import numpy as np,json
from simplify import O,pos,idx,write
q=np.round(pos.astype(np.float64)/1e-9).astype(np.int64);uq,w=np.unique(q,axis=0,return_inverse=True)
def topology(ix):
 t=w[ix.reshape(-1,3)];st=np.sort(t,axis=1);_,c=np.unique(st,axis=0,return_counts=True)
 degen=int(np.sum((st[:,0]==st[:,1])|(st[:,1]==st[:,2])))
 edges=np.concatenate((t[:,[0,1]],t[:,[1,2]],t[:,[2,0]]));ordered=np.sort(edges,axis=1);e,inv,ct=np.unique(ordered,axis=0,return_inverse=True,return_counts=True)
 signs=np.where(edges[:,0]<edges[:,1],1,-1);direction=np.bincount(inv,weights=signs,minlength=len(e))
 parent=np.arange(len(uq),dtype=np.int64)
 def find(a):
  while parent[a]!=a:parent[a]=parent[parent[a]];a=parent[a]
  return a
 for a,b in e:
  x,y=find(a),find(b)
  if x!=y:parent[x]=y
 roots=np.array([find(a) for a in t[:,0]])
 v=uq.astype(np.float64)*1e-9;tri=v[t];vol=np.einsum('ij,ij->i',tri[:,0],np.cross(tri[:,1],tri[:,2]))/6
 rr=np.unique(roots);volumes=[float(vol[roots==r].sum()) for r in rr]
 return {'triangles':len(t),'duplicates':int(np.sum(c-1)),'degenerate':degen,'boundary_edges':int(np.sum(ct==1)),'nonmanifold_edges':int(np.sum(ct>2)),'winding_imbalanced_edges':int(np.sum(direction!=0)),'components':len(rr),'component_signed_volumes_m3':volumes}
source=topology(idx)
from topology_controls import strict_cancel
reports=[]
for label in ('balanced','aggressive'):
 for kind in ('appearance','geometry'):
  name=label+'-'+kind
  ix=np.load(O/(name+'-source-vertex-map.npz'))['source_indices'];out,rem=strict_cancel(ix);t=topology(out)
  if any(t[k] for k in ('duplicates','degenerate','boundary_edges','nonmanifold_edges','winding_imbalanced_edges')) or t['components']!=source['components'] or min(t['component_signed_volumes_m3'])<=0:raise ValueError(t)
  reports.append(write('cancel-'+name,out,{'removed_pairs':rem,'topology':t,'scope':'Exact opposite winding pair cancellation only after topology gate; index-only retained source attributes.'}))
(O/'cancellation.json').write_text(json.dumps({'source_topology':source,'candidates':reports},indent=2));print([(r['name'],r['triangles'],r['topology']) for r in reports])

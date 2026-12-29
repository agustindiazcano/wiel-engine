"""Independent static decorative geometry audit, no construction validation."""
import bpy, numpy as np, json, pathlib
from mathutils.bvhtree import BVHTree
from collections import Counter
P=pathlib.Path(__file__).resolve().parent
a=json.loads((P/'linked-geometry.json').read_text());b=json.loads((P/'unique-geometry.json').read_text())
assert a['placements']==b['placements'] and a['evaluated_triangles']==b['evaluated_triangles']
proto={}
for k in a['prototype_meshes']:
 x=np.load(P/f'linked-{k}.npz');y=np.load(P/f'unique-{k}.npz')
 assert all(np.array_equal(x[n],y[n]) for n in x.files),k
 v=x['vertices_m'];f=x['faces']
 edges=Counter(tuple(sorted((int(i),int(j)))) for t in f for i,j in zip(t,np.roll(t,-1)))
 directed=Counter((int(i),int(j)) for t in f for i,j in zip(t,np.roll(t,-1)))
 assert all(n==2 for n in edges.values()) and all(directed[(i,j)]==directed[(j,i)]==1 for i,j in edges)
 assert np.linalg.norm(np.cross(v[f[:,1]]-v[f[:,0]],v[f[:,2]]-v[f[:,0]]),axis=1).min()>1e-12
 proto[k]=(v,f)
items=[]
for p in a['placements']:
 v,f=proto[p['prototype']];v=v+np.array([p['x_m'],p['y_m'],0])
 items.append((p['name'], v.min(0),v.max(0),BVHTree.FromPolygons(v.tolist(),f.tolist(),all_triangles=True)))
contacts=[];tested=0
for i,(na,lo,hi,t) in enumerate(items):
 for nb,l,h,r in items[i+1:]:
  if np.any(hi<l) or np.any(h<lo):continue
  tested+=1
  hit=t.overlap(r)
  if hit:contacts.append({'a':na,'b':nb,'triangle_overlap_pairs':len(hit)})
report={'exact_reuse_npz_and_placements':True,'prototype_closed_oriented_nondegenerate':True,'neighbor_bbox_candidates':tested,'bvh_overlap_object_pairs':len(contacts),'sample_contacts':contacts[:12], 'scope':'Blender BVH triangle overlap detection on static art mesh; not physical structural or installation validation.'}
(P/'geometry-audit.json').write_text(json.dumps(report,indent=2));print(report)

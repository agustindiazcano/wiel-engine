"""Static visual asset array inspection only; GLB source verified before use."""
import struct,json,hashlib,numpy as np
from pathlib import Path
p=Path(__file__).parent/'source/CarConcept.glb';b=p.read_bytes()
assert len(b)==11778688 and hashlib.sha256(b).hexdigest()=='c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b'
assert struct.unpack_from('<4sII',b)==(b'glTF',2,len(b))
n,k=struct.unpack_from('<I4s',b,12);assert k==b'JSON';g=json.loads(b[20:20+n]);p2=20+n;nc,k=struct.unpack_from('<I4s',b,p2);assert k==b'BIN\0' and p2+8+nc==len(b)
buf=memoryview(b)[p2+8:]
def read(i):
 a=g['accessors'][i];v=g['bufferViews'][a['bufferView']];typ={5120:'i1',5121:'u1',5122:'<i2',5123:'<u2',5125:'<u4',5126:'<f4'}[a['componentType']];c={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']];d=np.dtype(typ);off=v.get('byteOffset',0)+a.get('byteOffset',0);stride=v.get('byteStride',c*d.itemsize)
 return np.ndarray((a['count'],c),dtype=d,buffer=buf,offset=off,strides=(stride,d.itemsize)).copy()
def matrix(n):
 if 'matrix' in n:return np.asarray(n['matrix']).reshape(4,4).T
 x,y,z,w=n.get('rotation',[0,0,0,1]);R=np.array([[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]])
 M=np.eye(4);M[:3,:3]=R@np.diag(n.get('scale',[1,1,1]));M[:3,3]=n.get('translation',[0,0,0]);return M
rows=[]
def walk(i,parent):
 n=g['nodes'][i];M=parent@matrix(n)
 if 'mesh' in n:
  tris=0;area=0.;vcount=0;lo=np.full(3,np.inf);hi=np.full(3,-np.inf);edge_angle=[]
  for pr in g['meshes'][n['mesh']]['primitives']:
   v=read(pr['attributes']['POSITION']).astype(float)@M[:3,:3].T+M[:3,3];t=read(pr['indices']).reshape(-1,3);tri=v[t]
   cross=np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]);a=.5*np.linalg.norm(cross,axis=-1)
   tris+=len(t);area+=a.sum();vcount+=len(v);lo=np.minimum(lo,v.min(0));hi=np.maximum(hi,v.max(0))
  rows.append(dict(node=i,name=n.get('name') or f'Tire-{i}',triangles=tris,vertices=vcount,surface_area_m2=float(area),aabb_min=lo.tolist(),aabb_max=hi.tolist(),density_tri_m2=float(tris/max(area,1e-9))))
 for c in n.get('children',[]):walk(c,M)
for i in g['scenes'][g.get('scene',0)]['nodes']:walk(i,np.eye(4))
out=dict(total_triangles=sum(r['triangles'] for r in rows),mesh_nodes=len(rows),bounds_min=np.min([x['aabb_min'] for x in rows],axis=0).tolist(),bounds_max=np.max([x['aabb_max'] for x in rows],axis=0).tolist(),parts=rows,scope='Static civilian product art only; source dimensions as imported; no runtime.')
(Path(__file__).parent/'results/source-static-geometry.json').write_text(json.dumps(out,indent=2))
print('triangle total',out['total_triangles'],'bounds',out['bounds_min'],out['bounds_max'])
for r in sorted(rows,key=lambda x:-x['triangles'])[:12]:print(r['name'],r['triangles'],'area',round(r['surface_area_m2'],3),'density',round(r['density_tri_m2']))

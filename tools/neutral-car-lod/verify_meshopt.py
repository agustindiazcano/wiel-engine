"""Independent structural exactness checks for the static car derivative."""
import hashlib,struct,json,sys
import numpy as np
from pathlib import Path
R=Path(__file__).parent
def read_glb(path):
 b=path.read_bytes();assert struct.unpack_from('<4sII',b)==(b'glTF',2,len(b));n,k=struct.unpack_from('<I4s',b,12);assert k==b'JSON';g=json.loads(b[20:20+n]);p=20+n;nn,k=struct.unpack_from('<I4s',b,p);assert k==b'BIN\0' and p+8+nn==len(b);return g,memoryview(b)[p+8:]
def arr(g,b,i):
 a=g['accessors'][i];v=g['bufferViews'][a['bufferView']];dtype=np.dtype({5123:'<u2',5125:'<u4',5126:'<f4'}[a['componentType']]);d={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']];off=v.get('byteOffset',0)+a.get('byteOffset',0)
 return np.ndarray((a['count'],d),dtype=dtype,buffer=b,offset=off,strides=(v.get('byteStride',dtype.itemsize*d),dtype.itemsize)).copy()
def imagebytes(g,b,i):
 v=g['bufferViews'][g['images'][i]['bufferView']];off=v.get('byteOffset',0);return bytes(b[off:off+v['byteLength']])
def verify(name):
 g,B=read_glb(R/'source/CarConcept.glb');h,C=read_glb(R/'results'/f'{name}.glb')
 for k in ['nodes','materials','textures','samplers','scenes','scene','extensions','extensionsUsed']:assert h.get(k)==g.get(k),k
 assert len(h['images'])==len(g['images'])
 for i in range(len(g['images'])):assert imagebytes(g,B,i)==imagebytes(h,C,i)
 assert len(h['meshes'])==len(g['meshes'])
 nv=nt=0;degenerate=0;area_zero=0;bad_norm=0
 for i,(a,b) in enumerate(zip(g['meshes'],h['meshes'])):
  assert a.get('name')==b.get('name') and len(a['primitives'])==len(b['primitives'])
  for p,q in zip(a['primitives'],b['primitives']):
   assert p['material']==q['material'] and p.get('extensions')==q.get('extensions')
   assert set(p['attributes'])==set(q['attributes'])
   keys=sorted(p['attributes']);X=np.concatenate([arr(g,B,p['attributes'][k]) for k in keys],axis=1);Y=np.concatenate([arr(h,C,q['attributes'][k]) for k in keys],axis=1)
   assert np.isfinite(X).all() and np.isfinite(Y).all()
   # All float32 attributes are copied bit-for-bit as a complete tuple, not independently.
   sx={r.tobytes() for r in X};assert all(r.tobytes() in sx for r in Y),(i,p['material'])
   t=arr(h,C,q['indices']).reshape(-1,3).astype(int);assert t.max()<len(Y)
   pos=arr(h,C,q['attributes']['POSITION']).astype(float);normal=arr(h,C,q['attributes']['NORMAL']).astype(float)
   bad_norm+=int(np.sum(np.linalg.norm(normal,axis=-1)<1e-6))
   degenerate+=int(np.sum((t[:,0]==t[:,1])|(t[:,0]==t[:,2])|(t[:,1]==t[:,2])))
   v=pos[t];area_zero+=int(np.sum(np.linalg.norm(np.cross(v[:,1]-v[:,0],v[:,2]-v[:,0]),axis=-1)<1e-12))
   nv+=len(Y);nt+=len(t)
 out={'variant':name,'triangles':nt,'vertices':nv,'primitives':sum(len(x['primitives']) for x in h['meshes']),'texture_images_byte_identical':len(h['images']),'nodes_materials_extensions_identical':True,'retained_complete_attribute_tuples_exact':True,'degenerate_index_triangles':degenerate,'zero_area_triangles_threshold_1e-12':area_zero,'zero_normals':bad_norm}
 (R/'results'/f'{name}-verification.json').write_text(json.dumps(out,indent=2));print(out);assert not(degenerate or area_zero or bad_norm)
for nm in sys.argv[1:]:verify(nm)

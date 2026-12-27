"""Portable standalone neutral geometry-only GLBs; core glTF shared mesh IDs.
No procedural Cycles shader, color/weathering, backing, floor, lighting or game integration.
"""
import pathlib,json,struct,math,hashlib,numpy as np
P=pathlib.Path(__file__).resolve().parent
report=json.loads((P/'linked-geometry.json').read_text())
C=np.array([[1,0,0],[0,0,1],[0,-1,0]],np.float32)
theta=math.radians(24)
proto={}
for k in report['prototype_meshes']:
 d=np.load(P/f'linked-{k}.npz');v=d['vertices_m'].astype(np.float32);f=d['faces'];n=d['corner_normals'].astype(np.float32)
 # glTF stores one normal per vertex. Split only where native triangle corner
 # normal differs, keeping exact positions and normals (float32).
 corner=v[f].reshape(-1,3)@C.T;normal=n.reshape(-1,3)@C.T
 packed=np.concatenate((corner,normal),axis=1)
 unique,inv=np.unique(packed,axis=0,return_inverse=True)
 proto[k]=(np.ascontiguousarray(unique[:,:3],dtype='<f4'),np.ascontiguousarray(unique[:,3:],dtype='<f4'),np.ascontiguousarray(inv,dtype='<u2' if len(unique)<65536 else '<u4'))
def build(shared):
 g={'asset':{'version':'2.0','generator':'Original neutral clay tile geometry witness'},'scene':0,'scenes':[{'nodes':list(range(len(report['placements'])))}],'nodes':[],'meshes':[],'buffers':[],'bufferViews':[],'accessors':[]}
 b=bytearray();meshmap={}
 def add(a,target,atype,ct):
  while len(b)%4:b.append(0)
  idx=len(g['bufferViews']);off=len(b);blob=a.tobytes();b.extend(blob);g['bufferViews'].append({'buffer':0,'byteOffset':off,'byteLength':len(blob),'target':target})
  ac={'bufferView':idx,'componentType':ct,'count':len(a),'type':atype};ac['min']=a.min(0).reshape(-1).tolist();ac['max']=a.max(0).reshape(-1).tolist()
  j=len(g['accessors']);g['accessors'].append(ac);return j
 def mesh(k):
  if shared and k in meshmap:return meshmap[k]
  pos,nrm,ix=proto[k];pr={'attributes':{'POSITION':add(pos,34962,'VEC3',5126),'NORMAL':add(nrm,34962,'VEC3',5126)},'indices':add(ix,34963,'SCALAR',5123 if ix.dtype.itemsize==2 else 5125),'mode':4}
  j=len(g['meshes']);g['meshes'].append({'name':k,'primitives':[pr]});meshmap[k]=j;return j
 for p in report['placements']:
  x=p['x_m'];y=p['y_m'];g['nodes'].append({'name':p['name'],'mesh':mesh(p['prototype']),'translation':[x,y*math.sin(theta),-y*math.cos(theta)],'rotation':[math.sin(theta/2),0,0,math.cos(theta/2)]})
 while len(b)%4:b.append(0)
 g['buffers']=[{'byteLength':len(b)}]
 j=json.dumps(g,separators=(',',':')).encode();j+=b' '*((-len(j))%4)
 blob=struct.pack('<4sII',b'glTF',2,12+8+len(j)+8+len(b))+struct.pack('<I4s',len(j),b'JSON')+j+struct.pack('<I4s',len(b),b'BIN\0')+b
 path=P/('Roof-Shared-Geometry.glb' if shared else 'Roof-Duplicated-Geometry.glb');path.write_bytes(blob)
 return path,g,{'file_bytes':len(blob),'binary_bytes':len(b),'nodes':len(g['nodes']),'mesh_ids':len(g['meshes']),'sha256':hashlib.sha256(blob).hexdigest()}
pa,ga,ma=build(True);pb,gb,mb=build(False)
# Verify exact decoded per-node geometric streams and transforms, not just counts.
def read(p,g,idx):
 a=g['accessors'][idx];v=g['bufferViews'][a['bufferView']];blob=p.read_bytes();jslen=struct.unpack_from('<I',blob,12)[0];off=12+8+jslen+8+v['byteOffset'];return blob[off:off+v['byteLength']]
for na,nb in zip(ga['nodes'],gb['nodes']):
 assert {k:v for k,v in na.items() if k!='mesh'}=={k:v for k,v in nb.items() if k!='mesh'}
 a=ga['meshes'][na['mesh']]['primitives'][0];b=gb['meshes'][nb['mesh']]['primitives'][0]
 for xa,xb in [(a['indices'],b['indices']),(a['attributes']['POSITION'],b['attributes']['POSITION']),(a['attributes']['NORMAL'],b['attributes']['NORMAL'])]:
  assert read(pa,ga,xa)==read(pb,gb,xb)
out={'shared':ma,'duplicated':mb,'all_node_transforms_and_position_normal_index_bytes_exact':True,'scope':'Geometry-only core glTF shared mesh node references, no procedural clay appearance, no draw-call/GPU claim.'}
(P/'glb-metrics.json').write_text(json.dumps(out,indent=2));print(out)

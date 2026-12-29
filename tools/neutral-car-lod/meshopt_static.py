"""Index-only, attribute-aware simplification of one verified licensed static art asset."""
import ctypes as C, hashlib, json, struct, sys, copy, time, math
from pathlib import Path
import numpy as np
R=Path(__file__).parent
src=R/'source/CarConcept.glb';b=src.read_bytes()
assert hashlib.sha256(b).hexdigest()=='c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b'
assert struct.unpack_from('<4sII',b)==(b'glTF',2,len(b))
n,k=struct.unpack_from('<I4s',b,12);assert k==b'JSON';g=json.loads(b[20:20+n]);p2=20+n;nc,k=struct.unpack_from('<I4s',b,p2);assert k==b'BIN\0' and p2+8+nc==len(b)
assert not g.get('skins') and not g.get('animations') and all('uri' not in x for x in g['buffers']+g['images'])
buf=memoryview(b)[p2+8:]
def read(i):
 a=g['accessors'][i];v=g['bufferViews'][a['bufferView']];assert not a.get('sparse')
 typ={5123:'<u2',5125:'<u4',5126:'<f4'}[a['componentType']];c={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4}[a['type']];d=np.dtype(typ);off=v.get('byteOffset',0)+a.get('byteOffset',0);stride=v.get('byteStride',c*d.itemsize)
 return np.ndarray((a['count'],c),dtype=d,buffer=buf,offset=off,strides=(stride,d.itemsize)).copy()
def uv_scales(mat):
 scale=[np.ones(2),np.ones(2)]
 def visit(x):
  if isinstance(x,dict):
   if 'index' in x and ('texCoord' in x or 'KHR_texture_transform' in x.get('extensions',{})):
    ext=x.get('extensions',{}).get('KHR_texture_transform',{});ix=ext.get('texCoord',x.get('texCoord',0))
    if ix<2:scale[ix]=np.maximum(scale[ix],np.abs(ext.get('scale',[1,1])))
   for v in x.values():visit(v)
  elif isinstance(x,list):
   for v in x:visit(v)
 visit(g['materials'][mat]);return scale
lib=C.CDLL(str(R/'meshopt-lib/libmeshopt.so'))
f=lib.meshopt_simplifyWithAttributes
P=C.POINTER(C.c_uint32);F=C.POINTER(C.c_float);U=C.POINTER(C.c_ubyte)
f.argtypes=[P,P,C.c_size_t,F,C.c_size_t,C.c_size_t,F,C.c_size_t,F,C.c_size_t,U,C.c_size_t,C.c_float,C.c_uint,C.POINTER(C.c_float)]
f.restype=C.c_size_t
def ptr(a,t):return a.ctypes.data_as(t)
def decimate(attrs,idx,mat,err):
 pos=np.ascontiguousarray(attrs['POSITION'],dtype=np.float32);i=np.ascontiguousarray(idx.ravel(),dtype=np.uint32);sc=uv_scales(mat)
 a=[];w=[]
 for name,v in attrs.items():
  if name=='POSITION':continue
  a.append(v.astype(np.float32))
  if name=='NORMAL':w.extend([.25]*3)
  elif name=='TANGENT':w.extend([.15,.15,.15,2.0])
  elif name=='TEXCOORD_0':w.extend(.05*sc[0])
  elif name=='TEXCOORD_1':w.extend(.05*sc[1])
  else:raise ValueError(name)
 arr=np.ascontiguousarray(np.concatenate(a,axis=1),dtype=np.float32);w=np.ascontiguousarray(w,dtype=np.float32)
 dest=np.empty_like(i);error=C.c_float(0)
 # Lock border, absolute error; no permissive/sloppy/pruning modes.
 nn=f(ptr(dest,P),ptr(i,P),len(i),ptr(pos,F),len(pos),12,ptr(arr,F),arr.shape[1]*4,ptr(w,F),len(w),None,6,err,1|4,C.byref(error))
 assert nn%3==0 and 0<nn<=len(i) and int(dest[:nn].max())<len(pos) and math.isfinite(error.value)
 return dest[:nn],float(error.value)
def save(err,name,choices=None):
 assert math.isfinite(err) and 0<=err<=.01
 if choices is not None:assert all(isinstance(x,(int,float)) and not isinstance(x,bool) and math.isfinite(x) and 0<=x<=.01 for x in choices.values())
 start=time.perf_counter();ng=copy.deepcopy(g);ng['accessors']=[];ng['bufferViews']=[];new=bytearray();seen={}
 def add_view(blob,target=None):
  key=(hashlib.sha256(blob).digest(),target)
  if key in seen:return seen[key]
  while len(new)%4:new.append(0)
  off=len(new);new.extend(blob);v=dict(buffer=0,byteOffset=off,byteLength=len(blob))
  if target:v['target']=target
  i=len(ng['bufferViews']);ng['bufferViews'].append(v);seen[key]=i;return i
 def acc(v,orig,target):
  v=np.ascontiguousarray(v);a=copy.deepcopy(orig);a.update(bufferView=add_view(v.tobytes(),target),byteOffset=0,count=len(v));a.pop('sparse',None)
  if 'min' in a:a['min']=v.min(0).tolist()
  if 'max' in a:a['max']=v.max(0).tolist()
  i=len(ng['accessors']);ng['accessors'].append(a);return i
 for im in ng['images']:
  old=g['bufferViews'][im['bufferView']];off=old.get('byteOffset',0)
  im['bufferView']=add_view(bytes(buf[off:off+old['byteLength']]))
 stats=[]
 mesh_names={n['mesh']:n.get('name',f"Mesh_{n['mesh']}") for n in g['nodes'] if 'mesh' in n}
 if choices is not None:assert set(choices)==set(mesh_names.values())
 for mi,m in enumerate(ng['meshes']):
  for pi,pr in enumerate(m['primitives']):
   orig=g['meshes'][mi]['primitives'][pi];assert orig.get('mode',4)==4 and not orig.get('targets')
   A={k:read(v) for k,v in orig['attributes'].items()};idx=read(orig['indices']).reshape(-1);mat=orig['material']
   part_error=err if choices is None else choices[mesh_names[mi]]
   if len(idx)//3>=240 and part_error>0:
    out,ae=decimate(A,idx,mat,part_error)
   else:out,ae=idx.astype(np.uint32),0.
   used,inv=np.unique(out,return_inverse=True);newidx=inv.astype(np.uint16 if len(used)<=65535 else np.uint32).reshape(-1,1)
   assert len(used)>=3 and newidx.max()<len(used)
   pr['attributes']={k:acc(v[used],g['accessors'][orig['attributes'][k]],34962) for k,v in A.items()}
   old_idx=copy.deepcopy(g['accessors'][orig['indices']]);old_idx['componentType']=5123 if newidx.dtype==np.uint16 else 5125
   pr['indices']=acc(newidx,old_idx,34963)
   stats.append(dict(mesh=mi,primitive=pi,material=mat,part_error=part_error,source_triangles=len(idx)//3,triangles=len(newidx)//3,source_vertices=len(A['POSITION']),retained_vertices=len(used),approx_error=float(ae)))
 ng['buffers']=[dict(byteLength=len(new))];ng['asset']['generator']='meshoptimizer v1.3 static art index-only sample; source attribution retained'
 js=json.dumps(ng,separators=(',',':')).encode();js+=b' '*((-len(js))%4)
 while len(new)%4:new.append(0)
 blob=struct.pack('<4sII',b'glTF',2,12+8+len(js)+8+len(new))+struct.pack('<I4s',len(js),b'JSON')+js+struct.pack('<I4s',len(new),b'BIN\0')+new
 out=R/'results'/f'{name}.glb';out.write_bytes(blob)
 report=dict(target_approx_absolute_error=err,source_triangles=sum(x['source_triangles'] for x in stats),triangles=sum(x['triangles'] for x in stats),source_vertices=sum(x['source_vertices'] for x in stats),retained_vertices=sum(x['retained_vertices'] for x in stats),source_file_bytes=len(b),output_bytes=len(blob),seconds=time.perf_counter()-start,parts=stats,scope='Private CC BY4 static art derivative, index-only exact retained vertex attributes, material and texture bindings preserved; approximate error is not formal Hausdorff.')
 (R/'results'/f'{name}-meshopt.json').write_text(json.dumps(report,indent=2));print({k:v for k,v in report.items() if k!='parts'})
if __name__=='__main__':
 if sys.argv[1]=='gated':save(0.,sys.argv[2],json.loads(Path(sys.argv[3]).read_text()))
 else:save(float(sys.argv[1]),sys.argv[2])

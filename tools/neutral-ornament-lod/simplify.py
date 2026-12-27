"""Standalone CC0 decorative sculpture LOD comparison; index-only meshoptimizer.
No game/renderer code. Positions, normals and UVs of retained vertices are exact."""
import pathlib,json,hashlib,ctypes as C,numpy as np,time,copy,os,sys
P=pathlib.Path(__file__).resolve().parent;S=P/'source';O=P/'results';O.mkdir(exist_ok=True)
manifest=json.loads((S/'source-manifest.json').read_text())
for n,j in manifest['files'].items():
 b=(S/n).read_bytes();assert len(b)==j['bytes'] and hashlib.sha256(b).hexdigest()==j['sha256']
g=json.loads((S/'lion_head_2k.gltf').read_text());raw=(S/'lion_head.bin').read_bytes()
pr=g['meshes'][0]['primitives'][0];assert len(g['meshes'])==1 and len(g['meshes'][0]['primitives'])==1 and 'skins' not in g and 'animations' not in g
def acc(i):
 a=g['accessors'][i];v=g['bufferViews'][a['bufferView']];dt={5123:'<u2',5125:'<u4',5126:'<f4'}[a['componentType']];c={'VEC2':2,'VEC3':3,'SCALAR':1}[a['type']]
 return np.ndarray((a['count'],c),dtype=dt,buffer=raw,offset=v.get('byteOffset',0)+a.get('byteOffset',0),strides=(v.get('byteStride',np.dtype(dt).itemsize*c),np.dtype(dt).itemsize)).copy()
A={k:acc(i) for k,i in pr['attributes'].items()};idx=acc(pr['indices']).reshape(-1).astype(np.uint32);pos=np.ascontiguousarray(A['POSITION'],dtype=np.float32)
assert len(idx)==141642 and len(pos)==25380
assert set(A)=={'POSITION','NORMAL','TEXCOORD_0'} and np.isfinite(pos).all()
# Prefer explicit path in reproducibility; source local previous independent MIT tool.
libpath=os.environ.get('MESHOPT_LIB',str(P/'meshopt-lib/libmeshopt.so'))
lib=C.CDLL(libpath);f=lib.meshopt_simplifyWithAttributes
U=C.POINTER(C.c_uint32);F=C.POINTER(C.c_float);B=C.POINTER(C.c_ubyte)
f.argtypes=[U,U,C.c_size_t,F,C.c_size_t,C.c_size_t,F,C.c_size_t,F,C.c_size_t,B,C.c_size_t,C.c_float,C.c_uint,C.POINTER(C.c_float)];f.restype=C.c_size_t
def p(a,t):return a.ctypes.data_as(t)
attrs=np.ascontiguousarray(np.concatenate((A['NORMAL'],A['TEXCOORD_0']),axis=1),dtype=np.float32)
def simp(weights,ratio,err):
 # Same attribute buffer even in geometry-only control; zero weights mean no
 # attribute error cost. Locked borders and standard topology-preserving mode.
 w=np.ascontiguousarray(weights,dtype=np.float32);tgt=int(len(idx)*ratio)//3*3;dest=np.empty_like(idx);e=C.c_float()
 start=time.perf_counter();n=f(p(dest,U),p(idx,U),len(idx),p(pos,F),len(pos),12,p(attrs,F),20,p(w,F),5,None,tgt,err,1|4,C.byref(e));sec=time.perf_counter()-start
 assert 0<n<=len(idx) and n%3==0
 return dest[:n].copy(),float(e.value),sec
def write(name,indices,meta):
 used,remap=np.unique(indices,return_inverse=True);remap=remap.astype('<u2' if len(used)<=65535 else '<u4')
 h=copy.deepcopy(g);h['accessors']=[];h['bufferViews']=[];buf=bytearray()
 def add(a,ct,typ,target):
  while len(buf)%4:buf.append(0)
  off=len(buf);b=np.ascontiguousarray(a).tobytes();buf.extend(b);v=len(h['bufferViews']);h['bufferViews'].append({'buffer':0,'byteOffset':off,'byteLength':len(b),'target':target});j=len(h['accessors']);spec={'bufferView':v,'componentType':ct,'count':len(a),'type':typ}
  if target==34963 or j==0:spec['min']=a.min(0).reshape(-1).tolist();spec['max']=a.max(0).reshape(-1).tolist()
  h['accessors'].append(spec);return j
 hp=h['meshes'][0]['primitives'][0];hp['attributes']={k:add(A[k][used],5126,'VEC2' if k=='TEXCOORD_0' else 'VEC3',34962) for k in ('POSITION','NORMAL','TEXCOORD_0')}
 hp['indices']=add(remap.reshape(-1,1),5123 if remap.dtype.itemsize==2 else 5125,'SCALAR',34963)
 h['buffers']=[{'byteLength':len(buf),'uri':name+'.bin'}]
 for im in h['images']:im['uri']='../source/'+im['uri']
 h['asset']['generator']='meshoptimizer index-only neutral sculpture experiment'
 (O/(name+'.bin')).write_bytes(buf);(O/(name+'.gltf')).write_text(json.dumps(h,indent=2))
 # Exact source-to-candidate correspondence provided for independent QA.
 np.savez_compressed(O/(name+'-source-vertex-map.npz'),source_vertex_indices=used,source_indices=indices)
 return {'name':name,'triangles':len(indices)//3,'retained_vertices':len(used),'geometry_buffer_bytes':len(buf),'source_geometry_buffer_bytes':len(raw),**meta}
# Geometric source range ~0.436m. Weights illustrative and compared, not line-quadrics implementation.
# Primary method protects normal and texture attributes in QEM. Geometry-only matched count controls.
W=[.12,.12,.12,.22,.22];ZERO=[0.,0.,0.,0.,0.]
if __name__=='__main__':
 cases=[];outputs={}
 for label,ratio,err in [('balanced',.50,.006),('aggressive',.25,.012),('conservative',.70,.0025)]:
  for kind,weights in [('appearance',W),('geometry',ZERO)]:
   name=label+'-'+kind;out,e,sec=simp(weights,ratio,err);outputs[name]=(out,e,sec,ratio,err,weights)
  # If simplifier stops early by error, match control to achieved larger count,
  # never compare different actual budgets without explicitly labeling.
  a,b=outputs[label+'-appearance'],outputs[label+'-geometry']
  target=max(len(a[0]),len(b[0]))
  for kind,old in [('appearance',a),('geometry',b)]:
   if len(old[0])!=target:
    out,e,sec=simp(old[5],target/len(idx)+1e-10,old[4]);outputs[label+'-'+kind]=(out,e,sec,target/len(idx),old[4],old[5])
 for name,(out,e,sec,ratio,err,w) in outputs.items():cases.append(write(name,out,{'target_ratio':ratio,'approx_error_limit':err,'returned_approx_error':e,'weights_normal_uv':w,'simplify_s':sec,'scope':'Index-only retained source attributes; meshopt error is not Hausdorff.'}))
 (O/'simplification.json').write_text(json.dumps(cases,indent=2));print(json.dumps(cases,indent=2))

"""Constrained component selector. Input is the known, verified local static art asset and generated NPZs."""
import argparse,pathlib,json,struct,hashlib
import numpy as np
from surface_qa import check,sample,query,locator
arg=argparse.ArgumentParser();arg.add_argument('results',type=pathlib.Path);arg.add_argument('source_glb',type=pathlib.Path);arg.add_argument('--aggregate-only',action='store_true');a=arg.parse_args();p=a.results
assert hashlib.sha256(a.source_glb.read_bytes()).hexdigest()=='c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b'
with a.source_glb.open('rb') as f:f.read(12);l,t=struct.unpack('<II',f.read(8));j=json.loads(f.read(l))
assert all(s.get('wrapS',10497)==10497 and s.get('wrapT',10497)==10497 for s in j.get('samplers',[]))
trans={}
for k,m in enumerate(j['materials']):
 name=m.get('name','Material_'+str(k));tt=[]
 def walk(o):
  if isinstance(o,dict):
   for key,v in o.items():
    if key.endswith('Texture') and isinstance(v,dict) and 'index' in v:
     e=v.get('extensions',{}).get('KHR_texture_transform',{});coord=e.get('texCoord',v.get('texCoord',0))
     if coord==0:
      sc=e.get('scale',[1,1]);a=e.get('rotation',0);R=np.array([[np.cos(a),-np.sin(a)],[np.sin(a),np.cos(a)]])@np.diag(sc);tt.append(R)
    walk(v)
  elif isinstance(o,list):
   for v in o:walk(v)
 walk(m);trans[name]=tt

def load(arm):
 j=json.loads((p/(arm+'-alluv-geometry.json')).read_text());z=np.load(p/(arm+'-alluv-geometry.npz'),allow_pickle=False);out={}
 for row in j:
  k=row['key'];v=z[k+'_v'];f=z[k+'_f'];m=z[k+'_mat'];names=row['materials'];n=z[k+'_corner_n'];uv=z[k+'_corner_uv0'] if k+'_corner_uv0' in z else None;uv1=z[k+'_corner_uv1'] if k+'_corner_uv1' in z else None
  if not np.isfinite(n).all() or np.any(np.linalg.norm(n,axis=-1)<1e-12) or any(u is not None and not np.isfinite(u).all() for u in [uv,uv1]):
   print('reject invalid normals/UV',arm,row['name']);continue
  g={}
  for material in np.unique(m):
   material=int(material);name=names[material] if 0<=material<len(names) else str(material);g.setdefault(name,[]).append(np.flatnonzero(m==material))
  for material,ii in g.items():
   idx=np.concatenate(ii);mesh=check(v,f[idx],n[idx]);out[(row['name'],material)]=(mesh,None if uv is None else uv[idx],None if uv1 is None else uv1[idx])
 return out

def stats(a,b,name,M=2048,seed=427):
 ma,ua,ua1=a;mb,ub,ub1=b
 if ma[-1] or mb[-1]:return np.full(7,np.inf)
 p,n,i,w=sample(ma,M,seed);d,nt,cp,j,z=query(mb,locator(mb),p)
 ang=np.degrees(np.arccos(np.clip(np.sum(n*nt,axis=-1),-1,1)));uvmax=0.
 if trans.get(name):
  if ua is None or ub is None:uvmax=np.inf
  else:
   s=np.einsum('ij,ijk->ik',w,ua[i]);t=np.einsum('ij,ijk->ik',z,ub[j]);delta=(s-t)*[1,-1]
   for R in trans[name]:
    dd=delta@R.T;dd-=np.rint(dd);uvmax=max(uvmax,float(np.quantile(np.linalg.norm(dd,axis=-1),.95)))
 uv1max=0.
 if ua1 is not None and ub1 is not None:
  s=np.einsum('ij,ijk->ik',w,ua1[i]);t=np.einsum('ij,ijk->ik',z,ub1[j]);uv1max=float(np.quantile(np.linalg.norm(s-t,axis=-1),.95))
 elif ua1 is not None or ub1 is not None:uv1max=np.inf
 return np.array([np.quantile(d,.95)*1000,d.max()*1000,np.quantile(ang,.95),uvmax,uv1max,ma[-1],mb[-1]])


def weighted_quantile(a,w,qs):
 i=np.argsort(a);a=a[i];w=w[i];c=np.cumsum(w)/np.sum(w)
 return [float(a[min(len(a)-1,np.searchsorted(c,q))]) for q in qs]
def aggregate(source,target,m=8192,seed=2741):
 if source.keys()!=target.keys():raise ValueError('material group mismatch')
 aa=[];nn=[];ww=[]
 for key,(mesh,*_) in source.items():
  t=target[key][0];pts,n,_,_=sample(mesh,m,seed);d,nt,*_=query(t,locator(t),pts);ang=np.degrees(np.arccos(np.clip(np.sum(n*nt,axis=-1),-1,1)));area=mesh[2].sum();aa.append(d);nn.append(ang);ww.append(np.full(m,area/m))
 a=np.concatenate(aa);n=np.concatenate(nn);w=np.concatenate(ww)
 return {'distance_mm_p50_p95_p99_max':(np.array(weighted_quantile(a,w,[.5,.95,.99,1]))*1e3).tolist(),'distance_mm_rms':float(np.sqrt(np.sum(w*a*a)/w.sum())*1e3),'normal_deg_p50_p95_p99_max':weighted_quantile(n,w,[.5,.95,.99,1]),'groups':len(source),'samples':len(a)}
if a.aggregate_only:
 A=load('reference');B=load('meshopt-gated')
 report={'source_to_gated':aggregate(A,B),'gated_to_source':aggregate(B,A)}
 (p/'aggregate-metrics.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
else:
 A=load('reference');arms=['meshopt006','meshopt002','meshopt0008'];opts={a:load(a) for a in arms};lim=np.array([2.5,15,12,.05,.01,0,0]);rec={}
 keysby={obj:[k for k in A if k[0]==obj] for obj in sorted(set(k[0] for k in A))}
 assert len(keysby)==97 and len(A)==108
 for arm,B in opts.items():
  rec[arm]={}
  for key,x in A.items():
   if key not in B:continue
   y=B[key];rec[arm][key]=np.maximum(stats(x,y,key[1],2048,427),stats(y,x,key[1],2048,427))
 sel={};final={}
 for obj,keys in keysby.items():
  candidates=[arm for arm in arms if all(k in rec[arm] and np.all(rec[arm][k]<=lim) for k in keys)]
  candidates.sort(key=lambda a:sum(len(opts[a][k][0][1]) for k in keys))
  sel[obj]='reference'
  for arm in candidates:
   vals={k:np.maximum(stats(A[k],opts[arm][k],k[1],4096,871),stats(opts[arm][k],A[k],k[1],4096,871)) for k in keys}
   if not all(np.all(v<=lim) for v in vals.values()):continue
   val2={k:np.maximum(stats(A[k],opts[arm][k],k[1],8192,2741),stats(opts[arm][k],A[k],k[1],8192,2741)) for k in keys}
   if not all(np.all(v<=lim) for v in val2.values()):continue
   sel[obj]=arm;final.update(val2);break
 total=sum(len((A if sel[k[0]]=='reference' else opts[sel[k[0]]])[k][0][1]) for k in A)
 report={'triangles':total,'worst_group_metrics':np.max(list(final.values()),axis=0).tolist(),'selection':sel}
 (p/'gate-metrics.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))

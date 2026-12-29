"""Topology-gated index-only simplification of neutral CC0 decorative sculpture.
Protect source neighborhoods implicated by defects in BOTH matched controls;
never merely delete duplicate triangles and leave a hole."""
import numpy as np,json,ctypes as C,time
from simplify import P,O,A,idx,pos,attrs,f,p,U,F,B,write,W,ZERO
from collections import Counter
from topology_controls import audit_welded
def audit(ix):return audit_welded(pos,ix)
src=audit(idx);assert not any(src[k] for k in ('duplicate_faces','degenerate_faces','boundary_edges','nonmanifold_edges')),src
def simp(weights,ratio,err,lock):
 ww=np.ascontiguousarray(weights,dtype=np.float32);tgt=int(len(idx)*ratio)//3*3;dest=np.empty_like(idx);e=C.c_float()
 st=time.perf_counter();nn=f(p(dest,U),p(idx,U),len(idx),p(pos,F),len(pos),12,p(attrs,F),20,p(ww,F),5,p(lock,B),tgt,err,1|4,C.byref(e));sec=time.perf_counter()-st
 assert nn>0 and nn%3==0
 return dest[:nn].copy(),float(e.value),sec
all_reports=[]
for name,ratio,err in [('balanced',.50,.006),('aggressive',.25,.012)]:
 lock=np.zeros(len(pos),np.uint8);passes=[]
 for iteration in range(4):
  cases={}
  for kind,weights in [('appearance',W),('geometry',ZERO)]:
   ix,e,sec=simp(weights,ratio,err,lock);cases[kind]=(ix,e,sec,audit(ix),weights)
  # Matched triangle counts matter; exact expected counts can differ by tiny parity.
  target=max(len(q[0]) for q in cases.values())
  for kind,(ix,e,sec,j,weights) in list(cases.items()):
   if len(ix)!=target:
    ix,e,sec=simp(weights,target/len(idx)+1e-10,err,lock);cases[kind]=(ix,e,sec,audit(ix),weights)
  passes.append({'iteration':iteration,'locked_source_vertices':int(lock.sum()),'arms':{k:v[3] for k,v in cases.items()}})
  bad=[i for v in cases.values() for i in v[3]['bad_source_vertices']]
  if not bad:break
  old=lock.copy()
  for i in bad:
   lock[np.linalg.norm(pos-pos[i],axis=1)<=.012]=1
  if np.array_equal(old,lock):break
 result={'name':name,'passes':passes,'valid':all(not v[3]['bad_source_vertices'] for v in cases.values()),'same_count':len({len(v[0]) for v in cases.values()})==1}
 if result['valid'] and result['same_count']:
  result['outputs']=[]
  for kind,(ix,e,sec,j,weights) in cases.items():
   result['outputs'].append(write('gated-'+name+'-'+kind,ix,{'target_ratio':ratio,'approx_error_limit':err,'returned_approx_error':e,'weights_normal_uv':weights,'simplify_s':sec,'locked_source_vertices':int(lock.sum()),'topology_audit':j,'scope':'Index-only source attributes; identical topology protection applied to both arms. Approximate error not Hausdorff.'}))
  np.savez_compressed(O/f'gated-{name}-locks.npz',locked_vertex_indices=np.flatnonzero(lock))
 all_reports.append(result)
(O/'gated-simplification.json').write_text(json.dumps(all_reports,indent=2));print(json.dumps(all_reports,indent=2))

"""Verify the actual imported mixed asset equals the independently accepted arms."""
import json,numpy as np
from pathlib import Path
R=Path(__file__).parent/'results'; choices=json.loads((R/'choices.json').read_text())
mapping={0.:'reference',.0008:'meshopt0008',.002:'meshopt002',.006:'meshopt006'}
files={k:np.load(R/f'{tag}-alluv-geometry.npz',allow_pickle=False) for k,tag in mapping.items()}
rows={k:{x['name']:x for x in json.loads((R/f'{tag}-alluv-geometry.json').read_text())} for k,tag in mapping.items()}
final=np.load(R/'meshopt-gated-alluv-geometry.npz',allow_pickle=False);fr={x['name']:x for x in json.loads((R/'meshopt-gated-alluv-geometry.json').read_text())}
assert set(fr)==set(choices)==set(rows[0.])
metrics=[];strict=0
for name,e in choices.items():
 a=files[e];x=rows[e][name];y=fr[name];k=x['key'];l=y['key']
 assert x['triangles']==y['triangles'] and x['materials']==y['materials'] and x['uv_names']==y['uv_names'] and x['has_custom_normals']==y['has_custom_normals'],name
 # Corner attributes independent of compacted vertex numbering.
 va=a[k+'_v'][a[k+'_f']];vb=final[l+'_v'][final[l+'_f']]
 fields=['_mat','_corner_n']+['_corner_uv'+str(i) for i in range(len(x['uv_names']))]
 exact=np.array_equal(va,vb)
 max_pos=float(np.max(abs(va-vb)));diff={}
 for f in fields:
  A=a[k+f];B=final[l+f];assert A.shape==B.shape,(name,f)
  diff[f]=float(np.max(abs(A.astype(float)-B.astype(float)))) if A.size else 0.
  exact=exact and np.array_equal(A,B)
 assert max_pos<1e-7 and all(v<1e-6 for v in diff.values()),(name,max_pos,diff)
 strict+=int(exact)
 metrics.append({'name':name,'choice':mapping[e],'triangles':y['triangles'],'position_max_m':max_pos,'corner_field_max':diff,'all_exact':exact})
out={'objects':len(metrics),'exact_objects':strict,'triangles':sum(x['triangles'] for x in metrics),'objects_detail':metrics}
assert out['triangles']==119549
(R/'assembly-verification.json').write_text(json.dumps(out,indent=2))
print('objects',len(metrics),'exact',strict,'triangles',out['triangles'])

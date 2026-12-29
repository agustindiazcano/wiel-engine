"""Measured display-space differences for the matched pearl renders."""
from pathlib import Path
import json,re
from PIL import Image
import numpy as np
root=Path(__file__).resolve().parent;p=root/'final';ref=np.array(Image.open(p/'fine.png').convert('RGB'),dtype=float);Y,X=np.indices(ref.shape[:2]);mask=((X-448)/295)**2+((Y-414)/286)**2<=1
result={'roi':'fixed central ellipse, excludes outer silhouette and ground','roi_pixels':int(mask.sum()),'render_differences':{},'payload':{},'spectral_errors':{}}
for name in ('single','compact','compact-half'):
    other=np.array(Image.open(p/(name+'.png')).convert('RGB'),dtype=float);d=np.abs(other-ref);v=d[mask];result['render_differences'][name]={'whole_mae_codes':float(d.mean()),'roi_mae_codes':float(v.mean()),'roi_rmse_codes':float(np.sqrt((v*v).mean())),'roi_p95_codes':float(np.percentile(v,95)),'roi_max_codes':float(v.max())}
for name in ('fine','compact'):result['payload'][name]=json.loads((root/'lut-final'/(name+'.json')).read_text())
for l in (root/'bake-finalcheck.log').read_text().splitlines():
    if l.startswith('ERROR,'):
       _,n,m,p95,maximum=l.split(',');result['spectral_errors'][n]={'mean':float(m),'p95':float(p95),'max':float(maximum)}
    if l.startswith('ENERGY_MAX,'):result['heldout_max_energy_error']=float(l.split(',')[1].split(';')[0])
result['renderer']='Blender 4.3.2 Cycles CPU; 900x900, 72 samples max, fixed camera/light/geometry/seed; optical appearance proxy, not calibrated photo'
result['render_seconds']={}
for name in ('single','fine','compact','compact-half','shell'):
    s=(root/('final-'+name+'.log')).read_text();m=re.search(r'^Time: (\d+):(\d+\.\d+)',s,re.M);result['render_seconds'][name]=60*int(m[1])+float(m[2]) if m else None
(root/'metrics.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))

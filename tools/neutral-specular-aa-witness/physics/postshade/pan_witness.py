"""Synthetic translated pixel footprint on real chart, fixed light/view; no scene motion claim."""
import json,numpy as np
from postshade import SAT,shade
# benchmark module only defines helpers/imports, no side effects.
from benchmark import load,direction
n,r,c=load();H,W=r.shape
l=direction(35,0);v=direction(35,180)
sh=shade(n,r,c,l,v);sat=SAT(sh);attr=SAT(np.concatenate((n,r[...,None],c),axis=-1))
results=[]
for footprint in (2,4,8,12):
    # 64x64 translated sampling grid, entire clip inside measured source.
    m=64;x,y=np.meshgrid(np.arange(m)*footprint+75.3,np.arange(m)*footprint+81.7)
    err={'before_shade':[],'point':[]};de={'before_shade':[],'point':[]};prev={}
    for t in range(48):
        dx=.19*t;dy=.13*t
        x0=x+dx;y0=y+dy
        rect=np.stack((x0,y0,x0+footprint,y0+footprint),-1)
        a=sat.mean(rect);at=attr.mean(rect);b=shade(at[...,:3],at[...,3],np.clip(at[...,4:],0,1),l,v)
        px=np.floor(x0+footprint/2).astype(int);py=np.floor(y0+footprint/2).astype(int);p=sh[py,px]
        row={'before_shade':b,'point':p}
        for k,z in row.items():
            e=z[...,3]-a[...,3];err[k].append(float(np.mean(e*e)))
            if k in prev:
                change=e-prev[k];de[k].append(float(np.mean(change*change)))
            prev[k]=e
    results.append(dict(footprint_texels=footprint,physical_width_m_at_source=footprint*2/1024,frames=48,grid=[64,64],translation_texels_per_frame=[.19,.13],static_spec_rmse={k:float(np.sqrt(np.mean(a))) for k,a in err.items()},temporal_increment_spec_residual_rmse={k:float(np.sqrt(np.mean(a))) for k,a in de.items()}))
print(json.dumps({'scope':'Fixed view/light direct GGX chart; translating ideal axis-aligned box over piecewise-constant texels. Exact post-shaded box is mathematical reference; point or averaged material before shading compared against expected frame-to-frame changes. Not native rendered animation or general temporal AA/photoreal claim.', 'cases':results},indent=2))

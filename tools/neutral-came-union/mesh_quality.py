"""Standalone neutral art mesh-quality diagnostics, not runtime benchmark."""
import json,time
import numpy as np
from came_union import build
from test_came_union import panel_centerlines
from resample import simplify_panel

def measure(v,f):
 v=np.asarray(v,dtype=np.float64);f=np.asarray(f,dtype=np.int64);t=v[f];e=np.roll(t,-1,axis=1)-t;L=np.linalg.norm(e,axis=2);ar=.5*np.linalg.norm(np.cross(e[:,0],-e[:,2]),axis=1)
 if np.any(L<=0) or np.any(ar<=0):raise ValueError('degenerate triangle')
 angles=np.degrees(np.arccos(np.clip(np.sum(e*-np.roll(e,1,axis=1),axis=2)/(L*np.roll(L,1,axis=1)),-1,1)));mi=angles.min(axis=1);quality=4*np.sqrt(3)*ar/(L*L).sum(axis=1)
 return {'area_lt_1e10':int(np.sum(ar<1e-10)),'area_lt_1e9':int(np.sum(ar<1e-9)),'area_min_m2':float(ar.min()),'area_p1_m2':float(np.quantile(ar,.01)),'area_median_m2':float(np.median(ar)),'min_angle_deg':float(mi.min()),'p1_min_angle_deg':float(np.quantile(mi,.01)), 'median_min_angle_deg':float(np.median(mi)),'quality_min':float(quality.min()),'quality_p1':float(np.quantile(quality,.01)),'quality_median':float(np.median(quality))}
if __name__=='__main__':
 p=panel_centerlines();results=[]
 for eps,grid,qs in [(0.,1e-7,8),(1e-5,1e-7,8),(1e-5,5e-6,4),(2.5e-5,5e-6,4),(5e-5,5e-6,4),(1e-4,5e-6,4)]:
  q,err=simplify_panel(p,eps) if eps else (p,0.);t=time.perf_counter();v,f,m=build(q,.0061,.0017,.0063,.00105,grid,qs);dt=time.perf_counter()-t
  results.append({'epsilon_m':eps,'grid':grid,'quad_segs':qs,'chord_error_m':err,'retained_points':sum(map(len,q)),'build_wall_seconds':dt,'geometry':m,'quality':measure(v,f)})
 print(json.dumps(results,indent=2))

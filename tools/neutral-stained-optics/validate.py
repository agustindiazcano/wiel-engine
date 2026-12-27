"""Reproducible static glass topology, actual slab and seam/control checks."""
import pathlib,json,numpy as np
from collections import Counter
P=pathlib.Path(__file__).resolve().parent
g=np.load(P/'volume-glass-geometry.npz')
vreport=json.loads((P/'volume-geometry-optics.json').read_text())
assert len(vreport['pieces'])==61 and len(g.files)==122
volumes=[];areas=[];thickness=[]
for i in range(61):
 v=g[f'p{i:02d}_v'].astype(np.float64);f=g[f'p{i:02d}_f'];tri=v[f]
 assert np.isfinite(v).all() and f.min()>=0 and f.max()<len(v) and len(v)%2==0
 n=len(v)//2;assert np.array_equal(v[:n,[0,2]],v[n:,[0,2]])
 d=v[n:,1]-v[:n,1];assert d.min()>0;thickness.extend(d.tolist())
 edges=Counter((int(a),int(b)) for t in f for a,b in zip(t,np.roll(t,-1)))
 assert all(c==1 and edges[(b,a)]==1 for (a,b),c in edges.items())
 area=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)/2
 volume=float(np.einsum('ij,ij->i',tri[:,0],np.cross(tri[:,1],tri[:,2])).sum()/6)
 assert area.min()>1e-12 and volume>0
 areas.append(float(area.min()));volumes.append(volume)
 p=vreport['pieces'][i];T=np.asarray(p['internal_T_RGB']);sigma=np.asarray(p['sigma_per_m'])
 assert np.all((T>0)&(T<1)) and np.all(sigma>0) and np.allclose(np.exp(-sigma*.003),T,rtol=1e-12)
for arm in ('opaque','naive','off'):
 q=np.load(P/f'{arm}-glass-geometry.npz');assert set(q.files)==set(g.files) and all(np.array_equal(q[k],g[k]) for k in g.files)
 j=json.loads((P/f'{arm}-geometry-optics.json').read_text())
 # Scene hash may be overwritten by a render launched before canonical audit.
 # Use the explicit canonical per-object control report for whole scene.
 assert j['pieces']==vreport['pieces'],arm
assert all(x['canonical_world_polygon_sha256_equal'] for x in json.loads((P/'geometry-match.json').read_text())['controls'].values())
assert json.loads((P/'off-geometry-optics.json').read_text())['rear_diffuser_emission_strength_range']==[0,0]
cal=json.loads((P/'calibration-multi.json').read_text());assert len(cal['cases'])==9
scalar=max(max(map(abs,x['error_vs_scalar'])) for x in cal['cases']);polar=max(max(map(abs,x['error_vs_polarized'])) for x in cal['cases'])
assert scalar<.001
step=json.loads((P/'step-compare.json').read_text());assert step['step1_vs_step01_same_seed']['six_pixel_block_rmse']<step['step01_seed62_vs_seed61_noise_floor']['six_pixel_block_rmse']*.2
seam=json.loads((P/'seam-diagnostic.json').read_text());assert seam['sealed_pixels_above_3_codes']==0 and seam['open_positive_control_pixels_above_30_codes']>1000
out={'61_closed_oriented_positive_glass_meshes':True,'glass_triangles':sum(len(g[f'p{i:02d}_f']) for i in range(61)),'min_triangle_area_m2':min(areas),'total_glass_volume_m3':sum(volumes),'actual_thickness_range_m':[min(thickness),max(thickness)],'all_glass_controls_bit_identical':True,'canonical_full_scene_geometry_equal_10nm':True,'slab_scalar_oracle_max_abs_error':scalar,'slab_polarized_oracle_max_abs_error':polar,'step_rate_test_pass':True,'seam_positive_control_pass':True,'scope':'Static decorative art geometry and actual RGB optics checks, not spectral or historical specimen validation.'}
(P/'validation.json').write_text(json.dumps(out,indent=2));print(out)

import pathlib,hashlib,json,sys,time,numpy as np
from PIL import Image
from mixture_l2 import l2,source_blocks
path=pathlib.Path(sys.argv[1]);sha='4cd3069a918cf891295b369b26f47c0a0631c634d0fd1006b6b7412a8f2b3550';assert hashlib.sha256(path.read_bytes()).hexdigest()==sha
normal=np.array(Image.open(path).convert('RGB'))[640:1408,640:1408];assert normal.shape==(768,768,3)
report={'scope':'Actual CC0 normal-map slopes; synthetic equal-weight intrinsic isotropic Beckmann r. Exact L2 slope density vs moment-fit using analytical Gaussian products. Not visual error, BRDF radiance, runtime or calibrated coating. 0.1 gate illustrative, not perceptual.','source':'https://polyhaven.com/a/blue_metal_plate','author':'Rob Tuytel','source_sha256':sha,'crop':[640,640,1408,1408],'cases':[]}
for block in (4,8):
 s=source_blocks(normal,block);n,k=s.shape[:2]
 for rough in (.08,.15,.25):
  c=rough**4/2
  a=[];b=[];t=time.perf_counter()
  for i in range(0,n,max(1,1_000_000//(k*k))):
   _,_,x,y=l2(s[i:i+max(1,1_000_000//(k*k))],c);a.append(x);b.append(y)
  a=np.concatenate(a);b=np.concatenate(b);elapsed=time.perf_counter()-t
  row={'block':block,'roughness_r':rough,'footprints':n,'texels_per_footprint':k,'cpu_analysis_s':elapsed,'anisotropic_fit_relL2_quantiles':np.quantile(a,[.1,.5,.9,.95,.99,1]).tolist(),'isotropic_fit_relL2_quantiles':np.quantile(b,[.1,.5,.9,.95,.99,1]).tolist(),'anisotropic_better_fraction':float(np.mean(a<b))}
  for name,v in [('anisotropic',a),('isotropic',b)]:
   acc=float(np.mean(v<=.1));row[name+'_illustrative_gate_pass_fraction']=acc;row[name+'_mean_components_if_exact_on_fail']=acc+(1-acc)*k
  report['cases'].append(row)
print(json.dumps(report,indent=2))

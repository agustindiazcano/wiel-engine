"""Measure native witness correction against direct target control."""
import json
from pathlib import Path
import numpy as np
from PIL import Image
root=Path(__file__).parent/'renders'
results={}
for v in ('main','holdout','close'):
 def f(m):return np.fromfile(root/f'{v}-{m}.rgbf32',dtype='<f4').reshape(720,960,3)
 def p(m):return np.asarray(Image.open(root/f'{v}-{m}.ppm').convert('RGB'),dtype=np.int16)
 m,n,c,d=[f(k) for k in ('matte','textured','corrected','target-direct')]
 assert all(np.isfinite(x).all() for x in (m,n,c,d))
 # A difference from matte is sufficient to define a conservative material ROI for this
 # fixture; the independent reviewer also separately counted nonconstant wall radiance.
 mask=np.any(abs(c-m)>1e-7,axis=-1)|np.any(abs(n-m)>1e-7,axis=-1)
 diff=c-d
 diag=sum(int(np.sum(np.all(x==[1,0,1],axis=-1))) for x in (m,n,c,d))
 naive=n-d;codes=np.abs(p('corrected')-p('target-direct'))
 results[v]={'roi_pixels':int(mask.sum()),'invalid_magenta_all_arms':diag,'max_abs_linear_corrected_vs_direct':float(abs(diff).max()),'roi_linear_rmse_corrected_vs_direct':float(np.sqrt(np.mean(diff[mask]**2))),'roi_linear_rmse_naive_vs_direct':float(np.sqrt(np.mean(naive[mask]**2))),'display_pixels_changed_corrected_vs_direct':int(np.any(codes,axis=-1).sum()),'max_display_code_error':int(codes.max())}
 assert diag==0 and abs(diff).max()<1e-6 and codes.max()<=1
 assert np.array_equal(n[~mask],c[~mask])
(root/'measurements.json').write_text(json.dumps(results,indent=2));print(json.dumps(results,indent=2))

"""Paired studio silhouette masks, not gameplay visibility."""
import numpy as np,json,sys
from pathlib import Path
from scipy.ndimage import binary_erosion,distance_transform_edt
from PIL import Image
R=Path(__file__).parent/'results'
def mask(p):
 a=np.asarray(Image.open(p).convert('RGBA'));return a[...,3]>=128
def metrics(a,b):
 union=np.sum(a|b);inter=np.sum(a&b);assert union>0
 ea=a&~binary_erosion(a);eb=b&~binary_erosion(b)
 # Directed Euclidean in screen pixels. Pixel centers sampled; no subpixel guarantee.
 d0=distance_transform_edt(~eb)[ea];d1=distance_transform_edt(~ea)[eb]
 return dict(iou=float(inter/union),reference_pixels=int(a.sum()),candidate_pixels=int(b.sum()),omitted_pixels=int((a&~b).sum()),excess_pixels=int((b&~a).sum()),reference_to_candidate_p95_px=float(np.percentile(d0,95)),candidate_to_reference_p95_px=float(np.percentile(d1,95)),bidirectional_max_px=float(max(d0.max(),d1.max())))
out={}
for variant in sys.argv[1:]:
 out[variant]={}
 for v in ('front','rear','wheel'):
  a=mask(R/f'mask-reference-{v}.png');b=mask(R/f'mask-{variant}-{v}.png')
  out[variant][v]=metrics(a,b)
print(json.dumps(out,indent=2));(R/('silhouette-'+'-'.join(sys.argv[1:])+'.json')).write_text(json.dumps(out,indent=2))

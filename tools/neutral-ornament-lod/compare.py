"""Independent display image and projected opaque silhouette checks.
The metrics are not photometry, beauty scores or formal geometry bounds."""
import pathlib,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
from scipy.ndimage import binary_erosion,distance_transform_edt
P=pathlib.Path(__file__).resolve().parent;O=P/'results'
names=['reference','gated-balanced-appearance','gated-balanced-geometry']
views=['overview','macro'];titles=['Reference · 47,214 tris','Appearance-aware · 23,606 tris','Geometry-only · 23,606 tris']
def mask(name,view,px=960,ss=2):
 d=np.load(O/(name+'-geometry.npz'));v=d['vertices_m'];f=d['faces']
 if view=='overview':pos=np.array([.46,-.88,.50]);aim=np.array([0,0,.217]);width=.62
 else:pos=np.array([-.36,-.72,.48]);aim=np.array([0,-.015,.315]);width=.28
 forward=aim-pos;forward/=np.linalg.norm(forward);right=np.cross(forward,[0,0,1.]);right/=np.linalg.norm(right);up=np.cross(right,forward)
 q=v-aim;xy=np.column_stack((q@right,-q@up))*(px*ss/width)+px*ss/2
 im=Image.new('1',(px*ss,px*ss));dr=ImageDraw.Draw(im)
 for t in f:dr.polygon([tuple(xy[i]) for i in t],fill=1)
 a=np.asarray(im).reshape(px,ss,px,ss).mean((1,3))
 return a>=.5
def edges(a):
 e=a&~binary_erosion(a);e[[0,-1],:]=False;e[:,[0,-1]]=False;return e
metrics={}
for view in views:
 m0=mask('reference',view);e0=edges(m0)
 for name in names[1:]+['gated-aggressive-appearance','gated-aggressive-geometry']:
  m=mask(name,view);e=edges(m);x=distance_transform_edt(~e)[e0];y=distance_transform_edt(~e0)[e]
  metrics[name+'-'+view]={'silhouette_iou':float(np.sum(m&m0)/np.sum(m|m0)),'silhouette_edge_p95_px_bidir':[float(np.quantile(x,.95)),float(np.quantile(y,.95))],'silhouette_edge_max_px_sampled':[float(x.max()),float(y.max())],'silhouette_scope':'Approximate 2x rasterized opaque silhouette, excludes viewport border from edge metric.'}
  pa=O/f'reference-{view}.png';pb=O/f'{name}-{view}.png'
  if pa.exists() and pb.exists():
   a=np.array(Image.open(pa).convert('RGB'),np.float64);b=np.array(Image.open(pb).convert('RGB'),np.float64);d=a-b;roi=m0|m
   metrics[name+'-'+view].update({'full_rmse_display_code':float(np.sqrt(np.mean(d*d))),'object_roi_rmse_display_code':float(np.sqrt(np.mean(d[roi]*d[roi]))),'object_roi_mae_display_code':float(np.mean(np.abs(d[roi]))),'pixel_exact_fraction':float(np.mean(np.all(d==0,axis=2)))})
(O/'image-metrics.json').write_text(json.dumps(metrics,indent=2))
if all((O/f'{n}-{v}.png').exists() for n in names for v in views):
 w=h=600;im=Image.new('RGB',(3*w,2*(h+40)),(22,25,30));dr=ImageDraw.Draw(im);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',21)
 for j,v in enumerate(views):
  for i,n in enumerate(names):
   x=i*w;y=j*(h+40);im.paste(Image.open(O/f'{n}-{v}.png').convert('RGB').resize((w,h),Image.Resampling.LANCZOS),(x,y+40));dr.text((x+12,y+8),titles[i]+(' / detail' if j else ''),font=font,fill=(244,244,244))
 im.save(O/'Ornament-LOD-Comparison.jpg',quality=94,subsampling=0)
print(json.dumps(metrics,indent=2))

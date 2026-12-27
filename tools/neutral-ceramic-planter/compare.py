"""Export matched visual contact sheet and image-code differences, not beauty metrics."""
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import numpy as np,json
P=Path(__file__).resolve().parent
R=P/'renders'
arms=['matte','glazed','optimized']
views=['overview','macro']
names={'matte':'Matte · 13,440 triangles','glazed':'Glaze · 13,440 triangles','optimized':'Glaze · 6,608 triangles'}
imgs={(a,v):Image.open(R/f'{a}-{v}.png').convert('RGB') for a in arms for v in views}
font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',22)
w,h=600,450
out=Image.new('RGB',(3*w,2*(h+40)),(22,25,30));dr=ImageDraw.Draw(out)
for i,a in enumerate(arms):
 for j,v in enumerate(views):
  im=imgs[a,v].resize((w,h),Image.Resampling.LANCZOS);x=i*w;y=j*(h+40)
  out.paste(im,(x,y+40));dr.text((x+13,y+9),names[a]+(' / detail' if v=='macro' else ''),font=font,fill=(238,241,244))
out.save(P/'Planter-Comparison.jpg',quality=93,subsampling=0)
metrics={}
for v in views:
 a=np.array(imgs['glazed',v],np.float64)
 for k in ('matte','optimized'):
  b=np.array(imgs[k,v],np.float64);e=np.mean(np.abs(a-b),axis=2)
  # Green/cyan pigment mask only, no claim full pot segmentation.
  mask=(a[:,:,1]>a[:,:,0]*1.12)&(a[:,:,2]>a[:,:,0]*1.05)
  metrics[f'{k}-{v}']={'full_display_code_mae':float(e.mean()),'pigment_roi_pixels':int(mask.sum()),'pigment_roi_code_mae':float(e[mask].mean()),'pigment_roi_code_p95':float(np.quantile(e[mask],.95)),'caveat':'Display-referred RGB codes, noise/material differences included; not calibration or perceptual proof'}
(P/'image-metrics.json').write_text(json.dumps(metrics,indent=2))

from pathlib import Path
from PIL import Image,ImageFont,ImageDraw
import numpy as np,json
P=Path(__file__).resolve().parent;R=P/'renders-v3';arms=['matte-opt','optimized'];views=['overview','macro'];labels=['Matte · 6,608 triangles','Glaze · 6,608 triangles']
im={(a,v):Image.open(R/f'{a}-{v}.png').convert('RGB') for a in arms for v in views}
w,h=720,540;out=Image.new('RGB',(w*2,(h+40)*2),(25,28,32));d=ImageDraw.Draw(out);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',23)
for j,v in enumerate(views):
 for i,a in enumerate(arms):
  x=i*w;y=j*(h+40);out.paste(im[a,v].resize((w,h),Image.Resampling.LANCZOS),(x,y+40));d.text((x+16,y+8),labels[i]+(' / detail' if j else ''),font=font,fill=(242,244,246))
out.save(P/'Planter-V3-Comparison.jpg',quality=93,subsampling=0)
metrics={}
for v in views:
 a=np.asarray(im['optimized',v],np.float64);b=np.asarray(im['matte-opt',v],np.float64);e=np.mean(np.abs(a-b),axis=2)
 mask=(a[:,:,1]>a[:,:,0]*1.12)&(a[:,:,2]>a[:,:,0]*1.05)
 metrics[v]={'display_code_mae_full':float(e.mean()),'pigment_mask_pixels':int(mask.sum()),'display_code_mae_pigment':float(e[mask].mean()),'p95_pigment':float(np.quantile(e[mask],.95))}
x=np.load(P/'optimized-v3-geometry.npz');y=np.load(P/'matte-opt-v3-geometry.npz')
metrics['geometry_bit_identical']={k:bool(np.array_equal(x[k],y[k])) for k in x.files}
metrics['scope']='Decoded RGB image-code differences, not photometry or aesthetics; path tracing noise included. Same exact geometry and all noncoat parameters.'
(P/'image-metrics-v3.json').write_text(json.dumps(metrics,indent=2))

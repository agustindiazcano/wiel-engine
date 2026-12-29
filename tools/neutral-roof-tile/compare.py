"""Matched native Cycles comparisons (not a photometric/perceptual score)."""
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import numpy as np,json
P=Path(__file__).resolve().parent;R=P/'renders'
views=['overview','macro'];keys=['coarse','linked-procedural','linked','unique']
ims={}
for k in keys:
 for v in views:
  p=R/f'{k}-{v}.png'
  if p.exists():ims[k,v]=Image.open(p).convert('RGB')
font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',21)
def sheet(arms,titles,file):
 assert all((k,v) in ims for k in arms for v in views)
 w,h=600,450;im=Image.new('RGB',(w*len(arms),2*(h+40)),(22,25,30));d=ImageDraw.Draw(im)
 for i,k in enumerate(arms):
  for j,v in enumerate(views):
   x=i*w;y=j*(h+40);im.paste(ims[k,v].resize((w,h),Image.Resampling.LANCZOS),(x,y+40));d.text((x+12,y+8),titles[i]+(' / detail' if j else ''),font=font,fill=(237,239,241))
 im.save(P/file,quality=93,subsampling=0)
if all((k,v) in ims for k in ['coarse','linked-procedural','linked'] for v in views):
 sheet(['coarse','linked-procedural','linked'],['Coarse / photo · 9,660 tris','Curved / procedural · 115,080 tris','Curved / photo · 115,080 tris'],'Roof-Geometry-Material.jpg')
elif all((k,v) in ims for k in ['linked-procedural','linked'] for v in views):
 sheet(['linked-procedural','linked'],['Procedural clay / 115,080 tris','CC0 face texture / same geometry'],'Roof-Material-Comparison.jpg')
if all((k,v) in ims for k in ['unique','linked'] for v in views):
 sheet(['unique','linked'],['Duplicated meshes · 105 IDs','Shared meshes · 10 IDs'],'Roof-Reuse-Comparison.jpg')
metrics={}
for v in views:
 if ('linked',v) not in ims:continue
 a=np.asarray(ims['linked',v],np.int16)
 for k in ['unique','coarse','linked-procedural']:
  if (k,v) not in ims:continue
  b=np.asarray(ims[k,v],np.int16);d=a-b
  metrics[f'{k}-{v}']={'pixel_exact_fraction':float(np.mean(np.all(d==0,axis=-1))),'max_abs_code':int(np.max(np.abs(d))),'rmse_code':float(np.sqrt(np.mean(d.astype(np.float64)**2))),'mae_code':float(np.mean(np.abs(d)))}
metrics['scope']='Matched decoded display RGB codes including Monte Carlo noise. Reuse comparison validates visual equivalence only for these two views; coarse/material comparisons are descriptive, not beauty scores.'
(P/'image-metrics.json').write_text(json.dumps(metrics,indent=2));print(metrics)

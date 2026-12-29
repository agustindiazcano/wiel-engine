import json
from pathlib import Path
from PIL import Image,ImageFont,ImageDraw
import numpy as np
p=Path('/tmp/wiel-anisotropic-tile-proof');m=json.loads((p/'metrics.json').read_text());a=np.mean([x['isotropic_mse'] for x in m['frames']]);b=np.mean([x['anisotropic_mse'] for x in m['frames']]);te=np.mean(m['temporal_delta_mse'],axis=0);perf=json.loads((p/'benchmark.json').read_text())
font='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf';bold='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'
def f(n,b=False):return ImageFont.truetype(bold if b else font,n)
im=Image.new('RGB',(1880,1000),'#071421');d=ImageDraw.Draw(im)
d.text((30,23),'WIEL ENGINE / OPTICAL SAMPLING',font=f(28,True),fill='#a8d9e9');d.text((30,67),'Preserve fine inlays at a grazing angle',font=f(44),fill='#e8f1f7');d.text((30,123),'Original procedural glazed-tile motif · same camera and illumination · independent pixel integration',font=f(25),fill='#9fb8ca')
for j,name in enumerate(['isotropic','anisotropic','reference']):
 x=30+j*620;y=220
 label=['ISOTROPIC MIPMAP','BOUNDED ANISOTROPIC','24×24 PROJECTED REFERENCE'][j]
 d.text((x,y-40),label,font=f(23,True),fill=('#b5c8d5' if j!=1 else '#7ce0ee'))
 plate=Image.open(p/('reference-refined.png' if j==2 else f'{name}-02.png')).convert('RGB');im.paste(plate,(x,y))
 inset=plate.crop((170,95,410,175)).resize((600,200),Image.Resampling.NEAREST);im.paste(inset,(x,y+388))
d.text((30,820),f'−{100*(1-b/a):.1f}% texture error (MSE)',font=f(34,True),fill='#7ce0ee')
d.text((675,820),f'−{100*(1-te[1]/te[0]):.1f}% temporal error (MSE)',font=f(32,True),fill='#7ce0ee')
d.text((1310,820),f'{perf["speedup"]:.2f}× grouped CPU kernel',font=f(30,True),fill='#e9c58c')
d.text((30,887),'Measured ROI: finite pixel footprint, aspect > 2, major axis < 120 texels. Anisotropic filtering costs more than isotropic.',font=f(22),fill='#a1b7ca')
d.text((30,929),'Synthetic art witness; no photo or hardware GPU performance claim. Reference is numerically sampled, not ground truth of a physical scene.',font=f(20),fill='#94a9bc')
im.save(p/'Anisotropic-Tile-Comparison.jpg',quality=95,subsampling=0)

import json,sys
from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw,ImageFont
p=Path(sys.argv[1]);m=json.loads((p/'metrics.json').read_text())
out=Image.new('RGB',(1600,1050),'#101921');d=ImageDraw.Draw(out)
def font(s):return ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',s)
d.text((32,24),'LIGHT THROUGH PORCELAIN',font=font(42),fill='#eaf1f5')
d.text((32,79),'Matched geometry, light, camera and sample seed · distinct scattering models',font=font(23),fill='#a7c2d2')
for i,(name,label) in enumerate([('surface','Surface reflection only'),('scattering','Subsurface scattering')]):
 im=Image.open(p/(name+'-filtered.png')).convert('RGB');im.thumbnail((640,640));x=30+i*662;out.paste(im,(x,145));d.text((x,112),label,font=font(25),fill='#ebcd99')
# Plot an independently computed two-flux thickness model, not fit to the render.
x0,y0=65,985;pw=1020;ph=155
d.text((45,805),'Independent two-flux slab model: diffuse transmission vs thickness',font=font(25),fill='#eaf1f5')
d.line((x0,y0-ph,x0,y0,x0+pw,y0),fill='#7f9cad',width=2)
d.text((x0-25,y0-ph-9),'1',font=font(17),fill='#aac2d1');d.text((x0-25,y0-10),'0',font=font(17),fill='#aac2d1')
for c,col in zip(m['cases'],['#7ce0ff','#f5bb79','#cc9ee8']):
 pts=[(x0+pw*(a[0]-1)/7,y0-ph*a[2]) for a in c['rta']];d.line(pts,fill=col,width=4)
 for x,y in pts:d.ellipse((x-4,y-4,x+4,y+4),fill=col)
d.text((x0-5,y0+8),'1 mm',font=font(19),fill='#aac2d1');d.text((x0+pw-50,y0+8),'8 mm',font=font(19),fill='#aac2d1')
d.text((1120,830),'K/S (m⁻¹)',font=font(20),fill='#eaf1f5')
for i,(c,col) in enumerate(zip(m['cases'],['#7ce0ff','#f5bb79','#cc9ee8'])):d.text((1120,865+i*34),f"{c['K']} / {c['S']}",font=font(20),fill=col)
d.text((1120,984),'Not calibrated porcelain.',font=font(18),fill='#a7c2d2')
out.save(p/'Porcelain-Comparison.jpg',quality=94)
# central fixed region, diagnostic only not a quality score
a=np.asarray(Image.open(p/'surface-filtered.png').convert('RGB'),float)[280:600,270:570]
b=np.asarray(Image.open(p/'scattering-filtered.png').convert('RGB'),float)[280:600,270:570]
m['render_roi']={'pixels':int(a.shape[0]*a.shape[1]),'surface_median_rgb':np.median(a,axis=(0,1)).tolist(),'scattering_median_rgb':np.median(b,axis=(0,1)).tolist(),'mean_abs_codes':float(np.mean(abs(a-b)))}
m['render_seconds']={'surface':48.29,'scattering':111.65};(p/'metrics.json').write_text(json.dumps(m,indent=2))

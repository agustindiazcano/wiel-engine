from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
import sys,json
p=Path(sys.argv[1]); out=Image.new('RGB',(1440,1320),'#0b141b');d=ImageDraw.Draw(out)
font=lambda n:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',n)
bold=lambda n:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',n)
d.text((42,28),'THE COLOR OF A GROOVE',font=bold(43),fill='#edf6f8')
d.text((44,88),'Scalar wave optics · 1.32 μm pitch · 12 coherent grooves · matched luminance control',font=font(23),fill='#a2b5bf')
for j,(ang,tag) in enumerate([(30,'LIGHT A · 30°'),(145,'LIGHT B · 145°')]):
 y=148+j*532
 d.text((44,y),tag,font=bold(21),fill='#d4b785')
 for i,mode in enumerate(['gray','spectral']):
  x=44+i*689
  im=Image.open(p/f'cycles-{ang}-{mode}.png').convert('RGB').resize((662,530),Image.Resampling.LANCZOS)
  # crop top/bottom for compact layout
  im=im.crop((0,44,662,486));out.paste(im,(x,y+44))
  d.text((x,y+495),'ACHROMATIC CONTROL' if i==0 else 'FINITE-GROOVE SPECTRAL RESPONSE',font=bold(19),fill='#c3d7e2' if i==0 else '#9be2df')
d.text((44,1235),'65,586 complex-amplitude checks  |  96 KiB approximate LUT  |  CPU kernel only',font=font(21),fill='#d4b785')
d.text((44,1272),'Cycles render, fixed geometry and studio per pair. Optical color is a single-light radiance proxy.',font=font(18),fill='#a2b5bf')
out.save(p/'Diffraction-Study.jpg',quality=93)

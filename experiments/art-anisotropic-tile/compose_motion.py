from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
p=Path('/tmp/wiel-anisotropic-tile-proof')
for o in ('H','V'):(p/o).mkdir(exist_ok=True)
font='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf';bold='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'
def f(n,b=False):return ImageFont.truetype(bold if b else font,n)
for i in range(48):
 plates=[Image.open(p/'native'/f'{j}-{i:04d}.png').convert('RGB') for j in range(2)]
 for o,W,H in [('H',1280,720),('V',720,1280)]:
  im=Image.new('RGB',(W,H),'#071421');d=ImageDraw.Draw(im)
  d.text((30,24),'WIEL ENGINE / DECORATIVE MATERIAL LAB',font=f(20,True),fill='#a9d3e7')
  d.text((30,64),'Detail at a grazing angle',font=f(34),fill='#e6eff6')
  d.text((30,110),'Identical texture, perspective and illumination.',font=f(20),fill='#a8bfcd')
  for j,plate in enumerate(plates):
   x,y=(30+j*620,175) if o=='H' else (60,170+j*520)
   d.text((x,y-31),('ISOTROPIC MIP' if j==0 else 'BOUNDED ANISOTROPIC'),font=f(22,True),fill=('#b3c6d5' if j==0 else '#81d4ea'))
   im.paste(plate,(x,y))
   inset=plate.crop((190,98,400,168)).resize((336,112),Image.Resampling.NEAREST)
   im.paste(inset,(x+132,y+366))
  d.text((30,H-31),'Native 24 fps • CPU reference study • no real GPU benchmark',font=f(17),fill='#91a8b9')
  im.save(p/o/f'{i:04d}.png')

from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
import csv,json
p=Path(__file__).resolve().parent;f=p/'final';m=json.loads((p/'metrics.json').read_text());F=lambda n,b=False:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans'+('-Bold' if b else '')+'.ttf',n)
c=Image.new('RGB',(1680,1380),(9,15,24));d=ImageDraw.Draw(c);d.text((28,20),'NÁCAR · Interferencia óptica multicapa',font=F(42,True),fill='#f2f7fc');d.text((30,79),'128 × 96 → 32 × 24 · 16× menos memoria de tabla · renders Cycles CPU',font=F(23),fill='#b8ccda')
for i,(name,label,caption) in enumerate([('single','Una bicapa','Control de referencia'),('fine','12 bicapas · tabla fina','96 KiB en RGBA16F'),('compact-half','12 bicapas · tabla compacta','6 KiB en RGBA16F')]):
 x=30+i*550;im=Image.open(f/(name+'.png')).convert('RGB').resize((520,520));c.paste(im,(x,132));d.text((x,657),label,font=F(24,True),fill='#eddbb1');d.text((x,690),caption,font=F(20),fill='#b9cfdb')
im=Image.open(f/'shell.png').convert('RGB').resize((584,584));c.paste(im,(30,750));d.text((32,723),'Mismo material en otra geometría',font=F(24,True),fill='#eddbb1')
# Spectral curves computed by the transfer matrix, not hue ramps.
x0,x1,y0,y1=695,1630,820,1145;d.text((650,738),'Reflectancia espectral · modelo isotrópico',font=F(29,True),fill='#eddbb1');d.text((650,780),'Espesor 360 nm · incidencia normal vs 60°',font=F(20),fill='#c0d1da')
for j in range(5):
 y=y1-j*(y1-y0)/4;d.line((x0,y,x1,y),fill='#344a5d');d.text((x0-12,y),f'{j*25}%',font=F(17),fill='#b2c8d8',anchor='rm')
for nm in [380,480,580,680,780]:
 x=x0+(nm-380)/400*(x1-x0);d.line((x,y0,x,y1),fill='#263849');d.text((x,y1+12),f'{nm}',font=F(18),fill='#b2c8d8',anchor='mt')
rows=list(csv.DictReader((p/'lut-finalcheck/spectra.csv').open()));
for co,color in [(1.,'#efa8ba'),(.5,'#7acfd8')]:
 pts=[(x0+(float(r['wavelength_nm'])-380)/400*(x1-x0),y1-float(r['reflectance'])*(y1-y0)) for r in rows if float(r['tablet_nm'])==360 and float(r['cos_incidence'])==co];d.line(pts,fill=color,width=4)
d.line((690,1194,730,1194),fill='#efa8ba',width=4);d.text((740,1182),'0°',font=F(19),fill='#efa8ba');d.line((830,1194,870,1194),fill='#7acfd8',width=4);d.text((879,1182),'60°',font=F(19),fill='#7acfd8')
err=m['render_differences']['compact-half']['roi_mae_codes'];d.text((650,1238),f'Diferencia media compacta: {err:.3f}/255 en región central.',font=F(23,True),fill='#d4e8f2');d.text((650,1280),'No mide FPS ni equivalencia fotográfica; color calculado.',font=F(20),fill='#b2c8d8');d.text((30,1350),'Modelo decorativo. No incluye birrefringencia, dispersión volumétrica ni difracción de la superficie del nácar real.',font=F(20),fill='#b3c9d6');c.save(p/'Nacre-LUT-Comparison.jpg',quality=92)

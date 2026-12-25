from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
import numpy as np,json
root=Path(__file__).resolve().parent;v=root/'v4'
font='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf';bold='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf';F=lambda s,b=False:ImageFont.truetype(bold if b else font,s)
canvas=Image.new('RGB',(1680,1300),(9,15,23));d=ImageDraw.Draw(canvas)
d.text((42,20),'MICROFIBRAS | material textil procedural',font=F(40,True),fill='#eff3fa');d.text((43,82),'Blender Cycles CPU • misma cámara y luz • geometría explícita',font=F(23),fill='#a8c2cf')
for i,(name,label) in enumerate([('base-macro.png','A  ·  Hilo trenzado, sin fibras sueltas'),('lod-macro.png','B  ·  Con microfibras curvas y afiladas')]):
 x=30+i*840;im=Image.open(v/name).convert('RGB').resize((810,583));canvas.paste(im,(x,135));d.text((x,727),label,font=F(25,True),fill='#fff2d9')
for i,(name,label) in enumerate([('full-far.png','Referencia: 2.000.000 triángulos de fibras'),('lod-far.png','Adaptativo: 802.384 triángulos de fibras')]):
 x=30+i*840;im=Image.open(v/name).convert('RGB');im.thumbnail((810,449));canvas.paste(im,(x+(810-im.width)//2,771));d.text((x,1220),label,font=F(24,True),fill='#cfeafd')
d.text((30,1260),'−59,88% en geometría de fibras; cota de 0,30 px para la línea central. No mide FPS ni realismo fotográfico.',font=F(21),fill='#bac7d4');canvas.save(root/'Textile-Flyaway-Comparison.jpg',quality=92)
a=np.array(Image.open(v/'full-far.png').convert('RGB'),dtype=float);b=np.array(Image.open(v/'lod-far.png').convert('RGB'),dtype=float);e=np.abs(a-b);metrics={'fiber_triangles_full':2000000,'fiber_triangles_adaptive':802384,'fiber_reduction':1-802384/2000000,'far_RGB_8bit_MAE':float(e.mean()),'far_RGB_RMSE':float((e**2).mean()**.5),'pixels_mean_error_gt_2_fraction':float((e.mean(2)>2).mean()),'centerline_error_bound_px':.3,'test_cases':500,'notes':'image comparison includes Monte Carlo/different geometry, not perceptual equivalence or GPU benchmark'};(root/'metrics.json').write_text(json.dumps(metrics,indent=2)+'\n');print(metrics)

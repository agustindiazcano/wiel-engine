"""Assemble actual A/B render plates and mathematical meridian section."""
import sys,math,json
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
import numpy as np
p=Path(sys.argv[1]);W,H=1600,1180;im=Image.new('RGB',(W,H),'#09141e');d=ImageDraw.Draw(im);reg='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf';bold='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf';F=lambda n:ImageFont.truetype(reg,n);B=lambda n:ImageFont.truetype(bold,n);white='#eef5f9';muted='#a9bfcb';gold='#e8c48b'
d.text((40,25),'THE GEOMETRY OF TWO SOAP BUBBLES',font=B(39),fill=white);d.text((40,78),'Equilibrium at fixed gas volumes 1 : 4 · equal film tension · no gravity',font=F(24),fill=muted)
for x,name,title,caption in [(40,'separate','SEPARATE SPHERES','Film area 17.022'),(550,'fine','EQUILIBRIUM / DENSE','Film area 16.237  ·  146,880 triangles'),(1060,'compact','EQUILIBRIUM / COMPACT','6,052 triangles · same analytic geometry')]:
 d.text((x,137),title,font=B(19),fill=gold);a=Image.open(p/(name+'-filtered.png')).convert('RGB');a.thumbnail((490,355),Image.Resampling.LANCZOS);im.paste(a,(x,170));d.text((x,536),caption,font=F(18),fill=white)
d.line((40,580,1560,580),fill='#36505d',width=2);d.text((40,614),'4.61% less film area',font=B(45),fill=gold);d.text((40,675),'95.88% fewer triangles',font=B(37),fill=white);d.text((40,733),'Maximum radial mesh deviation: 0.479 px',font=F(24),fill=muted);d.text((40,768),'Compact chamber volume error: ≤0.512%',font=F(23),fill=muted);d.text((40,811),'CPU Cycles, 900 × 648 / 96 samples',font=F(21),fill=muted);d.text((40,841),'Same OIDN treatment for all three plates',font=F(21),fill=muted);d.text((40,898),'Reference: standard double-bubble theorem',font=F(21),fill=muted);d.text((40,929),'Hutchings et al. (2002)',font=F(20),fill=muted)
d.text((865,615),'AXIAL SECTION',font=B(22),fill=gold);caps=np.loadtxt(p/'caps.csv',delimiter=',',skiprows=1);s=166;ox,oy=1125,863
for i,(a,h,sign,R,t,area,vol) in enumerate(caps):
 theta=np.linspace(0,t,350);x=sign*(R*np.cos(theta)-(R-h));r=R*np.sin(theta);co=['#86ccdd','#d7e7f0','#f2be84'][i];
 for lr in [-1,1]:d.line([(ox+float(xx)*s,oy+float(yy)*s*lr) for xx,yy in zip(x,r)],fill=co,width=4)
a=caps[0,0];px,py=ox,oy-a*s;d.ellipse((px-5,py-5,px+5,py+5),fill=gold)
for i,(aa,h,sign,R,t,area,vol) in enumerate(caps):
 tx=sign*math.sin(t);tr=-math.cos(t);end=(px+tx*52,py-tr*52);d.line((px,py,*end),fill=gold,width=3)
d.text((px+57,py-44),'120°',font=B(23),fill=gold);d.text((900,1062),'Curved shared film; one common contact circle.',font=F(18),fill=muted);d.text((40,1125),'Matched synthetic material, not a calibrated photograph or GPU performance claim.',font=F(20),fill=muted)
im.save(p/'Double-Bubble-Comparison.jpg',quality=94)

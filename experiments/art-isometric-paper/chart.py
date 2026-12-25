from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
import sys
p=Path(sys.argv[1]);im=Image.new('RGB',(1600,1120),(10,18,27));d=ImageDraw.Draw(im)
def f(n):return ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',n)
def t(x,y,s,n=22,c=(223,235,244)):d.text((x,y),s,font=f(n),fill=c)
t(34,22,'RIGID PAPER FOLD  /  REST-SPACE INK',38)
t(36,76,'Matched studio, camera and 120 facets. Only the geometric fold changes.',22,(163,190,202))
for x,mode,head,desc in [(32,'flat','REST SHEET','Original ink and panel dimensions'),(548,'height-only','HEIGHT-ONLY DEFORMATION','18.9% maximum stretch · +24.5% area'),(1064,'rigid','ISOMETRIC FOLD','Panel distances preserved')]:
    pic=Image.open(p/(mode+'.png')).convert('RGB');pic.thumbnail((504,504));im.paste(pic,(x,125))
    t(x,581,head,21,(232,202,143));t(x,617,desc,18)
    pic=Image.open(p/(mode+'.png')).convert('RGB').crop((230,255,710,620)).resize((504,383),Image.Resampling.LANCZOS);im.paste(pic,(x,657))
t(34,1060,'Exact facet distances and area preserved to 3×10⁻¹⁵ relative error. 74.6% fewer stored positions with shared indexing.',20)
t(34,1090,'Decorative ideal thin-sheet geometry; no physical thickness, load, or manufacturing simulation.',17,(163,190,202))
im.save(p/'Origami-Comparison.jpg',quality=94)

from pathlib import Path
import sys
from PIL import Image,ImageDraw,ImageFont
out=Path(sys.argv[1]); font='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'
def f(px): return ImageFont.truetype(font,px)
im=Image.new('RGB',(1600,1130),(12,20,27));d=ImageDraw.Draw(im)
d.text((36,26),'BOTANICAL CAST  /  EQUAL-AREA PHYLLOTAXIS',font=f(35),fill=(231,236,239))
d.text((36,80),'900 linked seed meshes · fixed camera and studio lights · 64 samples / Cycles CPU',font=f(20),fill=(173,187,193))
for x,mode,head,sub in [(32,'random','Random uniform surface','821 near pairs · clustered patches'),(548,'projected','Projected golden angle','1 near pair · pole heavy'),(1064,'spiral','Equal-area golden angle','0 near pairs · uniform cap')]:
    pic=Image.open(out/(mode+'.png')).convert('RGB');pic.thumbnail((504,504));im.paste(pic,(x,122))
    d.text((x,610),head,font=f(24),fill=(236,217,166))
    d.text((x,650),sub,font=f(19),fill=(187,202,211))
    # crop close: preserve same crop in all images
    p=Image.open(out/(mode+'.png')).convert('RGB').crop((250,170,650,430));p=p.resize((504,328),Image.Resampling.LANCZOS)
    im.paste(p,(x,686))
d.text((36,1040),'Surface-area quartiles: random 203 / 225 / 250 / 222   ·   projected 271 / 240 / 210 / 179   ·   corrected 225 / 225 / 225 / 225',font=f(18),fill=(203,214,220))
d.text((36,1077),'Near pair = center separation < 64 mm; not a mesh contact test. Decorative mathematical model; not a measured specimen.',font=f(17),fill=(155,172,183))
im.save(out/'Phyllotaxis-Study.jpg',quality=94)

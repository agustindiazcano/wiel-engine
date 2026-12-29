from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
import json
p=Path('/tmp/wiel-pebble-distribution-proof');q=json.loads((p/'states.json').read_text())
font='/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf';bold='/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf';serif='/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf'
def f(n,face=font):return ImageFont.truetype(face,n)
im=Image.new('RGB',(1800,1110),'#071421');d=ImageDraw.Draw(im)
def txt(x,y,v,sz=24,c='#e5f0f6',face=font):d.text((x,y),v,font=f(sz,face),fill=c)
txt(32,20,'WIEL ENGINE  /  PROCEDURAL DECORATIVE ART',24,'#90c8df',bold);txt(32,59,'Keep the stones apart without adding geometry',44,face=serif);txt(32,118,'Exactly the same 96 pebbles, materials and camera; placement is the only variable.',26,'#a4b8c8')
for j,k in enumerate(['iid','packed']):
 x=32+j*882;y=200
 txt(x,y-35,('UNCONSTRAINED RANDOM' if j==0 else 'MINIMUM-SEPARATION LAYOUT'),24,('#e8bc88' if j==0 else '#82d7ea'),bold)
 a=Image.open(p/f'{k}-1000.png').convert('RGB');a.thumbnail((850,637),Image.Resampling.LANCZOS);im.paste(a,(x,y))
 txt(x,862,f'{q[k]["overlap_pairs"]} bounding-disk overlaps',30,('#e8bc88' if j==0 else '#82d7ea'),bold)
 txt(x,905,f'95th percentile gap from nearest edge: {q[k]["empty_space_p95_m"]*1000:.1f} mm',21,'#a4b8c8')
txt(32,978,f'{q["speedup"]:.1f}× faster exact placement on CPU',34,'#e9c58c',bold);txt(32,1028,'1,250 disks • same accepted coordinates • 2,802,390 → 18,967 pair checks',24,'#b9cddb')
txt(32,1071,'Conservative assigned disks, not actual mesh collision counts; not measured rock samples or real GPU performance.',18,'#8da5b9')
im.save(p/'Pebble-Distribution-Comparison.jpg',quality=95,subsampling=0)

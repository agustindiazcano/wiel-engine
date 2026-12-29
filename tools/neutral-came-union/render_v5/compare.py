"""Display-referred V4 vs V5 art comparison; no photometric or beauty claims."""
import json,pathlib,hashlib,os,numpy as np
from PIL import Image,ImageDraw,ImageFont
P=pathlib.Path(__file__).parent;BASE=pathlib.Path(os.environ.get('NEUTRAL_OPTICAL_BASE',str(P.parent.parent/'neutral-stained-optics'))).resolve()
cases=['adaptive','chamfer','crown2']
m={}
for name in cases:
 a=np.array(Image.open(P/f'{name}-macro-seam.png').convert('RGB'));b=np.array(Image.open(P/f'{name}-macro-seam-open.png').convert('RGB'));assert a.shape==b.shape==(720,720,3)
 c=int(np.sum(np.max(a,axis=2)>3));o=int(np.sum(np.max(b,axis=2)>30));assert c==0 and o>10000
 m[name]={'closed_max_code':int(a.max()),'closed_pixels_above_3':c,'positive_control_max_code':int(b.max()),'positive_control_pixels_above_30':o}
g={}
for name in ['baseline','dense','adaptive','bevel','shade','chamfer','crown2']:
 g[name]=json.loads((P/f'{name}-macro-pilot.json').read_text())
assert len({a['nonlead_geometry_and_light_digest'] for a in g.values()})==1
m['pilot_native']=g;m['source_v4_blend_sha256']=hashlib.sha256((BASE/'Stained-Glass-Art.blend').read_bytes()).hexdigest()
m['scope']='Same immutable V4 source and all nonlead mesh/light states; only decorative metal lead changed. Direct seam diagnostic at one heldout macro camera, black all opaque surfaces and only rear diffuser on. Not all-view sealing guarantee, not photoreal or GPU performance.'
finals={}
for v in ['macro','overview']:
 b=P/f'crown2-{v}-final.png'
 if b.exists():
  a=np.array(Image.open(BASE/'renders'/f'volume-{v}.png').convert('RGB'),dtype=np.float64)
  c=np.array(Image.open(b).convert('RGB'),dtype=np.float64)
  assert a.shape==c.shape==(900,900,3)
  finals[v]={**json.loads((P/f'crown2-{v}-final.json').read_text()),'full_display_code_RMSE':float(np.sqrt(np.mean((a-c)**2)))}
m['final_native']=finals
(P/'native-metrics.json').write_text(json.dumps(m,indent=2))
if len(finals)==2:
 out=Image.new('RGB',(1440,1520),(22,25,30));dr=ImageDraw.Draw(out);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',22)
 for row,v in enumerate(['overview','macro']):
  for i,(path,label) in enumerate([(BASE/'renders'/f'volume-{v}.png','V4 / intersecting swept lead'),(P/f'crown2-{v}-final.png','V5 / unified crowned lead')]):
   x=i*720;y=row*760;dr.text((x+15,y+7),label,font=font,fill=(240,240,245));out.paste(Image.open(path).convert('RGB').resize((720,720),Image.Resampling.LANCZOS),(x,y+40))
 out.save(P/'Came-V4-V5-Comparison.jpg',quality=94,subsampling=0)
print(json.dumps({'seam':{k:m[k] for k in cases},'final_native':finals},indent=2))

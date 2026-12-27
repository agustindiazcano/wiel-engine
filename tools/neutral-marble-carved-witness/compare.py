"""Actual paired decorative stone render comparison, not aesthetic metrics."""
import pathlib,sys,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
P=pathlib.Path(sys.argv[1] if len(sys.argv)>1 else pathlib.Path(__file__).resolve().parent)
views=['overview','macro','heldout'];rows={}
for v in views:
 for arm in ('uv','solid'):
  tag=f'{arm}-{v}-final';m=json.loads((P/(tag+'.json')).read_text());rows[tag]=m
assert len({m['geometry_sha256'] for m in rows.values()})==1
assert all(m['source_crop_sha']==next(iter(rows.values()))['source_crop_sha'] for m in rows.values())
if (P/'triplanar-macro-final.json').exists():
 m=json.loads((P/'triplanar-macro-final.json').read_text());assert m['geometry_sha256']==next(iter(rows.values()))['geometry_sha256'];rows['triplanar-macro-final']=m
metrics=dict(scope='Matched native images and exact mesh/source hashes; full decoded code differences are not realism or physical reflectance scores.',geometry=next(iter(rows.values()))['geometry_sha256'],vertices=next(iter(rows.values()))['vertices'],triangles=next(iter(rows.values()))['triangles'],source_crop_sha=next(iter(rows.values()))['source_crop_sha'],render_seconds={k:m['render_seconds'] for k,m in rows.items()},display_code_rmse={})
for v in views:
 a=np.asarray(Image.open(P/f'uv-{v}-final.png').convert('RGB'),float);b=np.asarray(Image.open(P/f'solid-{v}-final.png').convert('RGB'),float);assert a.shape==b.shape==(1000,800,3)
 metrics['display_code_rmse'][v]=float(np.sqrt(np.mean((a-b)**2)))
(P/'final-metrics.json').write_text(json.dumps(metrics,indent=2))
# Three paired views at exact aspect, no misleading enlargement/crop.
w,h=420,525;out=Image.new('RGB',(3*w,2*(h+42)),(22,25,30));d=ImageDraw.Draw(out);f=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',19)
for row,arm in enumerate(('uv','solid')):
 for col,view in enumerate(views):
  x=col*w;y=row*(h+42);d.text((x+10,y+9),('Cylindrical UV' if arm=='uv' else 'Continuous solid-style map')+' / '+view,font=f,fill=(235,238,241));out.paste(Image.open(P/f'{arm}-{view}-final.png').convert('RGB').resize((w,h),Image.Resampling.LANCZOS),(x,y+42))
out.save(P/'Marble-Mapping-Comparison.jpg',quality=94,subsampling=0)
print(metrics)

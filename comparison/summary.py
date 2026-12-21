import csv,gzip,json,struct,platform
from pathlib import Path
import numpy as np
from PIL import Image
native=Path("native.csv").read_text().splitlines()
counts=struct.unpack("<3I",Path("scene.bin").read_bytes()[:12])
with open('summary.csv','w') as output,open('loads.csv','w') as loads:
 w=csv.writer(output)
 w.writerow(['renderer','instances','draws','triangles','samples','fps','frame_p50_ms','frame_p95_ms','frame_p99_ms','submit_p50_ms','submit_p95_ms','submit_p99_ms','pass_p50_ms','pass_p95_ms','pass_p99_ms','MAE_RGB_255','pixels_over_3_pct'])
 l=csv.writer(loads)
 l.writerow(['renderer','first_frame_ms','script_eval_ms','raw_bytes','gzip_bytes'])
 for name in ['native','wasm','gpu','gl2']:
  if name=='native':
   data=dict(first=float(native[1].split(',')[1]),frames=[[float(v) for v in row.split(',')[1:]] for row in native if row.startswith("sample,")],passes=[],motion=[[float(v) for v in row.split(",")[1:]] for row in native if row.startswith("motion,")])
  else:
   if not Path(name+'.json').is_file():continue
   data=json.loads(Path(name+'.json').read_text())
   print(name,data['meta'],data['counts'],data['version'])
  l.writerow([name,round(data['first']+data.get('script',0),3),data.get('script',''),sum(data.get('bytes',[])) or '',sum(data.get('gzip',[])) or ''])
  if data['motion']:
   rows=np.array(data['motion'])
   assert rows.shape==(180,5)
   w.writerow([name+"-motion",192,4,counts[2]*4,len(rows),round(1000/rows[:,4].mean(),2),*np.percentile(rows[:,4],[50,95,99]).round(4),*np.percentile(rows[:,3],[50,95,99]).round(4),*([""]*5)])
  for n in (1,2,4):
   def pixels(prefix):return np.asarray(Image.open(f'{prefix}-{n}.png').convert('RGB'),dtype=float)
   d=np.abs(pixels(name)-pixels('native'))
   rows=np.array([r for r in data['frames'] if r[0]==n*n*48])
   assert rows.shape==(180,5)
   gpu=[p[2] for p in data['passes'] if p[0]==n*n*48]
   def stats(samples):return np.percentile(samples,[50,95,99]).round(4).tolist()
   row=[name,48*n*n,counts[0],counts[2]*n*n,len(rows),round(1000/rows[:,4].mean(),2),*stats(rows[:,4]),*stats(rows[:,3]),*(stats(gpu) if gpu and min(gpu)>0 else ['']*3),round(d.mean(),4),round((d.max(2)>3).mean()*100,4)]
   print(*row)
   w.writerow(row)

with open('visual.csv','w') as output:
 writer=csv.writer(output)
 writer.writerow(['instances','webgpu_max_channel_difference','webgpu_mean_absolute_difference'])
 for n in (1,2,4):
  a,b=[np.asarray(Image.open(f'{m}-{n}.png').convert('RGB'),float) for m in ('wasm','gpu')]
  delta=np.abs(a-b)
  writer.writerow([48*n*n,delta.max(),delta.mean()])

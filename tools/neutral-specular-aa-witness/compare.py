"""Compare actual scene-linear native render arrays, independent ray seeds."""
import pathlib,json,numpy as np,argparse
from PIL import Image,ImageDraw,ImageFont
P=pathlib.Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('--input',type=pathlib.Path,default=P/'final');ap.add_argument('--output',type=pathlib.Path,default=P);ap.add_argument('--maps',type=pathlib.Path,default=P/'maps.npz');a=ap.parse_args();D=a.input;O=a.output;O.mkdir(exist_ok=True,parents=True)
maps=np.load(a.maps,allow_pickle=False);b=int(maps['block']);n=len(maps['mean_normal']);Y=np.array([.2126,.7152,.0722],np.float64)
def read(arm,light,seed):
 tag=f'{arm}-{light}-seed{seed}';v=np.load(D/(tag+'-rgb.npy'),allow_pickle=False).astype(np.float64);m=json.loads((D/(tag+'.json')).read_text());assert np.isfinite(v).all() and v.min()>=0 and m['distribution']=='BECKMANN' and m['resolution']==v.shape[0]
 if arm=='reference':assert v.shape==(n*b,n*b,3);v=v.reshape(n,b,n,b,3).mean((1,3))
 else:assert v.shape==(n,n,3)
 return v,m
def rmse(x,y,mask=None):
 z=x-y
 if mask is not None:z=z[mask]
 return float(np.sqrt(np.mean(z*z)))
def centroid(x):
 v=x@Y;yy,xx=np.indices(v.shape);return [float(np.sum(xx*v)/np.sum(v)),float(np.sum(yy*v)/np.sum(v))]
def display(x):
 # Exactly shared fixed monotonic display transform, scene-linear analysis above.
 y=x/(1+x);s=np.where(y<=.0031308,12.92*y,1.055*y**(1/2.4)-.055);return Image.fromarray(np.rint(np.clip(s,0,1)*255).astype(np.uint8))
def errimg(v):
 # Same absolute scene-linear RGB error scale, 0..0.30 (saturation deliberate).
 e=np.sqrt(np.mean(v*v,axis=-1));q=np.clip(e/.3,0,1)
 rgb=np.stack((np.clip(q*2,0,1),np.clip((q-.35)*2,0,1),np.clip((q-.8)*5,0,1)),axis=-1);return Image.fromarray(np.rint(rgb*255).astype(np.uint8))
cases={};images={};metas={}
for light in ('train','heldout'):
 allv={};allm={}
 for arm in ('reference','mean','variance'):
  allv[arm]=[];allm[arm]=[]
  for seed in (51,52):
   v,m=read(arm,light,seed);allv[arm].append(v);allm[arm].append(m);metas[f'{arm}-{light}-seed{seed}']=m
 avg={k:np.mean(v,axis=0) for k,v in allv.items()};ref=avg['reference'];refy=ref@Y
 # Fixed relative transition definition and excluded 2-pixel frame border;
 # no result-specific mask fitting.
 roi=(refy>.01*refy.max())&(refy<.85*refy.max());roi[:2]=False;roi[-2:]=False;roi[:,:2]=False;roi[:,-2:]=False
 cr={'roi_px':int(np.sum(roi)),'ref_peak_luma':float(refy.max()),'ref_centroid_px':centroid(ref),'arms':{}}
 for arm in ('mean','variance'):
  x=avg[arm];cr['arms'][arm]=dict(full_rmse=rmse(x,ref),edge_rmse=rmse(x,ref,roi),seed_rmse_full=[rmse(allv[arm][j],allv['reference'][j]) for j in range(2)],seed_rmse_edge=[rmse(allv[arm][j],allv['reference'][j],roi) for j in range(2)],noise_seed_rmse_full=rmse(*allv[arm]),noise_seed_rmse_edge=rmse(*allv[arm],roi),reference_integrated_ratio=float(np.sum(x)/np.sum(ref)),peak_luma_ratio=float((x@Y).max()/refy.max()),centroid_px=centroid(x))
 cr['reference_seed_rmse_full']=rmse(*allv['reference']);cr['reference_seed_rmse_edge']=rmse(*allv['reference'],roi)
 cr['full_rmse_reduction']=1-cr['arms']['variance']['full_rmse']/cr['arms']['mean']['full_rmse'];cr['edge_rmse_reduction']=1-cr['arms']['variance']['edge_rmse']/cr['arms']['mean']['edge_rmse'];cases[light]=cr;images[light]=avg
assert len({m['maps_sha256'] for m in metas.values()})==1
report=dict(scope='Actual native scene-linear EXR data, 768² reference reduced by exact aligned 4×4 box mean before display. Two independent ray seeds each. Full and fixed illuminated-transition ROI errors; not a realism score or GPU/runtime speed claim. No fitted per-view parameters.',cases=cases,render_seconds={k:m['render_seconds'] for k,m in metas.items()},map_sha256=next(iter(metas.values()))['maps_sha256'])
fine=D/'reference-train-seed51-spatial2-rgb.npy'
if fine.exists():
 raw=np.load(fine,allow_pickle=False).astype(np.float64);assert raw.shape==(n*b*2,n*b*2,3) and np.isfinite(raw).all()
 fm=json.loads((D/'reference-train-seed51-spatial2.json').read_text());assert fm['maps_sha256']==report['map_sha256'] and fm['distribution']=='BECKMANN'
 f=raw.reshape(n,b*2,n,b*2,3).mean((1,3));base=images['train'];rm=rmse(base['mean'],f);rv=rmse(base['variance'],f)
 report['spatial_convergence']={'reference_1536_vs_768_two_seed_rmse':rmse(f,base['reference']),'reference_integrated_ratio':float(f.sum()/base['reference'].sum()),'mean_rmse_vs_1536':rm,'variance_rmse_vs_1536':rv,'reduction_vs_1536':1-rv/rm,'render_seconds':fm['render_seconds'],'fine_samples':fm['samples'],'scope':'Same source texture nearest, same train light, additional independent spatial integration (not higher source content).'}
(O/'native-metrics.json').write_text(json.dumps(report,indent=2))
font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',18);w=n*2;h=w
for kind in ('comparison','errors'):
 ncol=3 if kind=='comparison' else 2
 sheet=Image.new('RGB',(ncol*w,2*(h+38)+48),(24,26,30));dr=ImageDraw.Draw(sheet)
 for row,light in enumerate(('train','heldout')):
  for col,arm in enumerate(('reference','mean','variance') if kind=='comparison' else ('mean','variance')):
   x=col*w;y=row*(h+38);name={'reference':'Resolved reference','mean':'Mean normal','variance':'Variance-aware'}[arm]
   dr.text((x+10,y+7),light.capitalize()+' / '+name,font=font,fill=(242,243,245))
   im=display(images[light][arm]) if kind=='comparison' else errimg(images[light][arm]-images[light]['reference'])
   sheet.paste(im.resize((w,h),Image.Resampling.NEAREST),(x,y+38))
 footer=2*(h+38)
 if kind=='comparison':dr.text((12,footer+13),'Native 192×192 target · nearest 2× display · two seeds averaged · fixed x/(1+x) → sRGB',font=font,fill=(229,232,235))
 else:
  dr.text((12,footer+13),'Absolute linear RGB RMS: 0',font=font,fill=(229,232,235))
  q=np.linspace(0,1,240);rgb=np.stack((np.clip(q*2,0,1),np.clip((q-.35)*2,0,1),np.clip((q-.8)*5,0,1)),axis=-1);bar=Image.fromarray(np.uint8(np.tile(rgb[None],(18,1,1))*255));sheet.paste(bar,(265,footer+14));dr.text((515,footer+13),'0.30+ (shared scale)',font=font,fill=(229,232,235))
 sheet.save(O/('Specular-AA-Comparison.jpg' if kind=='comparison' else 'Specular-AA-Errors.png'),quality=94)
print(json.dumps(report,indent=2))

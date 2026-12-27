"""Matched decoded display-code optical comparison, not physical photometry."""
import pathlib,sys,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
from scipy.ndimage import gaussian_filter,gaussian_filter1d
P=pathlib.Path(sys.argv[1] if len(sys.argv)>1 else pathlib.Path(__file__).resolve().parent)
def load(n):
 a=np.asarray(Image.open(P/(n+'.png')).convert('RGB'),np.float64);assert a.shape==(720,960,3);return a
def luma(a):return a@np.array((.2126,.7152,.0722))
def rmse(a,b,mask):return float(np.sqrt(np.mean((a[mask]-b[mask])**2)))
def edge(y):
 a=gaussian_filter(y,(2,2));grad=np.gradient(a,axis=0);lo,hi=220,520;g=np.maximum(grad[lo:hi],0);cent=[]
 for j in range(48,912):
  col=g[:,j];i=int(np.argmax(col));left=max(0,i-20);right=min(len(col),i+21);weight=col[left:right];cent.append(lo+np.sum(np.arange(left,right)*weight)/max(1e-15,np.sum(weight)))
 return np.asarray(cent)
arms=['solid','layer','peel','authored'];allnames=[f'{a}-overview-final' for a in arms]+[f'{a}-macro-final' for a in arms[:-1]]+[f'{a}-macro-final-seed98' for a in ('layer','peel')]
r={n:json.loads((P/(n+'.json')).read_text()) for n in allnames}
for key in ('source_sha256','geometry_sha256','nonbody_graph_sha256'):assert len({x[key] for x in r.values()})==1,key
assert all(x['material_slots']==r[allnames[0]]['material_slots'] for x in r.values())
im={n:load(n) for n in allnames};ys={n:luma(im[n]) for n in allnames if '-macro-' in n};e={n:edge(y) for n,y in ys.items() if n.startswith(('layer','peel'))}
base=(e['layer-macro-final']+e['layer-macro-final-seed98'])/2;roi=np.zeros((720,960),bool)
for j,b in enumerate(base,48):roi[max(0,int(b)-45):min(720,int(b)+46),j]=True
ys={n:gaussian_filter(y,1.5) for n,y in ys.items()};pairs={}
for a,b in [('layer-macro-final','peel-macro-final'),('layer-macro-final-seed98','peel-macro-final-seed98'),('layer-macro-final','layer-macro-final-seed98'),('peel-macro-final','peel-macro-final-seed98')]:pairs[a+' / '+b]=rmse(ys[a],ys[b],roi)
d1=e['peel-macro-final']-e['layer-macro-final'];d2=e['peel-macro-final-seed98']-e['layer-macro-final-seed98'];hp=lambda z:z-gaussian_filter1d(z,40)
m=dict(scope='Decoded AgX luma codes after fixed sigma1.5 pixel Gaussian, projected reflection-edge ROI. Pixel signal vs independent ray seed, not reflectance/photometry/beauty. Edge center derivative-centroid within fixed band. Source geometry and nonpaint node/material hash exact across controls.',source_sha256=r[allnames[0]]['source_sha256'],geometry_sha256=r[allnames[0]]['geometry_sha256'],nonbody_graph_sha256=r[allnames[0]]['nonbody_graph_sha256'],objects=r[allnames[0]]['objects'],triangles=r[allnames[0]]['triangles'],paint_objects=r[allnames[0]]['paint_objects'],reflection_roi_px=int(roi.sum()),display_luma_rmse=pairs,edge_shift_seed_correlation=float(np.corrcoef(hp(d1),hp(d2))[0,1]),edge_shift_rms_px=[float(np.sqrt(np.mean(hp(d)**2))) for d in (d1,d2)],render_seconds={n:x['render_seconds'] for n,x in r.items()})
(P/'final-metrics.json').write_text(json.dumps(m,indent=2))
font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',20);w=480;h=360
out=Image.new('RGB',(3*w,2*(h+42)),(22,25,30));d=ImageDraw.Draw(out)
order=[('solid-overview-final','Solid dielectric / control'),('peel-overview-final','Layered metallic / subtle peel'),('authored-overview-final','Authored paint / recolored'),('solid-macro-final','Solid / 100mm field'),('layer-macro-final','Clearcoat / smooth'),('peel-macro-final','Clearcoat / 3µm RMS target')]
for i,(n,label) in enumerate(order):
 x=i%3*w;y=i//3*(h+42);d.text((x+10,y+8),label,font=font,fill=(240,240,245));out.paste(Image.open(P/(n+'.png')).convert('RGB').resize((w,h),Image.Resampling.LANCZOS),(x,y+42))
out.save(P/'Automotive-Paint-Comparison.jpg',quality=94,subsampling=0)
print(json.dumps(m,indent=2))

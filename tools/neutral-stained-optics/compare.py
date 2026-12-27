"""Matched display-referred optical control differences, no physical photometry."""
import pathlib,json,numpy as np
from PIL import Image,ImageDraw,ImageFont
from scipy.ndimage import binary_erosion
P=pathlib.Path(__file__).resolve().parent;R=P/'renders'
arms=['opaque','naive','volume','off'];names=['Opaque paint','Surface-tinted glass','Absorbing glass / light on','Absorbing glass / light off']
def interior_mask(view,px):
 d=np.load(P/'volume-glass-geometry.npz')
 if view=='overview':pos=np.array([.25,-.64,.40]);aim=np.array([0,.005,.177]);width=.46
 else:pos=np.array([-.20,-.57,.32]);aim=np.array([.010,.002,.218]);width=.235
 f=aim-pos;f/=np.linalg.norm(f);right=np.cross(f,[0,0,1.]);right/=np.linalg.norm(right);up=np.cross(right,f)
 mask=np.zeros((px,px),bool);panes=[]
 for k in range(61):
  v=d[f'p{k:02d}_v'];tri=d[f'p{k:02d}_f'];q=v-aim;xy=np.column_stack((q@right,-q@up))*px/width+px/2
  im=Image.new('1',(px,px));dr=ImageDraw.Draw(im)
  for t in tri:dr.polygon([tuple(xy[i]) for i in t],fill=1)
  roi=binary_erosion(np.asarray(im),iterations=5);mask|=roi;panes.append(roi)
 return mask,panes
metrics={}
for view in ['overview','macro']:
 if not (R/f'volume-{view}.png').exists():continue
 a=np.asarray(Image.open(R/f'volume-{view}.png').convert('RGB'),np.float64);px=a.shape[0];roi,panes=interior_mask(view,px)
 for arm in arms:
  file=R/f'{arm}-{view}.png'
  if not file.exists():continue
  b=np.asarray(Image.open(file).convert('RGB'),np.float64);lum=b@np.array([.2126,.7152,.0722])
  metrics[arm+'-'+view]={'pane_interior_roi_pixels':int(roi.sum()),'display_RGB_mean':b[roi].mean(0).tolist(),'display_luma_code_mean':float(lum[roi].mean()),'display_RGB_RMSE_vs_absorbing_on':float(np.sqrt(np.mean((b[roi]-a[roi])**2))),'pane_mean_luma_codes':[float(lum[q].mean()) if q.any() else None for q in panes]}
metrics['scope']='AgX display-referred RGB/luma codes, same geometry/camera/lighting except declared material/emitter differences. Approximate projected pane interior mask, not calibrated radiometry, photometry or beauty score.'
(P/'image-metrics.json').write_text(json.dumps(metrics,indent=2))
if all((R/f'{a}-overview.png').exists() for a in arms) and all((R/f'{a}-macro.png').exists() for a in ('opaque','volume')):
 w=520;h=520;im=Image.new('RGB',(4*w,2*(h+40)),(22,25,30));dr=ImageDraw.Draw(im);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',20)
 for i,(a,n) in enumerate(zip(arms,names)):
  x=i*w;im.paste(Image.open(R/f'{a}-overview.png').convert('RGB').resize((w,h),Image.Resampling.LANCZOS),(x,40));dr.text((x+12,8),n,font=font,fill=(239,240,242))
 for i,a in enumerate(('opaque','volume')):
  x=i*2*w;im.paste(Image.open(R/f'{a}-macro.png').convert('RGB').resize((2*w,h),Image.Resampling.LANCZOS),(x,h+80));dr.text((x+12,h+48),('Opaque / same geometry' if a=='opaque' else 'Absorbing glass / detail'),font=font,fill=(239,240,242))
 # Macro should preserve square aspect; put each in 1040x540 slot centered.
 for i,a in enumerate(('opaque','volume')):
  x=i*2*w;dr.rectangle((x,h+80,x+2*w,h*2+79),fill=(22,25,30));im.paste(Image.open(R/f'{a}-macro.png').convert('RGB').resize((h,h),Image.Resampling.LANCZOS),(x+w//2,h+80))
 im.save(P/'Stained-Glass-Comparison.jpg',quality=94,subsampling=0)
print(metrics.keys())

import numpy as np,json
from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
root=Path(__file__).resolve().parent;render=root/'renders';result={}
for view in ['main','holdout','close']:
 names=['matte','textured','corrected','target-direct'];a={n:np.fromfile(render/f'{view}-{n}.rgbf32',dtype='<f4').reshape(720,960,3) for n in names};base=a['matte'];non=np.all(base==0,axis=2)
 for col in [(0.07,.075,.08),(.095,.105,.12)]:non|=np.max(abs(base-np.array(col,dtype=np.float16).astype(np.float32)),axis=2)<1e-7
 mask=~non
 imgs={n:np.array(Image.open(render/f'{view}-{n}.ppm')).astype(np.int16) for n in names}
 naive=a['textured']-a['target-direct'];corrected=a['corrected']-a['target-direct'];diff=imgs['textured']-imgs['corrected'];truth=imgs['corrected']-imgs['target-direct']
 invalid={n:int(np.sum(np.all(a[n]==[1,0,1],axis=2))) for n in names}
 m=dict(wall_pixels=int(mask.sum()),outside_pixels=int(non.sum()),invalid_magenta=invalid,naive_wall_rmse=float(np.sqrt(np.mean(naive[mask]**2))),naive_corrected_wall_mae=float(np.mean(abs((a['textured']-a['corrected'])[mask]))),naive_corrected_wall_max=float(abs((a['textured']-a['corrected'])[mask]).max()),corrected_wall_rmse=float(np.sqrt(np.mean(corrected[mask]**2))),corrected_direct_max=float(abs(corrected).max()),naive_corrected_rgb8_changed=int(np.count_nonzero(np.any(diff!=0,axis=2))),naive_corrected_rgb8_wall_mae=float(abs(diff[mask]).mean()),corrected_target_rgb8_changed=int(np.count_nonzero(np.any(truth!=0,axis=2))),corrected_target_rgb8_max=int(abs(truth).max()),outside_raw_max=float(max(abs((a[n]-base)[non]).max() for n in names)),outside_rgb8_max=int(max(abs((imgs[n]-imgs['matte'])[non]).max() for n in names)))
 assert all(v==0 for v in invalid.values()) and m['corrected_direct_max']<2e-7 and m['outside_raw_max']==0 and m['outside_rgb8_max']==0
 result[view]=m
(root/'native-metrics.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2))

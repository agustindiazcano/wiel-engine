"""Compare actual dense/alternate geometry native renders with mapping fixed."""
import json,pathlib,sys,numpy as np
from PIL import Image,ImageDraw,ImageFont
from scipy.ndimage import gaussian_filter
D=pathlib.Path(sys.argv[1]);A=pathlib.Path(sys.argv[2]);O=pathlib.Path(sys.argv[3]);O.mkdir(exist_ok=True,parents=True)
prefix=sys.argv[4] if len(sys.argv)>4 else ""
assert prefix in ("","analytic-")
res={'scope':'Actual matched native render evidence with geometry changed only. Display code differences may include Monte Carlo variance and normal interpolation. Approximate warm-color segmentation is diagnostic, not exact silhouette or aesthetic metric. CPU render time single observations, no runtime performance claim.', 'views':{}}
out=Image.new('RGB',(900,2*(562+36)),(20,23,28));d=ImageDraw.Draw(out);font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',19)
for row,v in enumerate(('overview','macro')):
    n=f'solid-{v}-final'
    x=D/(prefix+n+'.png');y=A/(prefix+'adaptive-'+n+'.png');a=np.asarray(Image.open(x).convert('RGB'),float);b=np.asarray(Image.open(y).convert('RGB'),float)
    m=json.loads((D/(prefix+n+'.json')).read_text());k=json.loads((A/(prefix+'adaptive-'+n+'.json')).read_text())
    assert bool(m.get('analytic_normals',False))==bool(k.get('analytic_normals',False))==bool(prefix)
    assert all(m[i]==k[i] for i in ('arm','view','source_crop_sha','solid_center_m','solid_basis','crop_dimensions_m','ortho_width_m','sample_count'))
    assert a.shape==b.shape==(1000,800,3) and k['triangles']==72576 and m['triangles']==108672
    mask=lambda im:(im[:,:,0]-im[:,:,2]>12)&(im@np.array([.2126,.7152,.0722])>60)
    ma,mb=mask(a),mask(b);roi=ma|mb
    assert roi.any()
    raw=a-b;filtered=gaussian_filter(a,(1.2,1.2,0))-gaussian_filter(b,(1.2,1.2,0))
    res['views'][v]={'analytic_normals':bool(prefix),'dense_triangles':m['triangles'],'adaptive_triangles':k['triangles'],'dense_native_sha256':m['geometry_sha256'],'adaptive_native_sha256':k['geometry_sha256'],'rgb_rmse_codes':float(np.sqrt(np.mean(raw**2))),'roi_filtered_rmse_codes':float(np.sqrt(np.mean(filtered[roi]**2))),'roi_exact_rgb_fraction':float(np.mean(np.all(raw[roi]==0,axis=-1))),'color_mask_iou':float((ma&mb).sum()/roi.sum()),'dense_render_s':m['render_seconds'],'adaptive_render_s':k['render_seconds']}
    for col,(label,path) in enumerate((('Dense · 108,672 triangles',x),('Adaptive · 72,576 triangles',y))):
        px=col*450;py=row*598;d.text((px+10,py+6),label+' / '+v,font=font,fill='white');out.paste(Image.open(path).convert('RGB').resize((450,562),Image.Resampling.LANCZOS),(px,py+36))
(O/(prefix+'native-metrics.json')).write_text(json.dumps(res,indent=2));out.save(O/('Marble-Adaptive-Analytic-Comparison.jpg' if prefix else 'Marble-Adaptive-Comparison.jpg'),quality=94,subsampling=0)
print(json.dumps(res,indent=2))

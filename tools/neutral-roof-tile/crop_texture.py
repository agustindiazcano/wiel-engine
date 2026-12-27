"""Crop interior roof tile color/roughness patches only, no baked overlap edges."""
from PIL import Image
import pathlib,hashlib,json,numpy as np
P=pathlib.Path(__file__).resolve().parent;S=P/'source'
src={k:S/f'roof_09_{k}_4k.jpg' for k in ('diff','rough')}
hashes={'diff':'a6171897fe39105d29fcd8478e8e16bd2562f9125e04b62aafcaa0392cf58968','rough':'766adf51e5952bf008902cc1a16d626f3b9253b6ddc5b54eb6cfc0610432ea77'}
for k,p in src.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==hashes[k]
# Verified manually against 800x800 thumbnail, rectangular interior patches entirely
# within individual exposed tile faces (no baked horizontal overlap or side seam).
boxes800=[(134,64,180,157),(211,194,258,279),(351,201,403,281),(438,325,478,417),(578,465,621,552)]
boxes=[tuple(round(v*4096/800) for v in b) for b in boxes800]
cw,ch,g=256,448,8;slot=cw+2*g;W=slot*len(boxes);H=ch+2*g
for k,p in src.items():
 im=Image.open(p).convert('RGB' if k=='diff' else 'L')
 atl=np.empty((H,W,3) if k=='diff' else (H,W),np.uint8)
 for i,b in enumerate(boxes):
  a=np.asarray(im.crop(b).resize((cw,ch),Image.Resampling.LANCZOS))
  pad=((g,g),(g,g),(0,0)) if k=='diff' else ((g,g),(g,g))
  atl[:,i*slot:(i+1)*slot]=np.pad(a,pad,mode='edge')
 Image.fromarray(atl).save(S/f'roof-face-{k}.png')
meta={'asset':'Roof 09','author':'Rob Tuytel','license':'CC0','official_url':'https://polyhaven.com/a/roof_09','source_full_width_m':4.0,'source_repeat_height_m_assumed_square_from_asset_shape':4.0,'source_dimensions_px':[4096,4096],'source_sha256':hashes,'download_urls':{k:f'https://dl.polyhaven.org/file/ph-assets/Textures/jpg/4k/roof_09/roof_09_{k}_4k.jpg' for k in src},'boxes_xyxy_4096':boxes,'crop_metric_extents_m':[[4*(b[2]-b[0])/4096,4*(b[3]-b[1])/4096] for b in boxes],'atlas':[W,H],'slot':[slot,ch+2*g],'inner':[cw,ch],'padding':g,'limits':'Five photo-derived exposed face patches only, no full-roof seam/normal/displacement stacked over geometry. Mapping to nominal .2–.24m curved arc by .41m length approximately preserves scale, not calibrated individual tile reflectance.'}
(S/'texture-manifest.json').write_text(json.dumps(meta,indent=2));print(json.dumps(meta,indent=2))

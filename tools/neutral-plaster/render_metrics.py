from pathlib import Path
from PIL import Image,ImageFilter
import numpy as np
import argparse,json
def hp(path):
 a=Image.open(path).convert('L');x=np.asarray(a,dtype=float);y=np.asarray(a.filter(ImageFilter.GaussianBlur(2)),dtype=float);return (x-y)[24:-24,24:-24]
def pixels(path):return np.asarray(Image.open(path).convert('RGB'),dtype=float)/255
if __name__=='__main__':
 parser=argparse.ArgumentParser();parser.add_argument('--render-dir',required=True,type=Path);parser.add_argument('--out',required=True,type=Path);args=parser.parse_args();p=args.render_dir;result={}
 for mode in ('matte','photo','mapped'):
  a=p/'actual'/f'macro-{mode}.png';b=p/'repeat'/f'macro-{mode}.png';aa=hp(a);bb=hp(b)
  result[mode]={'highpass_cross_seed_correlation':float(np.corrcoef(aa.ravel(),bb.ravel())[0,1]),'highpass_std_codes':float(aa.std()),'repeat_rmse_srgb':float(np.sqrt(np.mean((pixels(a)-pixels(b))**2)))}
 for view in ('overview','macro'):
  a=pixels(p/'actual'/f'{view}-photo.png');b=pixels(p/'actual'/f'{view}-mapped.png')
  result[f'{view}_photo_vs_mapped_rmse_srgb']=float(np.sqrt(np.mean((a-b)**2)))
 if (p/'grazing/macro-mapped.png').exists():
  a=pixels(p/'grazing/macro-photo.png');b=pixels(p/'grazing/macro-mapped.png');result['grazing_photo_vs_mapped_rmse_srgb']=float(np.sqrt(np.mean((a-b)**2)))
 args.out.write_text(json.dumps(result,indent=2));print(result)

from PIL import Image
import numpy as np,json
from pathlib import Path
r=Path(__file__).parent/'results';out={}
for view in ['front','grazing']:
 crop=(slice(120,640),slice(240,720));ref=np.asarray(Image.open(r/f'{view}-dense.png').convert('RGB'),float)[crop]/255
 out[view]={}
 for m in ['matte','flat','naive','corrected','filtered']:
  a=np.asarray(Image.open(r/f'{view}-{m}.png').convert('RGB'),float)[crop]/255
  e=a-ref;out[view][m]={'display_rgb_rmse':float(np.sqrt(np.mean(e*e))),'p95_abs':float(np.percentile(abs(e),95))}
(r/'image-metrics.json').write_text(json.dumps({'roi_pixels':[240,120,720,640],'reference':'dense 131072 front triangles, same view, includes render noise','metrics':out},indent=2))

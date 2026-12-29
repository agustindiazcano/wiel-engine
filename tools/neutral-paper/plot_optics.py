"""Visualize illustrative layer coefficients; no measured data."""
import argparse
from pathlib import Path
import numpy as np
from PIL import Image
from kubelka_munk import slab
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--maps',type=Path,required=True);p.add_argument('--out',required=True);a=p.parse_args()
 fig=plt.figure(figsize=(12,7),layout='constrained');fig.patch.set_facecolor('#f8f6ef');gs=fig.add_gridspec(2,2,height_ratios=[1,1.2]);ax=fig.add_subplot(gs[0,:]);d=np.linspace(.001,.8,300);r,t,A=slab(.5,15,d)
 for x,c,lab in zip((r,t,A),('#376383','#c57334','#777c88'),('Reflected','Transmitted','Absorbed')):ax.plot(d,x,label=lab,color=c,lw=2.5)
 for xx,l in [(.1,'Single layer'),(.2,'Two layers')]:
  ax.axvline(xx,color='#aaa',lw=1,ls='--');ax.text(xx+.01,.89,l,fontsize=10)
 ax.set(xlabel='Illustrative thickness (mm)',ylabel='Diffuse flux fraction',ylim=(0,1),xlim=(0,.8));ax.legend(loc='center right',frameon=False);ax.grid(alpha=.15);ax.spines[['top','right']].set_visible(False)
 for i,label in enumerate(('sheet','overlap')):
  b=fig.add_subplot(gs[1,i]);arr=np.asarray(Image.open(a.maps/f'{label}-T.png'),dtype=float)/65535
  # Physical shared scale; crop same location so fiber formation can be seen.
  m=b.imshow(arr[200:360,300:580],cmap='magma',vmin=.18,vmax=.41,interpolation='nearest',extent=(0,.082,0,.046));b.set(title=('Illustrative single layer' if label=='sheet' else 'Illustrative doubled layer')+f' · mean T={arr.mean():.3f}',xlabel='Width (m)',ylabel='Height (m)')
 fig.colorbar(m,ax=fig.axes[1:3],label='Transmitted fraction',shrink=.85)
 fig.suptitle('PAPER TRANSLUCENCY  /  Stable finite-layer two-flux model\nK = 0.5 mm⁻¹, S = 15 mm⁻¹ · illustrative, not measured',fontsize=16,fontweight='bold',color='#173747');fig.savefig(a.out,dpi=150);plt.close(fig)

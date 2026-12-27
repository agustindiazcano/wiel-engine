"""Plot the distribution of normal slopes, not wall image radiance."""
from pathlib import Path
import argparse
import numpy as np
from PIL import Image
from slope_moments import *
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--source',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
 name='beige_wall_002';rgb=np.asarray(Image.open(a.source/f'{name}_nor_gl_1k.jpg').convert('RGB'));s=slopes(rgb)
 ar=np.maximum(.02,(np.asarray(Image.open(a.source/f'{name}_rough_1k.jpg').convert('L'),dtype=float)/255)**2);rng=np.random.default_rng(912)
 i=rng.integers(0,s.shape[0]-16);j=rng.integers(0,s.shape[1]-17);patch=s[i:i+16,j:j+17];alpha=ar[i:i+16,j:j+17]
 q=np.stack(np.meshgrid(np.linspace(-.85,.85,121),np.linspace(-.85,.85,121)),axis=-1).reshape(-1,2);raw=moments(patch,alpha).mean((0,1));f=[dense_ndf(patch,alpha.ravel(),q),gaussian_ndf(mean_only(patch,alpha),q),gaussian_ndf(raw,q,True),gaussian_ndf(raw,q)]
 vals=[(x/(1+np.sum(q*q,axis=-1))**2).reshape(121,121) for x in f]
 fig,axes=plt.subplots(2,4,figsize=(13,7),height_ratios=[1,.7],layout='constrained')
 fig.patch.set_facecolor('#f7f6f1'); vmax=max(x.max() for x in vals)
 for ax,title,x in zip(axes[0],['Dense mixture','Mean normal only','Diagonal covariance','Full covariance'],vals):
  im=ax.imshow(x,extent=[-.85,.85,-.85,.85],origin='lower',vmin=0,vmax=vmax,cmap='viridis');ax.contour(x,extent=[-.85,.85,-.85,.85],origin='lower',levels=[vmax*.2,vmax*.5,vmax*.8],colors='white',linewidths=.55);ax.set(title=title,xlabel='U slope');ax.set_yticks([-.75,0,.75])
 axes[0,0].set_ylabel('V slope');fig.colorbar(im,ax=axes[0].tolist(),shrink=.73,label='Probability density')
 axes[1,0].imshow(rgb[i:i+16,j:j+17]);axes[1,0].set_title('Authored normal-map patch');axes[1,0].axis('off')
 bound=max(np.max(np.abs(x-vals[0])) for x in vals[1:])
 for ax,x in zip(axes[1,1:],vals[1:]):
  z=x-vals[0];im2=ax.imshow(z,extent=[-.85,.85,-.85,.85],origin='lower',vmin=-bound,vmax=bound,cmap='RdBu_r');ax.set_title(f'Signed error · relative L2 {np.linalg.norm(z)/np.linalg.norm(vals[0]):.2%}');ax.set_xticks([]);ax.set_yticks([])
 fig.colorbar(im2,ax=axes[1,1:].tolist(),shrink=.65,label='Density error')
 fig.suptitle('FINER SURFACE OPTICS  /  Natural beige plaster\nSame 272 authored-map samples · same scale · distribution only',fontsize=15,fontweight='bold',color='#123347')
 fig.savefig(a.out,dpi=150);plt.close(fig)

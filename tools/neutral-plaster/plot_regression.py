"""Independent material NDF result table without exaggerating visible effect."""
import argparse,json
import numpy as np
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
p=argparse.ArgumentParser();p.add_argument('--input',required=True);p.add_argument('--out',required=True);a=p.parse_args();data=json.load(open(a.input))
labels=['Mean-only','1 Gaussian','2 components','4 components'];cols=['#a2acb6','#4f86a4','#2c9f91','#d4a359'];fig,axs=plt.subplots(1,2,figsize=(12,5.5),layout='constrained');fig.patch.set_facecolor('#f8f7f2')
for ax,title,vals in [(axs[0],'White plaster · original regression',[data['white_plaster_02'][f'original_regression_{ang}']['mean_rel_l2'] for ang in (20,60)]),(axs[1],'Beige plaster · spatial holdout',[data['beige_wall_002'][f'near{ang}']['mean_rel_l2'] for ang in (20,60)])]:
 x=np.arange(2); width=.19
 for i,(lab,c) in enumerate(zip(labels,cols)):
  values=100*np.array(vals)[:,i];bars=ax.bar(x+(i-1.5)*width,values,width,label=lab,color=c)
  ax.bar_label(bars,fmt='%.2f',fontsize=9,padding=2)
 ax.set_xticks(x,['20° view','60° view']);ax.set_ylabel('Relative NDF error (%)');ax.set_title(title,fontsize=12,fontweight='bold');ax.grid(axis='y',alpha=.2);ax.set_axisbelow(True);ax.spines[['right','top']].set_visible(False);ax.set_ylim(0,max(100*np.array(vals).flatten())*1.25)
axs[1].legend(loc='upper right',frameon=False,fontsize=9)
fig.suptitle('ARCHITECTURAL MATERIAL OPTICS   /   Correction for heterogeneous roughness\nApproximation error against dense normal-distribution mixture · 8 footprints each',fontweight='bold',fontsize=15,color='#153747')
fig.savefig(a.out,dpi=150)

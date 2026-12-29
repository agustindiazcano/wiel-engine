from analysis import *
import analysis as a
# Prefilter macro height before point sampling. Gaussian -3dB spatial cutoff near
# grid Nyquist, sigma=cell*sqrt(ln(2))/pi ~= 4.24px for 16px spacing.
u=np.rint(np.linspace(0,N,65)).astype(int)
mm={}
for sig in [4.24,6.8,8.0]:
 a.hgrid=np.pad(gaussian_filter(h,sig,mode='wrap'),((0,1),(0,1)),mode='wrap')
 m,z,g,res=grids(u,u);key=f'prefilter{sig}';mm[key]=m
 if sig==4.24:np.savez(R/'results'/'filtered65.npz',ys=u,xs=u,heights=z,repeat_m=S)
(R/'results'/'prefilter.json').write_text(json.dumps(mm,indent=2))
print(mm)

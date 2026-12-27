"""Independent CC0 wall-surface specimen. Geometry and shading-normal correction."""
import numpy as np, json, hashlib
from scipy.ndimage import gaussian_filter,gaussian_filter1d,map_coordinates
from pathlib import Path
from PIL import Image
R=Path(__file__).parent
S=1.77
def norm(v):return v/np.maximum(np.linalg.norm(v,axis=-1,keepdims=True),1e-9)
raw=np.flipud(np.asarray(Image.open(R/'source/disp.jpg').convert('L'),dtype=np.float64))/255
src_n=norm(np.flipud(np.asarray(Image.open(R/'source/nor_gl.jpg').convert('RGB'),dtype=np.float64))/127.5-1)
# Source pixel values are normalized, not a measured depth scan. Use explicit illustrative 12 mm robust amplitude.
lo,hi=np.percentile(raw,[1,99]);hm=.012*(np.clip((raw-lo)/(hi-lo),0,1)-.5)
# Smooth to separate low-frequency geometry and fine authored normal detail.
h=gaussian_filter(hm,2.0,mode='wrap')
# Use pixel-center samples; for planar periodic mesh, wrap first column/row at last vertex.
hgrid=np.pad(h,((0,1),(0,1)),mode='wrap')
N=h.shape[0]
def knot(a,n):
 d=np.gradient(np.gradient(a,axis=0),axis=0);w=np.mean(d*d,axis=1)**.25
 w=gaussian_filter1d(w,1);w+=.25*w.mean()
 if not np.any(w):return np.rint(np.linspace(0,len(a)-1,n)).astype(int)
 c=np.r_[0,np.cumsum((w[1:]+w[:-1])/2)]
 q=np.rint(np.interp(np.linspace(0,c[-1],n),c,np.arange(len(a)))).astype(int);q[0]=0;q[-1]=len(a)-1
 for i in range(1,n-1):q[i]=np.clip(q[i],q[i-1]+1,len(a)-n+i)
 return q
def grids(ys,xs):
 Y,X=np.indices((N,N));i=np.minimum(np.searchsorted(ys,Y,side='right')-1,len(ys)-2);j=np.minimum(np.searchsorted(xs,X,side='right')-1,len(xs)-2)
 a=(X-xs[j])/(xs[j+1]-xs[j]);b=(Y-ys[i])/(ys[i+1]-ys[i]);z=hgrid[np.ix_(ys,xs)]
 z00=z[i,j];z10=z[i,j+1];z01=z[i+1,j];z11=z[i+1,j+1]
 G=np.where(a>=b,(1-a)*z00+(a-b)*z10+b*z11,(1-b)*z00+(b-a)*z01+a*z11)
 dx=(xs[j+1]-xs[j])*S/N;dy=(ys[i+1]-ys[i])*S/N
 gx=np.where(a>=b,z10-z00,z11-z01)/dx;gy=np.where(a>=b,z11-z10,z01-z00)/dy
 Geom=norm(np.stack([-gx,-gy,np.ones_like(gx)],-1))
 T=norm(np.stack([np.ones_like(gx),np.zeros_like(gx),gx],-1));B=np.cross(Geom,T)
 naive=norm(T*src_n[...,0:1]+B*src_n[...,1:2]+Geom*src_n[...,2:3])
 res=np.stack([np.sum(T*src_n,axis=-1),np.sum(B*src_n,axis=-1),np.sum(Geom*src_n,axis=-1)],axis=-1)
 recon=norm(T*res[...,0:1]+B*res[...,1:2]+Geom*res[...,2:3])
 angle=lambda x,y:np.degrees(np.arccos(np.clip(np.sum(x*y,axis=-1),-1,1)))
 err=G-h
 metrics=dict(triangles=int(2*(len(xs)-1)*(len(ys)-1)),height_rmse_mm=float(np.sqrt(np.mean(err**2))*1e3),height_p95_mm=float(np.percentile(abs(err),95)*1e3),height_max_mm=float(abs(err).max()*1e3),naive_normal_mean_deg=float(angle(naive,src_n).mean()),naive_normal_p95_deg=float(np.percentile(angle(naive,src_n),95)),corrected_normal_p95_deg=float(np.percentile(angle(recon,src_n),95)),invalid_hemisphere_fraction=float(np.mean(res[...,2]<=0)))
 return metrics,z,Geom,res
metrics={}
for n in [33,65,129,257]:
 u=np.rint(np.linspace(0,N,n)).astype(int)
 for mode in (['uniform','adaptive'] if n!=257 else ['uniform']):
  x=u if mode=='uniform' else knot(hgrid.T,n); y=u if mode=='uniform' else knot(hgrid,n)
  m,z,g,res=grids(y,x);key=f'{mode}{n}';metrics[key]=m
  if n==65 or n==257:
   np.savez(R/'results'/f'{key}.npz',ys=y,xs=x,heights=z,repeat_m=S,source_n=src_n.astype(np.float32) if n==65 else np.zeros(1))
   # Encode geometrically corrected target normal in object axes; normal map decoded linearly.
   # A residual tangent map is diagnostic only: bitmap filtering across per-face frames is unsafe.
   if n==65:Image.fromarray(np.flipud(np.rint(np.clip((res+1)*127.5,0,255)).astype(np.uint8))).save(R/'results'/f'{key}-local-residual.png')
# Uniform flat geometry. Exact authored normalized source normals for object-space map.
Image.fromarray(np.flipud(np.rint(np.clip((src_n+1)*127.5,0,255)).astype(np.uint8))).save(R/'results'/'object-normal.png')
# Align texture pixel centers with periodic mesh: UV=(i+.5)/N, endpoints include first texel repeated.
out=dict(source='Slumped Mortar Brick, Dimitrios Savva, Poly Haven CC0, 1.77m repeat; actual downloads verified locally',scale='Illustrative 12 mm robust normalized displacement; Gaussian sigma 2 pixels periodic',height_percentile_1_99=[float(lo),float(hi)],source_sha256={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in (R/'source').glob('*.jpg')},metrics=metrics)
(R/'results'/'analysis.json').write_text(json.dumps(out,indent=2))
for k,v in metrics.items():print(k,v)

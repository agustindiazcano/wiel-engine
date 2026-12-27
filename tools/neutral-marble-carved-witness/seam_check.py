"""Independent source-coordinate seam check, not a perceptual quality score."""
import pathlib,json,numpy as np,math
from PIL import Image
P=pathlib.Path(__file__).resolve().parent
m=json.loads((P/'source-manifest.json').read_text());w,h=m['crop_physical_m'];d=np.load(P/'geometry.npz');v=d['vertices'].astype(float)
r=json.loads((P/'solid-overview-pilot.json').read_text());U,V,D=map(np.asarray,r['solid_basis']);center=np.asarray(r['solid_center_m']);N=192;assert (len(v)-2)%N==0;points=v[:-2:N]
im=np.asarray(Image.open(P/'source/stone-color.png').convert('RGB'),float)/255;im=np.where(im<=.04045,im/12.92,((im+.055)/1.055)**2.4)
def sample(q,repeat=False):
 # OpenGL-like normalized UV; pixel centers, v axis up.
 ny,nx=im.shape[:2];x=q[:,0]*nx-.5;y=(1-q[:,1])*ny-.5;i=np.floor(x).astype(int);j=np.floor(y).astype(int);fx=(x-i)[:,None];fy=(y-j)[:,None]
 def p(a,b):
  if repeat:return im[b%ny,a%nx]
  return im[np.clip(b,0,ny-1),np.clip(a,0,nx-1)]
 return (1-fy)*((1-fx)*p(i,j)+fx*p(i+1,j))+fy*((1-fx)*p(i,j+1)+fx*p(i+1,j+1))
def solid(x):
 dd=x@D;u=x@U+.005*np.sin(2*np.pi*dd/.19)+.06*dd;z=x@V-.04*dd
 return (np.stack((u,z),axis=-1)-center)/np.array([w,h])+.5
q0=np.stack((np.zeros(len(points)),(points[:,2]-.015)/h),-1);q1=q0.copy();q1[:,0]=2*np.pi*.082/w
diff=sample(q0,True)-sample(q1,True)
eps=1e-6;v0=points.copy();v1=points.copy();v0[:,1]=points[:,0]*np.sin(eps);v1[:,1]=-v0[:,1];v0[:,0]*=np.cos(eps);v1[:,0]*=np.cos(eps)
sd=sample(solid(v0))-sample(solid(v1))
out=dict(scope='Actual source crop decoded linear RGB bilinear texture sampling on identical cylindrical seam positions. Conventional UV samples opposite chart limits; continuous solid evaluates near-coincident points at ±1e−6 rad. Not measured radiometry or global texture distortion.',seam_ring_count=len(points),baseline_chart_limit_linear_rgb_rmse=float(np.sqrt(np.mean(diff*diff))),baseline_chart_limit_p95_rgb_norm=float(np.quantile(np.linalg.norm(diff,axis=1),.95)),solid_near_seam_linear_rgb_rmse=float(np.sqrt(np.mean(sd*sd))),solid_near_seam_p95_rgb_norm=float(np.quantile(np.linalg.norm(sd,axis=1),.95)),solid_exact_same_world_point_max_diff=float(np.max(np.abs(sample(solid(points))-sample(solid(points.copy()))))),solid_uv_bounds=[d['solid_uv'].min(axis=0).tolist(),d['solid_uv'].max(axis=0).tolist()])
(P/'seam-metrics.json').write_text(json.dumps(out,indent=2));print(out)

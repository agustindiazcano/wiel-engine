import numpy as np,struct,json,hashlib
from pathlib import Path
from PIL import Image
root=Path(__file__).resolve().parent.parent;out=Path(__file__).resolve().parent/'fixture';out.mkdir(exist_ok=True)
a=np.load(root/'results/uniform65.npz',allow_pickle=False);xs=a['xs'];ys=a['ys'];h=a['heights'];rep=float(a['repeat_m']);N=1024
assert h.shape==(65,65) and len(xs)==len(ys)==65 and np.isfinite(h).all() and min(np.diff(xs))>0 and min(np.diff(ys))>0
def load(p):return np.asarray(Image.open(root/'source'/p).convert('RGB'),np.float64)/255
srgb=lambda x:np.where(x<=.04045,x/12.92,((x+.055)/1.055)**2.4)
diff=srgb(load('diff.jpg'));norm=load('nor_gl.jpg');rough=load('rough.jpg')
assert all(v.shape==(N,N,3) and np.isfinite(v).all() and np.min(v)>=0 and np.max(v)<=1 for v in [diff,norm,rough])
mean=diff.mean((0,1));rmean=float(rough[:,:,0].mean());assert (mean>=.001).all()
levels=[];layers=[diff,norm,rough]
for i in range(11):
 for v in layers:levels.append(np.rint(np.clip(np.concatenate([v,np.ones((*v.shape[:2],1))],-1),0,1)*255).astype('uint8').tobytes())
 if i<10:layers=[v.reshape(v.shape[0]//2,2,v.shape[1]//2,2,3).mean((1,3)) for v in layers]
atlas=b''.join(levels);uniform=b''.join(struct.pack('<4f4I',*(list(mean)+[rmean] if j==1 else [1.,1.,1.,0.]),0,0,0,0) for j in range(16))
rows=[];idx=[]
def vertex(p,uv,tag,col):
 rgb=tuple(col)+(1.,);rows.append(struct.pack('<3f16e2fI',*p,*(rgb*4),*uv,tag));return len(rows)-1
xx,yy=np.meshgrid((xs/N-.5)*rep,.18+ys/N*rep);zz=-.80+h;pts=np.stack([xx,yy,zz],-1)
for i in range(65):
 for j in range(65):
  vertex(pts[i,j],((xs[j]+.5)/N,1-(ys[i]+.5)/N),1,mean*.5)
for i in range(64):
 for j in range(64):
  k=i*65+j;idx.extend([k,k+1,k+66,k,k+66,k+65])
front_count=len(idx)//3
def quad(points,col=(.07,.075,.08)):
 o=len(rows)
 for p in points:vertex(p,(0,0),0,col)
 idx.extend([o,o+1,o+2,o,o+2,o+3])
# Solid shallow backing, physically decorative only. Edges exactly join macro surface.
zback=-.88
edges=[pts[0],pts[:,-1],pts[-1,::-1],pts[::-1,0]]
for edge in edges:
 for p,q in zip(edge[:-1],edge[1:]):
  p0=(p[0],p[1],zback);q0=(q[0],q[1],zback);quad([p,q,q0,p0])
x0,x1=xx.min(),xx.max();y0,y1=yy.min(),yy.max();quad([(x1,y0,zback),(x0,y0,zback),(x0,y1,zback),(x1,y1,zback)])
quad([(-4,0,-4),(-4,0,4),(4,0,4),(4,0,-4)],(.095,.105,.12))
mesh=struct.pack('<4s6I',b'NTL1',1,56,len(rows),len(idx),2,0)+b''.join(rows)+np.asarray(idx,dtype='<u2').tobytes()
assert front_count==8192 and len(atlas)==sum((1024>>i)**2*4*3 for i in range(11)) and len(uniform)==512 and len(rows)<65536
for name,data in [('scene.ntl',mesh),('atlas.rgba8',atlas),('materials.bin',uniform)]:(out/name).write_bytes(data)
m=dict(front_triangles=front_count,total_triangles=len(idx)//3,vertices=len(rows),texture_bytes=len(atlas),repeat_m=rep,mean_linear_rgb=mean.tolist(),mean_roughness=rmean,uv='source top-down, v=1-(y+.5)/1024',height_m=[float(h.min()),float(h.max())],sha256={f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in [root/'source/diff.jpg',root/'source/nor_gl.jpg',root/'source/rough.jpg',root/'results/uniform65.npz']},scope='Independent solid decorative masonry sample; illustrative displacement, no game or runtime integration')
(out/'manifest.json').write_text(json.dumps(m,indent=2));print(json.dumps(m,indent=2))

import argparse,json,numpy as np
from pathlib import Path
from surface_qa import check,sample,query,locator

def topology(v,f,tol=1e-9):
 v=np.asarray(v,float);f=np.asarray(f)
 if v.ndim!=2 or v.shape[1]!=3 or f.ndim!=2 or f.shape[1]!=3 or not np.isfinite(v).all() or f.min()<0 or f.max()>=len(v):raise ValueError('invalid mesh')
 key=np.rint(v/tol).astype(np.int64);q,iv=np.unique(key,axis=0,return_inverse=True);g=iv[f]
 p=v[f];c=np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]);area=np.linalg.norm(c,axis=1)*.5
 directed=np.stack((g,np.roll(g,-1,axis=1)),axis=-1).reshape(-1,2);e=np.sort(directed,axis=1);u,j,cnt=np.unique(e,axis=0,return_inverse=True,return_counts=True);sense=np.where(directed[:,0]<directed[:,1],1,-1)
 orient=np.bincount(j,weights=sense,minlength=len(u));volume=np.sum(np.einsum('ij,ij->i',p[:,0],c))/6
 par=np.arange(len(q))
 def root(i):
  while par[i]!=i:par[i]=par[par[i]];i=par[i]
  return i
 for a,b in u:
  x,y=root(a),root(b)
  if x!=y:par[y]=x
 components=len({root(i) for i in np.unique(g)})
 return {'vertices':len(v),'welded_vertices':len(q),'triangles':len(f),'min_face_area_m2':float(area.min()),'degenerate':int(np.sum(area<=1e-16)), 'weld_collapsed':int(np.sum((g[:,0]==g[:,1])|(g[:,1]==g[:,2])|(g[:,0]==g[:,2]))),'boundary':int(np.sum(cnt==1)),'nonmanifold':int(np.sum(cnt>2)),'same_winding':int(np.sum((cnt==2)&(orient!=0))),'components':components,'signed_volume_m3':float(volume),'bbox':np.stack((v.min(0),v.max(0))).tolist(),'area_m2':float(area.sum())}
def load(folder,label):
 z=np.load(folder/(label+'-geometry.npz'),allow_pickle=False)
 return check(z['vertices_m'],z['faces'],z['corner_normals']),z['corner_uv'],topology(z['vertices_m'],z['faces'])
def metric(a,b,m,seed):
 ma,ua,_=a;mb,ub,_=b
 if ma[-1] or mb[-1]:raise ValueError('degenerate source or target')
 pts,n,i,w=sample(ma,m,seed);dist,nt,cp,j,z=query(mb,locator(mb),pts)
 ang=np.degrees(np.arccos(np.clip(np.sum(n*nt,axis=-1),-1,1)))
 uv=np.linalg.norm(np.einsum('ij,ijk->ik',w,ua[i])-np.einsum('ij,ijk->ik',z,ub[j]),axis=-1)*2048
 def q(x):return {'p95':float(np.quantile(x,.95)),'max':float(x.max()),'rms':float(np.sqrt(np.mean(x*x)))}
 return {'distance_mm':q(dist*1000),'corner_normal_deg':q(ang),'uv_texels_raw':q(uv)}
def main(folder):
 A=load(folder,'reference');result={'reference_topology':A[2],'arms':{}}
 for lab in ['gated-balanced-appearance','gated-balanced-geometry','gated-aggressive-appearance','gated-aggressive-geometry']:
  B=load(folder,lab);result['arms'][lab]={'topology':B[2],'seed871_32768':{'forward':metric(A,B,32768,871),'reverse':metric(B,A,32768,871)}}
  if 'balanced' in lab:result['arms'][lab]['seed2741_65536']={'forward':metric(A,B,65536,2741),'reverse':metric(B,A,65536,2741)}
 return result
if __name__=='__main__':
 parser=argparse.ArgumentParser();parser.add_argument('results',type=Path);args=parser.parse_args();print(json.dumps(main(args.results),indent=2))

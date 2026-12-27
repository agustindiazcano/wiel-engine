import numpy as np
import vtk
from vtk.util.numpy_support import numpy_to_vtk,numpy_to_vtkIdTypeArray
from scipy.stats import qmc

def check(v,f,n=None):
 v=np.ascontiguousarray(v,np.float64);f=np.asarray(f)
 if v.ndim!=2 or v.shape[1]!=3 or len(v)==0 or len(v)>2_000_000 or not np.isfinite(v).all():raise ValueError('invalid vertices')
 if f.ndim!=2 or f.shape[1]!=3 or len(f)==0 or len(f)>3_000_000 or not np.issubdtype(f.dtype,np.integer) or f.min()<0 or f.max()>=len(v):raise ValueError('invalid faces')
 f=np.ascontiguousarray(f,np.int64);p=v[f];c=np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]);area=np.linalg.norm(c,axis=-1)/2
 good=area>1e-20
 if not good.any():raise ValueError('no positive-area triangles')
 if n is not None:
  n=np.asarray(n,np.float64)
  if n.shape not in (v.shape,(len(f),3,3)) or not np.isfinite(n).all() or np.any(np.linalg.norm(n,axis=-1)<1e-12):raise ValueError('invalid normals')
  n=n/np.linalg.norm(n,axis=-1,keepdims=True)
  if n.ndim==3:n=n[good]
 return v,f[good],area[good],c[good]/(2*area[good,None]),n,int((~good).sum())
def norm_at(faces,fn,n,ids,b):
 if n is None:return fn[ids]
 x=np.einsum('ij,ijk->ik',b,(n[ids] if n.ndim==3 else n[faces[ids]]));l=np.linalg.norm(x,axis=-1,keepdims=True)
 return np.where(l>1e-12,x/np.maximum(l,1e-12),fn[ids])
def sample(mesh,m=8192,seed=427):
 v,f,area,fn,n,_=mesh
 if m<1 or m>262144 or m&(m-1):raise ValueError('m power of 2 required')
 q=qmc.Sobol(d=3,scramble=True,seed=seed).random_base2(m.bit_length()-1)
 cdf=np.cumsum(area);ids=np.minimum(np.searchsorted(cdf,q[:,0]*cdf[-1],side='right'),len(f)-1)
 s=np.sqrt(q[:,1]);b=np.stack((1-s,s*(1-q[:,2]),s*q[:,2]),axis=-1);pts=np.einsum('ij,ijk->ik',b,v[f[ids]])
 return pts,norm_at(f,fn,n,ids,b),ids,b
def locator(mesh):
 v,f,*_=mesh;p=vtk.vtkPoints();p.SetData(numpy_to_vtk(v,deep=True));cells=vtk.vtkCellArray();cells.SetData(numpy_to_vtkIdTypeArray(np.arange(0,3*len(f)+1,3,dtype=np.int64),deep=True),numpy_to_vtkIdTypeArray(f.ravel(),deep=True))
 pd=vtk.vtkPolyData();pd.SetPoints(p);pd.SetPolys(cells);loc=vtk.vtkStaticCellLocator();loc.SetDataSet(pd);loc.BuildLocator();return loc
def query(mesh,loc,pts):
 v,f,area,fn,n,_=mesh;pts=np.asarray(pts,np.float64)
 if pts.ndim!=2 or pts.shape[1]!=3 or not np.isfinite(pts).all() or len(pts)>262144:raise ValueError('invalid query')
 closest=np.empty_like(pts);ids=np.empty(len(pts),np.int64);dist=np.empty(len(pts));cp=[0.,0.,0.];cell=vtk.reference(0);sub=vtk.reference(0);d=vtk.reference(0.)
 for i,p in enumerate(pts):
  loc.FindClosestPoint(p,cp,cell,sub,d);closest[i]=cp;ids[i]=int(cell);dist[i]=float(d)
 if np.any(ids<0) or not np.isfinite(dist).all() or np.any(dist<0):raise ValueError('invalid locator result')
 tri=v[f[ids]];u=tri[:,1]-tri[:,0];w=tri[:,2]-tri[:,0];p=closest-tri[:,0];dot=lambda a,b:np.einsum('ij,ij->i',a,b)
 uu=dot(u,u);uw=dot(u,w);ww=dot(w,w);pu=dot(p,u);pw=dot(p,w);den=uu*ww-uw**2
 b=np.stack((np.ones_like(den),(pu*ww-pw*uw)/np.maximum(den,1e-80),(pw*uu-pu*uw)/np.maximum(den,1e-80)),axis=-1);b[:,0]=1-b[:,1]-b[:,2]
 if np.any(np.abs(b)>1+1e-5):raise ValueError('barycentric precision failure')
 b=np.clip(b,0,1);b/=b.sum(axis=-1,keepdims=True)
 return np.sqrt(dist),norm_at(f,fn,n,ids,b),closest,ids,b

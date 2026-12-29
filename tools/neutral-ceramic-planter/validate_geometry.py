"""Independent nearest-triangle sampled geometry check for original static planter."""
import numpy as np, vtk, json, pathlib
from vtk.util.numpy_support import numpy_to_vtk,numpy_to_vtkIdTypeArray
P=pathlib.Path(__file__).resolve().parent
def load(a):
 d=np.load(P/(a+'-geometry.npz'));return d['vertices_m'],d['faces']
def sample(v,f,n,seed):
 rng=np.random.default_rng(seed);tri=v[f];a=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)
 ix=rng.choice(len(f),n,p=a/a.sum());q=tri[ix];r=rng.random((n,2));r=np.where(r.sum(1,keepdims=True)>1,1-r,r)
 return q[:,0]+r[:,0,None]*(q[:,1]-q[:,0])+r[:,1,None]*(q[:,2]-q[:,0])
def dist(v,f,p):
 pts=vtk.vtkPoints();pts.SetData(numpy_to_vtk(np.ascontiguousarray(v),deep=True))
 cells=vtk.vtkCellArray();cells.SetData(numpy_to_vtkIdTypeArray(np.arange(len(f)+1,dtype=np.int64)*3,deep=True),numpy_to_vtkIdTypeArray(np.ascontiguousarray(f.reshape(-1),dtype=np.int64),deep=True))
 pd=vtk.vtkPolyData();pd.SetPoints(pts);pd.SetPolys(cells)
 loc=vtk.vtkStaticCellLocator();loc.SetDataSet(pd);loc.BuildLocator()
 out=[];c=[0.,0.,0.];ci=vtk.reference(0);si=vtk.reference(0);d2=vtk.reference(0.)
 for x in p:
  loc.FindClosestPoint(x,c,ci,si,d2);out.append(float(d2))
 return np.sqrt(out)*1000
v,f=load('glazed'); q=sample(v,f,20000,197)
result={}
for a in ('coarse','optimized'):
 w,g=load(a);p=sample(w,g,20000,198);d1=dist(w,g,q);d2=dist(v,f,p)
 result[a]={'dense_to_target_mm_q50_q95_q99_max':np.quantile(d1,[.5,.95,.99,1.]).tolist(),'target_to_dense_mm_q50_q95_q99_max':np.quantile(d2,[.5,.95,.99,1.]).tolist(),'symmetric_sample_rms_mm':float(np.sqrt(np.mean(np.r_[d1,d2]**2))), 'samples_each_direction':20000, 'scope':'Area-weighted heldout points and exact nearest triangle; samples do not certify Hausdorff bound'}
(P/'geometry-validation.json').write_text(json.dumps(result,indent=2))
print(json.dumps(result,indent=2))

"""Area-weighted exact nearest-triangle sampled distances for two roof mesh resolutions."""
import pathlib, numpy as np,json,vtk
from vtk.util.numpy_support import numpy_to_vtk,numpy_to_vtkIdTypeArray
P=pathlib.Path(__file__).resolve().parent
def load(k,a):
 d=np.load(P/f'{a}-{k}.npz');return d['vertices_m'],d['faces']
def sample(v,f,n,seed):
 rng=np.random.default_rng(seed);tri=v[f];a=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1);q=tri[rng.choice(len(f),n,p=a/a.sum())];r=rng.random((n,2));r=np.where(r.sum(1,keepdims=True)>1,1-r,r)
 return q[:,0]+r[:,0,None]*(q[:,1]-q[:,0])+r[:,1,None]*(q[:,2]-q[:,0])
def distance(v,f,p):
 pts=vtk.vtkPoints();pts.SetData(numpy_to_vtk(np.ascontiguousarray(v),deep=True))
 cells=vtk.vtkCellArray();cells.SetData(numpy_to_vtkIdTypeArray(np.arange(len(f)+1,dtype=np.int64)*3,deep=True),numpy_to_vtkIdTypeArray(np.ascontiguousarray(f.reshape(-1),dtype=np.int64),deep=True))
 pd=vtk.vtkPolyData();pd.SetPoints(pts);pd.SetPolys(cells);loc=vtk.vtkStaticCellLocator();loc.SetDataSet(pd);loc.BuildLocator()
 c=[0.,0.,0.];i=vtk.reference(0);j=vtk.reference(0);d2=vtk.reference(0.);d=[]
 for x in p:loc.FindClosestPoint(x,c,i,j,d2);d.append(float(d2))
 return np.sqrt(d)*1000
r=json.loads((P/'linked-geometry.json').read_text())
stats={};al=[]
for i,k in enumerate(r['prototype_meshes']):
 v,f=load(k,'linked');w,g=load(k,'coarse');x=distance(w,g,sample(v,f,5000,917+i));y=distance(v,f,sample(w,g,5000,1917+i));al.extend([x,y])
 stats[k]={'detailed_to_coarse_mm_p95':float(np.quantile(x,.95)),'coarse_to_detailed_mm_p95':float(np.quantile(y,.95)),'symmetric_sample_rmse_mm':float(np.sqrt(np.mean(np.r_[x,y]**2))),'sample_max_mm':float(max(x.max(),y.max()))}
a=np.concatenate(al);out={'each_prototype_samples_each_direction':5000,'all_sample_rmse_mm':float(np.sqrt(np.mean(a*a))),'all_sample_p95_mm':float(np.quantile(a,.95)),'all_sample_max_mm':float(a.max()),'per_prototype':stats,'scope':'Exact nearest triangle for deterministic area-weighted sample points, not a formal Hausdorff bound or structural tolerance.'}
(P/'geometry-error.json').write_text(json.dumps(out,indent=2));print({k:v for k,v in out.items() if k!='per_prototype'})

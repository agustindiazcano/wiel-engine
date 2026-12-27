"""Independent VTK triangle contact witness on four static neighboring art tiles."""
import pathlib,json,numpy as np,vtk
from vtk.util.numpy_support import numpy_to_vtk,numpy_to_vtkIdTypeArray
P=pathlib.Path(__file__).resolve().parent
r=json.loads((P/'linked-geometry.json').read_text());parts={p['name']:p for p in r['placements']}
def pd(name):
 p=parts[name];d=np.load(P/('linked-'+p['prototype']+'.npz'));v=d['vertices_m']+[p['x_m'],p['y_m'],0];f=d['faces']
 pts=vtk.vtkPoints();pts.SetData(numpy_to_vtk(np.ascontiguousarray(v),deep=True))
 cc=vtk.vtkCellArray();cc.SetData(numpy_to_vtkIdTypeArray(np.arange(len(f)+1,dtype=np.int64)*3,deep=True),numpy_to_vtkIdTypeArray(np.ascontiguousarray(f.reshape(-1),dtype=np.int64),deep=True))
 poly=vtk.vtkPolyData();poly.SetPoints(pts);poly.SetPolys(cc);return poly
pairs=[('channel-00-00','channel-01-00'),('channel-00-00','cap-00-00'),('cap-00-00','cap-01-00'),('cap-00-00','channel-01-00')]
samples=[]
for a,b in pairs:
 f=vtk.vtkCollisionDetectionFilter();f.SetInputData(0,pd(a));f.SetInputData(1,pd(b));f.SetTransform(0,vtk.vtkTransform());f.SetTransform(1,vtk.vtkTransform());f.SetBoxTolerance(0);f.SetCellTolerance(0);f.SetNumberOfCellsPerNode(2);f.SetCollisionModeToAllContacts();f.Update()
 bounds=f.GetContactsOutput().GetBounds();samples.append({'a':a,'b':b,'contacts':f.GetNumberOfContacts(),'y_m_range':[bounds[2],bounds[3]]})
report={'scope':'VTK CollisionDetectionFilter actual static mesh triangle contacts, no construction/physics/runtime claim','samples':samples,'visual_limit':'Corrected macro visibly removes earlier protrusions but concealed interpenetrations remain; not physically accurate assembly.'}
(P/'overlap-check.json').write_text(json.dumps(report,indent=2));print(report)

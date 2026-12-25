"""Independent NumPy audit of exported OBJ triangle geometry."""
import numpy as np,sys,json
from pathlib import Path
p=Path(sys.argv[1]);caps=np.loadtxt(p/'caps.csv',delimiter=',',skiprows=1)
def audit(path):
 verts=[];groups={};name=None
 for line in path.read_text().splitlines():
  k,*s=line.split()
  if k=='o':name=s[0];groups[name]=[]
  elif k=='v':verts.append([float(x) for x in s])
  elif k=='f':groups[name].append([int(x.split('/')[0])-1 for x in s])
 v=np.array(verts);result=[]
 for idx,(name,faces) in enumerate(groups.items()):
  t=v[np.asarray(faces)];a,h,sign,R,angle,area,volume=caps[idx];center=np.array([sign*(h-R),0,0]);t2=t-center
  # Closest point on every planar triangle to the sphere center: orthogonal
  # projection if inside; otherwise closest segment. Max radial deviation is
  # at this closest point (all vertices lie on the sphere).
  A,B,C=t2.transpose(1,0,2);AB=B-A;AC=C-A;cross=np.cross(AB,AC);length=np.linalg.norm(cross,axis=1);N=cross/length[:,None];dot=lambda x,y:np.sum(x*y,axis=1)
  proj=dot(A,N)[:,None]*N;AP=proj-A;aa=dot(AB,AB);bb=dot(AB,AC);cc=dot(AC,AC);pa=dot(AP,AB);pc=dot(AP,AC);den=aa*cc-bb*bb;u=(cc*pa-bb*pc)/den;w=(aa*pc-bb*pa)/den;inside=(u>=0)&(w>=0)&(u+w<=1)
  def dist_seg(S,E):
   D=E-S;j=np.clip(-dot(S,D)/dot(D,D),0,1);return np.linalg.norm(S+j[:,None]*D,axis=1)
  dd=np.minimum.reduce([dist_seg(A,B),dist_seg(B,C),dist_seg(C,A)]);dd=np.where(inside,np.linalg.norm(proj,axis=1),dd);sag=R-dd
  winding=dot(cross,np.mean(t2,axis=1));vol=np.sum(dot(t[:,0],np.cross(t[:,1],t[:,2])))/6
  result.append(dict(name=name,triangles=len(t),max_surface_error=float(np.max(sag)),max_vertex_error=float(np.max(np.abs(np.linalg.norm(t2,axis=2)-R))),area=float(length.sum()/2),area_relative_error=float(length.sum()/2/area-1),cap_volume=abs(float(vol)),cap_volume_relative_error=abs(float(vol))/volume-1,winding_positive=bool((winding>0).all())))
 # mesh volume of each closed chamber (shared curved cap orientation per side)
 v=[i['cap_volume'] for i in result];signed=caps[2,2]*v[2];return {'surfaces':result,'chamber_volumes':[v[0]+signed,v[1]-signed],'total_triangles':sum(x['triangles'] for x in result),'max_projected_error_px':max(x['max_surface_error'] for x in result)*900/4.2,'total_area':sum(x['area'] for x in result)}
a,b=audit(p/'fine.obj'),audit(p/'compact.obj');assert all(s['winding_positive'] for r in [a,b] for s in r['surfaces']);assert b['max_projected_error_px']<=.5, b
print(json.dumps({'fine':a,'compact':b,'triangle_reduction':1-b['total_triangles']/a['total_triangles']},indent=2))

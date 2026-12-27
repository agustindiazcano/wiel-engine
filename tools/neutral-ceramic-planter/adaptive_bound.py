"""Standalone conservative cubic Bézier chord refinement for revolved decorative art.
A Bézier subcurve lies in its control hull, and distance to a segment is
convex, so every point on it is at most max(distance(control_i, chord)).
The bound is on the 2D meridian only, not the complete 3D mesh or Hausdorff.
"""
import ast, heapq, json, math, pathlib
import numpy as np
from collections import Counter
P=pathlib.Path(__file__).resolve().parent

def chord_bound(c):
    p=c[0]; v=c[-1]-p
    vv=float(v@v)
    f=np.clip((c-p)@v/max(vv,1e-30),0,1)
    return float(np.linalg.norm(c-p-f[:,None]*v,axis=1).max())

def split(c):
    a=(c[:-1]+c[1:])*0.5
    b=(a[:-1]+a[1:])*0.5
    m=(b[0]+b[1])*0.5
    return np.array([c[0],a[0],b[0],m]),np.array([m,b[1],a[2],c[3]])

def refine(segments,n):
    segments=np.asarray(segments,dtype=float)
    if segments.ndim!=3 or segments.shape[1:]!=(4,2) or not len(segments) or not np.isfinite(segments).all():raise ValueError("expected finite cubic 2D spans")
    if not isinstance(n,int) or n>100000 or n<len(segments):raise ValueError("invalid interval budget")
    heap=[(-chord_bound(c),i,0.,1.,c) for i,c in enumerate(segments)]
    heapq.heapify(heap)
    while len(heap)<n:
        _,i,a,b,c=heapq.heappop(heap)
        left,right=split(c);m=(a+b)*.5
        heapq.heappush(heap,(-chord_bound(left),i,a,m,left))
        heapq.heappush(heap,(-chord_bound(right),i,m,b,right))
    ordered=sorted(heap,key=lambda x:(x[1],x[2]))
    return np.array([q[-1][0] for q in ordered]),float(-min(q[0] for q in ordered)),ordered

def bez(c,t):
    t=np.asarray(t)[...,None];a=1-t
    return a**3*c[0]+3*a*a*t*c[1]+3*a*t*t*c[2]+t**3*c[3]

def uniform(segments,n,arc):
    ts=np.linspace(0,1,4097)
    points=[bez(c,ts) for c in segments]
    cum=[np.r_[0,np.cumsum(np.linalg.norm(np.diff(p,axis=0),axis=1))] for p in points]
    lens=np.array([l[-1] for l in cum]); weights=lens/lens.sum() if arc else np.full(len(segments),1/len(segments))
    quotas=(n-len(segments))*weights; count=np.floor(quotas).astype(int)+1
    for i in np.argsort(-(quotas-np.floor(quotas)),kind='stable')[:n-count.sum()]: count[i]+=1
    out=[]
    for c,l,m in zip(segments,cum,count):
        t=np.arange(m)/m
        t=np.interp(t*l[-1],l,ts) if arc else t
        out.extend(bez(c,t))
    assert len(out)==n
    return np.array(out)

def revolve(pr,n):
    a=2*np.pi*np.arange(n)/n
    r,z=pr[:,0:1],pr[:,1:2]
    amp=.00045*(.25+.75*np.sin(np.pi*z/.30)**2)
    r=r+amp*(.7*np.sin(3*a+.4)+.3*np.sin(7*a-2*z/.30))
    v=np.stack([r*np.cos(a),r*np.sin(a),np.broadcast_to(z,r.shape)],axis=-1).reshape(-1,3)
    i=np.arange(len(pr))[:,None];j=np.arange(n)[None,:]
    A=i*n+j;B=i*n+(j+1)%n;C=((i+1)%len(pr))*n+(j+1)%n;D=((i+1)%len(pr))*n+j
    # same winding; diagonal chosen consistently
    f=np.stack([np.stack([A,B,C],axis=-1),np.stack([A,C,D],axis=-1)],axis=2).reshape(-1,3)
    return v,f

def main():
    from vtk.util.numpy_support import numpy_to_vtk,numpy_to_vtkIdTypeArray
    import vtk
    # Extract a literal, not executable code, from the co-located original design.
    tree=ast.parse((P/'planter.py').read_text())
    segments=np.asarray(ast.literal_eval(next(a.value for a in tree.body if isinstance(a,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='segments' for t in a.targets))))
    n=59;az=56
    profile,bound,intervals=refine(segments,n)
    # Held-out independent point-to-chord distances.
    actual=[]
    for _,i,a,b,c in intervals:
        v=c[-1]-c[0];p=bez(segments[i],np.linspace(a,b,401));t=np.clip((p-c[0])@v/max(v@v,1e-30),0,1)
        actual.append(float(np.linalg.norm(p-c[0]-t[:,None]*v,axis=1).max()))
    assert max(actual)<=bound+1e-12
    def load(name):
        d=np.load(P/(name+'-geometry.npz'))
        return d['vertices_m'],d['faces']
    def samples(v,f,n,seed):
        rng=np.random.default_rng(seed); tri=v[f];area=np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)
        q=tri[rng.choice(len(f),n,p=area/area.sum())];r=rng.random((n,2));r=np.where(r.sum(1,keepdims=True)>1,1-r,r)
        return q[:,0]+r[:,0,None]*(q[:,1]-q[:,0])+r[:,1,None]*(q[:,2]-q[:,0])
    def distance(v,f,p):
        pts=vtk.vtkPoints();pts.SetData(numpy_to_vtk(np.ascontiguousarray(v),deep=True))
        cells=vtk.vtkCellArray();cells.SetData(numpy_to_vtkIdTypeArray(np.arange(len(f)+1,dtype=np.int64)*3,deep=True),numpy_to_vtkIdTypeArray(np.ascontiguousarray(f.reshape(-1),dtype=np.int64),deep=True))
        pd=vtk.vtkPolyData();pd.SetPoints(pts);pd.SetPolys(cells)
        loc=vtk.vtkStaticCellLocator();loc.SetDataSet(pd);loc.BuildLocator()
        out=[];c=[0.,0.,0.];ci=vtk.reference(0);si=vtk.reference(0);d2=vtk.reference(0.)
        for x in p:loc.FindClosestPoint(x,c,ci,si,d2);out.append(float(d2))
        return np.sqrt(out)*1000
    ref=load('glazed')
    q=samples(*ref,30000,691)
    choices={'existing_adaptive':load('optimized'),'uniform_arc_length':revolve(uniform(segments,n,True),az),'uniform_per_span':revolve(uniform(segments,n,False),az),'conservative_meridian_priority':revolve(profile,az)}
    result={'reference_triangles':len(ref[1]),'meridian_bound_mm':bound*1000,'meridian_sample_max_mm':max(actual)*1000,'samples_per_direction':30000,'methods':{}}
    for name,(v,f) in choices.items():
        assert len(f)==6608 and np.isfinite(v).all()
        ed=Counter(tuple(sorted((int(a),int(b)))) for tri in f for a,b in zip(tri,np.roll(tri,-1)))
        assert all(v==2 for v in ed.values())
        a=distance(v,f,q);b=distance(*ref,samples(v,f,30000,692))
        result['methods'][name]={'triangles':len(f),'rms_mm':float(np.sqrt(np.mean(np.r_[a,b]**2))),'p95_mm':[float(np.quantile(x,.95)) for x in (a,b)],'max_sample_mm':[float(x.max()) for x in (a,b)]}
    (P/'adaptive-bound-results.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2))
if __name__=='__main__':main()

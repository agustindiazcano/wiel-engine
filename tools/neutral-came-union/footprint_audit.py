"""Independent GEOS planar footprint comparison, sampled Hausdorff brackets.
Bounds refer to the original *polygonal* buffer, not an unsampled analytic shape.
"""
import ctypes as C, math, numpy as np, json
from scipy.spatial import cKDTree
from test_came_union import panel_centerlines
from resample import simplify_panel
G=C.CDLL('libgeos_c.so.1');P=C.c_void_p;D=C.c_double;I=C.c_int;U=C.c_uint
for n,args,ret in [('initGEOS',[P,P],None),('GEOSGeomFromWKT',[C.c_char_p],P),('GEOSBuffer',[P,D,I],P),('GEOSGeom_setPrecision',[P,D,I],P),('GEOSSymDifferencePrec',[P,P,D],P),('GEOSBoundary',[P],P),('GEOSGetNumGeometries',[P],I),('GEOSGetGeometryN',[P,I],P),('GEOSGeom_getCoordSeq',[P],P),('GEOSCoordSeq_getSize',[P,C.POINTER(U)],I),('GEOSCoordSeq_getX',[P,U,C.POINTER(D)],I),('GEOSCoordSeq_getY',[P,U,C.POINTER(D)],I),('GEOSGeom_destroy',[P],None),('GEOSArea',[P,C.POINTER(D)],I),('finishGEOS',[],None)]:
 f=getattr(G,n);f.argtypes=args;f.restype=ret
G.initGEOS(None,None);alloc=[]
def own(g):
 if not g:raise RuntimeError('GEOS failed')
 alloc.append(g);return g
def footprint(ls,width,grid,qs):
 wkt='MULTILINESTRING ('+','.join('('+','.join(f'{x:.17g} {y:.17g}' for x,y in l)+')' for l in ls)+')';q=own(G.GEOSGeomFromWKT(wkt.encode()));b=own(G.GEOSBuffer(q,width/2,qs));return own(G.GEOSGeom_setPrecision(b,grid,0))
def area(g):
 a=D()
 if G.GEOSArea(g,C.byref(a))!=1:raise RuntimeError('area failed')
 return a.value
step=25e-6
def sample(g):
 b=own(G.GEOSBoundary(g));a=[];count=0
 for j in range(G.GEOSGetNumGeometries(b)):
  s=G.GEOSGeom_getCoordSeq(G.GEOSGetGeometryN(b,j));nn=U()
  if not s or not G.GEOSCoordSeq_getSize(s,C.byref(nn)):raise RuntimeError('coordinate sequence failed')
  q=[]
  for i in range(nn.value):
   x=D();y=D()
   if not G.GEOSCoordSeq_getX(s,i,C.byref(x)) or not G.GEOSCoordSeq_getY(s,i,C.byref(y)):raise RuntimeError('coordinate failed')
   q.append((x.value,y.value))
  q=np.asarray(q)
  for p,r in zip(q,q[1:]):
   n=max(1,math.ceil(np.linalg.norm(r-p)/step));count+=n
   if count>2_000_000:raise ValueError('boundary sampling budget exceeded')
   a.append(p+(r-p)*np.arange(n)[:,None]/n)
 return np.concatenate(a)
try:
 paths=panel_centerlines();results=[]
 for name,width in [('flange',.0061),('web',.0017)]:
  base=footprint(paths,width,1e-7,8);p=sample(base);pt=cKDTree(p)
  for eps,grid,qs in [(1e-5,5e-6,4),(1e-5,5e-6,8),(5e-5,5e-6,4),(1e-4,5e-6,4),(5e-5,1e-6,6),(2.5e-5,5e-6,4)]:
   ls,_=simplify_panel(paths,eps);cand=footprint(ls,width,grid,qs);q=sample(cand);qt=cKDTree(q);a=qt.query(p,workers=1)[0];b=pt.query(q,workers=1)[0];hd=max(a.max(),b.max());sym=area(own(G.GEOSSymDifferencePrec(base,cand,1e-7)));results.append(dict(name=name,eps=eps,grid=grid,qs=qs,samples=[len(p),len(q)],sym_diff_m2=sym,sym_diff_percent=100*sym/area(base),sample_hd_um=hd*1e6,certified_bracket_um=[max(0,hd-step/2)*1e6,(hd+step/2)*1e6],p95_um=[np.quantile(a,.95)*1e6,np.quantile(b,.95)*1e6]))
 print(json.dumps(results,indent=2))
finally:
 for g in reversed(alloc):G.GEOSGeom_destroy(g)
 G.finishGEOS()

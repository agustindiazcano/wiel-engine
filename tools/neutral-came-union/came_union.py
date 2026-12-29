"""Neutral decorative art-metal H-section network from conforming 2D footprints.
GEOS 3.10+ constrained Delaunay; no game runtime dependencies.
"""
import ctypes as C, math, collections
P=C.c_void_p; D=C.c_double; I=C.c_int; U=C.c_uint; B8=C.c_byte

def build(lines, flange_width, web_width, height, flange_t, grid=1e-7, quad_segs=8, chamfer=0., crown_width=0., crown_drop=0., crown_bands=3):
 lines=[list(map(tuple,path)) for path in lines]
 nums=[flange_width,web_width,height,flange_t,grid,chamfer,crown_width,crown_drop]
 if not all(math.isfinite(x) for x in nums) or not(1e-9<=grid<=1e-4 and 10*grid<=web_width<flange_width<=1 and 10*grid<=flange_t<height/2<=1 and flange_width-web_width>=8*grid):raise ValueError('invalid dimensions/precision')
 if chamfer<0 or (chamfer and not (4*grid<=chamfer<min(flange_t/2,(flange_width-web_width)/4))):raise ValueError('invalid chamfer')
 if crown_width or crown_drop:
  if chamfer or not isinstance(crown_bands,int) or not 2<=crown_bands<=6 or not (4*grid*crown_bands<=crown_width<(flange_width-web_width)/2 and 4*grid<=crown_drop<flange_t):raise ValueError('invalid crown')
 profile_widths=[chamfer] if chamfer else [crown_width*i/crown_bands for i in range(1,crown_bands+1)] if crown_width else []
 profile_drops=[chamfer,0.] if chamfer else [crown_drop*(1-math.sqrt(1-(1-i/crown_bands)**2)) for i in range(crown_bands+1)] if crown_width else []
 if not(1<=len(lines)<=256 and isinstance(quad_segs,int) and 2<=quad_segs<=16 and sum(map(len,lines))<=4096):raise ValueError('input budget')
 for path in lines:
  if len(path)<2 or any(len(q)!=2 or any(not math.isfinite(x) or abs(x)>10 for x in q) for q in path):raise ValueError('invalid centerline')
  if any(math.dist(a,b)<4*grid for a,b in zip(path,path[1:])):raise ValueError('short/zero segment')
 g=C.CDLL('libgeos_c.so.1')
 def bind(name,args,ret):
  f=getattr(g,name);f.argtypes=args;f.restype=ret;return f
 init=bind('GEOS_init_r',[],P);finish=bind('GEOS_finish_r',[P],None);ctx=init()
 if not ctx:raise RuntimeError('GEOS context')
 allocated=[]
 try:
  read=bind('GEOSGeomFromWKT_r',[P,C.c_char_p],P);buffer=bind('GEOSBuffer_r',[P,P,D,I],P);prec=bind('GEOSGeom_setPrecision_r',[P,P,D,I],P);diff=bind('GEOSDifferencePrec_r',[P,P,P,D],P);cdt=bind('GEOSConstrainedDelaunayTriangulation_r',[P,P],P);destroy=bind('GEOSGeom_destroy_r',[P,P],None)
  valid=bind('GEOSisValid_r',[P,P],B8);areaf=bind('GEOSArea_r',[P,P,C.POINTER(D)],I);num=bind('GEOSGetNumGeometries_r',[P,P],I);get=bind('GEOSGetGeometryN_r',[P,P,I],P);ring=bind('GEOSGetExteriorRing_r',[P,P],P);seq=bind('GEOSGeom_getCoordSeq_r',[P,P],P);size=bind('GEOSCoordSeq_getSize_r',[P,P,C.POINTER(U)],I);getx=bind('GEOSCoordSeq_getX_r',[P,P,U,C.POINTER(D)],I);gety=bind('GEOSCoordSeq_getY_r',[P,P,U,C.POINTER(D)],I)
  def owned(x):
   if not x:raise RuntimeError('GEOS operation failed')
   allocated.append(x);return x
  def area(x):
   a=D()
   if areaf(ctx,x,C.byref(a))!=1 or not math.isfinite(a.value):raise RuntimeError('invalid area')
   return a.value
  wkt='MULTILINESTRING ('+','.join('('+','.join(f'{x:.17g} {y:.17g}' for x,y in path)+')' for path in lines)+')';q=owned(read(ctx,wkt.encode('ascii')))
  F=owned(prec(ctx,owned(buffer(ctx,q,flange_width/2,quad_segs)),grid,0));W=owned(prec(ctx,owned(buffer(ctx,q,web_width/2,quad_segs)),grid,0));S=owned(diff(ctx,F,W,grid));outside=owned(diff(ctx,W,F,grid))
  af,aw,ass=map(area,(F,W,S));tol=max(1e-14,af*1e-9)
  if any(valid(ctx,x)!=1 for x in (F,W,S,outside)) or min(af,aw,ass)<=0 or area(outside)>tol or abs(af-aw-ass)>tol:raise ValueError('invalid or non-nested footprints')
  def tris(x):
   t=owned(cdt(ctx,x));nn=num(ctx,t)
   if not(0<nn<=500000):raise ValueError('triangulation budget')
   out=[];total=0
   for j in range(nn):
    p=get(ctx,t,j);r=ring(ctx,p);s=seq(ctx,r);count=U()
    if not s or size(ctx,s,C.byref(count))!=1 or count.value!=4:raise ValueError('nontriangle CDT output')
    a=[]
    for i in range(3):
     u=D();v=D()
     if not(getx(ctx,s,i,C.byref(u)) and gety(ctx,s,i,C.byref(v))):raise ValueError('coord')
     X=round(u.value/grid);Y=round(v.value/grid)
     if max(abs(X*grid-u.value),abs(Y*grid-v.value))>grid*1e-4:raise ValueError('off precision grid')
     a.append((X,Y))
    A,B0,C0=a;cross=(B0[0]-A[0])*(C0[1]-A[1])-(B0[1]-A[1])*(C0[0]-A[0])
    if not cross:raise ValueError('degenerate planar triangle')
    if cross<0:a.reverse()
    total+=abs(cross);out.append(tuple(a))
   if abs(total*grid*grid*.5-area(x))>tol:raise ValueError('CDT area mismatch')
   return out
  wt=tris(W);st=tris(S)
  def boundary(tt):
   d=collections.Counter((a,b) for t in tt for a,b in zip(t,t[1:]+t[:1]))
   if any(n!=1 for n in d.values()):raise ValueError('duplicate planar directed edge')
   return {(a,b) for a,b in d if (b,a) not in d}
  wb=boundary(wt);sb=boundary(st);fb=boundary(wt+st)
  if not wb or not fb or not all((b,a) in sb for a,b in wb):raise ValueError('nonconforming web/shoulder boundary')
  if sb-{(b,a) for a,b in wb}!=fb:raise ValueError('nonconforming flange boundary')
  # Optional outer profile: nested inset footprints and conforming triangle
  # annuli. Top/bottom faces are piecewise planar graph surfaces over F, not
  # a post-hoc mesh bevel. The exact removed volume is integral of each face drop.
  bevel_removed=0.;it=[];bands=[];prev=F;prev_boundary=fb
  if profile_widths:
   for level,width in enumerate(profile_widths):
    inner=owned(prec(ctx,owned(buffer(ctx,F,-width,quad_segs)),grid,0));band=owned(diff(ctx,prev,inner,grid));inner_outside=owned(diff(ctx,inner,prev,grid));web_outside=owned(diff(ctx,W,inner,grid))
    ai,ab=map(area,(inner,band))
    if any(valid(ctx,g0)!=1 for g0 in (inner,band,inner_outside,web_outside)) or min(ai,ab)<=0 or abs(ai+ab-area(prev))>tol or area(inner_outside)>tol or area(web_outside)>tol:raise ValueError('profile inset not nested or crosses web')
    it=tris(inner);bt=tris(band);ib=boundary(it);bb=boundary(bt)
    if not ib or not bb or not all((b,a) in bb for a,b in ib) or bb-{(b,a) for a,b in ib}!=prev_boundary or boundary(it+bt)!=prev_boundary:raise ValueError('nonconforming profile partition')
    border_outer={p for e in prev_boundary for p in e};border_inner={p for e in ib for p in e}
    if border_outer&border_inner:raise ValueError('collapsed profile band')
    if any(p not in border_outer and p not in border_inner for t in bt for p in t):raise ValueError('unsupported interior profile vertex')
    def doubled(t):
     a,b,c=t;return abs((b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]))
    bevel_removed+=grid*grid*math.fsum(doubled(t)*sum(profile_drops[level] if q in border_outer else profile_drops[level+1] for q in t)/3 for t in bt)
    bands.append((bt,border_outer));prev=inner;prev_boundary=ib
 finally:
  for x in reversed(allocated):destroy(ctx,x)
  finish(ctx)
 nlev=len(profile_drops);z=tuple(-height/2+i for i in profile_drops)+tuple(height/2-i for i in profile_drops)+(-height/2+flange_t,height/2-flange_t) if profile_widths else (-height/2,-height/2+flange_t,height/2-flange_t,height/2);verts=[];lookup={};faces=[]
 def vertex(p,k):
  key=(*p,k)
  if key not in lookup:lookup[key]=len(verts);verts.append((p[0]*grid,p[1]*grid,z[k]))
  return lookup[key]
 def cap(tt,k,reverse=False):
  for t in tt:
   a=tuple(vertex(p,k) for p in t);faces.append(a[::-1] if reverse else a)
 def walls(bb,k,l):
  for a,b in sorted(bb):
   i,j,m,n=vertex(a,k),vertex(b,k),vertex(b,l),vertex(a,l);faces.extend(((i,j,m),(i,m,n)))
 if profile_widths:
  cap(it,nlev-1,True);cap(it,2*nlev-1)
  for k,(bt,border_outer) in enumerate(bands):
   for t in bt:
    faces.append(tuple(vertex(p,k if p in border_outer else k+1) for p in reversed(t)))
    faces.append(tuple(vertex(p,nlev+k if p in border_outer else nlev+k+1) for p in t))
  cap(st,2*nlev);cap(st,2*nlev+1,True);walls(fb,0,2*nlev);walls(fb,2*nlev+1,nlev);walls(wb,2*nlev,2*nlev+1)
 else:
  cap(wt+st,0,True);cap(wt+st,3);cap(st,1);cap(st,2,True);walls(fb,0,1);walls(fb,2,3);walls(wb,1,2)
 directed=collections.Counter();links=[collections.defaultdict(set) for _ in verts];areas=[]
 def sub(a,b):return tuple(x-y for x,y in zip(a,b))
 def cross(a,b):return(a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
 def dot(a,b):return sum(x*y for x,y in zip(a,b))
 volume_terms=[]
 for t in faces:
  a,b,c=t
  if len(set(t))!=3:raise ValueError('degenerate mesh indices')
  A,B,C0=(verts[i] for i in t);ar=.5*math.hypot(*cross(sub(B,A),sub(C0,A)))
  if not ar>0:raise ValueError('degenerate mesh area')
  areas.append(ar);volume_terms.append(dot(A,cross(B,C0))/6)
  for i,j,k in ((a,b,c),(b,c,a),(c,a,b)):
   directed[i,j]+=1;links[i][j].add(k);links[i][k].add(j)
 if any(n!=1 or directed[b,a]!=1 for (a,b),n in list(directed.items())):raise ValueError('open or nonmanifold edge')
 for link in links:
  if not link or any(len(v)!=2 for v in link.values()):raise ValueError('nonmanifold vertex link')
  seen=set();todo=[next(iter(link))]
  while todo:
   j=todo.pop()
   if j in seen:continue
   seen.add(j);todo.extend(link[j]-seen)
  if len(seen)!=len(link):raise ValueError('bowtie vertex link')
 vol=math.fsum(volume_terms);expected=2*flange_t*af+(height-2*flange_t)*aw-bevel_removed
 if vol<=0 or abs(vol-expected)>max(1e-16,expected*1e-8):raise ValueError('volume/orientation mismatch')
 adj=[set() for _ in verts]
 for a,b in directed:adj[a].add(b)
 unseen=set(range(len(verts)));components=0
 while unseen:
  components+=1;todo=[unseen.pop()]
  while todo:
   for k in adj[todo.pop()]&unseen:unseen.remove(k);todo.append(k)
 chi=len(verts)-len(directed)//2+len(faces);genera=(2*components-chi)//2
 if (2*components-chi)%2 or genera<0:raise ValueError('Euler consistency')
 return verts,faces,dict(vertices=len(verts),edges=len(directed)//2,triangles=len(faces),components=components,euler=chi,genus_total=genera,volume=vol,expected_volume=expected,volume_error=vol-expected,area_flange=af,area_web=aw,area_shoulder=ass,web_boundary_edges=len(wb),flange_boundary_edges=len(fb),min_triangle_area=min(areas),nonmanifold_edges=0,nonmanifold_vertices=0,grid=grid,chamfer=chamfer,chamfer_removed_volume=bevel_removed,crown_width=crown_width,crown_drop=crown_drop,crown_bands=crown_bands if crown_width else 0)

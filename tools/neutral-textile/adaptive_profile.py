"""Fixed-budget sampled chord refinement in separable parameter directions.
Not certified Hausdorff error, geometric solver or dynamic LOD. Mandatory knots
preserve declared features; sample density controls undetected detail risk.
"""
import numpy as np
PI=np.pi

def _vector(x,name):
 a=np.asarray(x)
 if a.ndim!=1 or not len(a) or a.dtype.kind not in 'fiu' or not np.isfinite(a).all():raise ValueError(name)
 return a.astype(np.float64)

def chord_distance(points,start,end):
 p,a,b=map(np.asarray,(points,start,end))
 if any(v.shape[-1:]!=(3,) or v.dtype.kind not in 'fiu' or not np.isfinite(v).all() for v in (p,a,b)):raise ValueError('finite 3D geometry required')
 if np.prod(np.broadcast_shapes(p.shape,a.shape,b.shape),dtype=object)>6_000_000:raise ValueError('chord sample work bound')
 p,a,b=(v.astype(np.float64,copy=False) for v in (p,a,b))
 d=b-a;den=np.sum(d*d,axis=-1);num=np.sum((p-a)*d,axis=-1)
 if not np.isfinite(den).all() or not np.isfinite(num).all():raise ValueError('geometry arithmetic overflow')
 frac=np.clip(np.divide(num,den,out=np.zeros_like(num),where=den>0),0,1)
 err=np.linalg.norm(p-a-frac[...,None]*d,axis=-1)
 if not np.isfinite(err).all():raise ValueError('nonfinite chord distance')
 return err

def adaptive_knots(surface,intervals,mandatory,transverse,axis,probes=129):
 """surface(u,v)->broadcast shape+(3,), axis0 refines u, axis1 v.
 Returns ordered endpoints including both bounds; for periodic geometry
 drop final duplicate vertex when constructing the ring. Deterministic lexicographic tie across intervals.
 """
 if type(intervals) is not int or not 1<=intervals<=4096 or type(probes) is not int or not 3<=probes<=4097 or type(axis) is not int or axis not in (0,1):raise ValueError('invalid budget/axis/probes')
 k=_vector(mandatory,'mandatory');f=_vector(transverse,'transverse')
 if len(k)<2 or len(k)>intervals+1 or np.any(np.diff(k)<=0) or not np.isfinite(np.diff(k)).all() or probes*len(f)>2_000_000 or probes*len(f)*2*intervals>50_000_000:raise ValueError('invalid mandatory knots or sample budget')
 k=k.tolist()
 def evaluate(u,v):
  shape=np.broadcast_shapes(np.shape(u),np.shape(v))+(3,);a=np.asarray(surface(u,v))
  if a.shape!=shape or a.dtype.kind not in 'fiu' or not np.isfinite(a).all():raise ValueError('invalid surface result')
  return a.astype(np.float64,copy=False)
 def trial(a,b):
  q=np.linspace(a,b,probes)[1:-1]
  if not len(q) or not np.isfinite(q).all() or not np.all((q>a)&(q<b)):raise ValueError('insufficient parameter precision')
  if axis==0:P=evaluate(q[:,None],f[None,:]);A=evaluate(a,f)[None,:,:];B=evaluate(b,f)[None,:,:]
  else:P=evaluate(f[None,:],q[:,None]);A=evaluate(f,a)[None,:,:];B=evaluate(f,b)[None,:,:]
  e=chord_distance(P,A,B).max(1);i=int(e.argmax());return float(e[i]),float(q[i])
 c=[trial(a,b) for a,b in zip(k[:-1],k[1:])]
 while len(k)<intervals+1:
  i=max(range(len(c)),key=lambda i:c[i]);_,q=c[i];a,b=k[i:i+2];k.insert(i+1,q);c[i:i+1]=[trial(a,q),trial(q,b)]
 return np.array(k)


FLOOR=.09215;EPS=.0007;PH_CONTACT_BEGIN=2.6344897214953993;PH_FLAT_BEGIN=2.685468016573

def cushion(theta,phi):
 """Specific static reference specimen; not a general physical deformation law."""
 t,p=np.broadcast_arrays(theta,phi);sp=lambda q,n:np.sign(q)*abs(q)**n;c=np.cos(p)
 rad=np.where((p==0)|(p==PI),0,np.maximum(0,np.sin(p))**(2/3.3));w=np.exp(-((p-PI/2)/.105)**2);wrap=lambda q:(q+PI)%(2*PI)-PI
 f=sum(a*np.exp(-(wrap(t-c0)/s)**2) for a,c0,s in [(1,-.58,.095),(.7,-1.18,.12),(.6,2.4,.14),(.4,.67,.10)])
 r=rad*(1-.009*w-.008*w*f);x=.31*r*sp(np.cos(t),2/4.6);y=.29*r*sp(np.sin(t),2/4.6)
 q=.171+.0775*sp(c,2/3.3)-.0055*np.exp(-((x+.08)/.14)**2-((y-.035)/.11)**2)*np.maximum(c,0)**1.4+.0018*(.75*x/.31-.25*y/.29)*np.maximum(c,0)**1.4-.008*np.maximum(-c,0)**1.3-FLOOR
 z=FLOOR+np.where(q>=EPS,q,np.where(q<=-EPS,0,(q+EPS)**2/(4*EPS)))
 return np.stack([x,y,z],-1)

def cushion_grid(n_theta=96,n_phi=32):
 th=adaptive_knots(cushion,n_theta,np.linspace(0,2*PI,5),np.linspace(.04,PI-.04,49),0)[:-1]
 ph=adaptive_knots(cushion,n_phi,[0,PI/2,PH_CONTACT_BEGIN,PH_FLAT_BEGIN,PI],np.linspace(0,2*PI,64,endpoint=False),1)
 return th,ph

def ellipsoid(theta,phi):
 t,p=np.broadcast_arrays(theta,phi);return np.stack([.9*np.cos(t)*np.sin(p),.15*np.sin(t)*np.sin(p),.25*np.cos(p)],-1)

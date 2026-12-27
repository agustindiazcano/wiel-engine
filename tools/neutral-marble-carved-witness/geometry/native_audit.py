"""Audit actual native grid-derived mesh; input NPZ produced by pedestal.py."""
import sys,json,math,numpy as np
from adaptive_profile import Profile,adaptive,mesh
from benchmark import KNOTS,BANDS,audit
from scipy.special import beta
from scipy.integrate import quad
p=Profile(KNOTS,BANDS);z,th,certificate,_=adaptive(p,.0003);v,f=mesh(p,z,th)
a=np.load(sys.argv[1],allow_pickle=False);native=a['vertices'];tri=a['faces']
assert np.array_equal(v.astype(np.float32),native)
assert len(tri)==len(f)
e=np.concatenate((tri[:,[0,1]],tri[:,[1,2]],tri[:,[2,0]]));u=np.sort(e,axis=1)
_,inv,c=np.unique(u,axis=0,return_inverse=True,return_counts=True)
wind=np.bincount(inv,weights=np.where(e[:,0]<e[:,1],1,-1))
assert np.all(c==2) and np.all(wind==0)
assert len(np.unique(native,axis=0))==len(native)
assert len(np.unique(np.sort(tri,axis=1),axis=0))==len(tri)
# Independently integrate R(z)^2-2RA E[F]+A^2 E[F^2].
f1=beta(p.power+.5,.5)/np.pi;f2=beta(2*p.power+.5,.5)/np.pi
vol=sum(quad(lambda x:np.pi*(p.R(x)**2-2*p.R(x)*p.A(x)*f1+p.A(x)**2*f2),float(a),float(b),epsabs=1e-14)[0] for a,b in zip(p.exact_breaks[:-1],p.exact_breaks[1:]))
r=audit(native.astype(float),tri);r.update({'certificate_m':certificate,'native_float32_max_narrowing_m':float(np.max(np.linalg.norm(v-native,axis=1))), 'exact_analytic_volume_m3':vol,'relative_volume_error_to_analytic':r['signed_volume_m3']/vol-1,'opposite_directed_edge_balance':int(np.max(np.abs(wind))),'native_vertex_arrays_identical_to_generated_float32':True,'unique_triangle_faces':len(tri)})
print(json.dumps(r,indent=2))

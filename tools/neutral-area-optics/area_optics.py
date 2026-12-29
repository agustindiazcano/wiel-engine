"""Neutral unoccluded rectangular-emitter layered dielectric material study.

No scene, occlusion, visibility, runtime lighting system or game imports.
All radiance/albedo values are linear, vectors and coordinates in a declared
Cartesian metre frame. Fixed dielectric IOR 1.5, separable Smith GGX.
"""
from dataclasses import dataclass
from numbers import Integral
import json
import hashlib
from pathlib import Path
import numpy as np
from numpy.polynomial.legendre import leggauss
from directional_albedo import DirectionalAlbedo, fresnel_dielectric

ORDERS = (4, 8, 12, 16, 24, 32)
MAX_POINTS = 1_000_000
RMIN, RMAX = .18, .98
POINT_STRIDE = 80
LIGHT_STRIDE = 64
POSITION_LIMIT = 10_000.0
RADIANCE_LIMIT = 10_000.0

def vec3(x, name):
    a = np.array(x, dtype=np.float64, copy=True)
    if a.shape != (3,) or not np.isfinite(a).all():
        raise ValueError(f"{name} must be a finite xyz vector")
    return a

@dataclass(frozen=True)
class AreaLight:
    center: np.ndarray
    half_u: np.ndarray
    half_v: np.ndarray
    radiance: np.ndarray
    def __post_init__(self):
        c = vec3(self.center, "center")
        u = vec3(self.half_u, "half_u")
        v = vec3(self.half_v, "half_v")
        L = vec3(self.radiance, "radiance")
        lu, lv = np.linalg.norm(u), np.linalg.norm(v)
        if abs(c).max() > POSITION_LIMIT or not .001 <= lu <= 100 or not .001 <= lv <= 100:
            raise ValueError("center/half-axis outside bounded metre range")
        if abs(np.dot(u, v)) > 1e-5*lu*lv:
            raise ValueError("half-axes must be orthogonal")
        if (L < 0).any() or (L > RADIANCE_LIMIT).any():
            raise ValueError("radiance outside [0,10000]")
        for name, z in (("center", c), ("half_u", u), ("half_v", v), ("radiance", L)):
            z.setflags(write=False)
            object.__setattr__(self, name, z)
    @property
    def normal(self):
        n = np.cross(self.half_u, self.half_v)
        return n/np.linalg.norm(n)
    @property
    def jacobian(self):
        return float(np.linalg.norm(np.cross(self.half_u, self.half_v)))
    @property
    def radius(self):
        return max(np.linalg.norm(self.half_u), np.linalg.norm(self.half_v))

def check_order(order):
    if isinstance(order, bool) or not isinstance(order, Integral) or order not in (0,*ORDERS,48):
        raise ValueError("order must be 0,4,8,12,16,24,32,48 (48 CPU reference only)")
    return int(order)

def validated_points(data, light, order):
    """Rows of [P.xyz, V.xyz, N.xyz, G.xyz, rho.rgb/roughness], each vec4.
    All four vector padding fields must be zero. No silent normalization.
    V,N,G approximately unit (within 2e-5); N and V above G, V above N.
    The caller must establish the unoccluded geometric contract."""
    order = check_order(order)
    if not isinstance(light,AreaLight):
        raise ValueError("expected AreaLight")
    raw = np.asarray(data)
    if raw.ndim != 3 or raw.shape[1:] != (5,4) or not 1 <= len(raw) <= MAX_POINTS or raw.dtype.kind not in "fiu":
        raise ValueError("expected bounded numeric point array")
    p = np.asarray(raw,dtype=np.float64)
    if not np.isfinite(p).all():
        raise ValueError("expected finite (1..1000000,5,4) point array")
    if (p[:,:4,3] != 0).any() or abs(p[:,0,:3]).max() > POSITION_LIMIT:
        raise ValueError("invalid padding or position")
    if np.max(abs(np.linalg.norm(p[:,1:4,:3],axis=-1)-1)) > 2e-5:
        raise ValueError("view, shading normal and geometric normal must be unit")
    V, N, G = p[:,1,:3],p[:,2,:3],p[:,3,:3]
    if min(np.min(np.sum(V*N,axis=-1)),np.min(np.sum(V*G,axis=-1)),np.min(np.sum(N*G,axis=-1))) <= 1e-5:
        raise ValueError("direction outside receiving/shading hemisphere")
    if (p[:,4,:3] < 0).any() or (p[:,4,:3] > 1).any() or (p[:,4,3] < RMIN-1e-7).any() or (p[:,4,3] > RMAX+1e-7).any():
        raise ValueError("substrate reflectance or roughness outside contract")
    # A tiny separation from the infinite source plane avoids a singular
    # area-to-solid-angle Jacobian. The heuristic adaptive mode has a stricter
    # documented far-enough domain, not a guarantee for arbitrary normals.
    dist = abs((p[:,0,:3]-light.center)@light.normal)
    if (dist < max(1e-4, .05*light.radius)).any():
        raise ValueError("receiver too close to the emitter plane")
    if order == 0 and (dist < 3*light.radius).any():
        raise ValueError("adaptive tier requires plane distance >= 3 max half-axis; use explicit fixed order")
    return p

def quadrature_points(light, order):
    x, w = leggauss(order)
    a,b = np.meshgrid(x,x,indexing="ij")
    wa,wb = np.meshgrid(w,w,indexing="ij")
    q=light.center+a.ravel()[:,None]*light.half_u+b.ravel()[:,None]*light.half_v
    weight=(wa*wb).ravel()*light.jacobian
    return q,weight

def adaptive_orders(p, light):
    """Empirical conservative tensor-order policy inside validated far domain.
    Angular size bound per emitter half-axis / GGX width alpha=r², with
    additional grazing factor. Not an error bound. Fixed modes remain available.
    """
    rough=np.clip(p[:,4,3], RMIN, RMAX)
    nv=np.clip(np.sum(p[:,1,:3]*p[:,2,:3],axis=-1),0,1)
    distance=abs((p[:,0,:3]-light.center)@light.normal)
    ratio=(light.radius/distance)/(rough**2*(.4+.6*nv))
    return np.select([ratio>8,ratio>6,ratio>4.5,ratio>3.25,ratio>1.65],[32,24,16,12,8],default=4)

def _clip_halfplane(poly, a, b, c):
    """Clip convex source-parameter polygon to a+b*u+c*v >= 0."""
    if len(poly)==0:return poly
    f=a+poly@np.array([b,c]);out=[]
    for i,x in enumerate(poly):
        j=(i+1)%len(poly);y=poly[j];fa=f[i];fb=f[j]
        if fa>=0:out.append(x)
        if (fa>=0)!=(fb>=0):out.append(x+(y-x)*(fa/(fa-fb)))
    return np.asarray(out,dtype=float).reshape(-1,2)

def clipped_nodes(light,order,coeff):
    """Exact parameter half-plane clipping then Duffy-mapped Gauss triangles.
    This is material angular support, not geometric scene occlusion."""
    poly=np.array([[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]])
    for a,b,c in coeff:poly=_clip_halfplane(poly,a,b,c)
    if len(poly)<3:return np.empty((0,3)),np.empty(0)
    x,w=leggauss(order);st,tt=np.meshgrid((x+1)*.5,(x+1)*.5,indexing="ij");wx,wy=np.meshgrid(w,w,indexing="ij")
    q=[];weights=[]
    for j in range(1,len(poly)-1):
        va=poly[0];vb=poly[j]-va;vc=poly[j+1]-va
        det=abs(vb[0]*vc[1]-vb[1]*vc[0])
        if det==0:continue
        uv=va+st.ravel()[:,None]*vb+((1-st)*tt).ravel()[:,None]*vc
        q.append(light.center+uv[:,0,None]*light.half_u+uv[:,1,None]*light.half_v)
        weights.append((wx*wy*(1-st)).ravel()*det*.25*light.jacobian)
    if not q:return np.empty((0,3)),np.empty(0)
    return np.concatenate(q),np.concatenate(weights)

def _integrate_nodes(a,q,area,light,albedo):
    P,V,N,G,C=a[:,0,:3],a[:,1,:3],a[:,2,:3],a[:,3,:3],a[:,4,:3]
    r=np.clip(a[:,4,3],RMIN,RMAX);aa=r[:,None]**4
    delta=q[None,:,:]-P[:,None,:]
    d2=np.sum(delta*delta,axis=-1);L=delta/np.sqrt(d2)[...,None]
    n_l=np.clip(np.einsum("pqc,pc->pq",L,N),0,1)
    n_v=np.clip(np.sum(N*V,axis=-1),0,1)
    g_l=np.einsum("pqc,pc->pq",L,G)
    cos_e=np.maximum(-L@light.normal,0)
    flux=area[None,:]/d2*cos_e*n_l*(g_l>0)
    H=L+V[:,None,:]
    H/=np.maximum(np.linalg.norm(H,axis=-1,keepdims=True),1e-15)
    nh=np.clip(np.einsum("pqc,pc->pq",H,N),0,1)
    vh=np.clip(np.einsum("pqc,pc->pq",H,V),0,1)
    denom=(1-nh*nh)+aa*nh*nh
    D=aa/(np.pi*denom*denom)
    dl=n_l+np.sqrt(aa+(1-aa)*n_l*n_l)
    dv=n_v[:,None]+np.sqrt(aa+(1-aa)*n_v[:,None]**2)
    fs=fresnel_dielectric(vh)*D/(dl*dv)
    Al,_=albedo.lookup(r[:,None],n_l)
    Av,Abar=albedo.lookup(r,n_v)
    fd=Al*(Av/Abar)[:,None]
    spec=np.sum(fs*flux,axis=1)[:,None]*light.radiance
    diffuse=C/np.pi*np.sum(fd*flux,axis=1)[:,None]*light.radiance
    control=C/np.pi*np.sum(flux,axis=1)[:,None]*light.radiance
    return np.stack([diffuse+spec,spec,control],axis=1)

def area_direct(data, light, albedo, order=0, *, clip_horizon=True):
    """Return linear RGB [full coated diffuse+single scatter spec, spec-only,
    plain Lambert control]. No indirect light or occlusion is included.
    Default clips the angular material support at the two receiving horizons.
    clip_horizon=False is retained for CPU convergence comparisons only."""
    p = validated_points(data,light,order)
    if not isinstance(albedo,DirectionalAlbedo):
        raise ValueError("expected validated directional albedo table")
    out = np.zeros((len(p),3,3),dtype=np.float64)
    if not light.radiance.any():
        return out
    orders=adaptive_orders(p,light) if order==0 else np.full(len(p),order)
    # Emitting plane orientation is independent of sample point on rectangle.
    front=((p[:,0,:3]-light.center)@light.normal)>0
    n=p[:,2:4,:3]
    center_dot=np.einsum("pc,pnc->pn",light.center-p[:,0,:3],n)
    u_dot=n@light.half_u;v_dot=n@light.half_v
    extent=abs(u_dot)+abs(v_dot)
    entirely_dark=((center_dot+extent)<=0).any(axis=1)|~front
    mixed=((center_dot-extent)<0).any(axis=1)&~entirely_dark
    if not clip_horizon:mixed[:]=False
    for k in np.unique(orders):
        ind=np.flatnonzero((orders==k)&~entirely_dark&~mixed)
        q,area=quadrature_points(light,int(k))
        chunk=max(1,min(2048,262144//len(q)))
        for start in range(0,len(ind),chunk):
            ids=ind[start:start+chunk]
            out[ids]=_integrate_nodes(p[ids],q,area,light,albedo)
        for i in np.flatnonzero((orders==k)&mixed):
            coeff=np.stack([center_dot[i],u_dot[i],v_dot[i]],axis=-1)
            q,w=clipped_nodes(light,int(k),coeff)
            if len(q):out[i:i+1]=_integrate_nodes(p[i:i+1],q,w,light,albedo)
    if not np.isfinite(out).all() or (out<0).any():
        raise RuntimeError("nonphysical output")
    return out

def pack_case(data,light,albedo,order,out):
    """Write caller-validated raw little-endian float32 neutral specimen inputs.
    No overwrite of an existing output directory. CPU reference uses the
    actual float32-quantized inputs and LUT so cross-check is matched."""
    order=check_order(order)
    if order==48:
        raise ValueError("48x48 is CPU reference only")
    p=validated_points(data,light,order).astype("<f4")
    cfg=np.zeros((4,4),dtype="<f4")
    cfg[0,:3]=light.center;cfg[0,3]=order
    cfg[1,:3]=light.half_u;cfg[2,:3]=light.half_v;cfg[3,:3]=light.radiance
    decoded=AreaLight(cfg[0,:3],cfg[1,:3],cfg[2,:3],cfg[3,:3])
    validated_points(p,decoded,order)
    # Native ABI uses the exact canonical shapes and quadratic axes.
    expected_r=.18+.80*np.linspace(0,1,65)**2;expected_r[-1]=.98
    expected_mu=np.linspace(0,1,193)**2
    if not (np.array_equal(albedo.roughness,expected_r) and np.array_equal(albedo.mu,expected_mu)):
        raise ValueError("native case requires canonical 65x193 quadratic axes")
    quantized=DirectionalAlbedo(albedo.roughness,albedo.mu,albedo.remaining.astype("<f4"))
    raw_lut=np.concatenate([quantized.remaining.ravel(),quantized.abar]).astype("<f4")
    ref=area_direct(p,decoded,quantized,order)
    f=np.zeros((len(p),3,4),dtype="<f4");f[:,:,:3]=ref
    out=Path(out);out.mkdir(parents=True,exist_ok=False)
    hashes={}
    for name,b in (("points.bin",p),("light.bin",cfg),("albedo.bin",raw_lut),("cpu.bin",f)):
        payload=b.tobytes();(out/name).write_bytes(payload);hashes[name]=hashlib.sha256(payload).hexdigest()
    (out/"manifest.json").write_text(json.dumps({"version":1,"points":len(p),"quadrature":order,"sha256":hashes,
      "geometry_contract":"caller-established unoccluded direct only","ior":1.5,
      "input_stride_bytes":POINT_STRIDE,"output_stride_bytes":48,
      "config_stride_bytes":LIGHT_STRIDE},indent=2)+"\n")

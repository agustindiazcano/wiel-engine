"""Static Lambertian transport for neutral architectural/decorative light baking.

The caller supplies area-uniform, cosine-weighted first-hit counts with a
separate patch for each represented side. Unresolved rays remain an explicit
energy sink. No renderer state, live scene logic, or runtime dependencies.
"""
from dataclasses import dataclass
import argparse
import hashlib
import json
from pathlib import Path
import numpy as np

def scene_fingerprint(scene):
    """Stable identity across the trace, solve and corner export stages."""
    digest=hashlib.sha256(b"neutral-diffuse-scene-v1")
    for name,dt in (("vertices","<f8"),("triangles","<i8"),("front_patch","<i8"),("back_patch","<i8"),("reflectance","<f8"),("emission","<f8"),("corner_rgb","<f8")):
        digest.update(name.encode()+b"\0")
        if name not in scene:
            if name!="corner_rgb":raise ValueError(f"missing scene field {name}")
            digest.update(b"absent");continue
        x=np.ascontiguousarray(scene[name],dtype=dt)
        digest.update(json.dumps(x.shape,separators=(",",":")).encode()+b"\0")
        digest.update(x.tobytes())
    return digest.hexdigest()

@dataclass(frozen=True)
class Result:
    area: np.ndarray
    exchange: np.ndarray
    form_factors: np.ndarray
    unresolved: np.ndarray
    direct_incident: np.ndarray
    full_incident: np.ndarray
    radiosity: np.ndarray
    metrics: dict

def solve(counts, area, reflectance, emission, rays_per_patch, *, tolerance=1e-10, max_iterations=5000):
    """Evaluate reusable diffuse transfer for a static collection of patches.

    Exchange W[i,j]=A[i]*F[i,j] is symmetrized and capped against each measured
    row of resolved outgoing ray power. This is a conservative approximation
    to reciprocity, not an exact recovery of unknown visibility. RGB values
    are linear; E and radiosity are exitance, not radiance.
    """
    c=np.asarray(counts);a=np.asarray(area,dtype=np.float64)
    r=np.asarray(reflectance,dtype=np.float64);e=np.asarray(emission,dtype=np.float64)
    n=len(a) if a.ndim==1 else 0
    if n<1 or n>4096 or c.shape!=(n,n) or r.shape!=(n,3) or e.shape!=(n,3):
        raise ValueError("invalid patch dimensions or dense patch limit exceeded")
    if c.dtype.kind not in 'iu' or (c<0).any() or (c>65536).any():
        raise ValueError("counts must be nonnegative integral values")
    samples=np.asarray(rays_per_patch)
    if samples.ndim==0:samples=np.full(n,samples)
    if samples.shape!=(n,) or samples.dtype.kind not in 'iu' or (samples<1).any() or (samples>65536).any():
        raise ValueError("positive integral ray count required per patch")
    if not all(np.isfinite(x).all() for x in (a,r,e)) or (a<=0).any() or (r<0).any() or (r>=1).any() or (e<0).any():
        raise ValueError("areas positive, reflectance in [0,1), emission nonnegative and finite")
    if not np.isfinite(tolerance) or not 0<tolerance<1e-3 or isinstance(max_iterations,bool) or not isinstance(max_iterations,int) or max_iterations<1:
        raise ValueError("invalid convergence policy")
    if np.any(c.sum(axis=1,dtype=np.uint64)>samples):raise ValueError("resolved rays exceed samples")
    raw=c.astype(np.float64)/samples[:,None]
    row=raw.sum(axis=1)
    if (row>1+1e-12).any():raise ValueError("resolved rays exceed samples")
    w0=a[:,None]*raw
    if not np.isfinite(w0).all() or not np.isfinite(a.sum()):raise ValueError("area-weighted exchange overflow")
    wscale=float(w0.max());normalized=w0/wscale if wscale else w0
    norm=np.linalg.norm(normalized+normalized.T)
    raw_recip=float(np.linalg.norm(normalized-normalized.T)/norm) if norm else 0.
    # Do not create power at a patch where no rays were resolved. Symmetric
    # diagonal scaling only removes over-budget exchange; never fills holes.
    w=w0*.5+w0.T*.5
    cap=a*np.minimum(row,1.)
    for it in range(max_iterations):
        rs=w.sum(axis=1)
        factor=np.minimum(1.,np.sqrt(np.divide(cap,rs,out=np.ones_like(cap),where=rs>0)))
        w*=factor[:,None]*factor[None,:]
        if np.max(np.maximum(w.sum(axis=1)-cap,0)/a)<=tolerance:break
    else:raise RuntimeError("reciprocal exchange balancing did not converge")
    ff=w/a[:,None]
    sink=np.maximum(0.,1.-ff.sum(axis=1))
    direct,incoming,b,lighting=_evaluate(ff,a,r,e,sink,tolerance,max_iterations)
    metrics={
        "patches":n,"raw_reciprocity_relative":raw_recip,
        "raw_area_weighted_escape":float(a@(1.-np.minimum(row,1.))/a.sum()),
        "reciprocity_absolute":float(np.max(np.abs(w-w.T))),
        "max_row":float(ff.sum(axis=1).max()),
        "area_weighted_sink":float(a@sink/a.sum()),
        "raw_exchange_adjustment_l1":float(np.abs(w-w0).sum()/w0.sum()) if w0.sum()>0 else 0.,
        "balance_iterations":it+1,**lighting,
    }
    if not np.isfinite(b).all() or (b<0).any():raise RuntimeError("invalid solution")
    a=a.copy()
    for arr in (a,w,ff,sink):arr.setflags(write=False)
    return Result(a,w,ff,sink,direct,incoming,b,metrics)

def _evaluate(ff,a,r,e,sink,tolerance,max_iterations):
    # Normalize each nonzero channel independently. A fixed absolute tolerance
    # in physical radiance units would prematurely terminate dim illuminants.
    scales=e.max(axis=0)
    safe=np.where(scales>0,scales,1.)
    en=e/safe
    direct_n=ff@en
    emitted_n=(a[:,None]*en).sum(axis=0)
    if not np.isfinite(emitted_n).all():raise ValueError("emission/area product overflow")
    b=en.copy()
    for it_s in range(max_iterations):
        new=en+r*(ff@b)
        delta=np.max(np.abs(new-b));b=new
        if delta<=tolerance:
            incoming_n=ff@b
            absorbed_n=(a[:,None]*(1.-r)*incoming_n).sum(axis=0)
            unresolved_n=(a[:,None]*b*sink[:,None]).sum(axis=0)
            residual_n=np.abs(emitted_n-absorbed_n-unresolved_n)
            closure=np.divide(residual_n,emitted_n,out=np.zeros(3),where=emitted_n>0)
            if closure.max()<=max(tolerance*10,1e-9):break
    else:raise RuntimeError("diffuse solve did not converge or close energy ledger")
    direct=direct_n*safe;incoming=incoming_n*safe;b=b*safe
    emitted=emitted_n*safe;absorbed=absorbed_n*safe;unresolved=unresolved_n*safe
    if not all(np.isfinite(x).all() for x in (direct,incoming,b,emitted,absorbed,unresolved)):
        raise ValueError("physical radiance or energy product overflow")
    metrics=dict(solve_iterations=it_s+1,fixed_point_residual=float(np.max(np.abs(b-e-r*incoming))),
        emitted=emitted.tolist(),absorbed=absorbed.tolist(),unresolved_power=unresolved.tolist(),
        closure_absolute=(residual_n*safe).tolist(),closure_relative=closure.tolist())
    return direct,incoming,b,metrics

def relight(cached: Result, reflectance, emission, *, tolerance=1e-10,max_iterations=5000):
    """Reuse immutable validated transport when the geometry is unchanged."""
    r=np.asarray(reflectance,dtype=np.float64);e=np.asarray(emission,dtype=np.float64);n=len(cached.area)
    if r.shape!=(n,3) or e.shape!=(n,3) or not np.isfinite(r).all() or not np.isfinite(e).all() or (r<0).any() or (r>=1).any() or (e<0).any() or not np.isfinite(tolerance) or not 0<tolerance<1e-3 or isinstance(max_iterations,bool) or not isinstance(max_iterations,int) or max_iterations<1:
        raise ValueError("invalid relighting parameters")
    direct,incoming,b,light=_evaluate(cached.form_factors,cached.area,r,e,cached.unresolved,tolerance,max_iterations)
    metrics={**cached.metrics,**light,"reused_geometry":True}
    return Result(cached.area,cached.exchange,cached.form_factors,cached.unresolved,direct,incoming,b,metrics)

def corner_radiance(incident, emission, patch, base_rgb):
    """Unsmoothed per-corner radiance, no topology change or hidden clamping."""
    inc=np.asarray(incident,dtype=np.float64);e=np.asarray(emission,dtype=np.float64)
    patch=np.asarray(patch);base=np.asarray(base_rgb,dtype=np.float64)
    if inc.ndim!=2 or inc.shape[1]!=3 or e.shape!=inc.shape or patch.shape!=base.shape[:-1] or base.shape[-1]!=3:
        raise ValueError("invalid corner data")
    if patch.dtype.kind not in 'iu' or (patch<0).any() or (patch>=len(inc)).any() or not all(np.isfinite(x).all() for x in (inc,e,base)) or (inc<0).any() or (e<0).any() or (base<0).any() or (base>1).any():
        raise ValueError("invalid corner radiance input")
    return (e[patch]+base*inc[patch])/np.pi

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('input',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    with np.load(a.input,allow_pickle=False) as src:
        identity=str(src['scene_sha256'].item())
        if len(identity)!=64 or any(c not in '0123456789abcdef' for c in identity):raise ValueError('invalid scene fingerprint')
        result=solve(src['counts'],src['area'],src['reflectance'],src['emission'],src['rays_per_patch'])
    a.output.parent.mkdir(parents=True,exist_ok=True)
    np.savez_compressed(a.output,scene_sha256=np.array(identity),form_factors=result.form_factors,unresolved=result.unresolved,direct_incident=result.direct_incident,full_incident=result.full_incident,radiosity=result.radiosity)
    a.output.with_suffix('.json').write_text(json.dumps(result.metrics,indent=2)+'\n')
    print(json.dumps(result.metrics,indent=2))
if __name__=='__main__':main()

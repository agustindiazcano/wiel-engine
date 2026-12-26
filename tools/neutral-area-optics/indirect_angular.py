"""Offline normalized angular bins for a neutral diffuse-bake incident field.

Directions/normal in a local frame with geometric normal +Y. Source values
are RGB *nonemissive* outgoing exitance (e.g. B-E in diffuse radiosity), and
target H_ind excludes direct emitter contribution. This is a sampled angular
approximation, not a glossy global-illumination solver or runtime importer.
"""
from dataclasses import dataclass
from numbers import Integral
import numpy as np
from directional_albedo import DirectionalAlbedo

MAX_RAYS=4_000_000
MAX_BINS=2048
MAX_RADIOMETRIC_VALUE=1e6

def _check_bin_counts(ny,nphi):
    if any(isinstance(x,bool) or not isinstance(x,Integral) or x<1 for x in (ny,nphi)) or ny>64 or nphi>128 or ny*nphi>MAX_BINS:
        raise ValueError("invalid bounded angular bin dimensions")
    return int(ny),int(nphi)

def _array(x):
    a=np.asarray(x)
    if a.dtype.kind not in 'fiu':raise ValueError("expected numeric data")
    return a.astype(np.float64,copy=False)

@dataclass(frozen=True)
class AngularBins:
    weights:np.ndarray   # normalized FP16 or FP32, sum M_y = 1 for active channel
    moments:np.ndarray   # normalized RGB vector moments, source hemisphere +Y
    irradiance:np.ndarray  # calibrated diffuse indirect incident irradiance
    ny:int
    nphi:int
    def __post_init__(self):
        ny,nphi=_check_bin_counts(self.ny,self.nphi);W=np.array(self.weights,copy=True);M=np.array(self.moments,copy=True);H=np.array(self.irradiance,dtype=np.float64,copy=True)
        if W.dtype not in (np.dtype('float16'),np.dtype('float32'),np.dtype('float64')) or M.dtype!=W.dtype or W.ndim!=3 or W.shape[1:]!=(ny*nphi,3) or not 1<=len(W)<=4096 or M.shape!=(*W.shape,3) or H.shape!=(len(W),3):
            raise ValueError("invalid bin shape/storage")
        if not all(np.isfinite(a).all() for a in (W,M,H)) or (W<0).any() or (H<0).any() or (H>MAX_RADIOMETRIC_VALUE).any() or (M[...,1]<0).any():
            raise ValueError("invalid physical angular weights")
        # Material channels declared zero have no spurious normalized radiance.
        inactive=H==0
        if np.any(W*inactive[:,None,:]) or np.any(M*inactive[:,None,:,None]):
            raise ValueError("inactive channel contains angular weight")
        # Half rounding permits small |M|>W. Severe inconsistency is not rounding.
        wf=W.astype(float);mf=M.astype(float);length=np.linalg.norm(mf,axis=-1)
        precision=np.finfo(W.dtype).eps
        if np.any(length>wf*(1+4*precision)+4*np.finfo(W.dtype).smallest_subnormal):
            raise ValueError("angular moment exceeds physical weight by more than quantization")
        z=mf[...,1].sum(axis=1)
        if np.any((H>0)&((z<.98)|(z>1.02))):
            raise ValueError("uncalibrated or lost positive angular channel")
        for a in (W,M,H):a.setflags(write=False)
        for k,x in [('weights',W),('moments',M),('irradiance',H),('ny',ny),('nphi',nphi)]:object.__setattr__(self,k,x)
    def decode(self):
        """Project tiny quantization errors and recalibrate exactly once in CPU.
        No runtime GPU performance claim. Output physical incident weights."""
        W=self.weights.astype(float);M=self.moments.astype(float)
        length=np.linalg.norm(M,axis=-1)
        M*=np.minimum(1.,np.divide(W,length,out=np.ones_like(W),where=length>0))[...,None]
        z=M[...,1].sum(axis=1)
        if np.any((self.irradiance>0)&(z<=0)):raise ValueError("lost positive channel")
        scale=np.divide(self.irradiance,z,out=np.zeros_like(z),where=z>0)
        with np.errstate(over="ignore",invalid="ignore"):
            W*=scale[:,None,:];M*=scale[:,None,:,None]
        if not np.isfinite(W).all() or not np.isfinite(M).all() or not np.allclose(M[...,1].sum(1),self.irradiance,rtol=1e-12,atol=1e-12):
            raise ValueError("decoded angular distribution outside numeric range")
        return W,M

def compress_indirect(directions,pdf,hits,nonemissive_exitance,target_indirect,*,ny=12,nphi=24,storage="f16"):
    """Monte Carlo rays with explicit PDFs and first-hit patch IDs (-1 unresolved).
    H is a trusted compatible scalar indirect solve; calibrating to it is not an
    independent absolute radiance estimate. Missing rays remain zero; positive
    unresolved target with no angular observations is a hard error."""
    ny,nphi=_check_bin_counts(ny,nphi)
    raw=np.asarray(directions)
    if raw.ndim!=3 or raw.shape[2]!=3 or not 1<=raw.shape[0]<=4096 or not 1<=raw.shape[1]<=65536 or raw.shape[0]*raw.shape[1]>MAX_RAYS or raw.shape[0]*ny*nphi>1_500_000:
        raise ValueError("invalid or oversized ray/bin count")
    D=_array(raw);p=_array(pdf);ids=np.asarray(hits);B=_array(nonemissive_exitance);H=_array(target_indirect)
    if p.shape!=D.shape[:2] or ids.shape!=p.shape or B.ndim!=2 or B.shape[1]!=3 or not 1<=len(B)<=4096 or H.shape!=(len(D),3) or ids.dtype.kind not in "iu":
        raise ValueError("invalid ray/exitance shapes")
    if not all(np.isfinite(a).all() for a in (D,p,B,H)) or (p<1e-12).any() or (B<0).any() or (B>MAX_RADIOMETRIC_VALUE).any() or (H<0).any() or (H>MAX_RADIOMETRIC_VALUE).any() or (ids<-1).any() or (ids>=len(B)).any() or (D[...,1]<0).any() or np.max(abs(np.linalg.norm(D,axis=-1)-1))>1e-5:
        raise ValueError("invalid ray hemisphere, pdf, hit ID or radiometric value")
    if storage not in ("f16","f32","f64"):raise ValueError("storage must be f16, f32 or f64")
    weights=B[np.maximum(ids,0)]/(np.pi*p[...,None]*D.shape[1]);weights[ids<0]=0
    raw_flat=np.einsum("prc,pr->pc",weights,D[...,1]);active=H>0
    if np.any(active&(raw_flat<=0)):raise ValueError("positive indirect target without observed angular energy")
    weights*=np.divide(1.,raw_flat,out=np.zeros_like(raw_flat),where=active&(raw_flat>0))[:,None,:]
    az=np.arctan2(D[...,2],D[...,0])%(2*np.pi)
    bins=np.minimum((D[...,1]*ny).astype(int),ny-1)*nphi+np.minimum((az*nphi/(2*np.pi)).astype(int),nphi-1)
    W=np.zeros((len(D),ny*nphi,3));M=np.zeros((len(D),ny*nphi,3,3))
    for i in range(len(D)):
        np.add.at(W[i],bins[i],weights[i]);np.add.at(M[i],bins[i],weights[i,:,:,None]*D[i,:,None,:])
    if not np.isfinite(W).all() or not np.isfinite(M).all() or not np.allclose(M[...,1].sum(axis=1),active,rtol=0,atol=1e-9):raise RuntimeError("flat-irradiance closure failed")
    dt={"f16":"<f2","f32":"<f4","f64":"<f8"}[storage]
    if np.max(abs(M))>np.finfo(dt).max or np.max(W)>np.finfo(dt).max:raise ValueError("normalized moments exceed storage range")
    return AngularBins(W.astype(dt),M.astype(dt),H,ny,nphi)

def _rows(albedo,r):
    # Roughness interpolation is independent of angular bin; compute it once
    # per receiver instead of repeating a 2-axis lookup for every RGB bin.
    if not isinstance(albedo,DirectionalAlbedo):raise ValueError("validated albedo required")
    r=np.asarray(r,float)
    if not np.isfinite(r).all() or (r<albedo.roughness[0]).any() or (r>albedo.roughness[-1]).any():raise ValueError("roughness outside table")
    i=np.clip(np.searchsorted(albedo.roughness,r,side="right")-1,0,len(albedo.roughness)-2)
    f=(r-albedo.roughness[i])/(albedo.roughness[i+1]-albedo.roughness[i])
    return (1-f[:,None])*albedo.remaining[i]+f[:,None]*albedo.remaining[i+1]

def _interp_rows(rows,u,axis):
    # Physical cosine fractions, never interpolation in transformed sqrt space.
    axis=np.asarray(axis,float)
    if np.array_equal(axis,np.linspace(0,1,len(axis))**2):
        j=np.minimum((np.sqrt(u)*(len(axis)-1)).astype(int),len(axis)-2)
    else:j=np.clip(np.searchsorted(axis,u,side="right")-1,0,len(axis)-2)
    f=(u-axis[j])/(axis[j+1]-axis[j])
    k=np.arange(len(rows)).reshape((len(rows),)+(1,)*(u.ndim-1))
    return rows[k,j]*(1-f)+rows[k,j+1]*f

def evaluate_weighted(W,M,normals,roughness,albedo):
    """Evaluate one already-calibrated distribution per normal, including
    optionally caller-interpolated spatial weights/moments. Return (K,H):
    K = estimated ∫ L A(r,n·l) (n·l)+ dω; H is same without A.
    To form a diffuse outgoing material term use rho/pi * A_v/Abar * K.
    Does not evaluate indirect specular."""
    W=_array(W);M=_array(M);n=_array(normals);r=_array(roughness)
    if W.ndim!=3 or W.shape[2]!=3 or not 1<=W.shape[1]<=MAX_BINS or W.shape[0]*W.shape[1]>4_000_000 or M.shape!=(*W.shape,3) or n.shape!=(len(W),3) or r.shape!=(len(W),):
        raise ValueError("invalid distribution evaluation shape")
    if not all(np.isfinite(x).all() for x in (W,M,n,r)) or (W<0).any() or (M[...,1]<-1e-12).any() or np.any(np.linalg.norm(M,axis=-1)>W*(1+1e-8)+1e-12) or np.max(abs(np.linalg.norm(n,axis=-1)-1))>2e-5 or (n[:,1]<=0).any():
        raise ValueError("nonphysical angular distribution/receiving normal")
    rows=_rows(albedo,r)
    mu=np.clip(np.divide(np.einsum("pbcd,pd->pbc",M,n),W,out=np.zeros_like(W),where=W>0),0,1)
    A=_interp_rows(rows,mu,albedo.mu)
    with np.errstate(over="ignore",invalid="ignore"):
        K=np.sum(W*mu*A,axis=1);H=np.sum(W*mu,axis=1)
    if not np.isfinite(K).all() or not np.isfinite(H).all():raise ValueError("angular response outside numeric range")
    return K,H

def evaluate_queries(bins,normals,roughness,albedo):
    """Evaluate the same held-out normal/roughness query list on every patch.
    Only one patch/channel angular matrix at a time; reuse roughness rows.
    Returns K,H shaped (patches, queries, RGB). Offline lookup construction."""
    if not isinstance(bins,AngularBins):raise ValueError("expected AngularBins")
    W,M=bins.decode();n=_array(normals);r=_array(roughness)
    if n.ndim!=2 or n.shape[1]!=3 or not 1<=len(n)<=4096 or r.shape!=(len(n),) or len(W)*len(n)*W.shape[1]>200_000_000 or not np.isfinite(n).all() or np.max(abs(np.linalg.norm(n,axis=-1)-1))>2e-5 or (n[:,1]<=0).any():
        raise ValueError("invalid bounded query vectors")
    rows=_rows(albedo,r)
    K=np.empty((len(W),len(n),3));H=np.empty_like(K)
    md=np.divide(M,W[...,None],out=np.zeros_like(M),where=W[...,None]>0)
    for i in range(len(W)):
        for c in range(3):
            u=np.clip(n@md[i,:,c].T,0,1)
            aa=_interp_rows(rows,u,albedo.mu);weight=W[i,None,:,c]*u
            K[i,:,c]=np.sum(weight*aa,axis=1);H[i,:,c]=np.sum(weight,axis=1)
    if not np.isfinite(K).all() or not np.isfinite(H).all():raise ValueError("angular response outside numeric range")
    return K,H

VERSION="neutral-optical-indirect-angular-v1"

def _sha_valid(x):
    return isinstance(x,str) and len(x)==64 and all(c in "0123456789abcdef" for c in x)

def _bounded_npz(path,allowed,maximum_bytes):
    """Local trusted scientific artifact, reject extra members or oversized payload."""
    import zipfile
    from pathlib import Path
    p=Path(path)
    if p.stat().st_size>maximum_bytes:raise ValueError("compressed input exceeds bound")
    with zipfile.ZipFile(p) as z:
        members=z.infolist()
        if sorted(x.filename for x in members)!=sorted(k+".npy" for k in allowed) or sum(x.file_size for x in members)>maximum_bytes:
            raise ValueError("NPZ schema or uncompressed size invalid")
    return np.load(p,allow_pickle=False)

def save_bins(path,bins,source_sha256):
    if not isinstance(bins,AngularBins) or not _sha_valid(source_sha256):raise ValueError("invalid angular bins/source fingerprint")
    from pathlib import Path
    with Path(path).open("xb") as f:
        np.savez_compressed(f,version=np.array(VERSION),source_sha256=np.array(source_sha256),
                            weights=bins.weights,moments=bins.moments,irradiance=bins.irradiance,
                            ny=np.array(bins.ny),nphi=np.array(bins.nphi))

def load_bins(path,expected_sha256=None):
    keys={"version","source_sha256","weights","moments","irradiance","ny","nphi"}
    with _bounded_npz(path,keys,256*1024*1024) as f:
        version=str(f["version"].item());h=str(f["source_sha256"].item())
        if version!=VERSION or not _sha_valid(h) or (expected_sha256 is not None and h!=expected_sha256):raise ValueError("incompatible angular bins or source fingerprint")
        ny=f["ny"].item();nphi=f["nphi"].item();_check_bin_counts(ny,nphi)
        b=AngularBins(f["weights"],f["moments"],f["irradiance"],ny,nphi)
    return b,h

def main():
    import argparse,hashlib
    from pathlib import Path
    from directional_albedo import load_table
    p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest="action",required=True)
    q=s.add_parser("compress");q.add_argument("input",type=Path);q.add_argument("output",type=Path);q.add_argument("--ny",type=int,default=12);q.add_argument("--nphi",type=int,default=24);q.add_argument("--storage",choices=["f16","f32","f64"],default="f16")
    q=s.add_parser("evaluate");q.add_argument("bins",type=Path);q.add_argument("queries",type=Path);q.add_argument("albedo",type=Path);q.add_argument("output",type=Path);q.add_argument("--expected-source-sha256")
    a=p.parse_args()
    if a.action=="compress":
        keys={"directions","pdf","hits","nonemissive_exitance","target_indirect"}
        with _bounded_npz(a.input,keys,256*1024*1024) as f:
            bins=compress_indirect(f["directions"],f["pdf"],f["hits"],f["nonemissive_exitance"],f["target_indirect"],ny=a.ny,nphi=a.nphi,storage=a.storage)
        with a.input.open("rb") as f:h=hashlib.file_digest(f,"sha256").hexdigest()
        save_bins(a.output,bins,h)
        print("compressed normalized angular bytes",bins.weights.nbytes+bins.moments.nbytes,"source",h)
    else:
        b,h=load_bins(a.bins,a.expected_source_sha256)
        with _bounded_npz(a.queries,{"normals","roughness"},4*1024*1024) as f:
            K,H=evaluate_queries(b,f["normals"],f["roughness"],load_table(a.albedo))
        with a.output.open("xb") as f:np.savez_compressed(f,source_sha256=np.array(h),K=K,H=H)
        print("evaluated",K.shape,"source",h)
if __name__=="__main__":main()

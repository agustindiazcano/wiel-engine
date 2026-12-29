"""Neutral offline material composition with an existing diffuse transport field.

This reduced hybrid uses nonemissive diffuse outgoing exitance for indirect
material response, including one glossy bounce. No scene or runtime tracing,
no fully coupled glossy GI or whole-scene energy conservation claim.
"""
import numpy as np
from directional_albedo import DirectionalAlbedo, fresnel_dielectric

MAX_VALUE=1e6
MAX_RAY_SAMPLES=4_000_000

def _finite_rgb(a,name):
    q=np.asarray(a,dtype=np.float64)
    if q.ndim<1 or q.shape[-1]!=3 or not np.isfinite(q).all() or (q<0).any() or (q>MAX_VALUE).any():
        raise ValueError(f"invalid bounded linear RGB {name}")
    return q

def nonemissive_exitance(full_exitance,emitted_exitance):
    B=_finite_rgb(full_exitance,"B");E=_finite_rgb(emitted_exitance,"E")
    if B.shape!=E.shape or (B<E).any():raise ValueError("B must include E")
    return B-E

def indirect_irradiance(full_irradiance,direct_irradiance):
    H=_finite_rgb(full_irradiance,"H");D=_finite_rgb(direct_irradiance,"direct H")
    if H.shape!=D.shape or (H<D).any():raise ValueError("full H must include direct H")
    return H-D

def _unit(a):
    return a/np.maximum(np.linalg.norm(a,axis=-1,keepdims=True),1e-30)

def vndf_directions(view,normal,geom_normal,roughness,uv):
    """Local isotropic GGX visible-normal sampling (spherical-cap formulation).
    uv is caller supplied [point, sample, 2] uniform/scrambled coordinates
    in [0,1); returns world direction and bounded single-scatter estimator
    weight F(v·h) G1(n·l) with rejected lower-hemisphere draws left at zero.
    No conditional renormalization, no scene query. Fixed IOR1.5."""
    v=np.asarray(view,float);n=np.asarray(normal,float);g=np.asarray(geom_normal,float);r=np.asarray(roughness,float);q=np.asarray(uv,float)
    if v.ndim!=2 or v.shape[1]!=3 or n.shape!=v.shape or g.shape!=v.shape or r.shape!=(len(v),) or q.ndim!=3 or q.shape[0]!=len(v) or q.shape[2]!=2 or not 1<=q.shape[1]<=65536 or not 1<=len(v) or len(v)*q.shape[1]>MAX_RAY_SAMPLES:
        raise ValueError("invalid bounded ray sample shapes")
    if not all(np.isfinite(x).all() for x in (v,n,g,r,q)) or max(np.max(abs(np.linalg.norm(x,axis=1)-1)) for x in (v,n,g))>2e-5 or min(np.min(np.sum(v*n,axis=1)),np.min(np.sum(v*g,axis=1)),np.min(np.sum(n*g,axis=1)))<=1e-5 or (r<.18).any() or (r>.98).any() or (q<0).any() or (q>=1).any():
        raise ValueError("invalid viewing/material/sample domain")
    ref=np.tile([0.,0.,1.],(len(n),1));ref[abs(n[:,2])>.94]=[1.,0.,0.]
    tangent=_unit(np.cross(ref,n));bitangent=np.cross(n,tangent)
    loc=np.stack([np.sum(v*tangent,axis=-1),np.sum(v*bitangent,axis=-1),np.sum(v*n,axis=-1)],axis=1)
    alpha=r*r;scale=np.stack([alpha,alpha,np.ones_like(alpha)],axis=1)
    vh=_unit(loc*scale);z=1-q[:,:,0]*(1+vh[:,2,None]);phi=2*np.pi*q[:,:,1];rad=np.sqrt(np.maximum(0,1-z*z))
    hloc=_unit((np.stack([rad*np.cos(phi),rad*np.sin(phi),z],axis=-1)+vh[:,None,:])*scale[:,None,:])
    h=_unit(hloc[:,:,0,None]*tangent[:,None,:]+hloc[:,:,1,None]*bitangent[:,None,:]+hloc[:,:,2,None]*n[:,None,:])
    vh=np.clip(np.einsum("pqc,pc->pq",h,v),0,1)
    l=_unit(2*vh[:,:,None]*h-v[:,None,:]);nl=np.clip(np.einsum("pqc,pc->pq",l,n),0,1)
    aa=alpha[:,None]**2;G1=2*nl/(nl+np.sqrt(aa+(1-aa)*nl*nl))
    weight=fresnel_dielectric(vh)*G1*(np.einsum("pqc,pc->pq",l,g)>0)
    if not np.isfinite(weight).all() or (weight<0).any() or (weight>1+1e-12).any():raise RuntimeError("invalid VNDF estimator")
    return l,weight

def indirect_glossy_from_exitance(weights,nonemissive_hit_exitance):
    """Estimate the indirect specular response of caller-supplied nonemitting
    hit exitance B-E for every sample. Missing/invalid hits supplied as zero.
    Keep the unconditional sample count; not a sampled scene/visibility tool."""
    w=np.asarray(weights,float);B=_finite_rgb(nonemissive_hit_exitance,"indirect hit exitance")
    if w.ndim!=2 or B.shape!=(*w.shape,3) or not 1<=len(w) or not 1<=w.shape[1]<=65536 or w.size>MAX_RAY_SAMPLES or not np.isfinite(w).all() or (w<0).any() or (w>1+1e-12).any():
        raise ValueError("invalid estimator samples")
    return np.mean(w[...,None]*B,axis=1)/np.pi

def compose_indirect(substrate,roughness,view_cosine,weighted_indirect,plain_indirect,indirect_specular,albedo):
    """Return [layered indirect diffuse+spec, plain diffuse, layered diffuse].
    K=integral L_ind A(r,n·l) max(n·l,0), H=integral L_ind max(n·l,0).
    The caller must have excluded source emission from H, K and specular.
    Direct reflected radiance belongs to a separate term and is not added here."""
    c=_finite_rgb(substrate,"substrate");K=_finite_rgb(weighted_indirect,"weighted indirect");H=_finite_rgb(plain_indirect,"plain indirect");S=_finite_rgb(indirect_specular,"indirect spec")
    r=np.asarray(roughness,float);v=np.asarray(view_cosine,float)
    if c.ndim!=2 or c.shape!=K.shape or c.shape!=H.shape or c.shape!=S.shape or r.shape!=(len(c),) or v.shape!=(len(c),) or (c>1).any() or (K>H+1e-10*np.maximum(H,1.)).any() or not isinstance(albedo,DirectionalAlbedo):
        raise ValueError("inconsistent material/indirect terms or shape")
    Av,Abar=albedo.lookup(r,v)
    if not np.isfinite(Av).all() or not np.isfinite(Abar).all() or (Av<0).any() or (Av>1).any() or (Abar<1e-6).any() or (Abar>1).any():
        raise ValueError("invalid directional albedo lookup")
    coated=c/np.pi*(Av/Abar)[:,None]*K
    matte=c/np.pi*H
    result=np.stack([coated+S,matte,coated],axis=1)
    if not np.isfinite(result).all() or (result<0).any():
        raise RuntimeError("invalid indirect composition")
    return result

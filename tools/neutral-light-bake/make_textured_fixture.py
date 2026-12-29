"""Exercise the neutral textured pipeline on the existing closed-room fixture.

Only the flat y=0 floor is selected. Procedural linear RGB8 checker/waves are
diagnostics for sampling and material normalization, not a photographic asset.
"""
import argparse
from pathlib import Path
import numpy as np
from material_modulation import normalize_material
from transport import scene_fingerprint,solve,relight
from bake_corners import bake
from pack_textured import pack

def make(scene,counts):
    fpr=scene_fingerprint(scene)
    if str(counts["scene_sha256"].item())!=fpr:raise ValueError("fixture trace identity mismatch")
    V=scene["vertices"];F=scene["triangles"];tri=V[F];front=scene["front_patch"];back=scene["back_patch"];rho=scene["reflectance"]
    ids=np.flatnonzero(np.abs(tri[:,:,1]).max(axis=1)<1e-10)
    if not len(ids) or np.any(back[ids]>=0):raise ValueError("expected one-sided fixture floor")
    rects=[];patches=np.unique(front[ids]);uv=np.zeros((len(F),3,2));uv[ids]=tri[ids][:,:,[0,2]]/.75
    tags=np.zeros(len(F),np.uint32);tags[ids]=1
    for p in patches:
        t=ids[front[ids]==p];u=uv[t]
        if len(t)!=2 or np.count_nonzero(front==p)!=2:raise ValueError("fixture patch is not a rectangular pair")
        rects.append(np.r_[u.min((0,1)),u.max((0,1))])
    a=(np.arange(512,dtype=float)+.5)/512.;x,y=np.meshgrid(a,a)
    patterned=.50+.13*np.sin(x*2*np.pi*17)+.08*np.cos(y*2*np.pi*8)+.04*np.sin((x+y)*2*np.pi*30)
    source=np.rint(np.stack([patterned,patterned,patterned],axis=-1)*255).astype(np.uint8)
    q=normalize_material(source.astype(float)/255,rects,rho[patches],counts["area"][patches],strength=.85)
    nr=rho.copy();nr[patches]=q.patch_reflectance
    base=solve(counts["counts"],counts["area"],rho,scene["emission"],counts["rays_per_patch"])
    r=relight(base,nr,scene["emission"])
    # The corner exporter intentionally uses original reflectance with updated
    # incident field. The viewer supplies local detail exactly once afterward.
    corners=bake(scene,dict(scene_sha256=np.array(fpr),direct_incident=r.direct_incident,full_incident=r.full_incident))
    norms=np.ones((16,4));norms[:,3]=0;norms[1]=[*q.mu,q.beta]
    mapping=dict(scene_sha256=np.array(fpr),uv=uv,material=tags,textures=source[None],norms=norms,layers=np.zeros(16,np.uint32))
    return corners,mapping
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("fixture",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    with np.load(a.fixture/"scene.npz",allow_pickle=False) as scene,np.load(a.fixture/"counts.npz",allow_pickle=False) as counts:
        c,m=make(scene,counts);mesh,atlas,norms,metrics=pack(scene,c,m)
    a.output.mkdir(parents=True,exist_ok=False)
    for name,value in [("scene.ntl",mesh),("atlas.rgba8",atlas),("materials.bin",norms)]: (a.output/name).write_bytes(value)
    np.savez_compressed(a.output/"corners.npz",**c);np.savez_compressed(a.output/"mapping.npz",**m)
    print(metrics)

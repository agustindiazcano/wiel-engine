"""Produce linear per-triangle-corner outgoing radiance, with two independent sides."""
import argparse
from pathlib import Path
import numpy as np
from transport import corner_radiance,scene_fingerprint

def bake(scene,bake):
    if str(bake['scene_sha256'].item())!=scene_fingerprint(scene):raise ValueError('scene identity does not match transport bake')
    rho=scene['reflectance'];E=scene['emission'];F=scene['triangles']
    # Optional exact per-corner reflectance (one RGB per triangle corner).
    colors=scene['corner_rgb'] if 'corner_rgb' in scene else None
    if colors is not None:
        if colors.shape!=(len(F),3,3) or not np.isfinite(colors).all() or (colors<0).any() or (colors>1).any():raise ValueError("invalid corner reflectance")
        points=scene['vertices'][F];area=np.linalg.norm(np.cross(points[:,1]-points[:,0],points[:,2]-points[:,0]),axis=1)*.5
        total_area=np.zeros(len(rho));rgb=np.zeros_like(rho)
        for side in ('front','back'):
            ids=scene[f'{side}_patch'];k=ids>=0
            np.add.at(total_area,ids[k],area[k]);np.add.at(rgb,ids[k],area[k,None]*colors[k].mean(axis=1))
        if (total_area<=0).any() or not np.allclose(rgb/total_area[:,None],rho,rtol=1e-6,atol=1e-7):raise ValueError("corner reflectance differs from area-weighted patch material")
    output={}
    for name in ('front','back'):
        ids=scene[f'{name}_patch']
        if ids.shape!=(len(F),) or ids.dtype.kind not in 'iu' or (ids<-1).any() or (ids>=len(rho)).any():raise ValueError('invalid side IDs')
        keep=ids>=0
        safe=np.repeat(ids[keep,None],3,axis=1)
        base=np.repeat(rho[ids[keep],None,:],3,axis=1) if colors is None else colors[keep]
        for mode,key in [('direct','direct_incident'),('full','full_incident')]:
            radiance=np.zeros((len(F),3,3),np.float32)
            value=corner_radiance(bake[key],E,safe,base)
            if not np.isfinite(value).all() or (value>np.finfo(np.float32).max).any():raise ValueError("corner radiance exceeds float32")
            radiance[keep]=value
            output[f'{mode}_{name}']=radiance
    output["scene_sha256"]=np.array(scene_fingerprint(scene))
    return output

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('scene',type=Path);p.add_argument('bake',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    with np.load(a.scene,allow_pickle=False) as s,np.load(a.bake,allow_pickle=False) as b:
        out=bake(s,b)
    a.output.parent.mkdir(parents=True,exist_ok=True);np.savez_compressed(a.output,**out)

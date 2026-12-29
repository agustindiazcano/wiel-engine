"""Pack a standalone neutral textured diffuse specimen, not a runtime material importer.

Inputs are caller-validated neutral scene, corner radiance using BASE albedo
with the relit patch irradiance, and an explicit mapping with physical UVs.
Texture RGB must ALREADY be linear RGBA8-equivalent RGB (not sRGB). Material
slot 0 is matte. Slot 1..15 selects one of up to eight texture layers and
contains that material group's mu/beta from material_modulation.
NTL1: <4s6I header, 56-byte interleaved corner records, exact indices.
NTM1: 16 fixed 32-byte records (4 f32, 4 u32) plus raw separate mip atlas.
"""
import argparse
import hashlib
import json
import struct
from pathlib import Path
import numpy as np
from transport import scene_fingerprint
from material_modulation import linear_from_u8, rgba8_mips

HEADER=struct.Struct("<4sIIIIII")
MAX_MATERIALS=16
MAX_LAYERS=8
SIZE=512
def texture_payload(textures, norms, layers):
    t=np.asarray(textures);n=np.asarray(norms,dtype=np.float64);l=np.asarray(layers)
    if t.dtype!=np.uint8 or t.ndim!=4 or t.shape[1:]!=(SIZE,SIZE,3) or not 1<=len(t)<=MAX_LAYERS:
        raise ValueError("expected 1..8 linear RGB8 512² source layers")
    if n.shape!=(MAX_MATERIALS,4) or not np.isfinite(n).all() or (n[:,:3]<.001).any() or (n[:,:3]>1).any() or (n[:,3]<0).any() or (n[:,3]>1).any():
        raise ValueError("invalid normalization")
    if l.shape!=(MAX_MATERIALS,) or l.dtype.kind not in "iu" or (l<0).any() or (l>=len(t)).any() or n[0,3]!=0:
        raise ValueError("invalid texture layer map or matte slot")
    mips=[rgba8_mips(linear_from_u8(x)) for x in t]
    payload=b"".join(mips[j][i].tobytes() for i in range(10) for j in range(len(t)))
    uniforms=b"".join(struct.pack("<4f4I",*ni,int(li),0,0,0) for ni,li in zip(n,l))
    return payload,uniforms

def pack(scene,corners,mapping):
    fpr=scene_fingerprint(scene)
    if str(corners["scene_sha256"].item())!=fpr or str(mapping["scene_sha256"].item())!=fpr:
        raise ValueError("geometry/corner/mapping identity mismatch")
    V=np.asarray(scene["vertices"],dtype=np.float64);F=np.asarray(scene["triangles"])
    if V.ndim!=2 or V.shape[1]!=3 or F.ndim!=2 or F.shape[1]!=3 or F.dtype.kind not in "iu" or not 1<=len(F)<=2_000_000 or (F<0).any() or (F>=len(V)).any() or not np.isfinite(V).all() or (abs(V)>1e6).any():
        raise ValueError("invalid geometry")
    uv=np.asarray(mapping["uv"],dtype=np.float64);tag=np.asarray(mapping["material"])
    if uv.shape!=(len(F),3,2) or not np.isfinite(uv).all() or (abs(uv)>1e6).any() or tag.shape!=(len(F),) or tag.dtype.kind not in "iu" or (tag<0).any() or (tag>=MAX_MATERIALS).any():
        raise ValueError("invalid UV or material selector")
    E=np.asarray(scene["emission"],dtype=np.float64);rho=np.asarray(scene["reflectance"],dtype=np.float64)
    if E.ndim!=2 or E.shape[1]!=3 or rho.shape!=E.shape or not np.isfinite(E).all() or (E<0).any() or not np.isfinite(rho).all() or (rho<0).any() or (rho>=1).any():
        raise ValueError("invalid patch material")
    side_ids=[]
    for side in ["front_patch","back_patch"]:
        ids=np.asarray(scene[side])
        if ids.shape!=(len(F),) or ids.dtype.kind not in 'iu' or (ids<-1).any() or (ids>=len(E)).any():raise ValueError("invalid patch sides")
        selected=(tag>0)&(ids>=0)
        if np.any(E[ids[selected]]>0):raise ValueError("selected emitting material")
        side_ids.append(ids)
    textures=np.asarray(mapping["textures"]);norms=np.asarray(mapping["norms"],dtype=np.float64);layers=np.asarray(mapping["layers"])
    atlas,uniforms=texture_payload(textures,norms,layers)
    # Check endpoint headroom using base corner reflectance when present; otherwise
    # use the declared side patch base. Convex filtered texels cannot exceed maxima.
    maxtex=textures.max(axis=(1,2))/255.
    corner_rgb=scene.get("corner_rgb") if hasattr(scene,"get") else scene["corner_rgb"] if "corner_rgb" in scene else None
    if corner_rgb is not None:
        corner_rgb=np.asarray(corner_rgb,dtype=np.float64)
        if corner_rgb.shape!=(len(F),3,3) or not np.isfinite(corner_rgb).all() or (corner_rgb<0).any() or (corner_rgb>=1).any():raise ValueError("invalid base corner albedo")
    for material in np.unique(tag[tag>0]):
        mask=tag==material
        mu,beta=norms[material,:3],norms[material,3]
        peak=1+beta*(maxtex[layers[material]]/mu-1)
        if corner_rgb is not None and np.max(corner_rgb[mask]*peak)>1-1e-7:raise ValueError("texture corner reflectance exceeds cap")
        for ids in side_ids:
            valid=mask&(ids>=0)
            if valid.any() and np.max(rho[ids[valid]]*peak)>1-1e-7:raise ValueError("texture patch reflectance exceeds cap")
    vals=[]
    for k in ("direct_front","direct_back","full_front","full_back"):
        z=np.asarray(corners[k],dtype=np.float64)
        if z.shape!=(len(F),3,3) or not np.isfinite(z).all() or (z<0).any() or (z>65504).any():raise ValueError("invalid or out of range corner radiance")
        vals.append(z.reshape(-1,3))
    rgb=np.stack(vals,axis=1)
    fp=np.ones((len(rgb),4,4),dtype="<f2");fp[:,:,:3]=rgb
    records=np.empty((len(rgb),56),np.uint8)
    records[:,:12]=V[F].astype("<f4").reshape(-1,3).view(np.uint8).reshape(-1,12)
    records[:,12:44]=fp.view(np.uint8).reshape(-1,32)
    records[:,44:52]=uv.astype("<f4").reshape(-1,2).view(np.uint8).reshape(-1,8)
    records[:,52:56]=np.repeat(tag,3).astype("<u4").view(np.uint8).reshape(-1,4)
    keys=np.ascontiguousarray(records).view(np.dtype((np.void,56))).ravel()
    _,idx,inv=np.unique(keys,return_index=True,return_inverse=True)
    order=np.argsort(idx);first=idx[order];remap=np.empty(len(order),dtype=np.int64);remap[order]=np.arange(len(order))
    index=remap[inv];unique=records[first]
    if len(unique)>2_000_000 or len(index)>6_000_000:raise ValueError("indexed mesh limit")
    if not np.array_equal(unique[index],records):raise RuntimeError("attributes changed")
    width=2 if len(unique)<=65536 else 4
    mesh=HEADER.pack(b"NTL1",1,56,len(unique),len(index),width,0)+unique.tobytes()+index.astype("<u2" if width==2 else "<u4").tobytes()
    metrics={"scene_sha256":fpr,"triangles":len(F),"vertices":len(unique),"vertex_bytes":unique.nbytes,"index_bytes":len(index)*width,"texture_layers":len(textures),"texture_bytes":len(atlas),"uniform_bytes":len(uniforms),"sha256":{k:hashlib.sha256(x).hexdigest() for k,x in zip(("mesh","atlas","norms"),(mesh,atlas,uniforms))}}
    return mesh,atlas,uniforms,metrics

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("scene",type=Path);p.add_argument("corners",type=Path);p.add_argument("mapping",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    with np.load(a.scene,allow_pickle=False) as s,np.load(a.corners,allow_pickle=False) as c,np.load(a.mapping,allow_pickle=False) as m:
        mesh,atlas,uniforms,metrics=pack(s,c,m)
    a.output.mkdir(parents=True,exist_ok=False)
    for name,x in [("scene.ntl",mesh),("atlas.rgba8",atlas),("materials.bin",uniforms)]: (a.output/name).write_bytes(x)
    (a.output/"manifest.json").write_text(json.dumps(metrics,indent=2)+"\n")
    print(json.dumps(metrics,indent=2))
if __name__=="__main__":main()

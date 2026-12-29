"""Pack neutral static corner radiance for the independent native viewer.

NLB1 little-endian layout: magic, version, vertex stride, vertex count,
index count, index width in bytes (2 or 4), reserved flags (=0); then
vertex records and triangle-list indices. Positions are always f32.
Only fully identical vertex records are shared; face sides, material
boundaries and divergent radiance remain distinct.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import tempfile
import os
import numpy as np
from transport import scene_fingerprint

HEADER=struct.Struct("<4sIIIIII")
def pack(scene, corners, fp16=True, indexed=True):
    fingerprint=scene_fingerprint(scene)
    if str(corners["scene_sha256"].item())!=fingerprint:raise ValueError("scene/corner identity mismatch")
    V=np.asarray(scene["vertices"],dtype=np.float64);F=np.asarray(scene["triangles"])
    if V.ndim!=2 or V.shape[1]!=3 or F.ndim!=2 or F.shape[1]!=3 or F.dtype.kind not in "iu" or len(F)==0 or len(F)>2_000_000:
        raise ValueError("invalid or oversized triangle data")
    if (F<0).any() or (F>=len(V)).any() or not np.isfinite(V).all() or (np.abs(V)>np.finfo(np.float32).max).any():
        raise ValueError("invalid geometry")
    vals=[]
    for name in ("direct_front","direct_back","full_front","full_back"):
        v=np.asarray(corners[name],dtype=np.float64)
        if v.shape!=(len(F),3,3) or not np.isfinite(v).all() or (v<0).any():
            raise ValueError(f"invalid radiance {name}")
        if (v>(np.finfo(np.float16).max if fp16 else 1e30)).any():
            raise ValueError(f"radiance exceeds storage range {name}")
        vals.append(v.reshape(-1,3))
    pos=V[F].reshape(-1,3).astype("<f4")
    rgb=np.stack(vals,axis=1)
    stride=44 if fp16 else 60
    records=np.empty((len(pos),stride),dtype=np.uint8)
    records[:,:12]=np.ascontiguousarray(pos).view(np.uint8).reshape(-1,12)
    if fp16:
        aligned=np.ones((len(pos),4,4),dtype="<f2")
        aligned[:,:,:3]=rgb
        records[:,12:]=aligned.view(np.uint8).reshape(-1,32)
        decoded=aligned[:,:,:3].astype(np.float64)
    else:
        f=rgb.astype("<f4")
        records[:,12:]=f.view(np.uint8).reshape(-1,48)
        decoded=f.astype(np.float64)
    # Stable first occurrence, exact byte equality including radiance on both sides.
    if indexed:
        keys=np.ascontiguousarray(records).view(np.dtype((np.void,stride))).ravel()
        _,idx,inv=np.unique(keys,return_index=True,return_inverse=True)
        order=np.argsort(idx);first=idx[order]
        remap=np.empty(len(order),dtype=np.int64);remap[order]=np.arange(len(order))
        index=remap[inv]
        unique=records[first]
        if len(unique)>2_000_000 or len(index)>6_000_000:raise ValueError("indexed mesh limit")
        if not np.array_equal(unique[index],records):raise RuntimeError("deduplication altered attributes")
        width=2 if len(unique)<=65536 else 4
        payload=HEADER.pack(b"NLB1",1,stride,len(unique),len(index),width,0)+unique.tobytes()+index.astype("<u2" if width==2 else "<u4").tobytes()
        nv=len(unique);ni=len(index)
    else:
        if records.nbytes>120_000_000:raise ValueError("raw mesh limit")
        payload=records.tobytes();nv=len(records);ni=0;width=0
    diff=decoded-rgb;den=np.linalg.norm(rgb)
    metrics=dict(scene_sha256=fingerprint,sha256=hashlib.sha256(payload).hexdigest(),triangles=len(F),
        input_corners=len(pos),vertices=nv,indices=ni,index_width=width,stride=stride,
        vertex_bytes=nv*stride,index_bytes=ni*width,total_bytes=len(payload),
        relative_linear_l2=float(np.linalg.norm(diff)/den) if den else 0.,
        max_linear_error=float(np.max(np.abs(diff))))
    return payload,metrics

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("scene",type=Path);p.add_argument("corners",type=Path);p.add_argument("output",type=Path)
    p.add_argument("--storage",choices=["f32","f16"],default="f16");p.add_argument("--raw",action="store_true")
    a=p.parse_args()
    with np.load(a.scene,allow_pickle=False) as s,np.load(a.corners,allow_pickle=False) as c:
        payload,metrics=pack(s,c,a.storage=="f16",not a.raw)
    a.output.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=a.output.parent, delete=False) as f:
        try:f.write(payload);f.flush();os.fsync(f.fileno())
        except BaseException:os.unlink(f.name);raise
    os.replace(f.name,a.output)
    a.output.with_suffix(".json").write_text(json.dumps(metrics,indent=2)+"\n")
    print(json.dumps(metrics,indent=2))
if __name__=="__main__":main()

"""Blender headless neutral art transport sampler.

blender -b -t 2 --factory-startup --disable-autoexec --python trace_bvh.py -- scene.npz rays.npy counts.npz --seed 915

The caller supplies vetted static decorative triangles, a patch id for each
front/back side (-1 for unrepresented), linear RGB reflectance and exitance.
Back sides are distinct; unresolved first hits are absorbing sinks, not skipped.
"""
import argparse
import json
from pathlib import Path
import sys
import time
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parent))
from transport import scene_fingerprint
from mathutils import Vector
from mathutils.bvhtree import BVHTree

def trace(v,triangles,front,back,reflectance,emission,samples,seed=915):
    v=np.asarray(v,dtype=np.float64);f=np.asarray(triangles);front=np.asarray(front);back=np.asarray(back)
    r=np.asarray(reflectance,dtype=np.float64);E=np.asarray(emission,dtype=np.float64)
    samples=np.asarray(samples,dtype=np.float64)
    m=len(r) if r.ndim==2 else 0
    if not (1<=m<=4096) or r.shape!=(m,3) or E.shape!=(m,3) or v.ndim!=2 or v.shape[1]!=3 or f.ndim!=2 or f.shape[1]!=3 or front.shape!=(len(f),) or back.shape!=(len(f),):
        raise ValueError("invalid or oversized neutral scene")
    if f.dtype.kind not in 'iu' or front.dtype.kind not in 'iu' or back.dtype.kind not in 'iu' or (f<0).any() or (f>=len(v)).any() or (front<-1).any() or (back<-1).any() or (front>=m).any() or (back>=m).any() or np.any((front==back)&(front>=0)):
        raise ValueError("invalid indices or shared ID for opposite sides")
    if samples.ndim!=2 or samples.shape[1]!=5 or not (1<=len(samples)<=65536) or (samples<0).any() or (samples>=1).any():
        raise ValueError("supply five-dimensional quasi-random samples in [0,1)")
    if not all(np.isfinite(x).all() for x in (v,r,E,samples)) or (r<0).any() or (r>=1).any() or (E<0).any():
        raise ValueError("invalid linear material data")
    p=v[f];cross=np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]);ar=np.linalg.norm(cross,axis=1)*.5
    if (ar<1e-12).any():raise ValueError("degenerate triangles; preprocess before tracing")
    normal=cross/(2*ar[:,None])
    groups=[[] for _ in range(m)];area=np.zeros(m)
    for j in range(len(f)):
        for i,sign in ((front[j],1),(back[j],-1)):
            if i>=0:groups[i].append((j,sign));area[i]+=ar[j]
    if (area<=0).any():raise ValueError("unrepresented patch ID")
    tree=BVHTree.FromPolygons(v.tolist(),f.tolist(),all_triangles=True,epsilon=0.)
    rng=np.random.default_rng(seed)
    counts=np.zeros((m,m),dtype=np.uint32);escape=np.zeros(m,dtype=np.uint32)
    misses=unrepresented=near=0;t0=time.perf_counter()
    # A scene-scale offset, not a distance-based visibility tweak.
    extent=float(np.max(np.ptp(v,axis=0)));epsilon=max(1e-8,extent*4e-7)
    for i,g in enumerate(groups):
        g=np.array(g);indices=g[:,0];sign=g[:,1];q=(samples+rng.random(5))%1
        cum=np.cumsum(ar[indices]);sel=np.minimum(np.searchsorted(cum,q[:,0]*cum[-1]),len(indices)-1);idx=indices[sel]
        a=np.sqrt(q[:,1]);b=q[:,2]
        ori=(1-a[:,None])*p[idx,0]+(a*(1-b))[:,None]*p[idx,1]+(a*b)[:,None]*p[idx,2]
        n=normal[idx]*sign[sel,None];seed_axis=np.zeros_like(n);seed_axis[:,0]=1;seed_axis[np.abs(n[:,0])>.87]=[0,1,0]
        tangent=np.cross(seed_axis,n);tangent/=np.linalg.norm(tangent,axis=1)[:,None];bitangent=np.cross(n,tangent)
        radius=np.sqrt(q[:,3]);phi=2*np.pi*q[:,4]
        direction=tangent*(radius*np.cos(phi))[:,None]+bitangent*(radius*np.sin(phi))[:,None]+n*np.sqrt(1-q[:,3])[:,None]
        ori+=n*epsilon
        for x,di in zip(ori,direction):
            hit,n_hit,j,dist=tree.ray_cast(Vector(x),Vector(di),max(1.,extent*4))
            if j is None:misses+=1;escape[i]+=1;continue
            receiver=front[j] if np.dot(normal[j],di)<=0 else back[j]
            if receiver<0:unrepresented+=1;escape[i]+=1;continue
            counts[i,receiver]+=1
            if dist<25*epsilon:near+=1
    rays=np.full(m,len(samples),np.int64)
    assert np.array_equal(counts.sum(axis=1)+escape,rays)
    diagnostics=dict(triangles=len(f),patches=m,rays=int(rays.sum()),misses=misses,unrepresented=unrepresented,near_hits=near,epsilon_m=epsilon,trace_wall_s=time.perf_counter()-t0)
    return counts,area,rays,escape,diagnostics

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('scene',type=Path);parser.add_argument('samples',type=Path);parser.add_argument('output',type=Path);parser.add_argument('--seed',type=int,default=915)
    args=parser.parse_args(sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else None)
    with np.load(args.scene,allow_pickle=False) as s:
        counts,area,rays,escape,diag=trace(s['vertices'],s['triangles'],s['front_patch'],s['back_patch'],s['reflectance'],s['emission'],np.load(args.samples,allow_pickle=False),args.seed)
        args.output.parent.mkdir(parents=True,exist_ok=True)
        np.savez_compressed(args.output,scene_sha256=np.array(scene_fingerprint(s)),counts=counts,area=area,reflectance=s['reflectance'],emission=s['emission'],rays_per_patch=rays,escape=escape)
    args.output.with_suffix('.json').write_text(json.dumps(diag,indent=2)+'\n');print(json.dumps(diag,indent=2),flush=True)
if __name__=='__main__':main()

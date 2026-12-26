"""Reproduce a standalone neutral material specimen with local CC0 maps.
No downloads, no scene integration. Native WGPU example computes the radiance;
this utility constructs fixed camera samples and assembles its raw output.
"""
import argparse
import hashlib
import json
from pathlib import Path
import numpy as np
from PIL import Image
from directional_albedo import load_table
from area_optics import AreaLight,pack_case,validated_points,adaptive_orders

def read_rgb(path):
    path=Path(path)
    if path.stat().st_size>32*1024*1024:raise ValueError("source exceeds 32MiB")
    with Image.open(path) as im:
        if not 16<=im.width<=4096 or not 16<=im.height<=4096:raise ValueError("source image dimensions outside bound")
        return np.asarray(im.convert("RGB"),dtype=float)/255.

def source(diffuse,normal,rough,repeat):
    if not np.isfinite(repeat) or not .01<=repeat<=100:raise ValueError("invalid repeat in metres")
    c=read_rgb(diffuse);c=np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4)
    n=read_rgb(normal)*2-1
    a=np.linalg.norm(n,axis=-1,keepdims=True)
    if (a<.2).any():raise ValueError("invalid normal map zero vectors")
    n=n/a
    # Source GL +T is increasing x and +B increasing image-up;
    # native UV row coordinate increases with z, so B points toward -z.
    n=n[:,:,[0,2,1]];n[:,:,2]*=-1
    if (n[:,:,1]<=0).any():raise ValueError("source contains below-surface normals")
    r=read_rgb(rough).mean(axis=2)
    if (r<.18).any() or (r>.98).any():raise ValueError("roughness outside validated [.18,.98]")
    hashes={k:hashlib.sha256(Path(p).read_bytes()).hexdigest() for k,p in [('diffuse',diffuse),('normal',normal),('roughness',rough)]}
    return c,n,r,repeat,hashes

def synthetic():
    u=(np.arange(512)+.5)/512.;x,z=np.meshgrid(u,u)
    c=np.stack([.28+.04*np.cos(2*np.pi*x),.18+.02*np.sin(2*np.pi*z),.10+.01*np.cos(2*np.pi*(x+z))],axis=-1)
    n=np.stack([.04*np.sin(2*np.pi*16*x),np.ones_like(x),.04*np.cos(2*np.pi*16*z)],axis=-1)
    n/=np.linalg.norm(n,axis=-1,keepdims=True);r=.45+.15*np.sin(2*np.pi*x)
    return c,n,r,1.7,{'synthetic':'explicit diagnostic, not photography'}

def sample(T,uv):
    # Periodic texel-centre linear sampling at fixed camera points. No image mip
    # or normal-distribution filtering here; motion is the emitter only.
    x=(uv[:,0]%1)*T.shape[1]-.5;y=(uv[:,1]%1)*T.shape[0]-.5
    i=np.floor(x).astype(int);j=np.floor(y).astype(int);u=x-i;v=y-j
    if T.ndim==3:u=u[:,None];v=v[:,None]
    return (1-v)*((1-u)*T[j%T.shape[0],i%T.shape[1]]+u*T[j%T.shape[0],(i+1)%T.shape[1]])+v*((1-u)*T[(j+1)%T.shape[0],i%T.shape[1]]+u*T[(j+1)%T.shape[0],(i+1)%T.shape[1]])

def camera(w,h,eye,look):
    eye=np.asarray(eye,float);f=np.asarray(look,float)-eye;f/=np.linalg.norm(f)
    right=np.cross(f,[0,1,0]);right/=np.linalg.norm(right);up=np.cross(right,f)
    x=(np.arange(w)+.5-w/2)/w*1.5;y=(h/2-np.arange(h)-.5)/w*1.5;X,Y=np.meshgrid(x,y)
    D=f+X[...,None]*right+Y[...,None]*up;D/=np.linalg.norm(D,axis=-1,keepdims=True)
    t=-eye[1]/D[...,1];return eye+D*t[...,None],-D

def build(args):
    if not 64<=args.width<=1400 or not 64<=args.height<=1400 or not 1<=args.frames<=120:raise ValueError("bounded specimen dimensions/frames")
    if args.width*args.height>1_000_000:raise ValueError("pixel budget")
    s0=synthetic() if args.synthetic else source(*args.maps,args.repeat)
    s1=source(*args.second_maps,args.second_repeat) if args.second_maps else None
    eye=[0.,2.15,3.6] if s1 else [1.4,2.,2.9];look=[0.,0.,.7]
    P,V=camera(args.width,args.height,eye,look)
    mask=(abs(P[...,0])<=3)&(abs(P[...,2])<=3)&(V[...,1]>0)
    # Separate the independent side-by-side swatches by a 3cm gap.
    if s1:mask&=abs(P[...,0])>=.015
    p=P[mask];v=V[mask];data=np.zeros((len(p),5,4),dtype=np.float64)
    data[:,0,:3]=p;data[:,1,:3]=v;data[:,3,1]=1.
    selectors=[(np.ones(len(p),bool),s0)] if not s1 else [(p[:,0]<0,s0),(p[:,0]>=0,s1)]
    for selected,(c,n,r,period,_) in selectors:
        uv=p[selected][:,[0,2]]/period
        data[selected,4,:3]=sample(c,uv);tmp=sample(n,uv);tmp/=np.linalg.norm(tmp,axis=-1,keepdims=True)
        data[selected,2,:3]=tmp;data[selected,4,3]=sample(r,uv)
    # Matched and explicit fallback for an invalid view-facing normal-map
    # proxy. Camera remains fixed during the sequence; no motion-pop claim.
    invalid=np.sum(data[:,1,:3]*data[:,2,:3],axis=1)<=.02
    data[invalid,2,:3]=[0,1,0]
    # Sweep actual rectangular source, not a composited moving highlight.
    shifts=np.linspace(-1.15,1.15,args.frames) if args.frames>1 else np.array([0.])
    light=lambda x:AreaLight([x,2.8,-.36],[.923076923,0,0],[0,0,.72],np.array([16,14.8,12.8])/np.pi)
    t=load_table(args.albedo);o=Path(args.out)
    pack_case(data,light(shifts[0]),t,0,o)
    cfg=np.zeros((len(shifts),4,4),dtype="<f4")
    for i,x in enumerate(shifts):
        l=light(x);cfg[i,0,:3]=l.center;cfg[i,1,:3]=l.half_u;cfg[i,2,:3]=l.half_v;cfg[i,3,:3]=l.radiance
    (o/"lights.bin").write_bytes(cfg.tobytes());np.save(o/"mask.npy",mask)
    details={'width':args.width,'height':args.height,'frames':args.frames,'eye':eye,'look':look,'points':len(data),'fixed_view_fallback_count':int(invalid.sum()),
             'nominal_quadrature_nodes_mean_first_frame':float(np.mean(adaptive_orders(data,light(shifts[0]))**2)),
             'source_left':s0[4],'source_right':s1[4] if s1 else None,'source_repeat_m':[s0[3],s1[3]] if s1 else [s0[3]],'lights_sha256':hashlib.sha256(cfg.tobytes()).hexdigest()}
    (o/"specimen.json").write_text(json.dumps(details,indent=2)+"\n");print(details)

def encode(linear,exposure=1.2):
    if not np.isfinite(exposure) or not .25<=exposure<=8.:raise ValueError("display exposure outside bound")
    q=np.maximum(linear,0)*exposure;q=q/(1+q)
    rgb=np.where(q<=.0031308,q*12.92,1.055*q**(1/2.4)-.055)
    return np.uint8(np.clip(rgb*255+.5,0,255))

def compose(args):
    src=Path(args.case);raw=Path(args.native);dest=Path(args.out)
    meta=json.loads((src/"specimen.json").read_text());w=meta['width'];h=meta['height'];n=meta['points'];f=meta['frames']
    mask=np.load(src/"mask.npy",allow_pickle=False)
    if not 1<=f<=120 or mask.shape!=(h,w) or mask.dtype!=bool or mask.sum()!=n or w*h>1_000_000:raise ValueError("invalid fixed camera specimen metadata")
    dest.mkdir(parents=True,exist_ok=False)
    for i in range(f):
        p=raw/f"{i:04}.bin"
        if p.stat().st_size!=n*48:raise ValueError("wrong native frame length")
        values=np.fromfile(p,"<f4").reshape(n,3,4)
        if not np.isfinite(values).all() or (values<0).any() or (values[:,:,3]!=0).any():raise ValueError("invalid native radiance")
        for label,c in (("layered",0),("spec",1),("diffuse",2)):
            a=np.zeros((h,w,3));a[mask]=values[:,c,:3];Image.fromarray(encode(a,args.exposure)).save(dest/f"{label}-{i:04}.png")
    (dest/"display.json").write_text(json.dumps({"exposure":args.exposure,"transfer":"Reinhard then sRGB; common to all arms"},indent=2)+"\n")

def main():
    p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest="action",required=True)
    q=sub.add_parser("build");q.add_argument("albedo");q.add_argument("out");q.add_argument("--width",type=int,default=800);q.add_argument("--height",type=int,default=540);q.add_argument("--frames",type=int,default=1)
    opt=q.add_mutually_exclusive_group(required=True);opt.add_argument("--synthetic",action="store_true");opt.add_argument("--maps",nargs=3,metavar=("DIFFUSE","NORMAL_GL","ROUGHNESS"));q.add_argument("--repeat",type=float,default=3.2);q.add_argument("--second-maps",nargs=3);q.add_argument("--second-repeat",type=float,default=1.7)
    q=sub.add_parser("compose");q.add_argument("case");q.add_argument("native");q.add_argument("out");q.add_argument("--exposure",type=float,default=1.2)
    a=p.parse_args()
    if a.action=="build":build(a)
    else:compose(a)
if __name__=="__main__":main()

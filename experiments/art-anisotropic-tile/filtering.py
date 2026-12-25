"""Neutral decorative texture filtering, no game/runtime integration."""
import math
import numpy as np

def mip_chain(texture):
    a=np.asarray(texture,dtype=np.float32)
    if a.ndim!=3 or a.shape[2]!=3 or a.shape[0]!=a.shape[1] or a.shape[0]&(a.shape[0]-1) or np.any(~np.isfinite(a)):raise ValueError('square power-of-two finite RGB')
    levels=[a]
    while a.shape[0]>1:
        a=(a[::2,::2]+a[1::2,::2]+a[::2,1::2]+a[1::2,1::2])*.25;levels.append(a)
    return levels

def bilinear(tex,uv,base_size):
    n=tex.shape[0];p=uv*(n/base_size)-.5;x=np.floor(p[...,0]).astype(np.int64);y=np.floor(p[...,1]).astype(np.int64);fx=(p[...,0]-x)[...,None];fy=(p[...,1]-y)[...,None]
    return (tex[y%n,x%n]*(1-fx)+tex[y%n,(x+1)%n]*fx)*(1-fy)+(tex[(y+1)%n,x%n]*(1-fx)+tex[(y+1)%n,(x+1)%n]*fx)*fy

def trilinear(levels,uv,lod):
    v=np.clip(lod,0,len(levels)-1);lo=np.floor(v).astype(np.int64);hi=np.minimum(lo+1,len(levels)-1);f=v-lo
    out=np.empty((*uv.shape[:-1],3),np.float32)
    for i in range(len(levels)):
        select=(lo==i)
        if not np.any(select):continue
        p=bilinear(levels[i],uv[select],levels[0].shape[0]);q=bilinear(levels[min(i+1,len(levels)-1)],uv[select],levels[0].shape[0])
        out[select]=p*(1-f[select,None])+q*f[select,None]
    return out

def principal(dx,dy):
    # texture-space covariance J J^T, exact eigenvalues and major axis
    a=dx[...,0]**2+dy[...,0]**2;b=dx[...,0]*dx[...,1]+dy[...,0]*dy[...,1];c=dx[...,1]**2+dy[...,1]**2
    gap=np.hypot(a-c,2*b);l1=(a+c+gap)*.5
    # Product of singular values equals abs(det J); avoids cancellation.
    det=dx[...,0]*dy[...,1]-dx[...,1]*dy[...,0]
    major=np.sqrt(np.maximum(l1,0));minor=np.abs(det)/np.maximum(major,1e-15)
    ang=.5*np.arctan2(2*b,a-c);direction=np.stack((np.cos(ang),np.sin(ang)),axis=-1)
    return major,minor,direction

def isotropic(levels,uv,dx,dy):
    major,_,_=principal(dx,dy);return trilinear(levels,uv,np.log2(np.maximum(major,1)))

def anisotropic(levels,uv,dx,dy,max_taps=8):
    if type(max_taps)!=int or not 1<=max_taps<=32:raise ValueError('tap bound')
    major,minor,axis=principal(dx,dy)
    # Bound aspect ratio instead of silently undersampling high anisotropy.
    effective=np.maximum.reduce((minor,np.ones_like(major),major/max_taps))
    count=np.minimum(max_taps,np.maximum(1,np.ceil(major/effective))).astype(int)
    # Rectangular line integral; variance of box base filter + line approximates
    # major footprint variance. This is not exact EWA or hardware AF.
    span=np.sqrt(np.maximum(major**2-effective**2,0));lod=np.log2(effective)
    out=np.zeros((*uv.shape[:-1],3),np.float32)
    for i in range(max_taps):
        sel=i<count
        if not np.any(sel):break
        p=uv[sel]+axis[sel]*span[sel,None]*((i+.5)/count[sel,None]-.5)
        out[sel]+=trilinear(levels,p,lod[sel])/count[sel,None]
    return out,count

def anisotropic_grouped(levels,uv,dx,dy,max_taps=8):
    """Same bounded line quadrature, reuse LOD decisions across all taps."""
    if type(max_taps)!=int or not 1<=max_taps<=32:raise ValueError('tap bound')
    major,minor,axis=principal(dx,dy)
    effective=np.maximum.reduce((minor,np.ones_like(major),major/max_taps))
    count=np.minimum(max_taps,np.maximum(1,np.ceil(major/effective))).astype(int)
    span=np.sqrt(np.maximum(major**2-effective**2,0))
    lod=np.clip(np.log2(effective),0,len(levels)-1);level=np.floor(lod).astype(int);frac=lod-level
    out=np.zeros((*uv.shape[:-1],3),np.float32);base=levels[0].shape[0]
    for j in range(len(levels)):
        sel=level==j
        if not np.any(sel):continue
        pos=uv[sel];line=axis[sel]*span[sel,None];n=count[sel];weight=frac[sel,None]
        acc=np.zeros((len(pos),3),np.float32)
        for i in range(max_taps):
            keep=i<n
            if not np.any(keep):break
            p=pos[keep]+line[keep]*((i+.5)/n[keep,None]-.5)
            a=bilinear(levels[j],p,base);b=bilinear(levels[min(j+1,len(levels)-1)],p,base)
            # Match previous function's explicit Float32 trilinear storage.
            c=(a*(1-weight[keep])+b*weight[keep]).astype(np.float32)
            acc[keep]+=c/n[keep,None]
        out[sel]=acc
    return out,count

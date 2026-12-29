"""Exact fractional rectangle averaging of already shaded texels (static, flat chart).
Not a general camera-space filter, motion reprojection, full BRDF or GPU implementation.
"""
import numpy as np

def unit(v):
    v=np.asarray(v,np.float64)
    if v.shape[-1:]!=(3,) or not np.isfinite(v).all():raise ValueError('invalid vectors')
    le=np.linalg.norm(v,axis=-1,keepdims=True)
    if np.any(le<1e-12):raise ValueError('zero vector')
    return v/le

def srgb_to_linear(c):
    a=np.asarray(c,np.float64)
    if not np.isfinite(a).all() or np.any((a<0)|(a>1)):raise ValueError('sRGB outside [0,1]')
    return np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)

def shade(n,r,color,l,v,f0=.04):
    """Single-scatter isotropic GGX direct-light diagnostic, unit incident radiance.

    Roughness input interpreted as perceptual r, alpha=r² (r>=0.03).
    Returns RGB total with a simple Lambertian base and spec-only fourth channel.
    No geometric masking across the normal map, shadowing or multi-scatter.
    """
    n=unit(n);l=unit(l);v=unit(v)
    if l.shape!=(3,) or v.shape!=(3,) or l[2]<=0 or v[2]<=0:raise ValueError('directions above base plane')
    r=np.asarray(r,float);color=np.asarray(color,float)
    if not np.isfinite(r).all() or np.any((r<.03)|(r>1)) or color.shape[-1:]!=(3,) or not np.isfinite(color).all() or np.any((color<0)|(color>1)) or not np.isfinite(f0) or not 0<=f0<1:raise ValueError('invalid material')
    h=unit(l+v)
    nl=np.clip(n@l,0.,1.);nv=np.clip(n@v,0.,1.);nh=np.clip(n@h,0.,1.)
    F=f0+(1-f0)*(1-np.clip(v@h,0.,1.))**5
    a2=r**4
    # GGX D stable when nh approaches one at tiny roughness.
    D=a2/(np.pi*((1-nh*nh)+nh*nh*a2)**2)
    GL=2*nl/(nl+np.sqrt(a2+(1-a2)*nl*nl))
    GVoNV=2/(nv+np.sqrt(a2+(1-a2)*nv*nv))
    spec=np.where((nl>0)&(nv>0)&(nh>0),.25*F*D*GL*GVoNV,0.)
    total=np.where((nv>0)[...,None],(1-f0)*color*nl[...,None]/np.pi,0.)+spec[...,None]
    return np.concatenate((total,spec[...,None]),axis=-1)

class SAT:
    def __init__(self,arr):
        a=np.asarray(arr,np.float64)
        if a.ndim==2:a=a[:,:,None]
        if a.ndim!=3 or min(a.shape)<1 or a.size>32_000_000 or not np.isfinite(a).all():raise ValueError('invalid array')
        self.h,self.w,self.c=a.shape
        self.s=np.zeros((self.h+1,self.w+1,self.c),np.float64)
        self.s[1:,1:]=np.cumsum(np.cumsum(a,axis=0),axis=1)
        if not np.isfinite(self.s).all():raise ValueError('overflow in prefix')
    def _integral(self,x,y):
        i=np.floor(x).astype(np.int64);j=np.floor(y).astype(np.int64)
        u=(x-i)[...,None];v=(y-j)[...,None]
        i1=np.minimum(i+1,self.w);j1=np.minimum(j+1,self.h)
        a=self.s[j,i];b=self.s[j,i1];c=self.s[j1,i];d=self.s[j1,i1]
        return (1-v)*((1-u)*a+u*b)+v*((1-u)*c+u*d)
    def mean(self,rect):
        q=np.asarray(rect,np.float64)
        if q.shape[-1:]!=(4,) or q.size>4_000_000 or not np.isfinite(q).all():raise ValueError('invalid rectangles')
        x0,y0,x1,y1=np.moveaxis(q,-1,0)
        w=x1-x0;h=y1-y0
        if np.any((x0<0)|(y0<0)|(x1>self.w)|(y1>self.h)|(w<.01)|(h<.01)):raise ValueError('out-of-bounds or tiny/negative rectangle')
        return (self._integral(x1,y1)-self._integral(x0,y1)-self._integral(x1,y0)+self._integral(x0,y0))/(w*h)[...,None]

def reference_mean(a,rect):
    """Independent clipped cell overlaps; small test oracle."""
    a=np.asarray(a,np.float64)
    if a.ndim==2:a=a[:,:,None]
    x0,y0,x1,y1=map(float,rect)
    if not (np.isfinite(rect).all() and 0<=x0<x1<=a.shape[1] and 0<=y0<y1<=a.shape[0]):raise ValueError('bad rectangle')
    xs=np.arange(int(np.floor(x0)),int(np.ceil(x1)));ys=np.arange(int(np.floor(y0)),int(np.ceil(y1)))
    wx=np.maximum(0,np.minimum(xs+1,x1)-np.maximum(xs,x0));wy=np.maximum(0,np.minimum(ys+1,y1)-np.maximum(ys,y0))
    return np.einsum('y,x,yxc->c',wy,wx,a[ys[0]:ys[-1]+1,xs[0]:xs[-1]+1])/(x1-x0)/(y1-y0)

def block_mean(a,block):
    """Exact aligned disjoint block averages, no full summed-area allocation."""
    a=np.asarray(a,np.float64)
    if a.ndim==2:a=a[:,:,None]
    if a.ndim!=3 or not isinstance(block,int) or isinstance(block,bool) or block<1 or a.shape[0]%block or a.shape[1]%block or not np.isfinite(a).all():raise ValueError('invalid aligned block grid')
    h,w,c=a.shape
    return a.reshape(h//block,block,w//block,block,c).mean(axis=(1,3))

def material_decode(normal,rough,color):
    normal=np.asarray(normal,float)/255.
    n=unit(normal*2-1)
    if np.any(n[...,2]<=0):raise ValueError('normal map extends outside upper hemisphere')
    r=np.maximum(np.asarray(rough,float)/255.,.03)
    c=srgb_to_linear(np.asarray(color,float)/255.)
    return n,r,c

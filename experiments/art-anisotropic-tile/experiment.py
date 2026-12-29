"""Perspective porcelain-inlay witness, controlled ray-plane texture sampling."""
from pathlib import Path
import json,time,math
import numpy as np
from PIL import Image
from filtering import *
out=Path('/tmp/wiel-anisotropic-tile-proof');out.mkdir(exist_ok=True)
N=1024
def make_tile():
    y,x=np.mgrid[0:N,0:N];u=(x+.5)/N;v=(y+.5)/N
    # Seamless original repeating 4×4 ornamental ceramic texture.
    X=(u*4)%1-.5;Y=(v*4)%1-.5;R=np.hypot(X,Y);A=np.arctan2(Y,X)
    grout=np.minimum(.5-np.abs(X),.5-np.abs(Y));edge=np.maximum(np.abs(X),np.abs(Y))
    rgb=np.broadcast_to([.055,.12,.165],(N,N,3)).copy()
    # Elaborate eight-fold inlay medallions, narrow ring and corner tesserae.
    gold=np.array([.54,.34,.14]);ivory=np.array([.72,.68,.53]);blue=np.array([.09,.27,.38])
    petal=.25+.075*np.cos(8*A)
    def paint(mask,c):
        nonlocal rgb
        m=np.clip(mask,0,1)[...,None];rgb=rgb*(1-m)+np.asarray(c)*m
    paint((.016-np.abs(R-petal))*170,gold)
    paint((.009-np.abs(R-(petal-.035)))*230,ivory)
    paint((.013-np.abs(R-.12))*190,blue)
    paint((.009-np.abs(R-.065))*220,gold)
    corner=np.minimum(np.hypot(abs(X)-.5,abs(Y)-.5),1)
    paint((.011-np.abs(corner-.16))*190,ivory)
    paint((.009-np.abs(edge-.445))*240,gold)
    # Fine repeating incised bands: these reveal the anisotropic blur.
    ring=(R>.32)&(R<.40)
    fine=.5+.5*np.cos(92*math.pi*X)*np.cos(92*math.pi*Y)
    paint(ring*(fine**3)*.9,gold)
    # Subtle physically-linked rough matte variation; same in all paths.
    rgb*= (1+.045*np.sin(2*math.pi*64*u)*np.sin(2*math.pi*76*v))[...,None]
    paint((.010-grout)*380,[.025,.032,.039])
    return np.clip(rgb,0,1).astype(np.float32)

def camera_map(W,H,shift):
    y,x=np.mgrid[0:H,0:W];x=x.astype(float)+.5;y=y.astype(float)+.5
    # camera looks down with low pitch, all rays hit planar floor.
    # Lens coordinate points along Z in local camera and world ground is y=0.
    F=H*.86;theta=math.radians(33);ct=math.cos(theta);st=math.sin(theta)
    def map_at(xx,yy):
        sx=(xx-W/2)/F;sy=(H/2-yy)/F
        den=st-sy*ct;zdir=ct+sy*st
        h=1.25;dist=h/den
        wx=dist*sx+shift;wz=dist*zdir
        # orthogonal texture rotation 18° relative to camera
        a=math.radians(18);U=(math.cos(a)*wx+math.sin(a)*wz)*N/.60;V=(-math.sin(a)*wx+math.cos(a)*wz)*N/.60
        return np.stack((U,V),-1),wx,wz
    uv,wx,wz=map_at(x,y);dx=(map_at(x+.5,y)[0]-map_at(x-.5,y)[0]);dy=(map_at(x,y+.5)[0]-map_at(x,y-.5)[0])
    return x,y,uv,dx,dy,wx,wz,map_at

def srgb(a):
    a=np.clip(a,0,1);return np.where(a<=.0031308,a*12.92,1.055*np.power(a,1/2.4)-.055)
def save(name,img):Image.fromarray(np.round(srgb(img)*255).astype('uint8')).save(out/name)

def run(W,H,shift,samples=12,save_index=None):
    xx,yy,uv,dx,dy,wx,wz,mapper=camera_map(W,H,shift)
    major,minor,_=principal(dx,dy);mask=(minor>=1)&(major/minor>2)&(major<120)
    # Smooth, fixed diffuse illumination and broad specular proxy. Both the
    # filters and independent projected-pixel quadrature use this exact
    # center lighting; this isolates texture filtering rather than lighting.
    lum=.68+.25*np.exp(-((wx+.75)**2+(wz-2.3)**2)/3.1)
    tint=np.array([1.0,.97,.92]);fog=np.clip((wz-7)/20,0,.38)[...,None]
    def shade(a):return a*lum[...,None]*tint*(1-fog)+fog*np.array([.075,.100,.122])
    times={}
    t=time.perf_counter();raw=isotropic(levels,uv,dx,dy);times['isotropic_s']=time.perf_counter()-t
    t=time.perf_counter();new,taps=anisotropic(levels,uv,dx,dy,8);times['anisotropic_s']=time.perf_counter()-t
    t=time.perf_counter();ref=np.zeros_like(raw)
    for j in range(samples):
        for i in range(samples):
            p=mapper(xx+(i+.5)/samples-.5,yy+(j+.5)/samples-.5)[0];ref+=bilinear(levels[0],p,N)/(samples*samples)
    times['reference_s']=time.perf_counter()-t
    a,b,c=map(shade,(raw,new,ref))
    def error(q):return float(np.mean((q[mask]-c[mask])**2))
    stats={**times,'samples':int(mask.sum()),'isotropic_mse':error(a),'anisotropic_mse':error(b),'median_aspect':float(np.median((major/minor)[mask])),'mean_taps':float(taps.mean()),'max_taps':int(taps.max())}
    if save_index is not None:
        for n,q in [('isotropic',a),('anisotropic',b),('reference',c)]:save(f'{n}-{save_index:02d}.png',q)
    return stats,(a,b,c,mask)
if __name__=='__main__':
    texture=make_tile();levels=mip_chain(texture);save('texture.png',texture)
    results=[];last=None;temporal=[]
    for i,shift in enumerate([0,.009,.018,.027,.036,.045]):
        st,arr=run(600,360,shift,12,i);results.append(st);print(i,st,flush=True)
        if last is not None:
            a,b,c,m=arr;la,lb,lc,lm=last;mask=m&lm
            temporal.append([float(np.mean(((a-la)-(c-lc))[mask]**2)),float(np.mean(((b-lb)-(c-lc))[mask]**2))])
        last=arr
    # Refinement of reference at 24x24, measured on the same projected scene.
    st,arr=run(300,180,.018,12);st2,fine=run(300,180,.018,24)
    ref_delta=float(np.mean((arr[2][arr[3]]-fine[2][arr[3]])**2))
    record={'frames':results,'temporal_delta_mse':temporal,'reference_refinement_mse':ref_delta,'texture_bytes':texture.nbytes,'mip_bytes':sum(m.nbytes for m in levels)}
    (out/'metrics.json').write_text(json.dumps(record,indent=2))

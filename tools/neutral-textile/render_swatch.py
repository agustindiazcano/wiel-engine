"""Controlled curved cloth optical specimen, aligned geometry normals.
Optional photographed diffuse map recolored to illustrative base, not measured BRDF.
"""
import numpy as np
from fabric_sheen import build_fabric_table,conservative_budget,charlie_ndf,layered_brdf
from PIL import Image,ImageDraw

def _normalize(x):return x/np.maximum(np.linalg.norm(x,axis=-1,keepdims=True),1e-15)
def _area_axis(x,m,axis):
 a=np.moveaxis(np.asarray(x,np.float64),axis,0);n=len(a)
 if m==n:return np.moveaxis(a,0,axis)
 edges=np.arange(m+1,dtype=np.float64)*n/m;edges[-1]=n;k=np.floor(edges).astype(int);f=edges-k
 prefix=np.concatenate((np.zeros((1,*a.shape[1:]),np.float64),np.cumsum(a,axis=0)),axis=0)
 integral=prefix[k]+f.reshape((-1,)+(1,)*(a.ndim-1))*a[np.minimum(k,n-1)]
 return np.moveaxis(np.diff(integral,axis=0)/(n/m),0,axis)
def _mips(x):
 base=np.asarray(x,np.float64);h,w=base.shape[:2];out=[base];level=1
 while out[-1].shape[0]>1 or out[-1].shape[1]>1:
  nh=max(1,h//(1<<level));nw=max(1,w//(1<<level));out.append(_area_axis(_area_axis(base,nw,1),nh,0));level+=1
 return out
def _sample(a,uv):
 h,w=a.shape[:2];x=(uv[...,0]%1)*w-.5;y=(uv[...,1]%1)*h-.5;ix=np.floor(x).astype(int);iy=np.floor(y).astype(int);fx=(x-ix)[...,None];fy=(y-iy)[...,None]
 return (1-fy)*((1-fx)*a[iy%h,ix%w]+fx*a[iy%h,(ix+1)%w])+fy*((1-fx)*a[(iy+1)%h,ix%w]+fx*a[(iy+1)%h,(ix+1)%w])
def _sample_mip(mips,uv,lod):
 l=np.clip(lod,0,len(mips)-1);a=np.floor(l).astype(int);b=np.minimum(a+1,len(mips)-1);f=l-a;q=np.zeros((*l.shape,mips[0].shape[-1]))
 for i,m in enumerate(mips):
  k=a==i
  if np.any(k):q[k]+=_sample(m,uv[k])*(1-f[k,None])
  k=b==i
  if np.any(k):q[k]+=_sample(m,uv[k])*f[k,None]
 return q
def _texture_rho(texture,base):
 p=np.asarray(texture,float)/255.;linear=np.where(p<=.04045,p/12.92,((p+.055)/1.055)**2.4);mu=linear.mean((0,1));base=np.asarray(base,float)
 if np.any(mu<=0):return np.broadcast_to(base,linear.shape).copy()
 mod=linear/mu;d=np.maximum(mod.max((0,1))-1,0);bound=np.full(3,np.inf);ok=(base>0)&(d>0);bound[ok]=(.98/base[ok]-1)/d[ok];beta=min(1.,float(bound.min()))
 return base*(1+beta*(mod-1))
def _cap(theta_deg,radius_deg,num):
 theta=np.deg2rad(theta_deg);radius=np.deg2rad(radius_deg);axis=np.array([np.sin(theta),0.,np.cos(theta)]);t=np.array([np.cos(theta),0.,-np.sin(theta)]);b=np.array([0.,1.,0.]);k=np.arange(num);z=1-(k+.5)/num*(1-np.cos(radius));phi=k*2*np.pi/((1+np.sqrt(5))/2)
 return z[:,None]*axis+np.sqrt(1-z*z)[:,None]*(np.cos(phi)[:,None]*t+np.sin(phi)[:,None]*b)
def render_swatch(table,*,width=320,height=240,radius=.18,physical_height=.32,repeat=(.2700788548673393,.27570000290870667),albedo=None,base=(.25,.20,.16),tint=(.35,.28,.20),roughness=.35,samples=64,angles=(20.,65.),disk_radius=12.):
 if not 1<=width<=1200 or not 1<=height<=1200 or not 1<=samples<=1024:raise ValueError('bounded specimen dimensions')
 x=(np.arange(width)+.5)/width*2.-1.;y=((np.arange(height)+.5)/height-.5)*physical_height;X,Y=np.meshgrid(x,y);Z=np.sqrt(np.maximum(1.-X*X,0.))
 g=np.stack((X,np.zeros_like(X),Z),-1);uv=np.stack((radius*np.arcsin(X)/repeat[0],Y/repeat[1]),-1)
 def lod(im):return np.log2(np.maximum(np.maximum(im.shape[1]*(2*radius/width)/(repeat[0]*Z),im.shape[0]*(physical_height/height)/repeat[1]),1.))
 rho=np.broadcast_to(np.asarray(base,float),g.shape).copy()
 if albedo is not None:rho=_sample_mip(_mips(_texture_rho(albedo,base)),uv,lod(albedo))
 n=g
 v=np.array([0.,0.,1.]);nv=np.maximum(n[...,2],0.);valid=nv>0.;Iv,Ev,Ebar=table.lookup(roughness,nv);sc=np.asarray(tint,float);Av=1.-Ev[...,None]*sc;Abar=1.-Ebar[...,None]*sc;result=[]
 for theta in angles:
  L0=np.zeros_like(n);L1=np.zeros_like(n)
  for l in _cap(theta,disk_radius,samples):
   mu=np.maximum(n@l,0.);ok=valid&((g@l)>0)&(mu>0);Il,El,_=table.lookup(roughness,mu);Al=1.-El[...,None]*sc;h=_normalize(l+v);nh=np.clip(n@h,0.,1.);den=4*(mu*Iv+nv*Il-mu*nv);f=np.divide(charlie_ndf(roughness,nh),den,out=np.zeros_like(den),where=ok&(den>0))
   L0+=rho/np.pi*(mu*ok)[...,None]/samples;L1+=(rho/np.pi*Al*Av/Abar+f[...,None]*sc)*(mu*ok)[...,None]/samples
  result.append((L0,L1))
 return result
def display(x,exposure=5.):
 q=np.maximum(x*exposure,0.);q=q/(1+q);q=np.where(q<=.0031308,12.92*q,1.055*q**(1/2.4)-.055);return np.uint8(np.clip(np.rint(q*255),0,255))
if __name__=='__main__':
 import argparse
 p=argparse.ArgumentParser();p.add_argument('out');p.add_argument('--albedo');p.add_argument('--width',type=int,default=480);p.add_argument('--height',type=int,default=360);p.add_argument('--samples',type=int,default=128);a=p.parse_args()
 tex=np.asarray(Image.open(a.albedo).convert('RGB')) if a.albedo else None
 r=render_swatch(conservative_budget(build_fabric_table()),width=a.width,height=a.height,albedo=tex,samples=a.samples)
 np.savez_compressed(a.out+'.npz',lambert_20=r[0][0],charlie_20=r[0][1],lambert_65=r[1][0],charlie_65=r[1][1])
 gap=12;title=28;im=Image.new('RGB',(2*a.width+3*gap,2*(a.height+title)+3*gap),(15,15,18));dr=ImageDraw.Draw(im)
 for j,(x,y) in enumerate(r):
  yy=gap+j*(a.height+title+gap)
  dr.text((gap,yy),f'Lambert / light {20 if j==0 else 65} deg',fill='white');dr.text((a.width+2*gap,yy),'Charlie sheen / same light',fill='white')
  im.paste(Image.fromarray(display(x)),(gap,yy+title));im.paste(Image.fromarray(display(y)),(a.width+2*gap,yy+title))
 im.save(a.out+'.png')

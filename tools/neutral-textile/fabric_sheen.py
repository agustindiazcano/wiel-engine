"""Reciprocal Charlie microfiber sheen for neutral decorative fabric.
Exact projected-area masking, no nonreciprocal terminator tweak. Artist tint,
not measured Fresnel or volumetric multiple scattering. Aligned normals only.
"""
from dataclasses import dataclass,field
from functools import lru_cache
from numbers import Integral
import numpy as np
RMIN=.1;RMAX=1.;TABLE_VERSION='neutral-charlie-projected-v1'
def _bounded(x,lo,hi,name):
 a=np.asarray(x,dtype=np.float64)
 if not np.isfinite(a).all() or (a<lo).any() or (a>hi).any():raise ValueError(f'{name} outside finite [{lo},{hi}]')
 return a
def _int(x,lo,hi,name):
 if isinstance(x,bool) or not isinstance(x,Integral) or not lo<=x<=hi:raise ValueError(f'invalid {name}')
 return int(x)
def _rough(r):
 a=_bounded(r,RMIN,RMAX,'roughness')
 if a.ndim:raise ValueError('scalar roughness required')
 return float(a)
@lru_cache(maxsize=8)
def _nodes(k):
 g,w=np.polynomial.legendre.leggauss(k);t=(g+1.)/2;w=w/2;t.setflags(write=False);w.setflags(write=False);return t,w
def _ndf(r,mu):return (2.+1./r)/(2.*np.pi)*np.maximum(1.-mu*mu,0.)**(.5/r)
def charlie_ndf(roughness,half_cosine):
 r,h=np.broadcast_arrays(_bounded(roughness,RMIN,RMAX,'roughness'),_bounded(half_cosine,0.,1.,'half cosine'))
 if not 1<=r.size<=4_000_000:raise ValueError('NDF work bound')
 return _ndf(r,h)
def projected_area(roughness,view_cosine,*,order=96):
 r=_rough(roughness);mu=_bounded(view_cosine,0.,1.,'view cosine');order=_int(order,16,512,'projected order')
 if mu.size<1 or mu.size*order>20_000_000:raise ValueError('projected area work bound')
 t,w=_nodes(order);v=mu[...,None];m0=np.sqrt(np.maximum(1.-v*v,0.));m=m0*np.sin(np.pi*t/2.);jac=m0*(np.pi/2.)*np.cos(np.pi*t/2.)
 a=v*m;b=m0*np.sqrt(np.maximum(1.-m*m,0.));ratio=np.divide(a,b,out=np.zeros_like(a),where=b>0);az=2.*(a*np.arccos(-np.clip(ratio,0.,1.))+np.sqrt(np.maximum(b*b-a*a,0.)))
 I=np.sum(_ndf(r,m)*az*jac*w,axis=-1)+mu**(3.+1./r)
 if not np.isfinite(I).all() or (I<=0).any() or np.any(I<mu-1e-10):raise RuntimeError('projected area failed')
 return I
def sheen_directional_albedo(roughness,view_cosine,*,order_mu=64,order_phi=128,projected_order=96):
 r=_rough(roughness);v0=_bounded(view_cosine,0.,1.,'view cosine');v=v0.reshape(-1);nm=_int(order_mu,16,512,'polar order');np_=_int(order_phi,32,1024,'azimuth order');po=_int(projected_order,16,512,'projected order')
 if not 1<=len(v)<=4096 or len(v)*nm*np_>200_000_000:raise ValueError('sheen albedo work bound')
 x,w=_nodes(nm);mu=np.sin(np.pi*x/2.)**2;wm=w*(np.pi/2.)*np.sin(np.pi*x);u,wp=_nodes(np_);cp=np.cos(np.pi*u);wp=wp*2.*np.pi
 Il=projected_area(r,mu,order=po)[None,:,None];l=mu[None,:,None];sl=np.sqrt(1.-l*l);out=np.empty(len(v))
 for k in range(0,len(v),24):
  vv=v[k:k+24,None,None];Iv=projected_area(r,v[k:k+24],order=po)[:,None,None];sv=np.sqrt(1.-vv*vv);dot=vv*l+sv*sl*cp[None,None,:];vh=np.sqrt(np.maximum((1.+dot)*.5,1e-30));nh=np.clip((vv+l)/(2.*vh),0.,1.)
  fmu=_ndf(r,nh)/(4.*(Iv+vv*Il/l-vv));out[k:k+24]=np.sum(fmu*wm[None,:,None]*wp[None,None,:],axis=(1,2))
 out[v==0]=1.
 if not np.isfinite(out).all() or (out<0).any() or (out>1.+1e-6).any():raise RuntimeError('sheen albedo failed physical bounds')
 return np.minimum(out,1.).reshape(v0.shape)
def _cosine_average(u,a):
 lo=u[:-1];d=np.diff(u);q=a[...,:-1];r=a[...,1:];return np.sum(2.*d*(lo*(q+r)*.5+d*(q/6.+r/3.)),axis=-1)
@dataclass(frozen=True)
class FabricTable:
 roughness:np.ndarray
 mu:np.ndarray
 projected:np.ndarray
 specular:np.ndarray
 specular_average:np.ndarray=field(init=False)
 def __post_init__(self):
  r=np.array(self.roughness,dtype=float,copy=True);u=np.array(self.mu,dtype=float,copy=True);p=np.array(self.projected,dtype=float,copy=True);e=np.array(self.specular,dtype=float,copy=True)
  if r.ndim!=1 or u.ndim!=1 or not 2<=len(r)<=129 or not 2<=len(u)<=257 or p.shape!=(len(r),len(u)) or e.shape!=p.shape:raise ValueError('table dimensions')
  _bounded(r,RMIN,RMAX,'roughness axis');_bounded(u,0.,1.,'cosine axis');_bounded(e,0.,1.,'specular albedo')
  if (np.diff(r)<=0).any() or u[0]!=0 or u[-1]!=1 or (np.diff(u)<=0).any() or not np.isfinite(p).all() or (p<=0).any() or np.any(p>(2.+1./r)[:,None]) or np.any(p<u[None,:]-1e-10) or not np.allclose(p[:,-1],1.,atol=1e-10,rtol=0) or not np.array_equal(e[:,0],np.ones(len(r))):raise ValueError('nonphysical table')
  avg=_cosine_average(u,e)
  if (avg<0).any() or (avg>=1).any():raise ValueError('invalid cosine average')
  for x in (r,u,p,e,avg):x.setflags(write=False)
  for n,x in zip(('roughness','mu','projected','specular','specular_average'),(r,u,p,e,avg)):object.__setattr__(self,n,x)
 def lookup(self,roughness,mu):
  r=_bounded(roughness,self.roughness[0],self.roughness[-1],'table roughness');u=_bounded(mu,0.,1.,'cosine');r,u=np.broadcast_arrays(r,u)
  if not 1<=r.size<=4_000_000:raise ValueError('lookup work bound')
  i=np.clip(np.searchsorted(self.roughness,r,side='right')-1,0,len(self.roughness)-2);j=np.clip(np.searchsorted(self.mu,u,side='right')-1,0,len(self.mu)-2)
  tr=(r-self.roughness[i])/(self.roughness[i+1]-self.roughness[i]);tu=(u-self.mu[j])/(self.mu[j+1]-self.mu[j])
  def interp(a):return (1-tr)*((1-tu)*a[i,j]+tu*a[i,j+1])+tr*((1-tu)*a[i+1,j]+tu*a[i+1,j+1])
  return interp(self.projected),interp(self.specular),(1-tr)*self.specular_average[i]+tr*self.specular_average[i+1]
def build_fabric_table(*,rough_nodes=65,view_nodes=193,order_mu=64,order_phi=128,projected_order=96):
 nr=_int(rough_nodes,2,129,'rough nodes');nv=_int(view_nodes,2,257,'view nodes');nm=_int(order_mu,16,512,'polar order');np_=_int(order_phi,32,1024,'azimuth order');po=_int(projected_order,16,512,'projected order')
 if nr*nv*nm*np_>600_000_000:raise ValueError('table work bound')
 r=RMIN+(RMAX-RMIN)*np.linspace(0.,1.,nr)**2;r[-1]=RMAX;u=np.linspace(0.,1.,nv)**2;p=np.stack([projected_area(x,u,order=po) for x in r]);e=np.stack([sheen_directional_albedo(x,u,order_mu=nm,order_phi=np_,projected_order=po) for x in r]);return FabricTable(r,u,p,e)
def sheen_brdf(roughness,mu_l,mu_v,cos_azimuth,*,table=None):
 r=_bounded(roughness,RMIN,RMAX,'roughness');l=_bounded(mu_l,0.,1.,'light cosine');v=_bounded(mu_v,0.,1.,'view cosine');c=_bounded(cos_azimuth,-1.,1.,'azimuth cosine');r,l,v,c=np.broadcast_arrays(r,l,v,c)
 if not 1<=r.size<=4_000_000:raise ValueError('BRDF evaluation work bound')
 if np.any((l==0)&(v==0)):raise ValueError('undefined both-grazing BRDF')
 if table is None:
  if r.size>1 and not np.all(r==r.flat[0]):raise ValueError('varying roughness requires table')
  Il=projected_area(float(r.flat[0]),l);Iv=projected_area(float(r.flat[0]),v)
 else:
  if not isinstance(table,FabricTable):raise ValueError('validated FabricTable required')
  Il,_,_=table.lookup(r,l);Iv,_,_=table.lookup(r,v)
 dot=l*v+np.sqrt(np.maximum(1.-l*l,0.))*np.sqrt(np.maximum(1.-v*v,0.))*c;vh=np.sqrt(np.maximum((1.+dot)*.5,1e-30));nh=np.clip((l+v)/(2.*vh),0.,1.);den=4.*(l*Iv+v*Il-l*v);f=_ndf(r,nh)/den
 if not np.isfinite(f).all() or (f<0).any():raise RuntimeError('invalid sheen BRDF')
 return f
def conservative_budget(table,margin=1e-4):
 """Numerical upper-budget view, not physical E; validated heldout margin."""
 if not isinstance(table,FabricTable):raise ValueError('validated FabricTable required')
 m=float(_bounded(margin,0.,.01,'numerical budget margin'));return FabricTable(table.roughness,table.mu,table.projected,np.minimum(1.,table.specular+m))
def layered_brdf(roughness,mu_l,mu_v,cos_azimuth,rho,sheen_color,table):
 base=_bounded(rho,0.,1.,'base reflectance');s=_bounded(sheen_color,0.,1.,'sheen tint')
 if base.ndim<1 or s.ndim<1 or base.shape[-1]!=3 or s.shape[-1]!=3:raise ValueError('RGB required')
 r,l,v,c=np.broadcast_arrays(roughness,mu_l,mu_v,cos_azimuth)
 if not 1<=r.size<=4_000_000:raise ValueError('layered BRDF work bound')
 base=np.broadcast_to(base,r.shape+(3,));s=np.broadcast_to(s,r.shape+(3,))
 f=sheen_brdf(r,l,v,c,table=table);_,El,Ebar=table.lookup(r,l);_,Ev,_=table.lookup(r,v);Al=1.-El[...,None]*s;Av=1.-Ev[...,None]*s;Abar=1.-Ebar[...,None]*s
 if not np.isfinite(Abar).all() or (Abar<=0).any():raise ValueError('invalid diffuse complement')
 result=base/np.pi*Al*Av/Abar+f[...,None]*s
 if not np.isfinite(result).all() or (result<0).any():raise RuntimeError('invalid layered response')
 return result
def save_table(table,destination):
 if not isinstance(table,FabricTable):raise ValueError('expected FabricTable')
 np.savez_compressed(destination,version=np.array(TABLE_VERSION),roughness=table.roughness,mu=table.mu,projected=table.projected,specular=table.specular,specular_average=table.specular_average)
def load_table(source):
 """Load trusted, locally generated NPZ data; not an adversarial-file parser."""
 with np.load(source,allow_pickle=False) as z:
  if str(z['version'].item())!=TABLE_VERSION:raise ValueError('incompatible sheen model')
  t=FabricTable(z['roughness'],z['mu'],z['projected'],z['specular']);a=np.asarray(z['specular_average'])
  if a.shape!=t.specular_average.shape or not np.allclose(a,t.specular_average,rtol=1e-13,atol=1e-15):raise ValueError('inconsistent sheen cosine integral')
 return t
def main():
 import argparse
 from pathlib import Path
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('output',type=Path);p.add_argument('--rough-nodes',type=int,default=65);p.add_argument('--view-nodes',type=int,default=193);p.add_argument('--order-mu',type=int,default=64);p.add_argument('--order-phi',type=int,default=128);p.add_argument('--projected-order',type=int,default=96);a=p.parse_args()
 if a.output.suffix!='.npz':raise ValueError('output must end in .npz')
 t=build_fabric_table(rough_nodes=a.rough_nodes,view_nodes=a.view_nodes,order_mu=a.order_mu,order_phi=a.order_phi,projected_order=a.projected_order);save_table(t,a.output);print(f'saved {t.specular.shape}, E range [{t.specular.min():.9g},{t.specular.max():.9g}]')
if __name__=='__main__':main()

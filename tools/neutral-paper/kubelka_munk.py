"""Finite diffuse two-flux slab, stable forward, stacking and inverse.
No directional scattering, no boundary Fresnel, not a full BRDF.
"""
import math
import numpy as np
from collections import namedtuple
Layer=namedtuple('Layer','front back transmit')
def slab(k,s,d):
 a=tuple(np.asarray(x,float) for x in (k,s,d))
 if math.prod(np.broadcast_shapes(*(x.shape for x in a)))>4e6 or any(not np.isfinite(x).all() or np.any(x<0) or np.any(x>1e6) for x in a):raise ValueError('invalid K,S,d')
 k,s,d=np.broadcast_arrays(*a);z=np.sqrt(k)*np.sqrt(k+2*s)*d
 h=np.ones_like(z);np.divide(np.tanh(z),z,out=h,where=z!=0);h*=d
 e=np.exp(-z);den=1+(k+s)*h
 r=s*h/den;t=2*e/(1+e*e)/den
 a=(np.expm1(-z)**2/(1+e*e)+k*h)/den
 return r,t,a
def layer(k,s,d):
 r,t,_=slab(k,s,d);return Layer(r,r,t)
def _layer(x):
 a=tuple(np.asarray(v,np.float64) for v in x)
 if len(a)!=3 or math.prod(np.broadcast_shapes(*(v.shape for v in a)))>4e6:raise ValueError('invalid layer shape')
 if any(not np.isfinite(v).all() or np.any(v<0) or np.any(v>1) for v in a):raise ValueError('invalid layer flux')
 f,b,t=np.broadcast_arrays(*a)
 if np.any(f+t>1+1e-13) or np.any(b+t>1+1e-13):raise ValueError('nonpassive layer')
 return Layer(f,b,t)
def add(a,b):
 a,b=_layer(a),_layer(b)
 if math.prod(np.broadcast_shapes(*(x.shape for x in (*a,*b))))>4e6:raise ValueError('composition too large')
 den=1-a.back*b.front
 if np.any(den<=0):raise ValueError('singular perfectly reflecting cavity')
 af=a.front+a.transmit**2*b.front/den;bb=b.back+b.transmit**2*a.back/den;t=a.transmit*b.transmit/den
 if np.any(af>1+1e-13) or np.any(bb>1+1e-13) or np.any(t>1+1e-13):raise ValueError('nonpassive composition')
 return _layer(Layer(np.minimum(af,1),np.minimum(bb,1),np.minimum(t,1)))
def inverse(r,t,d):
 a=tuple(np.asarray(x,float) for x in (r,t,d))
 if math.prod(np.broadcast_shapes(*(x.shape for x in a)))>4e6 or any(not np.isfinite(x).all() for x in a):raise ValueError('invalid inverse input')
 r,t,d=np.broadcast_arrays(*a)
 if np.any(r<0) or np.any(t<1e-12) or np.any(t>1) or np.any(r+t>1+2e-14) or np.any(d<1e-8) or np.any(d>1e6):raise ValueError('inverse outside measurable/passive policy')
 A=np.maximum(0,1-r-t);z=2*np.arcsinh(np.sqrt(A*(A+2*r)/(4*t)))
 c=np.ones_like(z);np.divide(np.sinh(z),z,out=c,where=z!=0)
 factor=1/(t*d*c);s=r*factor;k=A*(1-r+t)*.5*factor
 return k,s

"""Common tangent-plane slope Gaussian density mixture; not a complete BRDF."""
import numpy as np,math

def checked(weights,means,C):
 w,m,C=map(lambda x:np.asarray(x,dtype=float),(weights,means,C))
 if w.ndim!=1 or not 1<=len(w)<=128 or m.shape!=(len(w),2) or C.shape!=(len(w),2,2) or not all(np.isfinite(v).all() for v in (w,m,C)) or np.any(w<0) or abs(w.sum()-1)>1e-12 or np.max(abs(m))>100 or np.max(abs(C))>1e4 or not np.allclose(C,C.swapaxes(-1,-2),rtol=1e-12,atol=1e-14):raise ValueError('invalid mixture')
 C=(C+C.swapaxes(-1,-2))/2
 eig=np.linalg.eigvalsh(C)
 if np.any(eig<=1e-16) or np.any(eig[:,1]/eig[:,0]>1e12):raise ValueError('non-SPD or ill-conditioned slope density')
 return w,m,C

def moment_fit(weights,means,C):
 w,m,C=checked(weights,means,C)
 mu=w@m;dm=m-mu
 cov=np.einsum('i,ijk->jk',w,C+dm[:,:,None]*dm[:,None,:])
 return mu,cov

def prepare(w,m,C):
 w,m,C=checked(w,m,C)
 P=np.linalg.inv(C);norm=w/(2*np.pi*np.sqrt(np.linalg.det(C)))
 if not np.isfinite(P).all() or not np.isfinite(norm).all():raise ValueError('invalid density')
 return m,P,norm

def pdf(prep,s):
 m,P,norm=prep;s=np.asarray(s,dtype=float)
 if s.shape[-1:]!=(2,) or not np.isfinite(s).all() or np.max(abs(s),initial=0)>1e6 or math.prod(s.shape[:-1])*len(m)>2_000_000:raise ValueError('invalid query')
 q=s[...,None,:]-m
 return np.sum(np.exp(-.5*np.einsum('...ki,kij,...kj->...k',q,P,q))*norm,axis=-1)

def ndf(prep,s):
 s=np.asarray(s,float);return pdf(prep,s)*(1+np.sum(s*s,axis=-1))**2

def exact_gauss(gmu,gC,bmu,bC):return np.asarray(gmu)+bmu,np.asarray(gC)+bC

"""Stable two-flux Kubelka–Munk slab with non-reflecting boundaries."""
import math

def slab(k,s,d):
    if not all(math.isfinite(v) and v>=0 for v in (k,s,d)): raise ValueError("finite nonnegative inputs required")
    if any(v>1e12 or (0<v<1e-12) for v in (k,s,d)): raise ValueError("outside supported numerical range")
    if d==0: return 0.,1.
    if s==0: return 0.,math.exp(-k*d)
    if k==0: return s*d/(1+s*d),1/(1+s*d)
    gamma=math.sqrt(k)*math.sqrt(k+2*s)
    x=gamma*d
    e=math.exp(-x)
    m=-math.expm1(-2*x)
    den=2*gamma+(k+s-gamma)*m
    return s*m/den,2*gamma*e/den

def combine(a,b):
    r,t=a; q,u=b
    den=1-r*q
    return r+t*t*q/den,t*u/den

def repeated(k,s,d,n):
    # Identical matched symmetric layers, so adding doubles exactly.
    if not isinstance(n,int) or isinstance(n,bool) or n<1 or n&(n-1): raise ValueError("power of two")
    a=slab(k,s,d/n)
    while n>1:
        a=combine(a,a); n//=2
    return a

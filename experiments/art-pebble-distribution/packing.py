"""Uniform candidate dart placement with variable radii and exact gap checks."""
from dataclasses import dataclass
import math, random

@dataclass(frozen=True)
class Disk:
    x:float
    y:float
    radius:float

def validate(radii,width,height,gap,tries):
    if not all(math.isfinite(v) and v>0 for v in (width,height)) or not math.isfinite(gap) or gap<0 or type(tries)!=int or tries<1:raise ValueError("invalid bounds or budget")
    if not radii or any(not math.isfinite(r) or r<=0 or 2*r>min(width,height) for r in radii):raise ValueError("invalid radius")
def iid(radii,width,height,seed):
    radii=tuple(radii);validate(radii,width,height,0,1);rng=random.Random(seed);return tuple(Disk(rng.uniform(r,width-r),rng.uniform(r,height-r),r) for r in radii)
def pack(radii,width,height,gap,seed,tries=5000,grid=True):
    """Identical ordered proposals and exact pair predicate for grid vs linear.
    Cell size is the maximum pair exclusion radius, so a 3×3 neighborhood
    cannot omit an overlapping bounding disk. No maximality or blue-noise
    spectrum is guaranteed. Fail on exhausted finite candidate budget.
    """
    radii=tuple(radii);validate(radii,width,height,gap,tries);cell=2*max(radii)+gap
    rng=random.Random(seed);bins={};out=[];checks=proposals=0
    for r in radii:
        for _ in range(tries):
            p=Disk(rng.uniform(r,width-r),rng.uniform(r,height-r),r);proposals+=1;cx=math.floor(p.x/cell);cy=math.floor(p.y/cell)
            neighbors=(q for i in range(cx-1,cx+2) for j in range(cy-1,cy+2) for q in bins.get((i,j),())) if grid else iter(out)
            ok=True
            for q in neighbors:
                checks+=1
                if (p.x-q.x)**2+(p.y-q.y)**2 < (p.radius+q.radius+gap)**2:ok=False;break
            if ok:
                out.append(p)
                if grid:bins.setdefault((cx,cy),[]).append(p)
                break
        else:raise ValueError("packing proposal budget exhausted")
    return tuple(out),{'proposals':proposals,'distance_checks':checks}

"""Equal-area spherical cap placement for independent decorative sculpture."""
import math
import random
import time
import statistics
import json
from collections import defaultdict

GOLDEN = math.pi * (3 - math.sqrt(5))

def cap_points(n, radius=1.5, theta=math.radians(55), seed=18, mode="spiral"):
    if not 2 <= n <= 50000 or not 0 < theta < math.pi / 2 or radius <= 0:
        raise ValueError("invalid cap")
    if mode not in ("spiral", "random", "projected"):
        raise ValueError("invalid mode")
    rng = random.Random(seed)
    shift=rng.random()*2*math.pi
    start=1-math.cos(theta)
    pts=[]
    for i in range(n):
        q=(i+.5)/n
        a=shift+i*GOLDEN
        if mode=="random":
            q=rng.random(); a=rng.random()*2*math.pi
        z=1-start*q
        if mode=="projected":
            z=math.sqrt(1-q*math.sin(theta)**2)
        r=math.sqrt(max(0,1-z*z))
        pts.append((radius*r*math.cos(a), radius*r*math.sin(a), radius*z))
    return pts

def brute_pairs(points, cutoff):
    cut2=cutoff**2
    return [(i,j) for i,p in enumerate(points) for j in range(i+1,len(points))
            if sum((a-b)**2 for a,b in zip(p,points[j])) < cut2]

def hash_pairs(points, cutoff):
    """Exact strict-distance query. One cell per cutoff; 27-cell neighborhood."""
    if not math.isfinite(cutoff) or cutoff <= 0:
        raise ValueError("invalid cutoff")
    grid=defaultdict(list); result=[]; cut2=cutoff**2
    for i,p in enumerate(points):
        x,y,z=(math.floor(v/cutoff) for v in p)
        for dx in (-1,0,1):
            for dy in (-1,0,1):
                for dz in (-1,0,1):
                    for j in grid.get((x+dx,y+dy,z+dz),()):
                        if sum((a-b)**2 for a,b in zip(p,points[j])) < cut2:
                            result.append((j,i))
        grid[x,y,z].append(i)
    return result

def metrics():
    n=900; cutoff=.064
    out={}
    for mode in ("random","projected","spiral"):
        pts=cap_points(n,mode=mode)
        t=[]; g=[]
        for _ in range(3):
            s=time.perf_counter(); b=brute_pairs(pts,cutoff); t.append(time.perf_counter()-s)
            s=time.perf_counter(); a=hash_pairs(pts,cutoff); g.append(time.perf_counter()-s)
            assert sorted(a)==b
        # Uniform actual surface-area quartiles, not projected radial quartiles.
        bands=[0]*4
        for p in pts:
            q=(1-p[2]/1.5)/(1-math.cos(math.radians(55)))
            bands[min(3,int(4*q))]+=1
        out[mode]={"pairs_under_64mm":len(a),"in_contact":len(set(i for pair in a for i in pair)),
                   "equal_area_quartiles":bands,"brute_median_s":statistics.median(t),
                   "hash_median_s":statistics.median(g)}
    return out

if __name__=="__main__":
    print(json.dumps(metrics(),indent=2))

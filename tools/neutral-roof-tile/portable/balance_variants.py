"""Deterministic histogram-preserving anti-repetition for decorative repeated assets.
A proximity graph uses local layout coordinates; swapping only within each
family preserves both stored mesh prototypes and the original color counts.
No geometry/collision guarantee, no renderer/runtime changes.
"""
import json, math, random, sys
from pathlib import Path
from collections import Counter

def solve_graph(colors, families, edges, steps=30_000, seed=20261227):
    """Minimize weighted exact repeats by swapping variants within families."""
    colors=list(colors);families=list(families);edges=list(edges)
    if len(colors)!=len(families) or not colors or not all(isinstance(f,str) for f in families) or not all(isinstance(c,(int,str)) and not isinstance(c,bool) for c in colors) or isinstance(steps,bool) or not isinstance(steps,int) or steps<0:
        raise ValueError("invalid variant graph inputs")
    n=len(colors);near=[[] for _ in colors];seen=set()
    for a,b,w in edges:
        if not all(isinstance(i,int) and not isinstance(i,bool) and 0<=i<n for i in (a,b)) or a==b or not isinstance(w,(int,float)) or isinstance(w,bool) or not math.isfinite(w) or w<=0 or tuple(sorted((a,b))) in seen:
            raise ValueError("invalid or duplicate weighted edge")
        seen.add(tuple(sorted((a,b))));near[a].append((b,w));near[b].append((a,w))
    def score(c):
        return sum(w for a,b,w in edges if c[a]==c[b])
    rng=random.Random(seed);best=colors.copy();bestscore=score(best);current=bestscore
    byfam=[[i for i,f in enumerate(families) if f==family] for family in sorted(set(families))]
    byfam=[xs for xs in byfam if len(xs)>=2]
    if not byfam:return best
    for t in range(steps):
        a,b=rng.sample(rng.choice(byfam),2)
        if colors[a]==colors[b]:continue
        old=sum(w for j,w in near[a] if j!=b and colors[j]==colors[a])+sum(w for j,w in near[b] if j!=a and colors[j]==colors[b])
        new=sum(w for j,w in near[a] if j!=b and colors[j]==colors[b])+sum(w for j,w in near[b] if j!=a and colors[j]==colors[a])
        d=new-old;temp=6*(.06/6)**(t/max(1,steps-1))
        if d<=0 or rng.random()<math.exp(-d/temp):
            colors[a],colors[b]=colors[b],colors[a];current+=d
            if current<bestscore:best=colors.copy();bestscore=current
    assert math.isclose(score(best),bestscore,rel_tol=1e-10,abs_tol=1e-10)
    return best

def solve(placements,steps=30_000,seed=20261227):
    pts=[];families=[];colors=[]
    for p in placements:
        family,row,col=p['name'].split('-')
        # Channel and cap interleave across the roof.
        pts.append((int(row),2*int(col)+(family=='cap')))
        families.append(family);colors.append(int(p['prototype'].rsplit('-',1)[-1]))
    edges=[]
    for a,(y,x) in enumerate(pts):
        for b,(yy,xx) in enumerate(pts[:a]):
            da,db=abs(y-yy),abs(x-xx)
            # Penalize exact duplicate photographic detail strongest in
            # direct or diagonal adjacent visible caps, then nearest
            # other-family neighbors, then medium-range repeated patterns.
            w=0
            if da==1 and db<=2:w=12 if families[a]==families[b] else 6
            elif da==0 and 0<db<=2:w=12 if db==2 else 6
            elif da<=2 and db<=4:w=1
            if w:
                edges.append((a,b,w))
    def metric(c):
        return {'weighted_repeats':sum(w for a,b,w in edges if c[a]==c[b]),'direct_same_family_repeats':sum(w==12 and c[a]==c[b] for a,b,w in edges),'direct_total_repeats':sum(w>=6 and c[a]==c[b] for a,b,w in edges),'direct_edges':sum(w>=6 for a,b,w in edges)}
    initial=metric(colors);best=solve_graph(colors,families,edges,steps,seed)
    orig=Counter(p['prototype'] for p in placements)
    out=[dict(p,prototype=f'{f}-{c}') for p,f,c in zip(placements,families,best)]
    assert Counter(p['prototype'] for p in out)==orig
    assert all({k:v for k,v in a.items() if k!='prototype'}=={k:v for k,v in b.items() if k!='prototype'} for a,b in zip(placements,out))
    return out,{'baseline':initial,'balanced':metric(best),'seed':seed,'steps':steps,'histogram_preserved':True,'all_placements_preserved':True}
if __name__=='__main__':
    src,dst=map(Path,sys.argv[1:3]);r=json.loads(src.read_text());r['placements'],m=solve(r['placements']);dst.write_text(json.dumps(r,indent=2));print(json.dumps(m,indent=2))

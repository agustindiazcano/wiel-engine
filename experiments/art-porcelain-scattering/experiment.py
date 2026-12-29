import json,random,time,statistics
from slab import slab,repeated
rng=random.Random(55)
cases=[(rng.uniform(10,160),rng.uniform(200,1100),rng.uniform(.001,.008)) for _ in range(8192)]
a=[slab(*p) for p in cases]
b=[repeated(*p,1024) for p in cases]
def timeit(fun):
 times=[]
 for _ in range(5):
  t=time.perf_counter(); [fun(*p) for p in cases]; times.append(time.perf_counter()-t)
 return statistics.median(times)
m={'heldout':len(a),'max_abs_change':max(abs(x-y) for u,v in zip(a,b) for x,y in zip(u,v)),
 'closed_s':timeit(slab),'adding_s':timeit(lambda *p:repeated(*p,1024)),
 'thickness_mm':[1,2,3,5,8],'cases':[{'K':k,'S':s,'rta':[[d,*slab(k,s,d*.001),1-sum(slab(k,s,d*.001))] for d in [1,2,3,5,8]]} for k,s in [(30,500),(60,650),(100,800)]]}
print(json.dumps(m,indent=2))

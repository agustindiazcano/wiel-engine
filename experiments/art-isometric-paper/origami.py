"""Original educational paper-art mesh: periodic rigid parallelogram facets.
A geometric illustration only, not fabrication, mechanical load, or structural design.
"""
import math,time,statistics,json,tracemalloc

def vertices(nx,ny,a=.22,b=.3,angle_deg=60,fold_deg=40,mode='rigid'):
    if type(nx) is not int or type(ny) is not int or any(isinstance(x,bool) or not isinstance(x,(float,int)) or not math.isfinite(x) for x in (a,b,angle_deg,fold_deg)):
        raise ValueError('invalid art parameters')
    if not (2<=nx<=512 and 2<=ny<=512 and 0<a<=10 and 0<b<=10 and 20<=angle_deg<=85 and 0<=fold_deg<angle_deg-1):
        raise ValueError('invalid art tessellation')
    if mode not in ('rigid','height-only','flat'):raise ValueError('mode')
    gamma=math.radians(angle_deg);theta=0. if mode=='flat' else math.radians(fold_deg)
    h=a*math.sin(theta)
    if mode=='height-only':
        u=a; s=b*math.cos(gamma);v=b*math.sin(gamma)
    else:
        u=a*math.cos(theta);s=b*math.cos(gamma)/math.cos(theta);v=math.sqrt(b*b-s*s)
    return [(i*u+(j%2)*s,j*v,(i%2)*h) for j in range(ny+1) for i in range(nx+1)]

def mesh(nx,ny,**kwargs):
    p=vertices(nx,ny,**kwargs)
    f=[(j*(nx+1)+i,j*(nx+1)+i+1,(j+1)*(nx+1)+i+1,(j+1)*(nx+1)+i) for j in range(ny) for i in range(nx)]
    return p,f

def diff(p,q):return tuple(a-b for a,b in zip(p,q))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def area(p,f):
    a,b,c,d=(p[i] for i in f)
    return math.sqrt(sum(x*x for x in cross(diff(b,a),diff(d,a))))
def distances(p,f):
    a,b,c,d=(p[i] for i in f)
    return [math.dist(x,y) for x,y in ((a,b),(b,c),(c,d),(d,a),(a,c),(b,d))]
def fidelity(nx=12,ny=10,**kwargs):
    p,fs=mesh(nx,ny,mode='flat',**kwargs);result={}
    for mode in ('height-only','rigid'):
        q,ff=mesh(nx,ny,mode=mode,**kwargs)
        errors=[];areas=[]
        for f in fs:
            errors.extend(abs(x/y-1) for x,y in zip(distances(q,f),distances(p,f)))
            areas.append(area(q,f)/area(p,f)-1)
        result[mode]={'max_distance_relative_error':max(errors),'max_area_relative_error':max(abs(x) for x in areas),
                      'mean_area_relative_error':sum(areas)/len(areas),'vertices':len(q),'quads':len(fs)}
    return result

def bench(nx=160,ny=120):
    def realized():
        p=vertices(nx,ny)
        # Explicit independent face-corner positions (no shared indexing).
        return [tuple(tuple(float(x) for x in p[k]) for k in (j*(nx+1)+i,j*(nx+1)+i+1,(j+1)*(nx+1)+i+1,(j+1)*(nx+1)+i)) for j in range(ny) for i in range(nx)]
    def indexed():return mesh(nx,ny)
    p,fs=indexed();r=realized();assert all(tuple(p[k] for k in f)==q for f,q in zip(fs,r))
    result={}
    for name,fn in (('realized',realized),('indexed',indexed)):
        times=[]
        for _ in range(5):
            t=time.perf_counter();q=fn();times.append(time.perf_counter()-t);del q
        tracemalloc.start();q=fn();peak=tracemalloc.get_traced_memory()[1];tracemalloc.stop();del q
        result[name]={'median_s':statistics.median(times),'traced_peak_bytes':peak}
    result['faces']=nx*ny;result['shared_vertices']=len(p);result['duplicated_positions']=4*len(fs)
    return result
if __name__=='__main__':print(json.dumps({'fidelity':fidelity(),'benchmark':bench()},indent=2))

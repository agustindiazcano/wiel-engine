"""Standalone decorative grooved-metal optical study, no engine dependency."""
import numpy as np
import time, json, sys
from pathlib import Path


def array_factor(q,n=12):
    # Remove the integral part before evaluating; at integral orders the limit is 1.
    r=q-np.rint(q)
    return (np.sinc(n*r)/np.sinc(r))**2

def direct(q,n=12):
    a=np.exp(2j*np.pi*q[...,None]*np.arange(n)).mean(axis=-1)
    return abs(a)**2

def cie(w):
    # Wyman/Sloan/Shirley 2013, asymmetric Gaussian fit
    def g(mu,a,b):
        x=(w-mu)*np.where(w<mu,a,b)
        return np.exp(-.5*x*x)
    return np.stack([.362*g(442,.0624,.0374)+1.056*g(599.8,.0264,.0323)-.065*g(501.1,.049,.0382),
                     .821*g(568.8,.0213,.0247)+.286*g(530.9,.0613,.0322),
                     1.217*g(437,.0845,.0278)+.681*g(459,.0385,.0725)],axis=-1)
XYZ_RGB=np.array([[3.2404542,-1.5371385,-.4985314],[-.969266,1.8760108,.041556],[.0556434,-.2040259,1.0572252]])
Y=np.array([.2126729,.7151522,.072175])
def spectrum(path, bins=81,n=12):
    w=np.linspace(380,780,bins)
    q=np.asarray(path)[...,None]/w
    # identical finite-width rectangular grooves, with a uniform source spectrum.
    power=array_factor(q,n)*np.sinc(.31*q)**2
    xyz=(power@cie(w))/cie(w)[:,1].sum()
    rgb=xyz@XYZ_RGB.T
    # Neutral-axis compression to preserve luminance while removing negatives.
    lum=xyz[...,1:2]
    lo=np.min(rgb,axis=-1,keepdims=True)
    fac=np.minimum(1,np.divide(lum,lum-lo,out=np.ones_like(lum),where=(lo<0)&(lum-lo>0)))
    return lum+fac*(rgb-lum),lum[...,0]

def lookup(path, table):
    # path lies in [0,1500] nm; interpolation is bounded.
    k=np.clip(abs(path)/1500*(len(table)-1),0,len(table)-1)
    i=np.minimum(k.astype(np.int32),len(table)-2); f=(k-i)[...,None]
    return table[i]*(1-f)+table[i+1]*f

def render(angle,table,gray=False,sz=1000):
    from PIL import Image
    # Oblique orthographic view of decorative disk. Surface grooves are radial
    # grating normals (concentric tracks), not a manufactured specimen scan.
    yy,xx=np.mgrid[0:sz,0:sz]; x=(xx+.5-sz*.5)/(sz*.385); y=(yy+.5-sz*.47)/(sz*.291)
    r=np.hypot(x,y); ux=x/np.maximum(r,1e-7); uy=y/np.maximum(r,1e-7)
    # Light sweep changes projected tangential phase difference. 1320nm pitch.
    theta=np.deg2rad(angle); ax=.63*np.cos(theta); ay=.63*np.sin(theta)-.18
    path=1320*(ax*ux+ay*uy)
    rgb=np.zeros((*path.shape,3))
    # Integrate a finite angular source (5 samples, normalized weights).
    for offset,weight in [(-.045,.08),(-.0225,.24),(0,.36),(.0225,.24),(.045,.08)]:
        shift=1320*.63*((np.cos(theta+offset)-np.cos(theta))*ux+(np.sin(theta+offset)-np.sin(theta))*uy)
        rgb+=weight*lookup(path+shift,table)
    if gray: rgb=np.broadcast_to((rgb@Y)[...,None],rgb.shape)
    # Neutral studio base, diffuse and broad anisotropic silver streak.
    radial=.009*np.cos(r*54)+.007*np.cos(r*233)+.002*np.cos(r*700)
    dot=ax*ux+ay*uy
    highlight=.19*np.exp(-((dot-.04)/.14)**2)
    base=.065+.035*(1-y)+radial+highlight
    # chromatic intensity is determined by the wave factor; common display gain
    # for both images and both lights (not a calibrated BRDF).
    metal=np.clip(base[...,None]+rgb*1.15,0,None)
    # Machined beveled polished ring; same scene and tone transfer.
    bevel=np.clip((r-.935)/.063,0,1)
    ring=.105+.48*np.maximum(0,(-.62*ux-.78*uy))**2+.012*np.sin(r*280)
    metal=metal*(1-bevel[...,None])+ring[...,None]*bevel[...,None]
    hub=np.clip((.235-r)/.025,0,1)
    hub_shade=.07+.11*np.maximum(0,-ux*.4-uy*.8)+.008*np.cos(r*155)
    metal=metal*(1-hub[...,None])+hub_shade[...,None]*hub[...,None]
    # body below front, subtle ambient contact shadow.
    rr=np.hypot(x+.025,y-.09)
    shadow=np.exp(-((rr-0.66)/.55)**4)
    bg=np.stack([.036+.025*(1-yy/sz),.051+.025*(1-yy/sz),.069+.028*(1-yy/sz)],-1)*(1-.58*shadow[...,None])
    body=np.clip((1-np.hypot(x,y-.065))*sz*.32,0,1)
    edge=np.stack([.052+.07*np.maximum(0,-ux),.06+.07*np.maximum(0,-ux),.073+.07*np.maximum(0,-ux)],-1)
    bg=bg*(1-body[...,None])+body[...,None]*edge
    mask=np.clip((1-r)*sz*.32+.5,0,1)
    lin=bg*(1-mask[...,None])+metal*mask[...,None]
    lin=lin/(1+.5*lin)
    out=np.where(lin<=.0031308,12.92*lin,1.055*np.maximum(lin,0)**(1/2.4)-.055)
    return Image.fromarray(np.round(np.clip(out,0,1)*255).astype(np.uint8))

def run(out):
    out=Path(out);out.mkdir(exist_ok=True,parents=True)
    rng=np.random.default_rng(15)
    q=np.concatenate([rng.uniform(-8,8,65536),np.arange(-12,13),np.arange(-12,13)+1e-11])
    a=array_factor(q); b=direct(q)
    assert np.max(abs(a-b))<3e-13 and a.min()>=0 and a.max()<=1+1e-14
    # warm and benchmark equal inputs, median of five.
    times=[]
    for f in [direct,array_factor]:
        f(q); t=[]
        for _ in range(5):
            s=time.perf_counter(); f(q); t.append(time.perf_counter()-s)
        times.append(float(np.median(t)))
    tabs=spectrum(np.linspace(0,1500,8192))[0].astype(np.float32)
    held=rng.uniform(0,1500,8192)
    ref=spectrum(held,401)[0]
    exact=spectrum(held)[0]
    lut=lookup(held,tabs)
    print('errors',np.mean(abs(ref-exact)),np.max(abs(ref-exact)),np.mean(abs(exact-lut)),np.max(abs(exact-lut)))
    assert np.max(abs(exact-lut))<.001 and np.mean(abs(ref-exact))<.0005
    metrics={'array_cases':len(q),'maximum_array_error':float(np.max(abs(a-b))),
      'direct_seconds_median':times[0],'analytic_seconds_median':times[1],'speed_ratio':times[0]/times[1],
      'heldout':len(held),'spectral_81_vs_401_mae':float(np.mean(abs(ref-exact))),
      'lut_vs_direct_mae':float(np.mean(abs(exact-lut))),'lut_vs_direct_max':float(np.max(abs(exact-lut))),
      'lut_float32_bytes':int(tabs.astype(np.float32).nbytes)}
    for angle in [30,115]:
        for gray in [True,False]:
            render(angle,tabs,gray).save(out/(f'{angle}-'+('gray' if gray else 'spectral')+'.png'))
    (out/'metrics.json').write_text(json.dumps(metrics,indent=2))
    print(metrics)

if __name__=='__main__': run(sys.argv[1])

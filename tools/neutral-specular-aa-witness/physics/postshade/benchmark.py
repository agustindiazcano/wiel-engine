"""Actual licensed material, fixed directional view/light, fractional texel box checks."""
import json,pathlib,time,hashlib,resource,numpy as np
from PIL import Image,ImageDraw,ImageFont
from postshade import SAT,shade,material_decode,reference_mean,block_mean
P=pathlib.Path(__file__).resolve().parent
S=P/'source'
EXPECTED={'normal.jpg':'7121d66175ffc7676c86b96280efd79ca88049da40f678c16dc2991be9d2e7ec','rough.jpg':'de178e3c7d2fbc65983b4e22ee6d7f9cf70bcd6f8ada3523337bb18baeaf0f95','color.jpg':'18f75c52bb66e985c21d2ec8770a92227848cef9024a5aa25a39ef13aa0d1450'}
def load():
    for name,h in EXPECTED.items():assert hashlib.sha256((S/name).read_bytes()).hexdigest()==h,name
    return material_decode(np.array(Image.open(S/'normal.jpg').convert('RGB')),np.array(Image.open(S/'rough.jpg').convert('L')),np.array(Image.open(S/'color.jpg').convert('RGB')))
def direction(theta,phi):
    t,p=np.radians([theta,phi]);return np.array([np.sin(t)*np.cos(p),np.sin(t)*np.sin(p),np.cos(t)])
def report_difference(a,b):
    e=b-a
    return {'rgb_rmse':float(np.sqrt(np.mean(e[:,:3]**2))),'spec_rmse':float(np.sqrt(np.mean(e[:,3]**2))),'spec_mean_reference':float(np.mean(a[:,3])),'spec_mean_approx':float(np.mean(b[:,3])),'spec_mean_relative_bias':float(np.sum(e[:,3])/max(1e-15,np.sum(a[:,3])))}
def display(a):
    # Fixed illustrative display for all arms. Do not compare tonemapped pixels as radiometry.
    x=np.maximum(a,0)*2.;x=x/(1+x);x=np.where(x<=.0031308,12.92*x,1.055*x**(1/2.4)-.055)
    return np.uint8(np.clip(np.round(x*255),0,255))
def witness():
    n,r,c=load();H,W=r.shape;assert (H,W)==(1024,1024)
    attrs=np.concatenate((n,r[...,None],c),axis=-1)
    t=time.perf_counter();at=SAT(attrs);attr_table_time=time.perf_counter()-t;out=[]
    seed=7419;rng=np.random.default_rng(seed)
    width=2**rng.uniform(1,6,4096);height=2**rng.uniform(1,6,4096);x=rng.uniform(0,W-width);y=rng.uniform(0,H-height);q=np.stack((x,y,x+width,y+height),axis=-1)
    avg=at.mean(q)
    for name,L,V in [('mirror35',(35,0),(35,180)),('grazing65',(65,0),(60,170)),('heldout',(20,40),(45,225))]:
        l=direction(*L);v=direction(*V);t=time.perf_counter();sh=shade(n,r,c,l,v);shade_s=time.perf_counter()-t
        t=time.perf_counter();sat=SAT(sh);build=time.perf_counter()-t
        exact=lambda:sat.mean(q)
        direct=lambda:np.array([reference_mean(sh,z) for z in q])
        a=direct();b=exact()
        naive=shade(avg[:,:3],avg[:,3],np.clip(avg[:,4:7],0,1),l,v)
        assert np.max(np.abs(a-b))<1e-7
        times=[[],[]]
        for k in range(5):
            for j,f in ([(0,direct),(1,exact)] if k%2==0 else [(1,exact),(0,direct)]):
                t=time.perf_counter();f();times[j].append(time.perf_counter()-t)
        ds,es=map(float,map(np.median,times));pay=build/max(1e-12,(ds-es)/len(q))
        row={'case':name,'light_angles_deg':L,'view_angles_deg':V,'shade_s':shade_s,'sat_build_s':build,'sat_bytes':sat.s.nbytes,'exact_vs_reference_max_abs':float(abs(a-b).max()),'direct_query_batch_s':ds,'sat_query_batch_s':es,'isolated_cached_query_ratio':ds/es,'break_even_query_count_excluding_common_shading':pay,'naive':report_difference(a,naive)}
        row['aligned_regular_grids']=[]
        for block in (2,4,8,16):
            ix,iy=np.meshgrid(np.arange(0,W,block),np.arange(0,H,block));qr=np.stack((ix,iy,ix+block,iy+block),axis=-1)
            tm=[[],[]]
            for rep in range(5):
                for kk,fn in ([(0,lambda:block_mean(sh,block)),(1,lambda:sat.mean(qr))] if rep%2==0 else [(1,lambda:sat.mean(qr)),(0,lambda:block_mean(sh,block))]):
                    t=time.perf_counter();fn();tm[kk].append(time.perf_counter()-t)
            u=block_mean(sh,block);z=sat.mean(qr);row['aligned_regular_grids'].append({'block':block,'queries':ix.size,'max_abs':float(abs(u-z).max()),'block_s':float(np.median(tm[0])),'sat_s_excluding_build':float(np.median(tm[1]))})
        row['size_bins']=[]
        for lo,hi in [(2,8),(8,16),(16,32),(32,64.001)]:
            mask=(np.maximum(width,height)>=lo)&(np.maximum(width,height)<hi)
            if mask.any():row['size_bins'].append({'max_width_lo':lo,'max_width_hi':hi,'n':int(mask.sum()),**report_difference(a[mask],naive[mask])})
        out.append(row)
        if name=='grazing65':
            ix,iy=np.meshgrid(np.arange(0,W,8),np.arange(0,H,8))
            rect=np.stack((ix,iy,ix+8,iy+8),axis=-1);filtered=sat.mean(rect);mean=at.mean(rect)
            nv=shade(mean[...,:3],mean[...,3],np.clip(mean[...,4:],0,1),l,v)
            base_img=display(nv[...,:3]);truth_img=display(filtered[...,:3])
            # Spec-only shared exposure; error panel explicitly scale normalized for diagnostic.
            e=np.abs(nv[...,3]-filtered[...,3]);mx=float(np.quantile(e,.99));spec_err=np.uint8(np.clip(e/max(mx,1e-10),0,1)*255)
            f=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',16);o=Image.new('RGB',(900,340),(22,25,30));d=ImageDraw.Draw(o)
            panels=[('Average maps, then shade',base_img),('Shade, then exact box',truth_img),('Spec error (99th pct scale)',np.repeat(spec_err[...,None],3,axis=-1))]
            for i,(label,a) in enumerate(panels):
                d.text((i*300+5,8),label,font=f,fill='white');o.paste(Image.fromarray(a).resize((300,300),Image.Resampling.NEAREST),(i*300,40))
            o.save(P/'Postshade-Static-Diagnostic.jpg',quality=94,subsampling=0)
    return dict(scope='Illustrative direct single-scatter GGX on actual physically sized CC0 flat texture chart, piecewise constant joint texels. SAT exact axis-aligned fractional box after shading, fixed view/light for each case. No runtime/GPU, no dynamic lighting cache or renderer quality claim.',asset='Rounded Square Tiled Wall; Charlotte Baglioni, Poly Haven CC0, 2m × 2m, 1024²',source_sha256=EXPECTED,physical_texel_m=2/1024,queries=4096,seed=seed,attributes_sat_build_s=attr_table_time,source_roughness_range=[float(r.min()),float(r.max())],whole_process_peak_rss_kib_linux=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,cases=out)
if __name__=='__main__':print(json.dumps(witness(),indent=2))

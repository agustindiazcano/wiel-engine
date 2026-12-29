import pathlib,hashlib,sys,json,time,resource,numpy as np
from PIL import Image
from moment_mip import raw_moments,pyramid,reconstruct
p=pathlib.Path(sys.argv[1]);sha='4cd3069a918cf891295b369b26f47c0a0631c634d0fd1006b6b7412a8f2b3550';assert hashlib.sha256(p.read_bytes()).hexdigest()==sha
a=np.asarray(Image.open(p).convert('RGB'),float)[640:1408,640:1408]/255*2-1
assert a.shape==(768,768,3) and np.min(a[...,2])>0
s=a[...,:2]/a[...,2,None];r=.15
t=time.perf_counter();raw=raw_moments(s,r);levels=pyramid(raw);sec=time.perf_counter()-t
report={'scope':'Actual CC0 normal shape with illustrative constant intrinsic Beckmann r=.15. Exact weighted raw moment hierarchy offline, not GPU storage format/runtime or full BRDF. Float32 roundoff check at this material only.','source':'https://polyhaven.com/a/blue_metal_plate','source_sha256':sha,'crop':[640,640,1408,1408],'cpu_build_s':sec,'float64_levels_bytes':sum(m.nbytes+c.nbytes for m,c in levels),'hypothetical_float32_raw_moments_bytes':sum(m.size*4 for m,c in levels),'hypothetical_uint32_count_bytes':sum(c.nbytes for m,c in levels),'levels':[]}
for i,(m,c) in enumerate(levels):
 mu,C=reconstruct(m)
 mu32,C32=reconstruct(m.astype(np.float32),roundoff=1e-5)
 row={'level':i,'shape':list(m.shape[:2]),'counts_total':int(c.sum()),'float32_mean_max_abs':float(abs(mu32-mu).max()),'float32_cov_max_abs':float(abs(C32-C).max()),'min_cov_eigenvalue':float(np.linalg.eigvalsh(C)[...,0].min())}
 if i in (2,3):
  k=2**i;H,W=s.shape[:2];x=s.reshape(H//k,k,W//k,k,2).transpose(0,2,1,3,4).reshape(H//k,W//k,k*k,2);d=x-x.mean(axis=2,keepdims=True);ref=np.einsum('...ki,...kj->...ij',d,d)/(k*k)+r**4/2*np.eye(2)
  row['direct_centered_cov_max_abs']=float(abs(C-ref).max())
 report['levels'].append(row)
assert all(x['counts_total']==768*768 for x in report['levels'])
report['whole_process_peak_rss_kib_linux']=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
print(json.dumps(report,indent=2))

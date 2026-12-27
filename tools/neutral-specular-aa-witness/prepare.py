"""Actual CC0 normal mip moments. Exact crop and independent covariance math."""
import pathlib,argparse,json,hashlib,numpy as np
from PIL import Image
P=pathlib.Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('--source',type=pathlib.Path,default=P/'source/nor2k.jpg');ap.add_argument('--output',type=pathlib.Path,default=P);ap.add_argument('--block',type=int,default=4);ap.add_argument('--roughness',type=float,default=.15);a=ap.parse_args()
O=a.output;O.mkdir(exist_ok=True,parents=True);sha='4cd3069a918cf891295b369b26f47c0a0631c634d0fd1006b6b7412a8f2b3550';assert hashlib.sha256(a.source.read_bytes()).hexdigest()==sha
assert a.block in (2,4,8,16) and 0<a.roughness<1
im=Image.open(a.source).convert('RGB');assert im.size==(2048,2048)
crop=(640,640,1408,1408);p=np.asarray(im.crop(crop),np.float64)/127.5-1
assert np.isfinite(p).all() and np.min(p[:,:,2])>.7
s=p[:,:,:2]/p[:,:,2:3] # tangent-normal slope components; sign convention fixed in all arms
def normal(s):
 v=np.concatenate((s,np.ones((*s.shape[:2],1))),axis=-1)
 return v/np.linalg.norm(v,axis=-1,keepdims=True)
n=768;b=a.block;q=n//b
t=s.reshape(q,b,q,b,2);mu=t.mean((1,3));dev=t-mu[:,None,:,None,:]
cov=np.einsum('aibjc,aibjd->abcd',dev,dev)/(b*b);assert np.min(np.linalg.eigvalsh(cov))>-1e-13
trace=np.trace(cov,axis1=-2,axis2=-1);assert np.min(trace)>=0
r=np.power(a.roughness**4+trace,.25);assert np.max(r)<=1
# Independent population moment identity, exact low block means.
v2=(t*t).mean((1,3)).sum(-1)-(mu*mu).sum(-1)
err=float(np.max(np.abs(trace-v2)));assert err<1e-12
# Actual float normal maps handed to Blender, no JPEG re-encoding.
ref=(normal(s)*.5+.5).astype(np.float32);mn=(normal(mu)*.5+.5).astype(np.float32)
np.savez_compressed(O/'maps.npz',reference_normal=ref,mean_normal=mn,roughness=r.astype(np.float32),variance=trace.astype(np.float32),covariance=cov.astype(np.float32),mean_slope=mu.astype(np.float32),source_slope=s.astype(np.float32),block=b,base_roughness=a.roughness,width_m=768*2.5/2048,source_sha256=sha)
report=dict(source='https://polyhaven.com/a/blue_metal_plate',author='Rob Tuytel',license='CC0',source_url='https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/blue_metal_plate/blue_metal_plate_nor_gl_2k.jpg',source_sha256=sha,source_md5=hashlib.md5(a.source.read_bytes()).hexdigest(),repeat_m=[2.5,2.5],crop_px=list(crop),crop_physical_m=768*2.5/2048,input_texel_m=2.5/2048,block=b,target_px=q,base_roughness=a.roughness,roughness_quantiles=np.quantile(r,[0,.5,.95,.99,1]).tolist(),slope_rms=float(np.sqrt(np.mean(np.sum(s*s,axis=-1)))),trace_quantiles=np.quantile(trace,[0,.5,.95,.99,1]).tolist(),min_cov_eigenvalue=float(np.min(np.linalg.eigvalsh(cov))),independent_moment_identity_max=err,scope='Actual CC0 photographed painted metal normal shape only; illustrative polished conductor BRDF. Fixed-tangent Gaussian isotropic covariance closure; exact covariance addition for Gaussian slopes but approximate real normal distribution and finite slope rotation, not GGX or measured material.')
(O/'map-metrics.json').write_text(json.dumps(report,indent=2));print(report)

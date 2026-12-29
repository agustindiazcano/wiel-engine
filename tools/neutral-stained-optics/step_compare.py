"""Compare actual scene-linear Cycles EXRs of identical glass panel, including noise floor."""
import bpy,numpy as np,json,pathlib
P=pathlib.Path(__file__).resolve().parent;R=P/'renders'
def load(n):
 i=bpy.data.images.load(str(R/n),check_existing=False);w,h=i.size
 return np.array(i.pixels[:],np.float64).reshape(h,w,4)[:,:,:3]
a=load('volume-macro-step01-linear.exr');b=load('volume-macro-step1-linear.exr');c=load('volume-macro-step01-linear-seed62.exr')
# Bright colored transmission ROI excludes most dark lead and background.
roi=(a.max(2)-a.min(2)>.12)&(a.mean(2)>.04)
def report(y):
 e=a-y;h,w=roi.shape;N=6
 # Mean-preserving blocks; discard mixed lead/glass edge blocks.
 aa=a.reshape(h//N,N,w//N,N,3).mean((1,3));yy=y.reshape(h//N,N,w//N,N,3).mean((1,3))
 rr=roi.reshape(h//N,N,w//N,N).mean((1,3))>=.9
 return {'roi_rgb_mean_reference':a[roi].mean(0).tolist(),'roi_rgb_mean_test':y[roi].mean(0).tolist(),'roi_rgb_mean_difference':e[roi].mean(0).tolist(),'roi_rgb_rmse':float(np.sqrt(np.mean(e[roi]**2))),'six_pixel_block_pure_roi_count':int(rr.sum()),'six_pixel_block_rmse':float(np.sqrt(np.mean((aa[rr]-yy[rr])**2))),'six_pixel_block_mean_abs':float(np.mean(np.abs(aa[rr]-yy[rr])))}
out={'pixels':list(a.shape[:2]),'roi_pixels':int(roi.sum()),'step1_vs_step01_same_seed':report(b),'step01_seed62_vs_seed61_noise_floor':report(c),'scope':'Actual scene-linear RGB EXR values. ROI chosen from reference color saturation/brightness; step vs noise comparison on same geometry, illumination, sample count, not general speed or physical spectral validation.'}
(P/'step-compare.json').write_text(json.dumps(out,indent=2));print(out)

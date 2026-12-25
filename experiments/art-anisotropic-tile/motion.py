"""Matched native 48-frame camera witnesses; no interpolation."""
from experiment import *
levels=mip_chain(make_tile());(out/'native').mkdir(exist_ok=True)
t=time.perf_counter()
for i in range(48):
    sh=.009*i;xx,yy,uv,dx,dy,wx,wz,_=camera_map(600,360,sh)
    lum=.68+.25*np.exp(-((wx+.75)**2+(wz-2.3)**2)/3.1);tint=np.array([1.0,.97,.92]);fog=np.clip((wz-7)/20,0,.38)[...,None]
    def shade(a):return a*lum[...,None]*tint*(1-fog)+fog*np.array([.075,.100,.122])
    for j,plate in enumerate([shade(isotropic(levels,uv,dx,dy)),shade(anisotropic_grouped(levels,uv,dx,dy,8)[0])]):
        Image.fromarray(np.round(srgb(plate)*255).astype('uint8')).save(out/'native'/f'{j}-{i:04d}.png')
print('motion elapsed',time.perf_counter()-t)

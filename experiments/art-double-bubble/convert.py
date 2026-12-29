import bpy,numpy as np,sys
from pathlib import Path
p=Path(sys.argv[-2]);mode=sys.argv[-1]
if mode=='pfm':
 im=bpy.data.images.load(str(p));w,h=im.size;arr=np.asarray(im.pixels[:],dtype=np.float32).reshape(h,w,4)[:,:,:3];print(w,h,arr.min(),arr.max());p.with_suffix('.pfm').write_bytes(f'PF\n{w} {h}\n-1.0\n'.encode()+arr.astype('<f4').tobytes())
else:
 with p.open('rb') as f:assert f.readline().strip()==b'PF';w,h=map(int,f.readline().split());scale=float(f.readline());a=np.frombuffer(f.read(),dtype='<f4').reshape(h,w,3)*abs(scale)
 im=bpy.data.images.new('HDR output',width=w,height=h,float_buffer=True,alpha=True);rgba=np.ones((h,w,4),np.float32);rgba[:,:,:3]=a;im.colorspace_settings.name='Linear Rec.709';im.pixels.foreach_set(rgba.ravel());im.update();s=bpy.context.scene;s.view_settings.view_transform='AgX';s.view_settings.look='AgX - Medium High Contrast';s.render.image_settings.file_format='PNG';im.save_render(str(p.with_suffix('.png')),scene=s)

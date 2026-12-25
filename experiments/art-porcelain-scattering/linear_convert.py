"""Convert Blender scene-linear RGB to/from PFM for optional local OIDN CLI."""
from pathlib import Path
import sys,bpy,numpy as np
path=Path(sys.argv[-2]);mode=sys.argv[-1]
if mode=='pfm':
 image=bpy.data.images.load(str(path));w,h=image.size
 rgb=np.asarray(image.pixels[:],np.float32).reshape(h,w,4)[...,:3].astype('<f4')
 path.with_suffix('.pfm').write_bytes(f'PF\n{w} {h}\n-1\n'.encode()+rgb.tobytes())
elif mode=='png':
 with path.open('rb') as f:
  assert f.readline().strip()==b'PF'
  w,h=map(int,f.readline().split());scale=float(f.readline());assert scale<0
  rgb=np.frombuffer(f.read(),dtype='<f4').reshape(h,w,3)*abs(scale)
 im=bpy.data.images.new('Linear RGB',width=w,height=h,float_buffer=True,alpha=True)
 im.colorspace_settings.name='Linear Rec.709';rgba=np.ones((h,w,4),np.float32);rgba[...,:3]=rgb
 im.pixels.foreach_set(rgba.ravel());im.update()
 sc=bpy.context.scene;sc.view_settings.view_transform='AgX';sc.view_settings.look='AgX - Medium High Contrast';sc.render.image_settings.file_format='PNG';im.save_render(str(path.with_suffix('.png')),scene=sc)
else: raise ValueError(mode)

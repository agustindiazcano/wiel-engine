"""Exact orthographic pixel footprint diagnostic in Blender Cycles 4.3."""
import bpy,sys,math,json,pathlib,argparse,time,hashlib,numpy as np
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent
ap=argparse.ArgumentParser();ap.add_argument('arm',choices=['reference','mean','variance']);ap.add_argument('light',choices=['train','heldout']);ap.add_argument('--maps',type=pathlib.Path,default=P/'maps.npz');ap.add_argument('--output',type=pathlib.Path,default=P);ap.add_argument('--samples',type=int,default=64);ap.add_argument('--seed',type=int,default=51);ap.add_argument('--spatial-factor',type=int,choices=[1,2],default=1);args=ap.parse_args(sys.argv[sys.argv.index('--')+1:]);O=args.output.resolve();O.mkdir(parents=True,exist_ok=True)
d=np.load(args.maps,allow_pickle=False);b=int(d['block']);base=float(d['base_roughness']);width=float(d['width_m']);coarse=d['mean_normal'].shape[0]
normal=d['reference_normal'] if args.arm=='reference' else d['mean_normal'];N=len(normal);assert normal.shape==(N,N,3) and N==(coarse*b if args.arm=='reference' else coarse)
bpy.ops.wm.read_factory_settings(use_empty=True);s=bpy.context.scene
# Single planar specimen: exact full-frame orthographic physical crop.
bpy.ops.mesh.primitive_plane_add(size=width,location=(0,0,0));obj=bpy.context.object;obj.name='Neutral decorative optical specimen'
assert obj.data.uv_layers.active is not None
mat=bpy.data.materials.new('Illustrative polished Beckmann surface');mat.use_nodes=True;nt=mat.node_tree;nt.nodes.clear();nodes=nt.nodes;links=nt.links
def fimage(name,p):
 if p.ndim==2:p=np.repeat(p[:,:,None],3,axis=-1)
 h,w=p.shape[:2];img=bpy.data.images.new(name,width=w,height=h,alpha=True,float_buffer=True);img.colorspace_settings.name='Non-Color'
 rgba=np.concatenate((p,np.ones((h,w,1),np.float32)),axis=-1).astype(np.float32,copy=False);img.pixels.foreach_set(np.ascontiguousarray(rgba[::-1]).ravel());img.update();return img
def tex(img):
 n=nodes.new('ShaderNodeTexImage');n.image=img;n.interpolation='Closest';n.extension='EXTEND';q=nodes.new('ShaderNodeTexCoord');links.new(q.outputs['UV'],n.inputs['Vector']);return n.outputs['Color']
nm=nodes.new('ShaderNodeNormalMap');nm.space='TANGENT';nm.uv_map=obj.data.uv_layers.active.name;nm.inputs['Strength'].default_value=1.;links.new(tex(fimage('Actual normalized normal texels',normal)),nm.inputs['Color'])
bs=nodes.new('ShaderNodeBsdfAnisotropic')
try:bs.distribution='BECKMANN'
except Exception as e:raise RuntimeError('Native BECKMANN unsupported') from e
assert bs.distribution=='BECKMANN';bs.inputs['Color'].default_value=(.72,.76,.8,1);bs.inputs['Roughness'].default_value=base;bs.inputs['Anisotropy'].default_value=0;links.new(nm.outputs['Normal'],bs.inputs['Normal'])
if args.arm=='variance':links.new(tex(fimage('Variance-aware roughness',d['roughness'])),bs.inputs['Roughness'])
out=nodes.new('ShaderNodeOutputMaterial');links.new(bs.outputs[0],out.inputs['Surface']);obj.data.materials.append(mat)
# Finite long reflected area source, physically fixed for each heldout trial.
light=bpy.data.lights.new('Rectangular studio reflector','AREA');light.shape='RECTANGLE';light.size=.18;light.size_y=.72;light.energy=2.5;light.color=(1,.97,.94);ob=bpy.data.objects.new('Rectangular studio reflector',light);s.collection.objects.link(ob)
if args.light=='train':ob.location=(.06,-.04,1.15);ob.rotation_euler=(0,0,math.radians(27))
else:ob.location=(-.10,.06,1.15);ob.rotation_euler=(0,0,math.radians(-38))
# Area emits local -Z. Camera is normal incidence; heldout reflector angle
# changes independently. No per-view parameter fitting or exposure changes.
camd=bpy.data.cameras.new('Orthographic footprint camera');cam=bpy.data.objects.new('Orthographic footprint camera',camd);s.collection.objects.link(cam);s.camera=cam;cam.location=(0,0,2.5);cam.rotation_euler=(0,0,0);camd.type='ORTHO';camd.ortho_scale=width
s.world=bpy.data.worlds.new('Black diagnostic environment');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=0
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=args.samples;s.cycles.use_adaptive_sampling=False;s.cycles.use_denoising=False;s.cycles.seed=args.seed;s.cycles.max_bounces=2;s.cycles.glossy_bounces=1;s.cycles.blur_glossy=0;s.cycles.pixel_filter_type='BOX';s.render.filter_size=1.0
s.render.threads_mode='FIXED';s.render.threads=2;assert args.spatial_factor==1 or args.arm=='reference';N=N*args.spatial_factor;s.render.resolution_x=s.render.resolution_y=N;s.render.resolution_percentage=100;s.render.image_settings.file_format='OPEN_EXR';s.render.image_settings.color_depth='32';s.render.image_settings.color_mode='RGB';s.view_settings.view_transform='Raw';s.view_settings.exposure=0
tag=f'{args.arm}-{args.light}-seed{args.seed}'+('-spatial2' if args.spatial_factor==2 else '');f=O/(tag+'.exr');s.render.filepath=str(f);t=time.perf_counter();bpy.ops.render.render(write_still=True);elapsed=time.perf_counter()-t
img=bpy.data.images.load(str(f),check_existing=False);p=np.empty(N*N*4,np.float32);img.pixels.foreach_get(p);a=np.ascontiguousarray(p.reshape(N,N,4)[::-1,:,:3]);assert np.isfinite(a).all() and a.min()>=0
np.save(O/(tag+'-rgb.npy'),a);(O/(tag+'.json')).write_text(json.dumps(dict(arm=args.arm,light=args.light,seed=args.seed,spatial_factor=args.spatial_factor,samples=args.samples,render_seconds=elapsed,resolution=N,physical_width_m=width,roughness_base=base,distribution=bs.distribution,normal_sampling='Closest, exact stored texel centers',pixel_filter='BOX width1',maps_sha256=hashlib.sha256(args.maps.read_bytes()).hexdigest(),rgb_min=float(a.min()),rgb_max=float(a.max()),scope='Real native finite-reflector render in fixed front orthographic view; illustrative surface, no measured BRDF or real-time use.'),indent=2));print('RENDER',tag,elapsed,flush=True)

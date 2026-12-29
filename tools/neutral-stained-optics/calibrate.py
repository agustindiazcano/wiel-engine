"""Small neutral slab test of Cycles RGB absorption against incoherent slab formula."""
import bpy, math, json, pathlib, numpy as np
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent
n=1.52;th=.003;T=np.array([.82,.50,.075]);sig=-np.log(T)/th
bpy.ops.wm.read_factory_settings(use_empty=True)
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=1024;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=False;s.cycles.seed=39
s.cycles.blur_glossy=0;s.cycles.max_bounces=24;s.cycles.transmission_bounces=20;s.cycles.volume_bounces=0;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=32;s.render.resolution_y=32;s.render.resolution_percentage=100;s.render.image_settings.file_format='OPEN_EXR';s.render.image_settings.color_depth='32';s.render.image_settings.color_mode='RGBA';s.view_settings.view_transform='Raw'
s.world=bpy.data.worlds.new('black');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(0,0,0,1)
mat=bpy.data.materials.new('emitter');mat.use_nodes=True;nd=mat.node_tree.nodes;nd.clear();e=nd.new('ShaderNodeEmission');e.inputs['Color'].default_value=(1,1,1,1);e.inputs['Strength'].default_value=1.;out=nd.new('ShaderNodeOutputMaterial');mat.node_tree.links.new(e.outputs[0],out.inputs['Surface'])
bpy.ops.mesh.primitive_plane_add(size=4,location=(0,.035,0),rotation=(math.pi/2,0,0));bpy.context.object.data.materials.append(mat)
def camera():
 d=bpy.data.cameras.new('Camera');o=bpy.data.objects.new('Camera',d);bpy.context.collection.objects.link(o);o.location=(0,-.30,0);o.rotation_euler=(math.pi/2,0,0);d.type='ORTHO';d.ortho_scale=.02;s.camera=o
camera()
bpy.ops.mesh.primitive_cube_add(size=1);o=bpy.context.object;o.scale=(1,th,1);bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
mat=bpy.data.materials.new('slab');mat.use_nodes=True;nd=mat.node_tree.nodes;nd.clear();bs=nd.new('ShaderNodeBsdfGlass');bs.inputs['Color'].default_value=(1,1,1,1);bs.inputs['Roughness'].default_value=0;bs.inputs['IOR'].default_value=n;vol=nd.new('ShaderNodeVolumeAbsorption');vol.inputs['Density'].default_value=float(sig.max());vol.inputs['Color'].default_value=(*map(float,1-sig/sig.max()),1);out=nd.new('ShaderNodeOutputMaterial');mat.node_tree.links.new(bs.outputs[0],out.inputs['Surface']);mat.node_tree.links.new(vol.outputs[0],out.inputs['Volume']);o.data.materials.append(mat)
def render(label):
 path=P/f'calibration-{label}.exr';s.render.filepath=str(path);bpy.ops.render.render(write_still=True);im=bpy.data.images.load(str(path),check_existing=False);a=np.array(im.pixels[:],np.float64).reshape(32,32,4)[:,:,:3];return a.mean((0,1)),a.std((0,1))
cases=[]
for deg in (0,60,75):
 theta=math.radians(deg);st=math.sin(theta)/n;ct=math.sqrt(1-st*st);ci=math.cos(theta)
 rs=((ci-n*ct)/(ci+n*ct))**2
 rp=((n*ci-ct)/(n*ci+ct))**2
 R=(rs+rp)/2
 cam=s.camera;cam.location=(.3*math.sin(theta),-.3*math.cos(theta),0);cam.rotation_euler=(-cam.location).to_track_quat('-Z','Y').to_euler()
 o.hide_render=True;ref,_=render(f'clear-{deg}');o.hide_render=False
 for d in (.0015,.003,.006):
  o.scale.y=d/th
  actual,sd=render(f'slab-{deg}-{round(d*1e6)}um');A=np.exp(-sig*d/ct)
  polarized=.5*((1-rs)**2*A/(1-rs**2*A*A)+(1-rp)**2*A/(1-rp**2*A*A))
  scalar=(1-R)**2*A/(1-R**2*A*A)
  cases.append({'angle_deg':deg,'thickness_m':d,'reference_RGB':ref.tolist(),'measured_RGB':(actual/ref).tolist(),'measured_sd':sd.tolist(),'exact_polarized_oracle':polarized.tolist(),'scalar_Fresnel_oracle':scalar.tolist(),'error_vs_polarized':(actual/ref-polarized).tolist(),'error_vs_scalar':(actual/ref-scalar).tolist()})
report={'ior':n,'reference_thickness_m':th,'internal_transmission_RGB':T.tolist(),'sigma_per_m':sig.tolist(),'volume_density':sig.max(),'volume_color':(1-sig/sig.max()).tolist(),'cases':cases,'scope':'Cycles RGB slab, ideal emitter, no scattering. Compare scalar Fresnel and polarization-specific incoherent oracles; Cycles does not preserve full polarization or spectrum. Finite Monte Carlo error.'}
(P/'calibration-multi.json').write_text(json.dumps(report,indent=2));print(report)

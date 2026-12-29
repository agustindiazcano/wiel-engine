"""Sample the actual Cycles 3D coherent noise scalar on three orthogonal SI planes."""
import bpy, numpy as np, pathlib,json,math
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent;rows=[];target=Vector((.78,-1.87,.75));n=512;w=.10
for axis in range(3):
 bpy.ops.wm.read_factory_settings(use_empty=True)
 normal=Vector(tuple(float(i==axis) for i in range(3)))
 bpy.ops.mesh.primitive_plane_add(size=.12,location=target);o=bpy.context.object
 o.rotation_euler=normal.to_track_quat('Z','Y').to_euler()
 mat=bpy.data.materials.new('Sample actual height field');mat.use_nodes=True;nt=mat.node_tree;nt.nodes.clear()
 g=nt.nodes.new('ShaderNodeNewGeometry');q=nt.nodes.new('ShaderNodeTexNoise');q.noise_dimensions='3D';q.inputs['Scale'].default_value=350;q.inputs['Detail'].default_value=0;q.inputs['Roughness'].default_value=.5;nt.links.new(g.outputs['Position'],q.inputs['Vector'])
 em=nt.nodes.new('ShaderNodeEmission');nt.links.new(q.outputs['Fac'],em.inputs['Color']);out=nt.nodes.new('ShaderNodeOutputMaterial');nt.links.new(em.outputs[0],out.inputs['Surface']);o.data.materials.append(mat)
 c=bpy.data.cameras.new('Orthographic sampler');cam=bpy.data.objects.new('Orthographic sampler',c);bpy.context.scene.collection.objects.link(cam);cam.location=target+normal*.4;cam.rotation_euler=(-normal).to_track_quat('-Z','Y').to_euler();c.type='ORTHO';c.ortho_scale=w
 s=bpy.context.scene;s.camera=cam;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=16;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=False;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=s.render.resolution_y=n;s.render.resolution_percentage=100;s.render.image_settings.file_format='OPEN_EXR';s.render.image_settings.color_depth='32';s.render.filepath=str(P/f'noise-axis{axis}.exr')
 bpy.ops.render.render(write_still=True);img=bpy.data.images.load(s.render.filepath,check_existing=False);p=np.empty(n*n*4,np.float32);img.pixels.foreach_get(p);h=p.reshape(n,n,4)[4:-4,4:-4,0].astype(float)
 gy,gx=np.gradient(h,w/n);rows.append(dict(axis=axis,mean=float(h.mean()),std=float(h.std()),gradient_rms_per_m=float(np.sqrt(np.mean(gx*gx+gy*gy))),gradient_max_per_m=float(np.max(np.hypot(gx,gy)))))
amp=3e-6/math.sqrt(np.mean([r['std']**2 for r in rows]))
m=dict(scope='Actual scalar shader render on three orthogonal finite samples; pixel-filtered approximate field diagnostics, not analytic bound or measured automotive coating.',scale_per_m=350,detail=0,rows=rows,chosen_distance_m=amp,target_rms_height_m=3e-6,estimated_rms_tangent_slope=float(amp*np.sqrt(np.mean([r['gradient_rms_per_m']**2 for r in rows]))),sampled_max_slope=float(amp*max(r['gradient_max_per_m'] for r in rows)))
(P/'noise-calibration.json').write_text(json.dumps(m,indent=2));print(m)

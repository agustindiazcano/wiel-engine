"""Standalone static civilian product art LOD witness. Blender 4.3. No runtime."""
import bpy, numpy as np, math, pathlib, json, sys, time, hashlib
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parent))
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from collections import defaultdict, Counter
root=pathlib.Path(__file__).resolve().parent
mvariant=sys.argv[sys.argv.index('--')+1]
assert mvariant in ('reference','meshopt002','meshopt006','meshopt0008','meshopt-gated')
src=root/'source/CarConcept.glb' if mvariant=='reference' else root/'results'/f'{mvariant}.glb'
assert src.is_file()
if mvariant=='reference':assert hashlib.sha256(src.read_bytes()).hexdigest()=='c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b'
out=root/'results'; out.mkdir(exist_ok=True)
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
mode=args[0] if args else 'all'
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(src))
bpy.context.view_layer.update()
objs=sorted([o for o in bpy.context.scene.objects if o.type=='MESH'],key=lambda o:o.name)
assert len(objs)==97
# Equal neutralization of the plate and steering-wheel emblem. Remove their visible
# textured branding without altering the model geometry. Original files unmodified.
plain=bpy.data.materials.new('Neutral unbranded inset'); plain.diffuse_color=(.09,.095,.10,1); plain.use_nodes=True
bs=plain.node_tree.nodes.get('Principled BSDF');bs.inputs['Base Color'].default_value=(.09,.095,.10,1);bs.inputs['Roughness'].default_value=.55
for o in objs:
 if o.name in ('License Plate','InteriorSteeringEmblem'):
  o.data=o.data.copy()
  for i in range(len(o.data.materials)):o.data.materials[i]=plain
  for p in o.data.polygons:p.material_index=0
# Optional unbranded presentation: the source's sidewall includes separate
# trademarked artwork, both color and embossing. Replace that *display*
# material equally in both arms with neutral rubber and shallow concentric ribs.
if 'unbranded' in args:
 for m in bpy.data.materials:
  if m.name!='Tireside' or not m.use_nodes: continue
  nt=m.node_tree;bs=next(n for n in nt.nodes if n.type=='BSDF_PRINCIPLED')
  for k in ('Base Color','Normal'):
   for link in list(bs.inputs[k].links):nt.links.remove(link)
  bs.inputs['Base Color'].default_value=(.013,.014,.016,1);bs.inputs['Roughness'].default_value=.48
  tex=nt.nodes.new('ShaderNodeTexCoord');center=nt.nodes.new('ShaderNodeVectorMath');center.operation='SUBTRACT';center.inputs[1].default_value=(.5,.5,0);nt.links.new(tex.outputs['UV'],center.inputs[0])
  rad=nt.nodes.new('ShaderNodeVectorMath');rad.operation='LENGTH';nt.links.new(center.outputs[0],rad.inputs[0])
  sc=nt.nodes.new('ShaderNodeMath');sc.operation='MULTIPLY';sc.inputs[1].default_value=500.;nt.links.new(rad.outputs['Value'],sc.inputs[0])
  wave=nt.nodes.new('ShaderNodeMath');wave.operation='SINE';nt.links.new(sc.outputs[0],wave.inputs[0])
  bump=nt.nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.22;bump.inputs['Distance'].default_value=.00018;nt.links.new(wave.outputs[0],bump.inputs['Height']);nt.links.new(bump.outputs[0],bs.inputs['Normal'])
# Preserve static pose and transforms; no animations or rig behavior used.
refs={o.name:o.data for o in objs}
matr={o.name:o.matrix_world.copy() for o in objs}
def arrays(o):
 m=o.data;m.calc_loop_triangles()
 v=np.array([tuple(o.matrix_world@x.co) for x in m.vertices],np.float64)
 f=np.array([t.vertices[:] for t in m.loop_triangles],np.int32)
 mat=np.array([t.material_index for t in m.loop_triangles],np.int16)
 return v,f,mat
if mvariant=='reference':
 B=np.concatenate([arrays(o)[0] for o in objs]);lo=B.min(0);hi=B.max(0)
else:
 rref=json.loads((out/'reference-alluv-geometry.json').read_text());lo=np.min([r['bbox'][0] for r in rref],axis=0);hi=np.max([r['bbox'][1] for r in rref],axis=0)
center=(lo+hi)/2
span=max(hi-lo);mid=Vector((center[0],center[1],center[2]))
# Studio floor/material and finite large softboxes. Fixed exposure/lighting both views.
floorz=float(lo[2])-.0007
bpy.ops.mesh.primitive_plane_add(size=50,location=(0,center[1],floorz));floor=bpy.context.object
fm=bpy.data.materials.new('Studio warm neutral matte');fm.use_nodes=True
fbs=fm.node_tree.nodes['Principled BSDF'];fbs.inputs['Base Color'].default_value=(.12,.137,.16,1);fbs.inputs['Roughness'].default_value=.74;floor.data.materials.append(fm)
def area(name,loc,aim,size,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=size;d.size_y=sy;d.energy=power;d.color=color
 a=bpy.data.objects.new(name,d);bpy.context.scene.collection.objects.link(a);a.location=loc;a.rotation_euler=(Vector(aim)-a.location).to_track_quat('-Z','Y').to_euler()
aim=(center[0],center[1],center[2]+.1)
area('Large overhead key',(-3,-3,6),aim,6,3,1250,(1,.95,.89))
area('Long side reflector',(5,-.3,3.5),aim,2,7,950,(.81,.9,1))
area('Rear rim',(0,5,4),aim,5,2.8,900,(1,.9,.76))
area('Front card',(-.5,-6,.9),aim,4,2,230,(.91,.96,1))
scene=bpy.context.scene
scene.world=bpy.data.worlds.new('Neutral studio world');scene.world.use_nodes=True;scene.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.38,.45,.58,1);scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.35
d=bpy.data.cameras.new('Product camera');cam=bpy.data.objects.new('Product camera',d);scene.collection.objects.link(cam);scene.camera=cam
scene.render.engine='CYCLES';scene.cycles.device='CPU';scene.cycles.samples=32 if 'pilot' in args else 96;scene.cycles.use_denoising=False;scene.cycles.use_adaptive_sampling=True;scene.cycles.adaptive_threshold=.025;scene.cycles.seed=97
scene.render.threads_mode='FIXED';scene.render.threads=4
scene.render.resolution_x=800 if 'pilot' in args else 960;scene.render.resolution_y=600 if 'pilot' in args else 720;scene.render.resolution_percentage=100
scene.render.image_settings.file_format='PNG';scene.view_settings.view_transform='AgX';scene.view_settings.exposure=-.25
def camera(view):
 if view=='front': loc=Vector((6.4,-8.4,3.3));target=Vector((0,-.1,.43));ortho=5.75
 elif view=='rear':loc=Vector((-6.4,8.0,2.7));target=Vector((0,-.1,.40));ortho=5.75
 elif view=='wheel':loc=Vector((5,-5.0,1.4));target=Vector((.98,-1.45,.45));ortho=1.42
 else: raise ValueError(view)
 cam.location=loc;cam.rotation_euler=(target-loc).to_track_quat('-Z','Y').to_euler();d.type='ORTHO';d.ortho_scale=ortho
def write_geom(label,metadata):
 data={}; rows=[]
 for i,o in enumerate(objs):
  v,f,m=arrays(o)
  k=f'o{i:03d}';data[k+'_v']=v;data[k+'_f']=f;data[k+'_mat']=m
  data[k+'_uv_layers']=np.array(len(o.data.uv_layers),np.int16)
  nm=o.matrix_world.to_3x3().inverted().transposed()
  cn=np.array([tuple((nm@n.vector).normalized()) for n in o.data.corner_normals],np.float32)
  ls=np.array([t.loops[:] for t in o.data.loop_triangles],np.int32)
  data[k+'_corner_n']=cn[ls]
  if o.data.uv_layers:
   uv=np.array([u.uv[:] for u in o.data.uv_layers.active.data],np.float32)
   data[k+'_corner_uv']=uv[ls]
   for j,layer in enumerate(o.data.uv_layers):
    uvj=np.array([u.uv[:] for u in layer.data],np.float32)
    data[k+f'_corner_uv{j}']=uvj[ls]
  rows.append(dict(key=k,name=o.name,vertices=len(v),triangles=len(f),bbox=[v.min(0).tolist(),v.max(0).tolist()],materials=[m.name if m else '' for m in o.data.materials],uv_names=[l.name for l in o.data.uv_layers],has_custom_normals=o.data.has_custom_normals,**metadata.get(o.name,{})))
 suffix='-alluv'
 np.savez_compressed(out/f'{label}{suffix}-geometry.npz',**data)
 (out/f'{label}{suffix}-geometry.json').write_text(json.dumps(rows,indent=2))
 return sum(r['triangles'] for r in rows)
labels=[mvariant]
if 'mask' in args:
 floor.hide_render=True
 mm=bpy.data.materials.new('Solid silhouette');mm.use_nodes=True;nt=mm.node_tree;nt.nodes.clear();em=nt.nodes.new('ShaderNodeEmission');em.inputs['Color'].default_value=(1,1,1,1);outnode=nt.nodes.new('ShaderNodeOutputMaterial');nt.links.new(em.outputs[0],outnode.inputs['Surface']);scene.view_layers[0].material_override=mm
 scene.render.film_transparent=True;scene.render.image_settings.color_mode='RGBA';scene.cycles.samples=8;scene.cycles.use_adaptive_sampling=False;scene.cycles.max_bounces=1
for label in labels:
 t=time.perf_counter();stats={}
 print('LOD',label, sum(len(o.data.loop_triangles) for o in objs) if 'skipgeom' in args else write_geom(label,stats),'prep_sec',time.perf_counter()-t,flush=True)
 for view in ([] if 'geometry' in args else [x for x in ('front','rear','wheel') if x in args] or ['front'] if 'pilot' in args else [x for x in ('front','rear','wheel') if x in args] or ['front','rear','wheel']):
  camera(view);scene.render.filepath=str(out/f'{"mask-" if "mask" in args else "presentation-" if "unbranded" in args else ""}{label}-{view}.png');st=time.perf_counter();bpy.ops.render.render(write_still=True);print('RENDER',label,view,time.perf_counter()-st,flush=True)

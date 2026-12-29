"""Neutral CC0 ornament static product render, fixed scene across actual imported LODs."""
import bpy, numpy as np, json, pathlib,sys,time,math,hashlib
from mathutils import Vector
P=pathlib.Path(__file__).resolve().parent;S=P/'source';O=P/'results';O.mkdir(exist_ok=True)
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
label=args[0] if args else 'reference'
src=S/'lion_head_2k.gltf' if label=='reference' else O/(label+'.gltf')
assert src.is_file()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(src))
bpy.context.view_layer.update()
objs=[o for o in bpy.context.scene.objects if o.type=='MESH'];assert len(objs)==1
o=objs[0];m=o.data;m.calc_loop_triangles()
v=np.array([tuple(o.matrix_world@q.co) for q in m.vertices],np.float64)
f=np.array([q.vertices[:] for q in m.loop_triangles],np.int32)
mat=np.array([q.material_index for q in m.loop_triangles],np.int16)
nm=o.matrix_world.to_3x3().inverted().transposed()
n=np.array([tuple((nm@q.vector).normalized()) for q in m.corner_normals],np.float32)
ls=np.array([q.loops[:] for q in m.loop_triangles],np.int32)
uv=np.array([q.uv[:] for q in m.uv_layers.active.data],np.float32)
np.savez_compressed(O/f'{label}-geometry.npz',vertices_m=v,faces=f,corner_normals=n[ls],corner_uv=uv[ls],material_index=mat)
meta={'label':label,'vertices':len(v),'triangles':len(f),'bounds_m':[v.min(0).tolist(),v.max(0).tolist()],'material_slots':[q.name for q in m.materials],'uv_names':[q.name for q in m.uv_layers],'custom_normals':m.has_custom_normals,'images':[(i.name,list(i.size),i.colorspace_settings.name) for i in bpy.data.images if i.source=='FILE'],'scope':'Original CC0 decorative ornament and index-only LOD, static museum-style product art; no game/runtime'}
(O/f'{label}-geometry.json').write_text(json.dumps(meta,indent=2));print('GEOMETRY',meta,flush=True)
if 'geometry' in args:sys.exit(0)
# Stage unchanged: source model grounded at z=0, neutral ivory-grey dark museum tabletop and fixed softbox rig.
def material(name,color,rough):
 mat=bpy.data.materials.new(name);mat.use_nodes=True;bs=mat.node_tree.nodes['Principled BSDF'];bs.inputs['Base Color'].default_value=(*color,1);bs.inputs['Roughness'].default_value=rough;return mat
bpy.ops.mesh.primitive_plane_add(size=40,location=(0,0,-.0006));floor=bpy.context.object;floor.name='Neutral exhibit surface';floor.data.materials.append(material('Warm neutral museum stage',(.115,.105,.09),.72))
def area(name,loc,target,sx,sy,power,color):
 d=bpy.data.lights.new(name,'AREA');d.shape='RECTANGLE';d.size=sx;d.size_y=sy;d.energy=power;d.color=color
 a=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(a);a.location=loc;a.rotation_euler=(Vector(target)-a.location).to_track_quat('-Z','Y').to_euler()
area('Museum key',(-.55,-.52,.70),(0,0,.25),.33,.68,24,(1,.91,.76))
area('Soft cool fill',(.50,-.25,.50),(0,0,.24),.60,.60,10,(.80,.91,1))
area('Rim',(0,.58,.57),(0,0,.24),.45,.30,13,(1,.91,.76))
s=bpy.context.scene;s.world=bpy.data.worlds.new('Neutral studio world');s.world.use_nodes=True;s.world.node_tree.nodes['Background'].inputs['Color'].default_value=(.37,.42,.52,1);s.world.node_tree.nodes['Background'].inputs['Strength'].default_value=.22
camd=bpy.data.cameras.new('Camera');cam=bpy.data.objects.new('Camera',camd);bpy.context.collection.objects.link(cam);s.camera=cam;camd.type='ORTHO'
def camera(view):
 if view=='overview':pos=(.46,-.88,.50);aim=(0,0,.217);camd.ortho_scale=.62
 elif view=='macro':pos=(-.36,-.72,.48);aim=(0,-.015,.315);camd.ortho_scale=.28
 elif view=='rear':pos=(-.65,.65,.51);aim=(0,0,.217);camd.ortho_scale=.62
 else:raise ValueError(view)
 cam.location=pos;cam.rotation_euler=(Vector(aim)-cam.location).to_track_quat('-Z','Y').to_euler()
pilot='pilot' in args
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=24 if pilot else 96;s.cycles.use_denoising=False;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.028;s.cycles.seed=47;s.render.threads_mode='FIXED';s.render.threads=2;s.render.resolution_x=640 if pilot else 960;s.render.resolution_y=640 if pilot else 960;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.exposure=-.2
views=[x for x in ('overview','macro','rear') if x in args] or ['overview','macro']
for v in views:
 camera(v);s.render.filepath=str(O/(f'{label}-{v}'+('.pilot.png' if pilot else '.png')));t=time.perf_counter();bpy.ops.render.render(write_still=True);print('RENDER',label,v,time.perf_counter()-t,flush=True)

"""Neutral material swatch, actual Cycles render with identical geometry/light.
Run Blender 4.3: -b --factory-startup -t 4 -P render.py -- maps output 64
"""
import bpy,sys
from pathlib import Path
from mathutils import Vector

a=sys.argv[sys.argv.index('--')+1:];maps=Path(a[0]).resolve();out=Path(a[1]).resolve();samples=int(a[2]);out.mkdir(parents=True,exist_ok=True)
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.samples=samples;s.cycles.use_adaptive_sampling=True;s.cycles.adaptive_threshold=.045
s.cycles.use_denoising=False;s.cycles.max_bounces=5;s.cycles.seed=91;s.view_settings.view_transform='AgX'
s.render.image_settings.file_format='PNG';s.world.color=(.10,.10,.10)
dx,dy,dz=1.,23./32.,1.
# One closed cuboid, exact per-face parameterization matching model::face.
points=[(-dx,-dy,-dz),(dx,-dy,-dz),(dx,dy,-dz),(-dx,dy,-dz),(-dx,-dy,dz),(dx,-dy,dz),(dx,dy,dz),(-dx,dy,dz)]
faces=[(4,5,6,7),(3,2,1,0),(0,1,5,4),(2,3,7,6),(3,0,4,7),(1,2,6,5)]
uvs=[[(0,0),(1,0),(1,1),(0,1)],[(0,1),(1,1),(1,0),(0,0)],[(0,0),(1,0),(1,1),(0,1)],[(1,0),(0,0),(0,1),(1,1)],[(1,0),(0,0),(0,1),(1,1)],[(0,0),(1,0),(1,1),(0,1)]]
mesh=bpy.data.meshes.new('One common solid wood specimen');mesh.from_pydata(points,[],faces);mesh.update()
uv=mesh.uv_layers.new(name='Shared world-coordinate cuts')
for poly,coords in zip(mesh.polygons,uvs):
 for li,pos in zip(poly.loop_indices,coords):uv.data[li].uv=pos
 poly.material_index=poly.index
obj=bpy.data.objects.new('Machined hardwood swatch',mesh);bpy.context.collection.objects.link(obj)
bev=obj.modifiers.new('Subtle machined bevel','BEVEL');bev.width=.009;bev.segments=3
obj.modifiers.new('Weighted normals','WEIGHTED_NORMAL')
obj.location.z=1.0
def mat(name,color,rough,metal=0.):
 m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF')
 p.inputs['Base Color'].default_value=(*color,1);p.inputs['Roughness'].default_value=rough;p.inputs['Metallic'].default_value=metal
 return m,p
stage,_=mat('Neutral dark grey studio',(.034,.037,.042),.6)
bpy.ops.mesh.primitive_plane_add(size=100,location=(0,0,-.012));bpy.context.object.data.materials.append(stage)
def area(name,loc,energy,size,color):
 bpy.ops.object.light_add(type='AREA',location=loc);o=bpy.context.object;o.name=name;o.data.energy=energy;o.data.shape='DISK';o.data.size=size;o.data.color=color
 o.rotation_euler=(Vector((0,0,1.))-o.location).to_track_quat('-Z','Y').to_euler()
area('Diffuse warm key',(-3,-4,6),520,4.5,(1.,.94,.86));area('Cool fill',(4,-1,4),260,3.5,(.88,.94,1.));area('Raking rim',(3,4,3.2),180,2.4,(1.,.95,.9))
bpy.ops.object.camera_add(location=(3.4,-5.2,4.5));cam=bpy.context.object;cam.data.type='ORTHO';s.camera=cam
def set_camera(kind):
 if kind=='cube':
  cam.location=(3.4,-5.2,4.6);target=Vector((0,0,1.));cam.data.ortho_scale=3.93;s.render.resolution_x=s.render.resolution_y=1000
 else:
  cam.location=(.36,-.78,6.);target=Vector((0,0,1.6));cam.data.ortho_scale=2.32;s.render.resolution_x=1000;s.render.resolution_y=800
 cam.rotation_euler=(target-cam.location).to_track_quat('-Z','Y').to_euler()
s.render.resolution_percentage=100
for label in ([a[3]] if len(a)>3 else ['baseline','anatomy']):
 mesh.materials.clear()
 for f in range(6):
  m,p=mat(f'{label} cut {f}',(.4,.21,.1),.46);nodes=m.node_tree.nodes;links=m.node_tree.links
  p.inputs['Coat Weight'].default_value=.045;p.inputs['Coat Roughness'].default_value=.40
  for k,dest in [('color','Base Color'),('rough','Roughness'),('height',None)]:
   t=nodes.new('ShaderNodeTexImage');t.image=bpy.data.images.load(str(maps/f'{label}-{f}-{k}.png'),check_existing=True);t.interpolation='Linear'
   if k!='color':t.image.colorspace_settings.name='Non-Color'
   if dest:links.new(t.outputs['Color'],p.inputs[dest])
   else:
    bump=nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.78;bump.inputs['Distance'].default_value=.24/32.
    links.new(t.outputs['Color'],bump.inputs['Height']);links.new(bump.outputs['Normal'],p.inputs['Normal'])
  mesh.materials.append(m)
 # Material indices survive clear/append only if set explicitly.
 for q in mesh.polygons:q.material_index=q.index
 for kind in ([a[4]] if len(a)>4 else ['cube','macro']):
  set_camera(kind);s.render.filepath=str(out/f'{label}-{kind}.png')
  bpy.ops.render.render(write_still=True)

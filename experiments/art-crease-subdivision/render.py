"""Matched CPU gallery render of actual Catmull–Clark output meshes.
blender -b -t 2 --python experiments/art-crease-subdivision/render.py -- /path/prefix [close]
"""
import bpy,sys
from pathlib import Path
from mathutils import Vector
args=sys.argv[sys.argv.index('--')+1:];prefix=Path(args[0]).resolve()
close=len(args)>1 and args[1]=='close'
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.device='CPU'
scene.cycles.samples=40;scene.cycles.use_adaptive_sampling=True;scene.cycles.adaptive_threshold=0.05
scene.cycles.use_denoising=False;scene.cycles.seed=1193
scene.render.threads_mode='FIXED';scene.render.threads=2
scene.render.resolution_x=760;scene.render.resolution_y=920;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX';scene.render.image_settings.file_format='PNG'
scene.world=bpy.data.worlds.new('Gallery');scene.world.color=(0.075,0.09,0.12)
def material(name,col,metal,rough,coat=0):
    m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value=(*col,1);p.inputs['Metallic'].default_value=metal;p.inputs['Roughness'].default_value=rough
    p.inputs['Coat Weight'].default_value=coat;p.inputs['Coat Roughness'].default_value=0.24
    return m
porcelain=material('Satin ice-blue ceramic',(0.25,0.45,0.66),0.04,0.28,0.30)
plinth=material('Dark honed stone',(0.044,0.054,0.072),0.08,0.62)
floor=material('Gallery floor',(0.018,0.026,0.038),0.,0.68)
bpy.ops.mesh.primitive_cylinder_add(vertices=96,radius=0.57,depth=0.14,location=(0,0,-0.07))
ob=bpy.context.object;ob.data.materials.append(plinth)
bevel=ob.modifiers.new('Plinth edge','BEVEL');bevel.width=0.014;bevel.segments=3
for p in ob.data.polygons:p.use_smooth=True
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-0.141));bpy.context.object.data.materials.append(floor)
center=Vector((0,0,1.02))
def lamp(name,pos,power,size,color,size_y):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=size;d.size_y=size_y;d.color=color
    ob=bpy.data.objects.new(name,d);scene.collection.objects.link(ob);ob.location=pos;ob.rotation_euler=(center-ob.location).to_track_quat('-Z','Y').to_euler()
lamp('Narrow grazing softbox',(-2.5,-2.8,2.95),340,0.85,(0.94,0.97,1.),2.6)
lamp('Warm back softbox',(2.2,1.7,2.7),250,0.9,(1.,0.80,0.58),2.4)
lamp('Cool fill',(2.9,-2.0,1.2),90,1.5,(0.62,0.79,1.),2.3)
if close:center=Vector((0,0,0.85))
d=bpy.data.cameras.new('Fixed gallery camera');cam=bpy.data.objects.new('Fixed gallery camera',d);scene.collection.objects.link(cam);scene.camera=cam
cam.location=center+Vector((1.7,-6.1,1.03));cam.rotation_euler=(center-cam.location).to_track_quat('-Z','Y').to_euler()
d.type='ORTHO';d.ortho_scale=1.42 if close else 2.56
for name in ('smooth','crease'):
    verts=[];faces=[]
    for line in Path(str(prefix)+'-'+name+'.obj').read_text().splitlines():
        s=line.split()
        if not s:continue
        if s[0]=='v':verts.append(tuple(map(float,s[1:])))
        elif s[0]=='f':faces.append(tuple(int(v)-1 for v in s[1:]))
    assert all(len(f)==4 for f in faces)
    mesh=bpy.data.meshes.new(name);mesh.from_pydata(verts,[],faces);mesh.update()
    ob=bpy.data.objects.new(name+' actual subdivided ceramic',mesh);scene.collection.objects.link(ob);mesh.materials.append(porcelain)
    for p in mesh.polygons:p.use_smooth=True
    # No Blender subdivision, bevel, modifier or normal split on specimen.
    scene.render.filepath=str(prefix)+'-'+name+('-close' if close else '')+'.png'
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(ob,do_unlink=True);bpy.data.meshes.remove(mesh)

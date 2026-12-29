"""Matched neutral sculpture studio from actual exported OBJ mesh triangles.
blender -b -t 2 --python experiments/art-rotation-minimizing-frame/render.py -- /path/prefix [close]
"""
import bpy,sys,math
from pathlib import Path
from mathutils import Vector
args=sys.argv[sys.argv.index('--')+1:]
prefix=Path(args[0]).resolve()
close=len(args)>1 and args[1]=='close'
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.device='CPU'
scene.cycles.samples=40;scene.cycles.use_adaptive_sampling=True;scene.cycles.adaptive_threshold=0.05
scene.cycles.use_denoising=False;scene.cycles.seed=1583
scene.render.threads_mode='FIXED';scene.render.threads=2
scene.render.resolution_x=740;scene.render.resolution_y=1000;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX';scene.render.image_settings.file_format='PNG'
scene.world=bpy.data.worlds.new('Sculpture studio');scene.world.color=(0.085,0.10,0.14)
def material(name,col,metal,rough,coat=0):
    m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value=(*col,1);p.inputs['Metallic'].default_value=metal;p.inputs['Roughness'].default_value=rough
    p.inputs['Coat Weight'].default_value=coat;p.inputs['Coat Roughness'].default_value=0.24
    return m
blue=material('Deep midnight enamel',(0.022,0.11,0.23),0.30,0.26,0.5)
gold=material('Champagne bronze inlay',(0.65,0.40,0.15),0.83,0.28,0.2)
dark=material('Dark anodized inlay',(0.025,0.033,0.042),0.62,0.33,0.1)
stone=material('Dark honed stone',(0.042,0.055,0.075),0.12,0.68)
floor=material('Studio floor',(0.016,0.026,0.043),0.,0.64)
def cylinder(name,location,radius,height,mat):
    bpy.ops.mesh.primitive_cylinder_add(vertices=96,radius=radius,depth=height,location=location)
    ob=bpy.context.object;ob.name=name;ob.data.materials.append(mat)
    bevel=ob.modifiers.new('Plinth edge','BEVEL');bevel.width=0.009;bevel.segments=3
    for p in ob.data.polygons:p.use_smooth=True
    return ob
# same base and endpoint position in both variants.
start=Vector((0.76*math.sin(-2.8),0.22*math.sin(-5.6),1.54+0.51*(-2.8)))
cylinder('Shared black pedestal',(start.x,start.y,0.045),0.31,0.09,stone)
cylinder('Small brass support',(start.x,start.y,0.090),0.065,0.035,gold)
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-0.002));bpy.context.object.data.materials.append(floor)
center=Vector((0,0,1.57))
def lamp(name,pos,power,size,color,shape='RECTANGLE',size_y=None):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape=shape;d.size=size;d.color=color
    if size_y is not None:d.size_y=size_y
    ob=bpy.data.objects.new(name,d);scene.collection.objects.link(ob);ob.location=pos
    ob.rotation_euler=(center-ob.location).to_track_quat('-Z','Y').to_euler()
lamp('Tall softbox',(-2.6,-3.2,3.9),540,1.6,(0.92,0.97,1.),size_y=4.0)
lamp('Warm rim',(2.3,1.6,3.5),390,1.35,(1.,0.78,0.50),size_y=3.0)
lamp('Cool fill',(2.4,-3.6,1.2),120,1.6,(0.58,0.77,1.),size_y=2.6)
d=bpy.data.cameras.new('Fixed sculpture view');cam=bpy.data.objects.new('Fixed sculpture view',d);scene.collection.objects.link(cam);scene.camera=cam
if close:center=Vector((0,0,1.54))
cam.location=center+Vector((1.05,-7.4,0.63));cam.rotation_euler=(center-cam.location).to_track_quat('-Z','Y').to_euler()
d.type='ORTHO';d.ortho_scale=1.28 if close else 3.48
for name in ('frenet','rmf'):
    vertices=[];faces=[];mats=[];active=0
    mapping={'blue-enamel':0,'warm-inlay':1,'dark-inlay':2}
    for line in Path(str(prefix)+'-'+name+'.obj').read_text().splitlines():
        s=line.split()
        if not s:continue
        if s[0]=='v':vertices.append(tuple(map(float,s[1:])))
        elif s[0]=='f':faces.append(tuple(int(v)-1 for v in s[1:]));mats.append(active)
        elif s[0]=='usemtl':active=mapping[s[1]]
    assert len(vertices)==3842 and len(faces)==7680
    mesh=bpy.data.meshes.new(name);mesh.from_pydata(vertices,[],faces);mesh.update()
    ob=bpy.data.objects.new(name+' actual triangular sculpture',mesh);scene.collection.objects.link(ob)
    for m in (blue,gold,dark):mesh.materials.append(m)
    for i,p in enumerate(mesh.polygons):p.material_index=mats[i];p.use_smooth=i<7632
    scene.render.filepath=str(prefix)+'-'+name+('-close' if close else '')+'.png'
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(ob,do_unlink=True);bpy.data.meshes.remove(mesh)

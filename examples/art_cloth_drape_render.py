"""Gallery witness from actual standalone solver OBJ files.
blender -b -t 2 --python examples/art_cloth_drape_render.py -- /path/prefix
Optional final args: 1 to render low pair only; or all (default 5 images).
"""
import bpy,sys,math
from pathlib import Path
from mathutils import Vector
args=sys.argv[sys.argv.index('--')+1:]
prefix=Path(args[0]).resolve()
names=['pbd-low','xpbd-low','pbd-high','xpbd-high','xpbd-fine']
if len(args)>1 and args[1]=='1':names=names[:2]
nominal=len(args)>1 and args[1]=='nominal'
if nominal:names=['pbd-nominal','xpbd-nominal','xpbd-fine']
def load(label):
    vertices=[];uv=[];faces=[]
    for line in Path(str(prefix)+'-'+label+'.obj').read_text().splitlines():
        s=line.split()
        if not s:continue
        if s[0]=='v':vertices.append(tuple(map(float,s[1:])))
        if s[0]=='vt':uv.append(tuple(map(float,s[1:])))
        if s[0]=='f':faces.append(tuple(int(v.split('/')[0])-1 for v in s[1:]))
    assert len(vertices)==31*37 and len(uv)==len(vertices) and len(faces)==30*36*2
    return vertices,uv,faces
# Fixed framing chosen from all five displayed configurations (even if
# rendering the low pair only); no per-image crop or lighting changes.
allv=[p for name in (names if nominal else ['pbd-low','xpbd-low','pbd-high','xpbd-high','xpbd-fine']) for p in load(name)[0]]
zmin=min(p[2] for p in allv);xmin=min(p[0] for p in allv);xmax=max(p[0] for p in allv)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene
scene.render.engine='CYCLES';scene.cycles.device='CPU';scene.cycles.samples=28
scene.cycles.use_denoising=False;scene.cycles.use_adaptive_sampling=True
scene.cycles.adaptive_threshold=0.06;scene.cycles.seed=723
scene.render.threads_mode='FIXED';scene.render.threads=2
scene.render.resolution_x=640;scene.render.resolution_y=760;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX';scene.render.image_settings.file_format='PNG'
scene.world=bpy.data.worlds.new('Gallery');scene.world.color=(0.09,0.11,0.15)
def mat(name,color,rough,metal=0):
    m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value=(*color,1);p.inputs['Roughness'].default_value=rough;p.inputs['Metallic'].default_value=metal
    return m
fabric=mat('Blue linen, procedural weave',(0.11,0.23,0.33),0.80)
p=fabric.node_tree.nodes.get('Principled BSDF');p.inputs['Sheen Weight'].default_value=0.23
nodes=fabric.node_tree.nodes;links=fabric.node_tree.links
uv=nodes.new('ShaderNodeTexCoord');split=nodes.new('ShaderNodeSeparateXYZ');links.new(uv.outputs['UV'],split.inputs[0])
def edge(op,source,v):
    n=nodes.new('ShaderNodeMath');n.operation=op;links.new(source,n.inputs[0]);n.inputs[1].default_value=v;return n.outputs[0]
a=edge('LESS_THAN',split.outputs['X'],0.032)
b=edge('GREATER_THAN',split.outputs['X'],0.968)
c=edge('LESS_THAN',split.outputs['Y'],0.033)
def maximum(a,b):
    n=nodes.new('ShaderNodeMath');n.operation='MAXIMUM';links.new(a,n.inputs[0]);links.new(b,n.inputs[1]);return n.outputs[0]
mix=nodes.new('ShaderNodeMixRGB');mix.blend_type='MIX';mix.inputs[1].default_value=(0.11,0.23,0.33,1);mix.inputs[2].default_value=(0.40,0.43,0.36,1)
links.new(maximum(maximum(a,b),c),mix.inputs[0]);links.new(mix.outputs[0],p.inputs['Base Color'])
noise=nodes.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=170.;noise.inputs['Detail'].default_value=2.
links.new(uv.outputs['UV'],noise.inputs['Vector'])
bump=nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=0.16;bump.inputs['Distance'].default_value=0.0006
links.new(noise.outputs['Fac'],bump.inputs['Height']);links.new(bump.outputs[0],p.inputs['Normal'])
wall=mat('Gallery wall',(0.043,0.057,0.075),0.86)
brass=mat('Warm bronze rail',(0.36,0.27,0.14),0.36,0.73)
center=Vector(((xmin+xmax)/2,0,zmin*0.48))
def cube(name,location,scale,material):
    bpy.ops.mesh.primitive_cube_add(size=1,location=location);ob=bpy.context.object;ob.name=name;ob.dimensions=scale;ob.data.materials.append(material);return ob
cube('Background gallery',(0,0.55,center.z),(9,0.04,9),wall)
# Actual pinned points from fine configuration; decorative hangers only.
pinned=load('xpbd-fine')[0]
def rod(a,b,r,material):
    v=Vector(b)-Vector(a);mid=(Vector(a)+Vector(b))/2
    bpy.ops.mesh.primitive_cylinder_add(vertices=28,radius=r,depth=v.length,location=mid);ob=bpy.context.object
    ob.rotation_euler=v.to_track_quat('Z','Y').to_euler();ob.data.materials.append(material)
    for p in ob.data.polygons:p.use_smooth=True
rod((-0.64,0.045,0.095),(0.64,0.045,0.095),0.013,brass)
for i in range(0,31,5):
    p=pinned[i];rod((p[0],0.045,0.095),(p[0],p[1],p[2]+0.006),0.0065,brass)
def light(name,xyz,power,size,color):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='DISK';d.size=size;d.color=color
    obj=bpy.data.objects.new(name,d);scene.collection.objects.link(obj);obj.location=xyz
    obj.rotation_euler=(center-obj.location).to_track_quat('-Z','Y').to_euler()
light('Large grazing key',(-1.8,-1.6,0.9),360,1.1,(1.,0.84,0.69))
light('Cool soft fill',(1.6,-1.4,-0.1),95,1.4,(0.58,0.73,1.))
light('Overhead edge',(0.7,0.1,1.4),95,0.7,(0.92,0.97,1.))
d=bpy.data.cameras.new('Fixed gallery view');cam=bpy.data.objects.new('Fixed gallery view',d);scene.collection.objects.link(cam);scene.camera=cam
cam.location=center+Vector((2.0,-5.4,0.65));cam.rotation_euler=(center-cam.location).to_track_quat('-Z','Y').to_euler()
d.type='ORTHO';d.ortho_scale=max(2.15,(0.19-zmin)*1.13,(xmax-xmin)*1.23*760/640)
for name in names:
    vertices,uvs,faces=load(name)
    mesh=bpy.data.meshes.new(name);mesh.from_pydata(vertices,[],faces);mesh.update()
    layer=mesh.uv_layers.new(name='MaterialCoordinates')
    for loop in mesh.loops:layer.data[loop.index].uv=uvs[loop.vertex_index]
    ob=bpy.data.objects.new('Simulated cloth '+name,mesh);scene.collection.objects.link(ob);mesh.materials.append(fabric)
    for poly in mesh.polygons:poly.use_smooth=True
    # Tiny visible edge thickness only; no subdivision or geometric smoothing.
    solid=ob.modifiers.new('Display edge thickness only','SOLIDIFY');solid.thickness=0.001;solid.offset=0
    scene.render.filepath=str(prefix)+'-'+name+('-tight' if nominal else '')+'.png';bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(ob,do_unlink=True);bpy.data.meshes.remove(mesh)
print('fixed gallery scale',d.ortho_scale,'fixed lowest z',zmin)

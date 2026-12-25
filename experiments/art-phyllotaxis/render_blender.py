"""Matched actual Cycles render: botanical-inspired decorative cast sculpture."""
import bpy,sys,math,random
from mathutils import Vector
from pathlib import Path
sys.path.insert(0,str(Path(__file__).parent))
from phyllotaxis import cap_points
out=Path(sys.argv[sys.argv.index('--')+1])
mode=sys.argv[sys.argv.index('--')+2]
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=64;s.cycles.use_denoising=False;s.cycles.seed=18
s.cycles.max_bounces=5;s.render.resolution_x=900;s.render.resolution_y=840;s.render.resolution_percentage=100
s.world.color=(.10,.10,.10);s.view_settings.view_transform='AgX';s.view_settings.look='AgX - Medium High Contrast'
def mat(name,col,rough,metal=0):
    m=bpy.data.materials.new(name); m.use_nodes=True;b=m.node_tree.nodes.get('Principled BSDF');b.inputs['Base Color'].default_value=(*col,1);b.inputs['Metallic'].default_value=metal;b.inputs['Roughness'].default_value=rough;return m,b
def mesh(name,v,f,m):
    d=bpy.data.meshes.new(name);d.from_pydata(v,[],f);d.update();d.materials.append(m)
    for p in d.polygons:p.use_smooth=True
    return d
def object(name,d):
    o=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(o);return o
def cylinder(name,r,h,z,m):
    bpy.ops.mesh.primitive_cylinder_add(vertices=160,radius=r,depth=h,location=(0,0,z));o=bpy.context.object;o.name=name;o.data.materials.append(m)
    b=o.modifiers.new('Edge bevel','BEVEL');b.width=.024;b.segments=4;o.modifiers.new('Normals','WEIGHTED_NORMAL')
    return o
rim,_=mat('Bronze rim',(.19,.092,.035),.32,.74)
base,_=mat('Dark oxidized bronze',(.023,.066,.054),.42,.68)
floor,_=mat('Black gallery tabletop',(.025,.029,.032),.51)
seed,b=mat('Hand cast metallic glaze',(.45,.23,.07),.31,.65)
nodes=seed.node_tree.nodes;links=seed.node_tree.links
info=nodes.new('ShaderNodeObjectInfo');ramp=nodes.new('ShaderNodeValToRGB')
ramp.color_ramp.elements.remove(ramp.color_ramp.elements[1])
for i,(pos,color) in enumerate([(0,(.048,.15,.11,1)),(.22,(.12,.25,.16,1)),(.48,(.31,.2,.071,1)),(.76,(.5,.29,.095,1)),(1,(.68,.42,.18,1))]):
    e=ramp.color_ramp.elements[0] if i==0 else ramp.color_ramp.elements.new(pos);e.position=pos;e.color=color
links.new(info.outputs['Random'],ramp.inputs[0]);links.new(ramp.outputs[0],b.inputs['Base Color'])
noise=nodes.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=26;noise.inputs['Detail'].default_value=3
bump=nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.22;bump.inputs['Distance'].default_value=.00085
links.new(noise.outputs['Fac'],bump.inputs['Height']);links.new(bump.outputs[0],b.inputs['Normal'])
R=1.5; theta=math.radians(55); zbase=R*math.cos(theta);rbase=R*math.sin(theta)
# Dome, identical in every alternative. z=0.1 at rim.
v=[(0,0,R-zbase+.10)];f=[];rings=40;segs=160
for j in range(1,rings+1):
    a=theta*j/rings
    for k in range(segs):
        t=2*math.pi*k/segs;v.append((R*math.sin(a)*math.cos(t),R*math.sin(a)*math.sin(t),R*math.cos(a)-zbase+.10))
for k in range(segs):f.append((0,1+k,1+(k+1)%segs))
for j in range(1,rings):
    for k in range(segs):
        a=1+(j-1)*segs+k;an=1+(j-1)*segs+(k+1)%segs
        f.append((a,a+segs,an+segs,an))
d=mesh('Spherical ceramic cap',v,f,base);object('Cap',d);cylinder('Foot',rbase+.025,.13,.065,rim)
# One repeated ribbed, tapered seed mesh, linked 900 times (no unique geometry).
v=[];f=[];segments=16;levels=16
for j in range(1,levels):
    u=math.pi*j/levels
    z=.034*math.cos(u)
    rad=math.sin(u)*(.91+.09*math.cos(u))
    for k in range(segments):
        a=2*math.pi*k/segments
        rib=1+.075*math.cos(5*a)
        v.append((.0285*rad*math.cos(a)*rib,.0225*rad*math.sin(a)*rib,z))
for j in range(levels-2):
    for k in range(segments):
        a=j*segments+k;an=j*segments+(k+1)%segments;f.append((a,an,an+segments,a+segments))
top=len(v);v.append((0,0,.034));bottom=len(v);v.append((0,0,-.034))
for k in range(segments):
    kn=(k+1)%segments
    f.append((top,kn,k))
    f.append((bottom,(levels-2)*segments+k,(levels-2)*segments+kn))
d=mesh('Shared cast seed',v,[tuple(reversed(x)) for x in f],seed)
rng=random.Random(421)
for i,p in enumerate(cap_points(900,mode=mode)):
    n=Vector(p).normalized();o=object(f'Seed-{i:04d}',d)
    o.location=Vector(p)+Vector((0,0,.1-zbase))+n*.021
    tangent=Vector((-n.y,n.x,0)).normalized()
    # tilted toward local tangent, matched across all samples.
    axis=(n*.88+tangent*.47).normalized();o.rotation_mode='QUATERNION';o.rotation_quaternion=axis.to_track_quat('Z','Y')
    o.scale=(1+rng.uniform(-.05,.05),1+rng.uniform(-.05,.05),1+rng.uniform(-.08,.08))
bpy.ops.mesh.primitive_plane_add(size=200);bpy.context.object.data.materials.append(floor)
def area(name,loc,power,size,size_y):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=size;d.size_y=size_y
    ob=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(ob);ob.location=loc;ob.rotation_euler=(Vector((0,0,.3))-ob.location).to_track_quat('-Z','Y').to_euler()
area('Softbox key',(-3,-2,5),420,2.5,1.6);area('Fill',(3,-2,3),155,3,2);area('Rim',(0,3,3),275,3,.7)
bpy.ops.object.camera_add(location=(0,-3.6,5.8));cam=bpy.context.object;cam.rotation_euler=(Vector((0,0,.29))-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=2.9;s.camera=cam
s.render.filepath=str(out/f'{mode}.png')
print('SHARED_MESH',len(d.vertices),len(d.polygons),sum(len(x.data.vertices) for x in bpy.data.objects if x.name.startswith('Seed-')),len(set(x.data for x in bpy.data.objects if x.name.startswith('Seed-'))))
bpy.ops.render.render(write_still=True)

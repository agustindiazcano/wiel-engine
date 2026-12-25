"""Decorative optical plate with finite-grating color field on real 3-D geometry.
The spectral term is a prescribed single-light outgoing radiance proxy, not
a dynamically evaluated spectral Cycles BSDF or calibrated specimen."""
import bpy,sys,math
from mathutils import Vector
from pathlib import Path
import numpy as np
sys.path.insert(0,str(Path(__file__).parent))
from diffraction import spectrum, lookup, Y
out=Path(sys.argv[sys.argv.index('--')+1]);out.mkdir(parents=True,exist_ok=True)
mode=sys.argv[sys.argv.index('--')+2]
angle=float(sys.argv[sys.argv.index('--')+3])
bpy.ops.object.select_all(action='SELECT');bpy.ops.object.delete(use_global=False)
s=bpy.context.scene;s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=64;s.cycles.use_denoising=False;s.cycles.seed=17;s.cycles.max_bounces=5
s.render.resolution_x=900;s.render.resolution_y=720;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG'
s.world.color=(.07,.07,.07);s.view_settings.view_transform='AgX';s.view_settings.look='AgX - Medium High Contrast'
def mat(name,color,rough=.28,metal=0):
    m=bpy.data.materials.new(name);m.use_nodes=True;b=m.node_tree.nodes.get('Principled BSDF')
    b.inputs['Base Color'].default_value=(*color,1);b.inputs['Roughness'].default_value=rough;b.inputs['Metallic'].default_value=metal
    return m,b
def cylinder(name,radius,depth,z,m, bevel):
    bpy.ops.mesh.primitive_cylinder_add(vertices=160,radius=radius,depth=depth,location=(0,0,z))
    o=bpy.context.object;o.name=name;o.data.materials.append(m)
    mod=o.modifiers.new('Machined edge','BEVEL');mod.width=bevel;mod.segments=4
    o.modifiers.new('Weighted normals','WEIGHTED_NORMAL')
    for p in o.data.polygons:p.use_smooth=True
    return o
steel,b=mat('Silver anodized metal',(.23,.25,.27),.24,1)
base=cylinder('Machined backing',1.08,.14,.09,steel,.035)
m,b=mat('Grating optical proxy',(.035,.042,.055),.29,.92)
# planar front surface UV; actual physical grating response to chosen key
# and fixed view direction, with finite source angular spread.
bpy.ops.mesh.primitive_circle_add(vertices=256,radius=1.04,fill_type='NGON',location=(0,0,.166))
o=bpy.context.object;o.data.materials.append(m)
uv=o.data.uv_layers.new(name='Optical coordinates')
for poly in o.data.polygons:
    for li in poly.loop_indices:
        v=o.data.vertices[o.data.loops[li].vertex_index].co
        uv.data[li].uv=((v.x/1.04+1)/2,(v.y/1.04+1)/2)
campos=Vector((0,-5.4,4.4));v=np.array(campos.normalized())[:2]
a=math.radians(angle)
keypos=Vector((4.6*math.cos(a),4.6*math.sin(a),4.3))
n=768
q=(np.arange(n)+.5)/n*2-1
x,y=np.meshgrid(q,q);r=np.hypot(x,y);ux=x/np.maximum(r,1e-8);uy=y/np.maximum(r,1e-8)
table=spectrum(np.linspace(0,1500,8192))[0].astype(np.float32)
rgb=np.zeros((n,n,3))
for da,w in [(-.05,.08),(-.025,.24),(0,.36),(.025,.24),(.05,.08)]:
    l=np.array(Vector((4.6*math.cos(a+da),4.6*math.sin(a+da),4.3)).normalized())[:2]
    path=1320*((l[0]+v[0])*ux+(l[1]+v[1])*uy)
    assert np.max(abs(path))<=1500
    rgb+=w*lookup(path,table)
if mode=='gray': rgb=np.broadcast_to((rgb@Y)[...,None],rgb.shape)
rgba=np.ones((n,n,4),np.float32);rgba[:,:,:3]=rgb
im=bpy.data.images.new('Finite grating radiance',width=n,height=n,float_buffer=True)
im.colorspace_settings.name='Linear Rec.709';im.pixels.foreach_set(rgba.ravel());im.update()
nodel=m.node_tree.nodes;links=m.node_tree.links
tex=nodel.new('ShaderNodeTexImage');tex.image=im;links.new(tex.outputs['Color'],b.inputs['Emission Color']);b.inputs['Emission Strength'].default_value=1.7
# Subtle radial tracks on the physically rendered silver base.
coord=nodel.new('ShaderNodeTexCoord');sep=nodel.new('ShaderNodeVectorMath');sep.operation='SUBTRACT';sep.inputs[1].default_value=(.5,.5,0);links.new(coord.outputs['UV'],sep.inputs[0]);length=nodel.new('ShaderNodeVectorMath');length.operation='LENGTH';links.new(sep.outputs[0],length.inputs[0])
mul=nodel.new('ShaderNodeMath');mul.operation='MULTIPLY';mul.inputs[1].default_value=450;links.new(length.outputs['Value'],mul.inputs[0]);sin=nodel.new('ShaderNodeMath');sin.operation='SINE';links.new(mul.outputs[0],sin.inputs[0]);bump=nodel.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.035;bump.inputs['Distance'].default_value=.0005;links.new(sin.outputs[0],bump.inputs['Height']);links.new(bump.outputs[0],b.inputs['Normal'])
cylinder('Central hub',.22,.075,.185,steel,.018)
floor,fb=mat('Charcoal stone tabletop',(.036,.041,.048),.36,0)
bpy.ops.mesh.primitive_plane_add(size=200);bpy.context.object.data.materials.append(floor)
def area(name,loc,power,size,size_y):
 d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='RECTANGLE';d.size=size;d.size_y=size_y
 ob=bpy.data.objects.new(name,d);bpy.context.collection.objects.link(ob);ob.location=loc;ob.rotation_euler=(-ob.location).to_track_quat('-Z','Y').to_euler()
area('Key',keypos,55,2.0,1.15);area('Fill',(-3,-2,4),35,2,3);area('Rear strip',(0,3,2),90,2.2,.45)
bpy.ops.object.camera_add(location=campos);cam=bpy.context.object;cam.rotation_euler=(Vector((0,0,.1))-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=2.9;s.camera=cam
s.render.filepath=str(out/f'cycles-{angle:g}-{mode}.png')
bpy.ops.render.render(write_still=True)

"""Actual neutral leaf graph with curved lamina under matched studio lighting.
blender -b -t 2 --python examples/art_leaf_growth_render.py -- /path/prefix
"""
import bpy, sys, math, csv
from pathlib import Path
from mathutils import Vector
prefix=Path(sys.argv[sys.argv.index('--')+1]).resolve()
def width(y):
    t=max(0.,min(1.,y/1.5))
    return 0.465*max(0.,math.sin(math.pi*t))**0.73*(0.86+0.19*t)
def surface(x,y):
    t=max(0.,min(1.,y/1.5));w=max(1e-5,width(y));u=max(-1.,min(1.,x/w))
    # Shared curved lamina; a subtle fold and slight waviness at edges.
    return 0.065*math.sin(math.pi*t)*(1-u*u)+0.025*x*math.sin(1.5*math.pi*t)+0.011*u*u*math.sin(t*14+u*3)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.device='CPU'
scene.cycles.samples=40;scene.cycles.use_adaptive_sampling=True;scene.cycles.adaptive_threshold=0.05
scene.cycles.use_denoising=False;scene.cycles.seed=730
scene.render.threads_mode='FIXED';scene.render.threads=2
scene.render.resolution_x=760;scene.render.resolution_y=960;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX'
scene.render.image_settings.file_format='PNG'
scene.world=bpy.data.worlds.new('Dark specimen room');scene.world.color=(0.045,0.055,0.07)
def material(name,color,rough,translucent):
    m=bpy.data.materials.new(name);m.use_nodes=True
    n=m.node_tree.nodes;l=m.node_tree.links
    p=n.get('Principled BSDF');p.inputs['Base Color'].default_value=(*color,1);p.inputs['Roughness'].default_value=rough
    p.inputs['Coat Weight'].default_value=0.17
    diffuse=n.new('ShaderNodeBsdfTranslucent');diffuse.inputs['Color'].default_value=(*color,1)
    mix=n.new('ShaderNodeMixShader');mix.inputs[0].default_value=translucent
    l.new(p.outputs[0],mix.inputs[1]);l.new(diffuse.outputs[0],mix.inputs[2]);l.new(mix.outputs[0],n.get('Material Output').inputs['Surface'])
    return m,p,diffuse
leaf,p,diffuse=material('Lamina: illustrative chlorophyll',(0.11,0.27,0.026),0.43,0.78)
n=leaf.node_tree.nodes;l=leaf.node_tree.links
uv=n.new('ShaderNodeTexCoord');noise=n.new('ShaderNodeTexNoise');noise.inputs['Scale'].default_value=16.;noise.inputs['Detail'].default_value=3.0
l.new(uv.outputs['Generated'],noise.inputs['Vector'])
ramp=n.new('ShaderNodeValToRGB');ramp.color_ramp.elements[0].position=0.23;ramp.color_ramp.elements[0].color=(0.036,0.12,0.008,1)
ramp.color_ramp.elements[1].position=0.8;ramp.color_ramp.elements[1].color=(0.22,0.43,0.048,1)
l.new(noise.outputs['Fac'],ramp.inputs[0]);l.new(ramp.outputs[0],p.inputs['Base Color']);l.new(ramp.outputs[0],diffuse.inputs[0])
mic=n.new('ShaderNodeTexNoise');mic.inputs['Scale'].default_value=245.;mic.inputs['Detail'].default_value=2.
l.new(uv.outputs['Generated'],mic.inputs['Vector'])
bump=n.new('ShaderNodeBump');bump.inputs['Strength'].default_value=0.12;bump.inputs['Distance'].default_value=0.0007
l.new(mic.outputs['Fac'],bump.inputs['Height']);l.new(bump.outputs[0],p.inputs['Normal'])
vein,vp,vd=material('Veins: illustrative pale tissue',(0.36,0.48,0.10),0.58,0.47)
stem,_,_=material('Petiole',(0.18,0.30,0.045),0.53,0.4)
# Shared leaf mesh: same continuous outline and surface for both trees.
nx,ny=65,141
verts=[];faces=[]
for j in range(ny):
    y=0.0003+(1.4994*j/(ny-1));w=width(y)
    for i in range(nx):
        x=w*(2*i/(nx-1)-1)
        verts.append((x,y,surface(x,y)))
for j in range(ny-1):
    for i in range(nx-1):
        a=i+j*nx;faces.append((a,a+1,a+1+nx,a+nx))
def object_mesh(name,v,f,mat):
    mesh=bpy.data.meshes.new(name);mesh.from_pydata(v,[],f);mesh.update()
    ob=bpy.data.objects.new(name,mesh);scene.collection.objects.link(ob);mesh.materials.append(mat)
    for poly in mesh.polygons:poly.use_smooth=True
    return ob
body=object_mesh('Shared curved leaf lamina',verts,faces,leaf)
# No Solidify on translucency surface: one sheet representing thin lamina.
def tube(v,f,a,b,r0,r1,sides=7):
    a,b=Vector(a),Vector(b);axis=b-a
    if axis.length<1e-8:return
    tangent=axis.normalized();t=tangent.cross(Vector((0,0,1)))
    if t.length<1e-8:t=tangent.cross(Vector((1,0,0)))
    t.normalize();u=tangent.cross(t).normalized();base=len(v)
    for point,r in ((a,r0),(b,r1)):
        for j in range(sides):
            theta=math.tau*j/sides;v.append(tuple(point+r*(math.cos(theta)*t+math.sin(theta)*u)))
    for j in range(sides):
        k=(j+1)%sides;f.append((base+j,base+k,base+sides+k,base+sides+j))
    f.extend([tuple(base+j for j in range(sides-1,-1,-1)),tuple(base+sides+j for j in range(sides))])
v=[];f=[]
tube(v,f,(0,-0.17,-0.015),(0,0.015,surface(0,0.015)),0.007,0.010,12)
object_mesh('Shared petiole',v,f,stem)
# Blackened specimen support is far behind: only the actual lamina is lit
# from below by the broad translucent witness source.
bg=bpy.data.materials.new('Specimen background');bg.diffuse_color=(0.007,0.012,0.018,1)
bpy.ops.mesh.primitive_plane_add(size=8,location=(0,0.75,-1.5));bpy.context.object.data.materials.append(bg)
c=Vector((0,0.69,0.018))
def lamp(name,pos,power,size,color):
    d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='DISK';d.size=size;d.color=color
    o=bpy.data.objects.new(name,d);scene.collection.objects.link(o);o.location=pos;o.rotation_euler=(c-o.location).to_track_quat('-Z','Y').to_euler()
lamp('Broad transmitted key',(0.12,0.66,-0.77),170,1.45,(1.,0.93,0.68))
lamp('Soft grazing top',(-0.92,0.3,1.25),85,1.1,(0.77,0.94,1.))
lamp('Quiet edge',(0.95,1.35,0.7),24,0.7,(1.,0.85,0.54))
d=bpy.data.cameras.new('Specimen camera');cam=bpy.data.objects.new('Specimen camera',d);scene.collection.objects.link(cam);scene.camera=cam
cam.location=c+Vector((0.18,-0.21,2.8));cam.rotation_euler=(c-cam.location).to_track_quat('-Z','Y').to_euler()
d.type='ORTHO';d.ortho_scale=1.86
for name in ['uniform','attracted']:
    data=list(csv.DictReader(Path(str(prefix)+'-'+name+'.csv').open()))
    nodes=[(float(r['x']),float(r['y']),float(r['radius'])) for r in data]
    v=[];f=[]
    for i,r in enumerate(data):
        j=int(r['parent'])
        if j<0:continue
        assert j<i
        a,b=nodes[j],nodes[i]
        # Identical radius scaling and embedded centerline rule; measured
        # metrics use 2D centerlines, not the render geometry.
        p=(a[0],a[1],surface(a[0],a[1])+0.34*a[2])
        q=(b[0],b[1],surface(b[0],b[1])+0.34*b[2])
        tube(v,f,p,q,1.10*a[2],1.10*b[2],7)
    ob=object_mesh(name+' actual vein graph',v,f,vein)
    scene.render.filepath=str(prefix)+'-'+name+'.png';bpy.ops.render.render(write_still=True)
    mesh=ob.data;bpy.data.objects.remove(ob,do_unlink=True);bpy.data.meshes.remove(mesh)

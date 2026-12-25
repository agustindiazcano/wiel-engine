"""Independent, neutral linen swatch; no runtime integration. Blender 4.3."""
import bpy, math, random, argparse, sys
from mathutils import Vector
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from fiber_model import centerline,tessellation
p=argparse.ArgumentParser();p.add_argument('--out',required=True);p.add_argument('--variant',choices=['base','full','lod'],required=True);p.add_argument('--samples',type=int,default=28);p.add_argument('--size',type=int,default=900);p.add_argument('--view',choices=['macro','far'],default='macro');a=p.parse_args(sys.argv[sys.argv.index('--')+1:]);out=Path(a.out);out.mkdir(parents=True,exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.samples=a.samples;scene.cycles.use_denoising=False;scene.cycles.max_bounces=7;scene.render.resolution_x=a.size;scene.render.resolution_y=int(a.size*.72);scene.render.resolution_percentage=100;scene.render.image_settings.file_format='PNG';scene.cycles.adaptive_threshold=.012;scene.view_settings.view_transform='AgX';scene.world=bpy.data.worlds.new('Studio');scene.world.use_nodes=True;scene.world.node_tree.nodes['Background'].inputs[0].default_value=(.17,.21,.27,1);scene.world.node_tree.nodes['Background'].inputs[1].default_value=.22

def mat(name,c,rough=.62):
 m=bpy.data.materials.new(name);m.use_nodes=True;n=m.node_tree.nodes.get('Principled BSDF');n.inputs['Base Color'].default_value=(*c,1);n.inputs['Roughness'].default_value=rough;n.inputs['Sheen Weight'].default_value=.27;n.inputs['Sheen Roughness'].default_value=.52;nt=m.node_tree;tex=nt.nodes.new('ShaderNodeTexNoise');tex.inputs['Scale'].default_value=180.;tex.inputs['Detail'].default_value=2.5;coord=nt.nodes.new('ShaderNodeTexCoord');nt.links.new(coord.outputs['Object'],tex.inputs['Vector']);bump=nt.nodes.new('ShaderNodeBump');bump.inputs['Strength'].default_value=.42;bump.inputs['Distance'].default_value=.0028;nt.links.new(tex.outputs['Fac'],bump.inputs['Height']);nt.links.new(bump.outputs['Normal'],n.inputs['Normal']);return m
warp=mat('indigo linen',(.038,.089,.115));weft=mat('natural linen',(.29,.19,.105));fiberA=mat('indigo flyaways',(.058,.12,.15),.72);fiberB=mat('linen flyaways',(.37,.26,.14),.72)
# Circular tube around a centerline using a stable vertical binormal.
def append_tube(points,radius,sides,verts,faces,flatten=1.):
 start=len(verts)
 for i,pt in enumerate(points):
  tangent=(Vector(points[min(i+1,len(points)-1)])-Vector(points[max(i-1,0)])).normalized(); u=tangent.cross(Vector((0,0,1)))
  if u.length<1e-5: u=tangent.cross(Vector((1,0,0)))
  u.normalize();v=tangent.cross(u);r=radius(i/(len(points)-1)) if callable(radius) else radius
  for j in range(sides):
   ang=2*math.pi*j/sides;verts.append(tuple(Vector(pt)+r*(u*math.cos(ang)+v*math.sin(ang)*flatten)))
 faces.append(tuple(start+j for j in reversed(range(sides))))
 faces.append(tuple(start+(len(points)-1)*sides+j for j in range(sides)))
 for i in range(len(points)-1):
  for j in range(sides):
   k=start+i*sides+j;n=start+i*sides+(j+1)%sides;faces.append((k,n,n+sides,k+sides))

def obj(name,verts,faces,m):
 mesh=bpy.data.meshes.new(name);mesh.from_pydata(verts,[],faces);mesh.update();ob=bpy.data.objects.new(name,mesh);scene.collection.objects.link(ob);ob.data.materials.append(m)
 for f in mesh.polygons:f.use_smooth=True
 return ob
spacing=.105;count=30;half=spacing*(count-1)/2;R=.049;undulation=.024
# Woven tube formed from 3 helical plies; yarn center alternates over/under crossovers.
def center(axis,n,s):
 z=undulation*math.cos(math.pi*(s/spacing+n+half/spacing))* (1 if axis==0 else -1)
 pos=(s,-half+n*spacing,z) if axis==0 else (-half+n*spacing,s,z)
 return Vector(pos)
for axis,m in [(0,warp),(1,weft)]:
 verts=[];faces=[]
 for n in range(count):
  for ply in range(13):
   pts=[]
   for j in range(281):
    s=-half+2*half*j/280;c=center(axis,n,s);ang=2*math.pi*s/.235+ply*2*math.pi/12
    radial=Vector((0,math.cos(ang),math.sin(ang))) if axis==0 else Vector((math.cos(ang),0,math.sin(ang)))
    radial.z*=.75
    pts.append(c+radial*(.034 if ply<12 else 0))
   append_tube(pts,.012 if ply<12 else .027,6,verts,faces,flatten=.7)
 obj('woven yarns '+str(axis),verts,faces,m)
# Each fiber has a rooted, curved and tapered trajectory; same positions across variants.
# LOD is an area-conserving lower-density representative set, not Gaussian paper implementation.
for axis,m in [(0,fiberA),(1,fiberB)]:
 rng=random.Random(9447+axis);verts=[];faces=[]
 for j in range(10000):
  n=rng.randrange(count);s=rng.uniform(-half,half);c=center(axis,n,s);az=rng.uniform(-.9,.9);c.z+=.032;c[1-axis]+=.021*math.sin(az)
  length=rng.uniform(.027,.11);height=rng.uniform(.012,.041);turn=rng.uniform(-1,1);side=rng.choice((-1,1));radius=rng.uniform(.00045,.0008)
  if a.variant=='base':continue
  pts=[]
  nseg=tessellation(length,height,turn,a.size/(1.10 if a.view=='macro' else 4.5)) if a.variant=='lod' else 12
  for t in [i/nseg for i in range(nseg+1)]:
   dx,dy,dz=centerline(t,length,height,turn,side);v=Vector(c);v[axis]+=dx;v[1-axis]+=dy;v.z+=dz;pts.append(v)
  append_tube(pts,lambda t:radius*(1-.78*t),4,verts,faces)
 if faces:obj('tapered surface fibers '+str(axis),verts,faces,m)
 print('FIBER_TRIANGLES',axis,sum(len(f)-2 for f in faces),flush=True)
# Display stage.
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.087));bpy.context.object.data.materials.append(mat('background',(.018,.022,.026),.83))
def area(name,loc,power,size,color,target=(0,0,0)):
 d=bpy.data.lights.new(name,'AREA');d.energy=power;d.shape='DISK';d.size=size;d.color=color;o=bpy.data.objects.new(name,d);scene.collection.objects.link(o);o.location=loc;o.rotation_euler=(Vector(target)-o.location).to_track_quat('-Z','Y').to_euler()
area('grazing softbox',(-1.8,2.4,1.9),370,2.1,(1,.85,.67));area('cool fill',(2,-2,3),130,2.4,(.72,.84,1));area('rim',(0,3,.65),160,2.0,(1,.93,.82))
cd=bpy.data.cameras.new('Lens');cam=bpy.data.objects.new('Lens',cd);scene.collection.objects.link(cam);scene.camera=cam;cd.type='ORTHO'
if a.view=='macro':cam.location=(.78,-2.2,1.26);target=Vector((0.0,-.91,.015));cd.ortho_scale=1.10
else:cam.location=(3,-4.5,4.2);target=Vector((0,0,0));cd.ortho_scale=4.5
cam.rotation_euler=(target-cam.location).to_track_quat('-Z','Y').to_euler();scene.render.filepath=str(out/f'{a.variant}-{a.view}.png');bpy.ops.render.render(write_still=True)

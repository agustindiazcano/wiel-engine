"""Standalone Cycles paper-lamp witness: explicit opt-in thin diffuse R/T surrogate."""
import bpy, math, sys, json, time, os
from pathlib import Path
from mathutils import Vector
from math import sin,cos,pi
mode,shot,od,tex,nor,rep,R,T=sys.argv[sys.argv.index('--')+1:];rep,R,T=map(float,(rep,R,T));assert mode in ('opaque','translucent','translucent-off') and all(math.isfinite(v) for v in (rep,R,T)) and rep>0 and 0<=R<=1 and 0<=T<=1-R
out=Path(od);out.mkdir(parents=True,exist_ok=True);actualT=T if mode!='opaque' else 0.;k=R+actualT
bpy.ops.wm.read_factory_settings(use_empty=True);sc=bpy.context.scene;sc.render.engine='CYCLES';sc.cycles.samples=int(os.environ.get('LAMP_SAMPLES','80'));sc.cycles.use_denoising=False;sc.cycles.seed=int(os.environ.get('LAMP_SEED','7291'));sc.cycles.max_bounces=8;sc.cycles.diffuse_bounces=5;sc.render.resolution_x=int(os.environ.get('LAMP_WIDTH','960'));sc.render.resolution_y=int(sc.render.resolution_x*.75);sc.render.resolution_percentage=100;sc.render.image_settings.file_format='PNG';sc.view_settings.view_transform='AgX';sc.view_settings.exposure=float(os.environ.get('LAMP_EXPOSURE','-.9'))
world=bpy.data.worlds.new('Evening studio');sc.world=world;world.use_nodes=True;bg=world.node_tree.nodes.get('Background');bg.inputs[0].default_value=(.13,.18,.26,1);bg.inputs[1].default_value=.075
def principled(name,col,rough=.57):
 m=bpy.data.materials.new(name);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF');p.inputs['Base Color'].default_value=(*col,1);p.inputs['Roughness'].default_value=rough;return m
paper=bpy.data.materials.new('Thin diffuse paper optical surrogate');paper.use_nodes=True;n=paper.node_tree.nodes;lk=paper.node_tree.links;n.clear();o=n.new('ShaderNodeOutputMaterial');d=n.new('ShaderNodeBsdfDiffuse');tr=n.new('ShaderNodeBsdfTranslucent');mix=n.new('ShaderNodeMixShader');mix.inputs[0].default_value=actualT/k if k>0 else 0.;lk.new(d.outputs[0],mix.inputs[1]);lk.new(tr.outputs[0],mix.inputs[2]);lk.new(mix.outputs[0],o.inputs['Surface']);d.inputs['Roughness'].default_value=.15
co=n.new('ShaderNodeTexCoord')
def image(path,data=False):
 x=n.new('ShaderNodeTexImage');x.image=bpy.data.images.load(path,check_existing=True);x.image.colorspace_settings.name='Non-Color' if data else 'sRGB';x.extension='REPEAT';lk.new(co.outputs['UV'],x.inputs['Vector']);return x
if tex!='-':
 t=image(tex);mul=n.new('ShaderNodeMixRGB');mul.blend_type='MULTIPLY';mul.inputs[0].default_value=1.;lk.new(t.outputs['Color'],mul.inputs[1]);mul.inputs[2].default_value=(k,k,k,1);lk.new(mul.outputs[0],d.inputs['Color']);lk.new(mul.outputs[0],tr.inputs['Color'])
else:
 d.inputs['Color'].default_value=(k,k*.97,k*.91,1);tr.inputs['Color'].default_value=(k,k*.97,k*.91,1)
if nor!='-':
 nm=n.new('ShaderNodeNormalMap');nm.space='TANGENT';nm.inputs['Strength'].default_value=.35;lk.new(image(nor,True).outputs['Color'],nm.inputs['Color']);lk.new(nm.outputs[0],d.inputs['Normal']);lk.new(nm.outputs[0],tr.inputs['Normal'])
NT=192;NZ=54;ZB=.20;ZT=.56
def point(theta,u,offset=0):
 r=.145+.065*sin(pi*u)**.85+.020*(1-u)+.004*sin(pi*u)**.55*cos(18*theta)+offset
 return (r*cos(theta),r*sin(theta),ZB+(ZT-ZB)*u)
verts=[point(j*2*pi/NT,i/NZ) for i in range(NZ+1) for j in range(NT)];faces=[]
for i in range(NZ):
 for j in range(NT):
  a=i*NT+j;b=i*NT+(j+1)%NT;faces.append((a,b,b+NT,a+NT))
m=bpy.data.meshes.new('Pleated open shell');m.from_pydata(verts,[],faces);m.update();ob=bpy.data.objects.new('Paper shade',m);sc.collection.objects.link(ob);ob.data.materials.append(paper)
uv=m.uv_layers.new(name='Metric-like paper wrapping');rref=.198;arc=[0.]
for i in range(1,NZ+1):arc.append(arc[-1]+(Vector(point(0,i/NZ))-Vector(point(0,(i-1)/NZ))).length)
vh=rep*600/1024
for poly in m.polygons:
 i,j=divmod(poly.index,NT);u0=2*pi*rref*j/(NT*rep);u1=2*pi*rref*(j+1)/(NT*rep);v0=arc[i]/vh;v1=arc[i+1]/vh
 for li,coord in zip(poly.loop_indices,[(u0,v0),(u1,v0),(u1,v1),(u0,v1)]):uv.data[li].uv=coord
 poly.use_smooth=True
# Optional exact passive R/T maps derived from synthetic optical thickness.
optical=os.environ.get('LAMP_OPTICAL_MAPS')
if optical:
 def paper_layer(label):
  mat=bpy.data.materials.new('Optical sheet '+label);mat.use_nodes=True
  nd=mat.node_tree.nodes;ls=mat.node_tree.links;nd.clear();outnode=nd.new('ShaderNodeOutputMaterial');dr=nd.new('ShaderNodeBsdfDiffuse');dt=nd.new('ShaderNodeBsdfTranslucent');ad=nd.new('ShaderNodeAddShader');ls.new(dr.outputs[0],ad.inputs[0]);ls.new(dt.outputs[0],ad.inputs[1]);ls.new(ad.outputs[0],outnode.inputs['Surface'])
  dr.inputs['Roughness'].default_value=.15;uvnode=nd.new('ShaderNodeTexCoord')
  def tx(path,data):
   z=nd.new('ShaderNodeTexImage');z.image=bpy.data.images.load(str(path),check_existing=True);z.image.colorspace_settings.name='Non-Color' if data else 'sRGB';z.extension='REPEAT';ls.new(uvnode.outputs['UV'],z.inputs['Vector']);return z.outputs['Color']
  photo=tx(tex,False) if tex!='-' else None
  for side,shader in [('R',dr),('T',dt)]:
   if side=='T' and mode=='opaque':shader.inputs['Color'].default_value=(0,0,0,1);continue
   if os.environ.get('LAMP_CONSTANT_OPTICS')=='1':
    # Constant mean from same deterministic map, not a different light/geometry.
    mm=json.loads((Path(optical)/'metrics.json').read_text())
    val=float(mm[label][side][2]);value=nd.new('ShaderNodeRGB');value.outputs[0].default_value=(val,val,val,1);field=value.outputs[0]
   else:field=tx(Path(optical)/f'{label}-{side}.png',True)
   if photo:
    mul=nd.new('ShaderNodeMixRGB');mul.blend_type='MULTIPLY';mul.inputs[0].default_value=1.;ls.new(field,mul.inputs[1]);ls.new(photo,mul.inputs[2]);field=mul.outputs[0]
   ls.new(field,shader.inputs['Color'])
  if nor!='-':
   nm=nd.new('ShaderNodeNormalMap');nm.space='TANGENT';nm.inputs['Strength'].default_value=.35;ls.new(tx(nor,True),nm.inputs['Color']);ls.new(nm.outputs[0],dr.inputs['Normal']);ls.new(nm.outputs[0],dt.inputs['Normal'])
  return mat
 ob.data.materials.clear();ob.data.materials.append(paper_layer('sheet'));ob.data.materials.append(paper_layer('overlap'))
 for poly in m.polygons:
  row,col=divmod(poly.index,NT)
  # Doubled 6.7 mm end hems, and one seam at rear (same geometry).
  if row in (0,NZ-1) or col==NT//4:poly.material_index=1
wood=principled('Bamboo rib',(.19,.105,.038),.46);dark=principled('Dark cord',(.025,.020,.016),.56)
def tube(name,coords,r,material,cyclic=False):
 c=bpy.data.curves.new(name,'CURVE');c.dimensions='3D';c.resolution_u=1;s=c.splines.new('POLY');s.points.add(len(coords)-1)
 for p,q in zip(s.points,coords):p.co=(*q,1)
 s.use_cyclic_u=cyclic;c.bevel_depth=r;c.bevel_resolution=2;c.resolution_u=1;o=bpy.data.objects.new(name,c);sc.collection.objects.link(o);c.materials.append(material);return o
for u in (0,1):tube('Bamboo end hoop',[point(j*2*pi/NT,u,-.0015) for j in range(NT)],.0027,wood,True)
for u in (.18,.36,.55,.74,.90):tube('Fine inner bamboo ring',[point(j*2*pi/NT,u,-.003) for j in range(NT)],.0011,wood,True)
for j in range(8):tube('Inner vertical rib',[point(j*pi/4,i/NZ,-.0035) for i in range(NZ+1)],.0014,wood)
bpy.ops.mesh.primitive_cylinder_add(vertices=48,radius=.034,depth=.025,location=(0,0,ZT+.006));bpy.context.object.data.materials.append(wood)
bpy.ops.mesh.primitive_cylinder_add(vertices=16,radius=.0024,depth=.65,location=(0,0,ZT+.32));bpy.context.object.data.materials.append(dark)
bpy.ops.object.light_add(type='POINT',location=(.035,-.012,.345));bulb=bpy.context.object;bulb.data.energy=0. if mode=='translucent-off' else float(os.environ.get('LAMP_POWER','14'));bulb.data.shadow_soft_size=.023;bulb.data.color=(1,.39,.14)
table=principled('Walnut tone table',(.095,.052,.027),.48)
nt=table.node_tree.nodes;lt=table.node_tree.links;pt=nt.get('Principled BSDF');co=nt.new('ShaderNodeTexCoord');scale=nt.new('ShaderNodeVectorMath');scale.operation='MULTIPLY';scale.inputs[1].default_value=(3,48,7);lt.new(co.outputs['Generated'],scale.inputs[0]);no=nt.new('ShaderNodeTexNoise');no.inputs['Scale'].default_value=3;no.inputs['Detail'].default_value=3;lt.new(scale.outputs[0],no.inputs['Vector']);ramp=nt.new('ShaderNodeValToRGB');ramp.color_ramp.elements[0].position=.18;ramp.color_ramp.elements[0].color=(.041,.019,.008,1);ramp.color_ramp.elements[1].position=.82;ramp.color_ramp.elements[1].color=(.14,.071,.028,1);lt.new(no.outputs['Fac'],ramp.inputs[0]);lt.new(ramp.outputs[0],pt.inputs['Base Color'])
back=principled('Studio floor',(.034,.042,.057),.70)
def cube(name,loc,dim,mat,bevel=0):
 bpy.ops.mesh.primitive_cube_add(size=1,location=loc);x=bpy.context.object;x.name=name;x.dimensions=dim;bpy.ops.object.transform_apply(location=False,rotation=False,scale=True);x.data.materials.append(mat)
 if bevel:
  mod=x.modifiers.new('Edge rounding','BEVEL');mod.width=bevel;mod.segments=3;bpy.context.view_layer.objects.active=x;bpy.ops.object.modifier_apply(modifier=mod.name)
 return x
cube('Table',(0,0,.025),(1.0,.88,.05),table,.009);cube('Ground',(0,0,-.06),(100,100,.12),back)
def area(loc,target,energy,w,h,col):
 bpy.ops.object.light_add(type='AREA',location=loc);a=bpy.context.object;a.data.shape='RECTANGLE';a.data.size=w;a.data.size_y=h;a.data.energy=energy;a.data.color=col;a.rotation_euler=(Vector(target)-a.location).to_track_quat('-Z','Y').to_euler()
area((-.75,-.85,.95),(0,0,.36),20,.7,1.1,(.83,.90,1));area((.8,.25,.73),(0,0,.37),8,.45,.75,(.74,.86,1));area((.1,.60,1.15),(0,0,.38),12,.55,.6,(1,.95,.85))
bpy.ops.object.camera_add();cam=bpy.context.object;sc.camera=cam;cam.data.type='ORTHO'
if shot=='overview':cam.location=(.88,-1.55,.66);look=(0,0,.32);cam.data.ortho_scale=.85
elif shot=='oblique':cam.location=(-1.18,-1.12,.62);look=(0,0,.32);cam.data.ortho_scale=.79
elif shot=='macro':cam.location=(.20,-.90,.45);look=(.06,-.15,.39);cam.data.ortho_scale=.14
else:raise ValueError(shot)
cam.rotation_euler=(Vector(look)-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.clip_start=.001
m.calc_loop_triangles();sc.render.filepath=str(out/f'{shot}-{mode}.png');t0=time.perf_counter();bpy.ops.render.render(write_still=True);sec=time.perf_counter()-t0
(out/f'{shot}-{mode}.json').write_text(json.dumps(dict(mode=mode,shot=shot,shade_triangles=len(m.loop_triangles),R=R,T=actualT,nominal_absorption=1-R-actualT,appearance_texture=Path(tex).name,illustrative_repeat_m=[rep,vh],seconds=sec,seed=sc.cycles.seed,samples=sc.cycles.samples,interior_power=bulb.data.energy,optical_maps=bool(optical),constant_optics=os.environ.get('LAMP_CONSTANT_OPTICS')=='1',optical_model='thin Lambert-like diffuse reflection/transmission mixture; no calibrated paper, no lateral scattering or volumetric tissue'),indent=2))

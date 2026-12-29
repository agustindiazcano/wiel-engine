"""Read-only native Blender check for the decorative artwork. Run --disable-autoexec."""
import bpy,json
s=bpy.context.scene;mats=[m for m in bpy.data.materials if m.use_nodes and any(n.type=='VOLUME_ABSORPTION' for n in m.node_tree.nodes)]
lead=[o for o in s.objects if o.type=='MESH' and 'Unified' in o.name]
print('NATIVE_NAMES', [o.name for o in s.objects if 'Lead' in o.name or 'lead' in o.name or 'Came' in o.name or 'came' in o.name or 'Union' in o.name or 'union' in o.name])
r={'meshes':sum(o.type=='MESH' for o in s.objects),'glass_absorption_materials':len(mats),'glass_emission_nodes':sum(n.type=='EMISSION' for m in mats for n in m.node_tree.nodes),'external_file_images':[(i.name,i.filepath) for i in bpy.data.images if i.source=='FILE' and not i.packed_file],'texts':list(bpy.data.texts.keys()),'linked_libraries':list(bpy.data.libraries.keys()),'camera':s.camera.name if s.camera else None,'samples':s.cycles.samples,'resolution':[s.render.resolution_x,s.render.resolution_y],'volume_step_rate':s.cycles.volume_step_rate}
assert r['glass_absorption_materials']==61 and r['glass_emission_nodes']==0 and not r['external_file_images'] and not r['texts'] and not r['linked_libraries'] and r['camera'] and r['meshes']==70
for o in lead:o.data.calc_loop_triangles()
r['union_triangle_counts']=[len(o.data.loop_triangles) for o in lead]
assert r['union_triangle_counts']==[87400] and r['resolution']==[900,900] and r['samples']==80
print('NATIVE_CHECK '+json.dumps(r))

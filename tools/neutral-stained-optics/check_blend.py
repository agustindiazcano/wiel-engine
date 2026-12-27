"""Read-only native Blender test for the standalone original art exhibit."""
import bpy,json
s=bpy.context.scene
mats=[m for m in bpy.data.materials if m.use_nodes and any(n.type=='VOLUME_ABSORPTION' for n in m.node_tree.nodes)]
result={'mesh_objects':sum(o.type=='MESH' for o in s.objects),'glass_absorption_materials':len(mats),'glass_emission_nodes':sum(n.type=='EMISSION' for m in mats for n in m.node_tree.nodes),'external_file_images':[(i.name,i.filepath) for i in bpy.data.images if i.source=='FILE' and not i.packed_file],'text_blocks':list(bpy.data.texts.keys()),'linked_libraries':list(bpy.data.libraries.keys()),'camera':s.camera.name if s.camera else None,'samples':s.cycles.samples,'volume_step_rate':s.cycles.volume_step_rate}
assert result['glass_absorption_materials']==61 and result['glass_emission_nodes']==0 and not result['external_file_images'] and not result['text_blocks'] and not result['linked_libraries'] and result['camera']
print('BLEND_CHECK '+json.dumps(result))

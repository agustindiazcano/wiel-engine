//! Executes only the generic opt-in material decode/parameter functions on WGSL.
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
fn function(src:&str,name:&str)->String{
 let key=format!("fn {name}(");let start=src.find(&key).unwrap();
 let first=src[start..].find('{').unwrap()+start;let mut depth=0;
 for (i,c) in src[first..].char_indices(){if c=='{'{depth+=1;}if c=='}'{depth-=1;if depth==0{return src[start..first+i+1].to_string();}}}
 panic!("unclosed function")
}
#[cfg(not(target_arch = "wasm32"))]
fn main(){
 let original=fs::read_to_string(std::env::args().nth(1).expect("original common.wgsl")).unwrap();
 let revised=fs::read_to_string(std::env::args().nth(2).expect("revised common.wgsl")).unwrap();
 let constants=revised.lines().filter(|l|l.starts_with("const MAT_LAST:")||l.starts_with("const MAT_GLAZED_CERAMIC:")).collect::<Vec<_>>().join("\n");
 let src=format!("{}\n{}\n{}\n{}\n{}\n{}",constants,
 function(&original,"unpack_mat").replace("fn unpack_mat(","fn old_unpack_mat("),
 function(&original,"material_params").replace("fn material_params(","fn old_material_params("),
 function(&revised,"unpack_mat"),function(&revised,"material_params"),
 r#"
 @group(0) @binding(0) var<storage,read_write> values: array<u32>;
 @compute @workgroup_size(64)
 fn audit(@builtin(global_invocation_id) id: vec3<u32>) {
   let i=id.x; if(i>=256u){return;}
   let a=f32(i)/255.0;
   let old=old_unpack_mat(a);let revised_id=unpack_mat(a);
   let p=old_material_params(old);let q=material_params(revised_id);let j=i*10u;
   values[j]=old;values[j+1u]=revised_id;
   for(var k=0u;k<4u;k=k+1u){values[j+2u+k]=bitcast<u32>(p[k]);values[j+6u+k]=bitcast<u32>(q[k]);}
 }"#);
 wiel_engine::shaders::validate(&src).expect("compute WGSL validation");
 pollster::block_on(run(&src));
}
#[cfg(not(target_arch = "wasm32"))]
async fn run(src:&str){
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::VULKAN,..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("software adapter");
 println!("{:?}",adapter.get_info().name);
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral ceramic parameter audit"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("ceramic material params"),source:wgpu::ShaderSource::Wgsl(src.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&shader,entry_point:Some("audit"),compilation_options:Default::default(),cache:None});
 let size=256*10*4;
 let buf=device.create_buffer(&wgpu::BufferDescriptor{label:None,size,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let staging=device.create_buffer(&wgpu::BufferDescriptor{label:None,size,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&pipeline.get_bind_group_layout(0),entries:&[wgpu::BindGroupEntry{binding:0,resource:buf.as_entire_binding()}]});
 let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
 {let mut pass=enc.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(4,1,1);}
 enc.copy_buffer_to_buffer(&buf,0,&staging,0,size);queue.submit(Some(enc.finish()));
 let slice=staging.slice(..);let (tx,rx)=std::sync::mpsc::channel();
 slice.map_async(wgpu::MapMode::Read,move |r|{tx.send(r).unwrap();});let _=device.poll(wgpu::Maintain::Wait);
 rx.recv().unwrap().unwrap();let data=slice.get_mapped_range();
 let d=data.chunks_exact(4).map(|x|u32::from_le_bytes(x.try_into().unwrap())).collect::<Vec<_>>();
 for (i,row) in d.chunks_exact(10).enumerate(){
  assert_eq!(row[0],(i as u32).min(21));
  if i!=23{assert_eq!(row[0],row[1]);assert_eq!(&row[2..6],&row[6..10]);}else{
   assert_eq!(row[1],23);
   let p=row[6..10].iter().copied().map(f32::from_bits).collect::<Vec<_>>();
   assert_eq!(p,[1.0,0.0,0.0,0.04]);
  }
 }
 println!("256 encoded bytes, only reserved 23 differs; new dielectric parameter vector exactly matched");
}

#[cfg(target_arch = "wasm32")]
fn main() { /* Desktop software-Vulkan audit only. */ }

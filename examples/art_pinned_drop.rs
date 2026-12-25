//! Isolated native decorative pigment-on-paper witness.
use wiel_engine::art_drop::{bake,captured_mass};
const N:usize=512;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let times=[0.55,0.86,0.98];
 let mut data:Vec<[f32;4]>=Vec::new();let mut csv=String::from("time,cell,mobile,captured,density,no_flow\n");
 for t in times {
    let a=bake(N,t,0.055,false).unwrap();let b=bake(N,t,0.055,true).unwrap();let d0=a.density();let d1=b.density();
    println!("t={t} captured={:.9} total={:.15}",captured_mass(t).unwrap(),b.total());
    for i in 0..N{
      data.push([d0[i]as f32,d1[i]as f32,b.mobile[i]as f32,b.captured[i]as f32]);
      csv+=&format!("{t},{i},{},{},{},{}\n",b.mobile[i],b.captured[i],d1[i],d0[i]);
    }
 }
 std::fs::write(format!("{prefix}.csv"),csv).unwrap();
 let inst=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=inst.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral pigment witness"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> lut:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn hash(p:vec2<i32>)->f32{
    let q=vec2<u32>(p);var h=q.x*1597334677u^q.y*3812015801u;
    h=(h^(h>>16u))*2246822519u;h=(h^(h>>13u))*3266489917u;h=h^(h>>16u);
    return f32(h&65535u)/65535.;
 }
 fn noise(p:vec2<f32>)->f32{
   let i=vec2<i32>(floor(p));let f=fract(p);let t=f*f*(3.-2.*f);
   return mix(mix(hash(i),hash(i+vec2<i32>(1,0)),t.x),mix(hash(i+vec2<i32>(0,1)),hash(i+vec2<i32>(1,1)),t.x),t.y);
 }
 fn density(r:f32,row:u32)->vec2<f32>{
    let x=clamp(r*512.-.5,0.,511.);
    let i=u32(x);return mix(lut[row*512u+i].xy,lut[row*512u+min(511u,i+1u)].xy,fract(x));
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   if id.x>=900u||id.y>=600u{return;}
   let col=id.x/300u;let row=id.y/300u;
   // Columns correspond to progress times; rows no-flow versus transport.
   let p=(vec2<f32>(f32(id.x%300u)+.5,f32(id.y%300u)+.5)-vec2<f32>(150.))/126.;
   let q=p+vec2<f32>(3.7,4.2);let r=length(p);
   var color=vec3<f32>(.83,.795,.70)*(.94+.06*noise(q*150.)+.025*noise(q*50.));
   if params.x==1u{
      let u=(f32(id.x%300u)+.5)/300.;
      let d=density(u,col);
      let v=select(d.x,d.y,row==1u);
      let c=u32(round(clamp(v/32.,0.,1.)*255.));
      out[id.y*900u+id.x]=c|(c<<8u)|(c<<16u)|0xff000000u;return;
   }
   let coverage=1.-smoothstep(.990,1.007,r);
   if coverage>0.{
     let d=density(min(r,.9999),col);
     let v=select(d.x,d.y,row==1u);
     // Same illustrative paper texture and pigment optical-depth coefficient
     // for both rows. Grain is artistic and not part of the mass solution.
     let grain=.84+.25*noise(q*58.)+.07*noise(q*165.);
     let trans=exp(-vec3<f32>(1.34,.66,.35)*v*.48*grain);
     color=mix(color,color*trans,coverage);
   }
   let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*900u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=900*600*4;
 let lut=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&lut,0,bytemuck::cast_slice(&data));
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:lut.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for m in 0..2u32{
  queue.write_buffer(&params,0,bytemuck::cast_slice(&[m,0,0,0]));
  let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
  {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(113,75,1);}
  encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
  let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
  let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
  wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{m}.png")),900,600,&data).unwrap();
 }
}

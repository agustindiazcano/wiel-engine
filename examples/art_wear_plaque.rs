//! Isolated decorative relief plaque, not a production material.
use wiel_engine::art_wear::{differential,penetration,smooth};
const N:usize=240;
fn gauss(x:f64,w:f64)->f64{(-(x/w).powi(2)).exp()}
fn plaque(x:f64,y:f64)->f64{
    let r=x.hypot(y);
    let a=y.atan2(x);
    let mut z=0.045*gauss(r,0.74);
    z+=0.19*gauss(r-0.79,0.056)+0.063*gauss(r-0.91,0.035);
    // Broad recessed inner cup with delicate raised rosette.
    z-=0.16*gauss(r,0.47);
    z+=0.084*gauss(r-0.15,0.034);
    z+=0.06*gauss(r,0.07);
    z+=0.092*gauss(r-(0.45+0.095*(6.*a).cos()),0.047);
    z+=0.035*gauss(r-0.65,0.022);
    z
}
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let start=std::time::Instant::now();
 let mut data:Vec<[f32;8]>=Vec::with_capacity(N*N);
 let mut coarse=Vec::with_capacity(N*N);
 let step=2.1/N as f64;
 for j in 0..N {for i in 0..N{
    let x=(i as f64+0.5)*step-1.05;let y=(j as f64+0.5)*step-1.05;
    let s=differential(plaque,x,y,0.001).unwrap();
    let query=|rings,sectors|penetration(plaque,x,y,s,0.24,rings,sectors).unwrap();
    let p=query(8,24); let fine=query(16,48);
    coarse.push(p as f32);
    let curvature=smooth(0.25,4.0,s.mean_curvature);
    let access=1.-smooth(0.004,0.035,fine);
    data.push([s.normal[0]as f32,s.normal[1]as f32,s.normal[2]as f32,s.height as f32,s.mean_curvature as f32,curvature as f32,(curvature*access)as f32,fine as f32]);
 }}
 let mut raw=Vec::with_capacity(data.len()*36);
 for (v,c) in data.iter().zip(coarse){for x in v{raw.extend(x.to_le_bytes());}raw.extend(c.to_le_bytes());}
 std::fs::write(format!("{prefix}-field.bin"),raw).unwrap();
 println!("offline bake {:.3}s {} bytes",start.elapsed().as_secs_f64(),data.len()*32);
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral relief plaque"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> field:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn at(x:u32,y:u32,m:u32)->vec4<f32>{return field[(y*240u+x)*2u+m];}
 fn sample(q:vec2<f32>,m:u32)->vec4<f32>{
   let p=clamp(q*240.-.5,vec2<f32>(0.),vec2<f32>(239.));
   let i=vec2<u32>(p);let j=min(i+vec2<u32>(1u),vec2<u32>(239u));
   return mix(mix(at(i.x,i.y,m),at(j.x,i.y,m),fract(p.x)),mix(at(i.x,j.y,m),at(j.x,j.y,m),fract(p.x)),fract(p.y));
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
  let W=960u;let H=360u;if id.x>=W||id.y>=H{return;}
  let m=id.x/320u;
  let q=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5)-vec2<f32>(160.,180.))/148.;
  let uv=q*.5+.5;
  let r=length(q);
  var color=vec3<f32>(.009,.014,.019);
  if r<.98{
   let a=sample(uv,0u);let b=sample(uv,1u);
   let n=normalize(vec3<f32>(a.x,-a.y,a.z));let l=normalize(select(vec3<f32>(-.65,.7,.65),vec3<f32>(.85,.2,.48),params.x==1u));
   let halfv=normalize(l+vec3<f32>(0.,0.,1.));
   let wear=select(select(b.y,b.z,m==2u),0.,m==0u);
   // Illustrative layered green patina and copper/brass substrate;
   // geometry and lighting are unchanged in all three cards.
   let stipple=.95+.05*sin(q.x*91.+2.*sin(q.y*65.))*sin(q.y*79.);
   let oxide=vec3<f32>(.027,.16,.126)*stipple;
   let brass=vec3<f32>(.42,.23,.092)*stipple;
   let base=mix(oxide,brass,wear);
   let diffuse=.18+.8*max(0.,dot(n,l));
   let specular=mix(.025,.25,wear)*pow(max(0.,dot(n,halfv)),mix(15.,36.,wear));
   color=base*diffuse+specular*mix(vec3<f32>(1.),vec3<f32>(1.,.77,.45),wear);
   if params.x==2u{color=vec3<f32>(wear,max(0.,min(1.,b.w/.07)),max(0.,min(1.,b.y)));}
   color=mix(color,vec3<f32>(.009,.014,.019),smoothstep(.966,.98,r));
  }
  let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
  out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*360*4;
 let field=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*32)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&field,0,bytemuck::cast_slice(&data));
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:field.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..3u32{
   queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
   let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
   {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,45,1);}
   encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
   let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
   let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
   wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,360,&data).unwrap();
 }
}

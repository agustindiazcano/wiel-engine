//! Isolated native decorative glaze tile. Same substrate, layer mean and light.
use wiel_engine::art_glaze::Coating;
const N:usize=192;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");let base=Coating::decorative_tile();
 let mut gravity=base.clone();gravity.capillary=0.;
 let t=0.40;
 let mut data:Vec<[f32;4]>=Vec::with_capacity(N*N*3);
 let mut csv=String::from("mode,x,y,substrate,free_surface,thickness,dx,dy\n");
 for (m,model,time) in [(0,&base,0.),(1,&gravity,t),(2,&base,t)]{
   let mut var=0.;let mut mean=0.;
   for j in 0..N{for i in 0..N{
     let x=(i as f64+0.5)*std::f64::consts::TAU/N as f64;let y=(j as f64+0.5)*std::f64::consts::TAU/N as f64;
     let s=model.sample(x,y,time).unwrap();var+=(s.free_surface-base.mean).powi(2);mean+=s.thickness;
     data.push([s.thickness as f32,s.gradient[0]as f32,s.gradient[1]as f32,s.free_surface as f32]);
     if i%6==0&&j%6==0{csv+=&format!("{m},{x},{y},{},{},{},{},{}\n",s.substrate,s.free_surface,s.thickness,s.gradient[0],s.gradient[1]);}
   }}
   println!("mode={m} mean={} surface_rms={}",mean/(N*N)as f64,(var/(N*N)as f64).sqrt());
 }
 std::fs::write(format!("{prefix}.csv"),csv).unwrap();
 let mut raw=Vec::new();for v in &data{for x in v{raw.extend(x.to_le_bytes());}}
 std::fs::write(format!("{prefix}-field.bin"),raw).unwrap();
 let inst=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=inst.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("decorative glaze witness"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> field:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn at(x:u32,y:u32,m:u32)->vec4<f32>{return field[(m*192u+y)*192u+x];}
 fn sample(uv:vec2<f32>,m:u32)->vec4<f32>{
    let q=clamp(uv*192.-.5,vec2<f32>(0.),vec2<f32>(191.));
    let i=vec2<u32>(q);let j=min(i+vec2<u32>(1),vec2<u32>(191));
    return mix(mix(at(i.x,i.y,m),at(j.x,i.y,m),fract(q.x)),mix(at(i.x,j.y,m),at(j.x,j.y,m),fract(q.x)),fract(q.y));
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   if id.x>=960u||id.y>=360u{return;}
   let m=id.x/320u;
   let p=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5)-vec2<f32>(160.,180.))/148.;
   let uv=p*.5+.5;
   let a=sample(uv,m);
   var color=vec3<f32>(.009,.016,.021);
   if max(abs(p.x),abs(p.y))<.97{
      let edge=1.-smoothstep(.935,.97,max(abs(p.x),abs(p.y)));
      // Artistic vertical exaggeration for macro-relief normals (10x).
      // The actual thin-film computation and thickness remain unscaled.
      let n=normalize(vec3<f32>(-a.y*10.,a.z*10.,1.));
      let l=normalize(select(vec3<f32>(-.65,.6,.82),vec3<f32>(.72,-.45,.68),params.x==1u));
      let h=normalize(l+vec3<f32>(0.,0.,1.));
      let d=a.x/.12;
      // A painted ceramic underglaze motif, fixed across the three cards.
      let r=length(p);let theta=atan2(p.y,p.x);
      let rose=.47+.15*cos(4.*theta);
      let outer=1.-smoothstep(.015,.042,abs(r-rose));
      let inner=1.-smoothstep(.010,.030,abs(r-(.27+.055*cos(4.*theta))));
      let frame=1.-smoothstep(.010,.028,abs(max(abs(p.x),abs(p.y))-.83));
      let pigment=clamp(max(outer,max(inner,frame)),0.,1.);
      let clay=mix(vec3<f32>(.72,.60,.39),vec3<f32>(.065,.14,.17),pigment);
      let ceramic=clay*exp(-vec3<f32>(2.1,.59,.29)*d);
      let blue=vec3<f32>(.018,.12,.16)*(1.-exp(-.82*d));
      let diffuse=.29+.68*max(0.,dot(n,l));
      let spec=.20*pow(max(0.,dot(n,h)),30.);
      let grain=.98+.022*sin(p.x*161.+sin(p.y*93.))*sin(p.y*151.);
      color=((ceramic+blue)*diffuse*grain+spec*vec3<f32>(1.,.87,.69))*edge+vec3<f32>(.15,.095,.045)*(1.-edge);
      if params.x==2u{color=vec3<f32>(clamp((d-.75)*2.,0.,1.),clamp((a.y+.04)/.08,0.,1.),clamp((a.z+.04)/.08,0.,1.));}
   }
   let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*960u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*360*4;
 let field=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&field,0,bytemuck::cast_slice(&data));
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:field.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..3u32 {
  queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
  let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
  {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,45,1);}
  encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
  let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
  wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,360,&data).unwrap();
 }
}

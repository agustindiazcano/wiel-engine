//! Neutral decorative quartz wedge mosaic under ideal polarizers. No
//! production shader integration; colors arise only from spectral retardance.
use wiel_engine::art_birefringence::{rgb,indices,crossed};
const N:usize=128;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let mut lut:Vec<[f32;4]>=Vec::new();
 for j in 0..N{for i in 0..N{
   let c=i as f64/(N-1)as f64;let d=180.*j as f64/(N-1)as f64;
   let a=rgb(c,d,61).unwrap();lut.push([a[0]as f32,a[1]as f32,a[2]as f32,0.]);
 }}
 let mut data=Vec::new();for v in &lut{for x in v{data.extend(x.to_le_bytes());}}
 std::fs::write(format!("{prefix}-lut.bin"),data).unwrap();
 let mut csv=String::from("w,n_o,n_e,c,d_um,azimuth,crossed\n");
 for w in (400..=700).step_by(10){let(o,e)=indices(w as f64).unwrap();for c in [0.,0.2,0.5,0.8,1.]{for d in [0.,30.,80.,145.,180.]{for a in [0.,0.2,0.7853981633974483,1.1]{
   csv+=&format!("{w},{o},{e},{c},{d},{a},{}\n",crossed(w as f64,c,d,a).unwrap());
 }}}}
 std::fs::write(format!("{prefix}-spectra.csv"),csv).unwrap();
 // Deliberate orientation diverse synthetic grains; no micrograph data.
 let mut grains=Vec::<[f32;4]>::new();let mut seed=7271u64;
 let mut rand=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((seed>>32)as u32)as f32/(u32::MAX as f32+1.)};
 for j in 0..5{for i in 0..5{
  grains.push([(i as f32+0.25+0.5*rand())/5.,(j as f32+0.25+0.5*rand())/5.,rand()*0.97,rand()*std::f32::consts::TAU]);
 }}
 let mut g=String::new();for p in &grains{g+=&format!("{},{},{},{}\n",p[0],p[1],p[2],p[3]);}
 std::fs::write(format!("{prefix}-grains.csv"),g).unwrap();
 let inst=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=inst.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral birefringent mineral wedge"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={} LUT={} bytes",adapter.get_info().name,lut.len()*16);
 let code=r#"
 @group(0) @binding(0) var<storage,read> lut:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read> grains:array<vec4<f32>>;
 @group(0) @binding(2) var<storage,read_write> out:array<u32>;
 @group(0) @binding(3) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn gamut(c:vec3<f32>)->vec3<f32>{
   // Neutral-axis gamut compression keeps linear luminance; no channel clipping
   // until display quantization. It is not a perceptual or spectral transform.
   let y=clamp(dot(c,vec3<f32>(.2126,.7152,.0722)),0.,1.);
   let d=c-vec3<f32>(y);
   var k=1.;
   for(var j=0u;j<3u;j++){
     if d[j]>0.000001{k=min(k,(1.-y)/d[j]);}
     if d[j]<-.000001{k=min(k,-y/d[j]);}
   }
   return vec3<f32>(y)+d*max(0.,k);
 }
 fn at(x:u32,y:u32)->vec3<f32>{return lut[y*128u+x].rgb;}
 fn spectral(c:f32,d:f32)->vec3<f32>{
   let q=vec2<f32>(clamp(c,0.,1.),clamp(d/180.,0.,1.))*127.;
   let i=vec2<u32>(q);let j=min(i+vec2<u32>(1),vec2<u32>(127));
   return mix(mix(at(i.x,i.y),at(j.x,i.y),fract(q.x)),mix(at(i.x,j.y),at(j.x,j.y),fract(q.x)),fract(q.y));
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
  if id.x>=960u||id.y>=360u{return;}
  let m=id.x/320u;
  let p=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5)-vec2<f32>(160.,180.))/146.;
  let uv=p*.5+.5;
  var color=vec3<f32>(.004,.007,.012);
  if max(abs(p.x),abs(p.y))<.97 {
    var d1=1e9;var d2=1e9;var k=0u;
    for(var i=0u;i<25u;i++){let dd=dot(uv-grains[i].xy,uv-grains[i].xy);
      if dd<d1{d2=d1;d1=dd;k=i;}else{d2=min(d2,dd);}
    }
    let g=grains[k];
    let thick=15.+145.*uv.x;let c=g.z;
    let phi=g.w+select(0.,.78539816,params.x==1u);
    let amp=pow(sin(2.*phi),2.);
    let sp=spectral(c,thick);
    // Mode 0 intentionally ignores optic-axis azimuth, yielding wrong
    // extinction. Mode 1 full crossed, mode 2 complementary parallel.
    let crossed=sp*amp;
    color=select(select(sp,crossed,m==1u),vec3<f32>(1.)-crossed,m==2u);
    let boundary=smoothstep(.0000,.0012,sqrt(d2)-sqrt(d1));
    color=color*mix(.12,1.,boundary);
    if params.x==2u{
       // Diagnostic only: normalized spectral lookup and amplitude.
       let q=vec2<f32>(uv.x,uv.y);
       let val=spectral(q.x,q.y*180.);
       color=select(select(val,val*.5,m==1u),vec3<f32>(1.)-val*.5,m==2u);
    }
    color=gamut(color);
  }
  let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
  out[id.y*960u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*360*4;
 let l=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(lut.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});queue.write_buffer(&l,0,bytemuck::cast_slice(&lut));
 let g=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(grains.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});queue.write_buffer(&g,0,bytemuck::cast_slice(&grains));
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:l.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:g.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:3,resource:params.as_entire_binding()}]});
 for i in 0..3u32{
   queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
   let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
   {let mut pass=enc.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,45,1);}
   enc.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(enc.finish()));
   let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
   wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,360,&data).unwrap();
 }
}

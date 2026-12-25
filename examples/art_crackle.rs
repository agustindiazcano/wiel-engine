//! Standalone decorative ceramic tile witness, no default renderer changes.
use wiel_engine::art_crackle::{self,Pattern};
use std::time::Instant;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let seed=84;let count=49;let n=512;let width=0.00145;
 let v=art_crackle::voronoi(seed,count).unwrap();
 let h=art_crackle::hierarchical(seed,count).unwrap();
 let mut txt=String::from("subdivision,index,ax,ay,bx,by,generation\n");
 for (name,p) in [("voronoi",&v),("hierarchical",&h)] {
    for(i,c)in p.cracks.iter().enumerate(){txt.push_str(&format!("{name},{i},{},{},{},{},{}\n",c.a[0],c.a[1],c.b[0],c.b[1],c.generation));}
 }
 std::fs::write(format!("{prefix}-segments.csv"),txt).unwrap();
 let metric=|p:&Pattern|{
    let total=p.cells.iter().map(|c|art_crackle::area(c)).sum::<f64>();
    let len=p.cracks.iter().map(|c|((c.a[0]-c.b[0]).powi(2)+(c.a[1]-c.b[1]).powi(2)).sqrt()).sum::<f64>();
    let angles=art_crackle::junction_angles(p);
    (total,len,angles.len(),angles.iter().filter(|&&a|a>=70.).count())
 };
 println!("voronoi cells={} segments={} area,length,interior_preexisting,near90={:?}",v.cells.len(),v.cracks.len(),metric(&v));
 println!("hierarchical cells={} segments={} area,length,interior_preexisting,near90={:?}",h.cells.len(),h.cracks.len(),metric(&h));
 let t=Instant::now();let maps=[art_crackle::depth(&v,n,width,false).unwrap(),art_crackle::depth(&h,n,width,false).unwrap(),art_crackle::warp_depth(&art_crackle::depth(&h,n,width,true).unwrap(),n).unwrap()];
 println!("3 depth bakes {:.3}ms",t.elapsed().as_secs_f64()*1000.);
 for (i,m) in maps.iter().enumerate(){
    let mean=m.iter().map(|x|*x as f64).sum::<f64>()/m.len()as f64;
    let coverage=m.iter().filter(|&&x|x>0.5).count()as f64/m.len()as f64;
    println!("map {i} mean={mean:.8} coverage_half={coverage:.8}");
    let rgba=m.iter().flat_map(|&x|{let v=(x*255.).round()as u8;[v,v,v,255]}).collect::<Vec<_>>();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-depth-{i}.png")),n as u32,n as u32,&rgba).unwrap();
 }
 let data=maps.into_iter().flatten().collect::<Vec<_>>();
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("isolated ceramic art"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> map:array<f32>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(c*12.92,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn hash(p:vec2<f32>)->f32{return fract(sin(dot(p,vec2<f32>(12.9898,78.233)))*43758.5453);}
 fn value(p:vec2<f32>)->f32{
   let i=floor(p);let f=fract(p);let u=f*f*(3.-2.*f);
   return mix(mix(hash(i),hash(i+vec2<f32>(1.,0.)),u.x),mix(hash(i+vec2<f32>(0.,1.)),hash(i+1.),u.x),u.y);
 }
 fn load(p:vec2<i32>,mode:u32)->f32{
   let i=vec2<u32>(clamp(p,vec2<i32>(0),vec2<i32>(511)));
   return map[mode*262144u+i.y*512u+i.x];
 }
 fn sample(p:vec2<f32>,mode:u32)->f32{
   let q=p*512.-.5;let i=vec2<i32>(floor(q));let t=fract(q);
   return mix(mix(load(i,mode),load(i+vec2<i32>(1,0),mode),t.x),mix(load(i+vec2<i32>(0,1),mode),load(i+vec2<i32>(1,1),mode),t.x),t.y);
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   let W=960u;let H=360u;if id.x>=W||id.y>=H{return;}
   let mode=id.x/320u;
   let p=vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5);
   var q=(p-vec2<f32>(160.,180.))/144.;
   if params.x==1u {q.y*=1.55;q.x=q.x*1.13+.18*q.y;}
   let rounded=abs(q)-vec2<f32>(.91);
   let sdf=length(max(rounded,vec2<f32>(0.)))+min(max(rounded.x,rounded.y),0.)-.075;
   let bg=vec3<f32>(.028,.035,.043);
   var color=bg;
   if sdf<0.{
     var uv=q*.5+.5;
     if params.x==1u {uv=.18+uv*.65;}
     let h=sample(uv,mode);
     let r=1./512.;
     let dx=sample(uv+vec2<f32>(r,0.),mode)-sample(uv-vec2<f32>(r,0.),mode);
     let dy=sample(uv+vec2<f32>(0.,r),mode)-sample(uv-vec2<f32>(0.,r),mode);
     // h represents depth, so physical surface has z=-depth.
     let n=normalize(vec3<f32>(dx,dy,1.)*vec3<f32>(.9,.9,1.));
     let l=normalize(select(vec3<f32>(-.35,-.32,.88),vec3<f32>(-.8,-.35,.29),params.x==1u));
     let v=normalize(select(vec3<f32>(0.,0.,1.),vec3<f32>(0.,.55,.84),params.x==1u));
     let hv=normalize(l+v);
     let f=.035+.965*pow(1.-max(dot(v,hv),0.),5.);
     let glaze=.83+.17*value(uv*15.)+.07*value(uv*70.);
     let base=vec3<f32>(.125,.35,.30)*glaze*mix(1.,.46,h);
     let direct=.27+.73*max(dot(n,l),0.);
     let spec=f*pow(max(dot(n,hv),0.),55.)*2.8*(1.-.55*h);
     let rim=smoothstep(-.06,0.,sdf);
     color=(base*direct+vec3<f32>(spec))*(1.-.28*rim);
     color=mix(color,bg,smoothstep(-.009,0.,sdf));
   }
   let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }"#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*360*4;let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let field=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*4)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&field,0,bytemuck::cast_slice(&data));
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[
    wgpu::BindGroupEntry{binding:0,resource:field.as_entire_binding()},
    wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},
    wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..2u32 {
    queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,45,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,360,&data).unwrap();
 }
}

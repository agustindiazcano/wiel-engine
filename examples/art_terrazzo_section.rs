//! Native standalone decorative terrazzo material, same selected 3D chips.
use wiel_engine::art_terrazzo::{generate,cut,area};
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let chips=generate(7391,9500).unwrap();let z=0.46;
 let sections=[cut(&chips,z,true),cut(&chips,z,false)];
 let vol=chips.iter().map(|c|c.volume()).sum::<f64>();
 println!("chips={} volume={vol} count={} true_area={} equatorial_area={}",chips.len(),sections[1].len(),sections[1].iter().map(|s|area(&s.points)).sum::<f64>(),sections[0].iter().map(|s|area(&s.points)).sum::<f64>());
 let mut csv=String::from("index,cx,cy,cz,hx,hy,hz,qx,qy,qz,qw,radius,material\n");
 for(i,c)in chips.iter().enumerate(){csv+=&format!("{i},{},{},{},{},{},{},{},{},{},{},{},{}\n",c.center.x,c.center.y,c.center.z,c.half.x,c.half.y,c.half.z,c.rotation.x,c.rotation.y,c.rotation.z,c.rotation.w,c.radius,c.material);}
 std::fs::write(format!("{prefix}-chips.csv"),csv).unwrap();
 let mut polycsv=String::new();let mut data:Vec<[f32;4]>=Vec::new();
 for (mode,s)in sections.iter().enumerate(){
  for p in s{
    let c=&chips[p.index];let n=p.points.len();assert!(n<=6);
    let min=p.points.iter().fold(wiel_engine::glam::DVec2::splat(1.),|a,b|a.min(*b));let max=p.points.iter().fold(wiel_engine::glam::DVec2::ZERO,|a,b|a.max(*b));
    data.push([min.x as f32,min.y as f32,max.x as f32,max.y as f32]);
    data.push([n as f32,c.material as f32,p.index as f32,0.]);
    for j in 0..6 {let a=p.points[j.min(n-1)]; data.push([a.x as f32,a.y as f32,0.,0.]);}
    polycsv+=&format!("{mode},{},{}\n",p.index,p.points.iter().map(|a|format!("{}:{}",a.x,a.y)).collect::<Vec<_>>().join(";"));
  }
 }
 std::fs::write(format!("{prefix}-polys.csv"),polycsv).unwrap();
 let inst=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=inst.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral polished aggregate"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> polys:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn hash(p:vec2<i32>)->f32{let q=vec2<u32>(p);var h=q.x*1597334677u^q.y*3812015801u;h=(h^(h>>16u))*2246822519u;h=(h^(h>>13u))*3266489917u;h=h^(h>>16u);return f32(h&65535u)/65535.;}
 fn noise(p:vec2<f32>)->f32{let i=vec2<i32>(floor(p));let f=fract(p);let t=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2<i32>(1,0)),t.x),mix(hash(i+vec2<i32>(0,1)),hash(i+vec2<i32>(1,1)),t.x),t.y);}
 fn color(k:u32)->vec3<f32>{
    if k==0u{return vec3<f32>(.085,.16,.18);}
    if k==1u{return vec3<f32>(.52,.19,.082);}
    if k==2u{return vec3<f32>(.75,.67,.48);}
    return vec3<f32>(.20,.22,.25);
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   if id.x>=960u||id.y>=480u{return;}
   let m=id.x/480u;let p=(vec2<f32>(f32(id.x%480u)+.5,f32(id.y)+.5))/480.;
   var material=vec3<f32>(.55,.51,.43);var mask=0.;var edge=0.;var sharp=vec2<f32>(0.);
   for(var j=0u;j<params.y;j++){
     let base=(m*params.y+j)*8u;let box=polys[base];
     if p.x<box.x-.002||p.y<box.y-.002||p.x>box.z+.002||p.y>box.w+.002{continue;}
     let info=polys[base+1u];let n=u32(info.x);
     var d=1.;var normal=vec2<f32>(0.);
     for(var k=0u;k<n;k++){
       let a=polys[base+2u+k].xy;let b=polys[base+2u+((k+1u)%n)].xy;
       let e=b-a;let q=normalize(vec2<f32>(-e.y,e.x));let dist=dot(p-a,q);
       if dist<d{d=dist;normal=q;}
     }
     if d>-.0018{
         let local=smoothstep(-.0014,.0014,d);
         material=mix(material,color(u32(info.y)),local);
         edge=max(edge,local*exp(-max(d,0.)*850.));sharp=normal;
         mask=max(mask,select(0.,1.,d>=0.));
     }
   }
   if params.x==2u{
     let c=u32(round(mask*255.));out[id.y*960u+id.x]=c|(c<<8u)|(c<<16u)|0xff000000u;return;
   }
   let g=.93+.08*noise(p*245.)+.05*noise(p*85.);
   let mineral=.94+.12*noise(p*95.+vec2<f32>(5.,8.));
   let l=normalize(select(vec2<f32>(-.65,-.72),vec2<f32>(.75,-.38),params.x==1u));
   let broad=.88+.12*(1.-p.y)+.045*sin(p.x*8.+p.y*3.);
   let shade=1.+edge*dot(l,sharp)*.16;
   let c=vec3<u32>(round(srgb(clamp(material*g*mineral*broad*shade,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*960u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*480*4;
 let field=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&field,0,bytemuck::cast_slice(&data));
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:field.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..3u32{
   queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,sections[1].len()as u32,0,0]));
   let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
   {let mut pass=enc.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,60,1);}
   enc.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(enc.finish()));
   let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
   wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,480,&data).unwrap();
 }
}

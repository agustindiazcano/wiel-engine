//! Native graphics experiment, no production scene/renderer integration.
use wiel_engine::art_materials::{ANISOTROPIC_WGSL,anisotropic_ggx};
fn main(){pollster::block_on(run());}
async fn run(){
 let output=std::env::args().nth(1).expect("output prefix");
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral art fixture"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter {}",adapter.get_info().name);
 let code=format!("{}\n{}",ANISOTROPIC_WGSL,r#"
@group(0) @binding(0) var<storage,read_write> out: array<u32>;
@group(0) @binding(1) var<uniform> params: vec4<u32>;
fn direction(i:u32, j:u32)->vec3<f32>{
    let z=0.1+0.9*f32((i*j+37u)%997u)/996.;
    let p=f32((i*(j+13u))%997u)*6.28318530718/997.;
    let r=sqrt(max(0.,1.-z*z));
    return vec3<f32>(r*cos(p),r*sin(p),z);
}
@compute @workgroup_size(64) fn audit(@builtin(global_invocation_id) id:vec3<u32>) {
  if id.x>=1024u{return;}
  let v=direction(id.x,17u);
  let l=direction(id.x,61u);
  let b=art_aniso_ggx(v,l,vec2<f32>(.08,.54),1.5,vec3<f32>(.12,.35,.73));
  out[id.x*9u]=bitcast<u32>(b.x);
  out[id.x*9u+1u]=bitcast<u32>(b.y);
  out[id.x*9u+2u]=bitcast<u32>(b.z);
  for(var j=0u;j<3u;j++){
    out[id.x*9u+3u+j]=bitcast<u32>(v[j]);
    out[id.x*9u+6u+j]=bitcast<u32>(l[j]);
  }
}
fn local_tilt(p:vec3<f32>)->vec3<f32>{return vec3<f32>(p.x,.83*p.y+.557763*p.z,-.557763*p.y+.83*p.z);}
fn world_tilt(p:vec3<f32>)->vec3<f32>{return vec3<f32>(p.x,.83*p.y-.557763*p.z,.557763*p.y+.83*p.z);}
fn torus(p:vec3<f32>)->f32{return length(vec2<f32>(length(p.xy)-.65,p.z))-.24;}
fn linear_to_srgb(c: vec3<f32>)->vec3<f32> {
    return select(12.92*c,1.055*pow(c,vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));
}
@compute @workgroup_size(8,8) fn render(@builtin(global_invocation_id) id:vec3<u32>){
  let W=960u;let H=360u;
  if id.x>=W || id.y>=H {return;}
  let panel=id.x/320u;
  let uv=vec2<f32>((f32(id.x%320u)+0.5-160.)/137.,(180.-f32(id.y)-0.5)/137.);
  let r2=dot(uv,uv);
  let bg=vec3<f32>(.025,.033,.045)+vec3<f32>(.014)*max(0.,1.-abs(uv.y));
  var color=bg;
  var hit=r2<1.;
  var normal=normalize(vec3<f32>(uv,sqrt(max(0.,1.-r2))));
  var x_axis=vec3<f32>(1.,0.,0.);
  var edge=smoothstep(.989,1.,r2);
  if params.y==1u {
    hit=false; edge=0.;
    var z=1.1;
    for(var i=0u;i<64u;i++){
      let p=local_tilt(vec3<f32>(uv,z));
      let dist=torus(p);
      if dist<.00075 {
        let q=length(p.xy);
        let local_normal=normalize(vec3<f32>(p.xy/q*(q-.65),p.z));
        normal=world_tilt(local_normal);
        x_axis=world_tilt(normalize(vec3<f32>(-p.y,p.x,0.)));
        hit=true;break;
      }
      z-=max(dist*.8,.0003);
      if z < -1.1 {break;}
    }
  }
  if hit {
    let n=normal;
    let tangent=normalize(x_axis-n*dot(x_axis,n));
    let binormal=cross(n,tangent);
    let v=vec3<f32>(tangent.z,binormal.z,n.z);
    let rho=vec3<f32>(.055,.19,.24);
    let iso=sqrt(.08*.54);
    var alpha=vec2<f32>(iso);
    if panel==1u{alpha=vec2<f32>(.08,.54);}
    if panel==2u{alpha=vec2<f32>(.54,.08);}
    let phase=f32(params.x)*.77;
    let key=vec3<f32>(-.28+sin(phase)*.65,.45+cos(phase)*.21,1.15);
    var direct=vec3<f32>(0.);
    // 3x3 stratified square-light approximation, directional samples.
    for(var i=0u;i<3u;i++){
      for(var j=0u;j<3u;j++){
        let light=normalize(key+vec3<f32>((f32(i)-1.)*.045,(f32(j)-1.)*.045,0.));
        let l=vec3<f32>(dot(light,tangent),dot(light,binormal),dot(light,n));
        direct+=art_aniso_ggx(v,l,alpha,1.5,rho)*max(l.z,0.)*vec3<f32>(3.4,3.25,3.1)/9.;
      }
    }
    color=direct+rho*(.19+.22*max(n.y,0.))*(1.-art_fresnel(v.z,1.5));
    let fill=normalize(vec3<f32>(.68,-.18,.6));
    let fl=vec3<f32>(dot(fill,tangent),dot(fill,binormal),dot(fill,n));
    color+=art_aniso_ggx(v,fl,alpha,1.5,rho)*max(fl.z,0.)*vec3<f32>(.26,.37,.55);
    color=mix(color,bg,edge);
  }
  // Single neutral display transform, shared by all comparison panels.
  color=linear_to_srgb(color/(1.+color));
  let bytes=vec3<u32>(round(clamp(color,vec3<f32>(0.),vec3<f32>(1.))*255.));
  out[id.y*W+id.x]=bytes.x|(bytes.y<<8u)|(bytes.z<<16u)|0xff000000u;
}
"#);
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let audit=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("audit"),compilation_options:Default::default(),cache:None});
 let render=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("render"),compilation_options:Default::default(),cache:None});
 let bytes=960*360*4;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let execute=|pipeline:&wgpu::ComputePipeline,is_render:bool,x:u32,y:u32,size:u64| {
   let layout=pipeline.get_bind_group_layout(0);
   let mut entries=vec![wgpu::BindGroupEntry{binding:0,resource:out.as_entire_binding()}];
   if is_render{entries.push(wgpu::BindGroupEntry{binding:1,resource:uniform.as_entire_binding()});}
   let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&entries});
   let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
   {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(x,y,1);}
   encoder.copy_buffer_to_buffer(&out,0,&read,0,size);queue.submit(Some(encoder.finish()));
   let slice=read.slice(..size);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
   let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
   let data=slice.get_mapped_range().to_vec();read.unmap();data
 };
 let t=std::time::Instant::now();let audit_data=execute(&audit,false,16,1,1024*36);
 let mut max_rel=0f64;let mut max_abs=0f64;let mut direction_error=0f64;
 let direction=|i:u32,j:u32|{let z=0.1+0.9*((i*j+37)%997)as f64/996.;let p=((i*(j+13))%997)as f64*std::f64::consts::TAU/997.;let r=(1.-z*z).sqrt();[r*p.cos(),r*p.sin(),z]};
 for (i,bytes) in audit_data.chunks_exact(36).enumerate(){
    let vals=bytes.chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap()) as f64).collect::<Vec<_>>();
    let norm=|a:[f64;3]|{let len=a.iter().map(|x|x*x).sum::<f64>().sqrt();a.map(|x|x/len)};
    let v=norm(vals[3..6].try_into().unwrap());let l=norm(vals[6..9].try_into().unwrap());
    for (a,b) in v.into_iter().zip(direction(i as u32,17)).chain(l.into_iter().zip(direction(i as u32,61))){
        direction_error=direction_error.max((a-b).abs());
    }
    let expected=anisotropic_ggx(v,l,[0.08,0.54],1.5,[0.12,0.35,0.73]).unwrap();
    for j in 0..3{
      let v=vals[j];
      let error=(v-expected[j]).abs();max_abs=max_abs.max(error);max_rel=max_rel.max(error/expected[j].max(0.01));
      assert!(v.is_finite()&&v>=0.);
    }
 }
 println!("audit 3072 channels max_abs={max_abs:.8} max_rel={max_rel:.8} direction_error={direction_error:.8} ms={:.2}",t.elapsed().as_secs_f64()*1000.);
 assert!(max_rel<0.005 && max_abs<0.0015 && direction_error<0.001);
 for shape in 0..2u32 {for phase in 0..3u32 {
   queue.write_buffer(&uniform,0,bytemuck::cast_slice(&[phase,shape,0,0]));
   let t=std::time::Instant::now();let data=execute(&render,true,120,45,bytes);
   wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{output}-{shape}-{phase}.png")),960,360,&data).unwrap();
   println!("fixture shape {shape} phase {phase} dispatch+read+png {:.2} ms",t.elapsed().as_secs_f64()*1000.);
 }}
}

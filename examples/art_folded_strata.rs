//! Standalone native WGPU decorative folded mineral layering witness.
use wiel_engine::art_strata::Fold;
const W:u32=960;const H:u32=420;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral stratified mineral"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:Default::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read_write> out:array<u32>;
 @group(0) @binding(1) var<uniform> params:vec4<u32>;
 const TAU=6.28318530718;
 fn dis(a:f32,k:f32,ph:f32,x:f32)->f32{let t=k*x+ph;return a*(sin(t)+.18*sin(2.*t+.7));}
 fn slope(a:f32,k:f32,ph:f32,x:f32)->f32{let t=k*x+ph;return a*k*(cos(t)+.36*cos(2.*t+.7));}
 fn map(p0:vec2<f32>,m:u32)->vec3<f32>{
   let off=f32(params.x)*.731;
   var p=p0;var det=1.;
   if m>0u{
      if m==1u{det*=1.-slope(.28,3.,1.2+off,p.y)*slope(.34,2.,-.6+off,p.x);p-=vec2<f32>(dis(.28,3.,1.2+off,p.y),dis(.34,2.,-.6+off,p.x));}
      else{p.y-=dis(.34,2.,-.6+off,p.x);p.x-=dis(.28,3.,1.2+off,p.y);}
      if m==1u{det*=1.-slope(.86,2.,.2+off,p.y)*slope(1.04,1.,.8-off,p.x);p-=vec2<f32>(dis(.86,2.,.2+off,p.y),dis(1.04,1.,.8-off,p.x));}
      else{p.y-=dis(1.04,1.,.8-off,p.x);p.x-=dis(.86,2.,.2+off,p.y);}
   }
   return vec3<f32>(p,det);
 }
 fn hash(p:vec2<i32>)->f32{
   let q=vec2<u32>(p);var h=q.x*1597334677u^q.y*3812015801u;
   h=(h^(h>>16u))*2246822519u;h=(h^(h>>13u))*3266489917u;h=h^(h>>16u);
   return f32(h&65535u)/65535.;
 }
 fn noise(p:vec2<f32>)->f32{
   let i=vec2<i32>(floor(p));let f=fract(p);let t=f*f*(3.-2.*f);
   return mix(mix(hash(i),hash(i+vec2<i32>(1,0)),t.x),mix(hash(i+vec2<i32>(0,1)),hash(i+vec2<i32>(1,1)),t.x),t.y);
 }
 fn strat(y:f32)->f32{
   return .55*sin(5.*y+.55*sin(2.*y))+.26*sin(11.*y+.9)+.13*sin(21.*y-1.4)+.06*sin(39.*y+.4);
 }
 fn pigment(v:f32)->vec3<f32>{
   let c0=vec3<f32>(.028,.048,.052);let c1=vec3<f32>(.092,.17,.176);
   let c2=vec3<f32>(.37,.31,.21);let c3=vec3<f32>(.69,.56,.39);let c4=vec3<f32>(.86,.82,.67);
   var c=mix(c0,c1,smoothstep(-.81,-.34,v));
   c=mix(c,c2,smoothstep(-.28,-.03,v));
   c=mix(c,c3,smoothstep(.02,.22,v));c=mix(c,c4,smoothstep(.30,.51,v));
   c=mix(c,vec3<f32>(.48,.16,.075),.86*exp(-pow((v+.10)/.038,2.)));
   c=mix(c,vec3<f32>(.87,.83,.72),.76*exp(-pow((v-.27)/.025,2.)));
   return c;
 }
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   if id.x>=960u||id.y>=420u{return;}
   let m=id.x/320u;
   let uv=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5))/vec2<f32>(320.,420.);
   let p=(uv*TAU);
   let geo=map(p,m);let q=geo.xy;
   var color=vec3<f32>(.008,.013,.019);
   if params.y==1u{
     // Native diagnostic: periodic mapped coordinates and signed Jacobian.
     color=vec3<f32>(fract(q/TAU),clamp(.5+.125*geo.z,0.,1.));
     let c=vec3<u32>(round(color*255.));
     out[id.y*960u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;return;
   }
   if min(uv.x,1.-uv.x)>.026 && min(uv.y,1.-uv.y)>.019 {
     // Material-space micrograin follows the layers; no extra post-warp.
     // Four fixed subpixel taps for thin bands, identical sample pattern
     // here for all cards so visual comparisons use identical filters.
     var col=vec3<f32>(0.);
     for(var i=0u;i<2u;i++){for(var j=0u;j<2u;j++){
        let d=(vec2<f32>(f32(i),f32(j))-.5)*vec2<f32>(TAU/640.,TAU/840.);
        let t=map(p+d,m).xy;
        let v=strat(t.y+.018*sin(4.*t.x+2.*sin(3.*t.y)));
        let grain=noise(t*23.)*.62+noise(t*57.)*.28+noise(t*103.)*.10;
        let fleck=pow(noise(t*139.),12.);
        col+=pigment(v)*(.83+.28*grain)+vec3<f32>(.16,.11,.06)*fleck;
     }}
     col*=.25;
     // Broad studio reflection on a flat polished cut; same in all cards.
     let light=.88+.12*sin(uv.x*3.14)+.06*uv.y;
     color=col*light+vec3<f32>(.028)*exp(-pow((uv.y-.30-.32*uv.x)/.10,2.));
   }
   let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*960u+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=(W*H*4)as u64;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:params.as_entire_binding()}]});
 for seed in [0u32,1] {
    let fold=Fold::variant(seed);
    let mut csv=String::from("x,y,naive_x,naive_y,naive_det,shear_x,shear_y\n");
    for j in 0..32{for i in 0..32{
     let p=[(i as f64+0.5)*std::f64::consts::TAU/32.,(j as f64+0.5)*std::f64::consts::TAU/32.];
     let (a,d)=fold.simultaneous(p).unwrap();let b=fold.inverse(p).unwrap();csv+=&format!("{},{},{},{},{},{},{}\n",p[0],p[1],a[0],a[1],d,b[0],b[1]);
    }}
    std::fs::write(format!("{prefix}-{seed}.csv"),csv).unwrap();
    for mode in 0..2u32{
       queue.write_buffer(&params,0,bytemuck::cast_slice(&[seed,mode,0,0]));
       let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
       {let mut pass=enc.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,53,1);}
       enc.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(enc.finish()));
       let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
       let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();let data=slice.get_mapped_range().to_vec();read.unmap();
       wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{seed}-{mode}.png")),W,H,&data).unwrap();
    }
 }
}

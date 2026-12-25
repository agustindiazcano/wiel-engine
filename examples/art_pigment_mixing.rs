//! Native neutral art material swatches. Synthetic spectra, not measured paint.
use wiel_engine::art_pigments::{*,Pigment};
fn main(){pollster::block_on(run());}
fn pigments()->[Pigment;5]{
    let sig=|x:f64|1./(1.+(-x).exp());
    let yellow=std::array::from_fn(|i|0.075+0.70*sig((FIRST_NM+i as f64*STEP_NM-510.)/15.));
    let blue=std::array::from_fn(|i|{
        let w=FIRST_NM+i as f64*STEP_NM;
        0.115+0.56*(-0.5*((w-445.)/54.).powi(2)).exp()+0.14*(-0.5*((w-530.)/32.).powi(2)).exp()
    });
    let red=std::array::from_fn(|i|0.065+0.69*sig((FIRST_NM+i as f64*STEP_NM-585.)/18.));
    [
        from_reflectance(yellow,[1.0;BANDS]).unwrap(),
        from_reflectance(blue,[0.85;BANDS]).unwrap(),
        from_reflectance(red,[0.74;BANDS]).unwrap(),
        from_reflectance([0.89;BANDS],[2.2;BANDS]).unwrap(),
        from_reflectance([0.045;BANDS],[0.58;BANDS]).unwrap()
    ]
}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let p=pigments();
 let pairs=[(0,1),(2,1),(0,4),(1,3)];
 let ts=[0.,0.25,0.5,0.75,1.];
 let daylight=blackbody(6500.).unwrap();let white=xyz(&[1.;BANDS],&daylight).unwrap();
 let mut all=Vec::new();
 for (phase,k) in [6500.,3200.].into_iter().enumerate(){
    let light=blackbody(k).unwrap();
    let color=|r:&Spectrum|display_rgb(xyz(r,&light).unwrap(),white).unwrap().map(|v|v*0.64);
    let mut colors=Vec::new();
    for (row,(a,b)) in pairs.into_iter().enumerate(){
      let ra=mix(&[(&p[a],1.)]).unwrap();let rb=mix(&[(&p[b],1.)]).unwrap();
      let ca=color(&ra);let cb=color(&rb);
      for t in ts{
        let predicted=mix(&[(&p[a],1.-t),(&p[b],t)]).unwrap();
        let km=color(&predicted);
        let rgb=std::array::from_fn::<_,3,_>(|j|ca[j]*(1.-t)+cb[j]*t);
        println!("light={phase} pair={row} t={t:.2} rgb={rgb:?} km={km:?}");
        // palette stored in linear light; clipping deferred to display.
        colors.push([rgb[0]as f32,rgb[1]as f32,rgb[2]as f32,0.]);
        colors.push([km[0]as f32,km[1]as f32,km[2]as f32,0.]);
      }
    }
    all.push(colors);
 }
 // Save spectra and tested mixtures in machine-readable CSV.
 let mut csv=String::from("lambda_nm,yellow_K,yellow_S,blue_K,blue_S,red_K,red_S,white_K,white_S,black_K,black_S,half_yellow_blue_R\n");
 let half=mix(&[(&p[0],0.5),(&p[1],0.5)]).unwrap();
 for i in 0..BANDS{
   let mut row=vec![(FIRST_NM+i as f64*STEP_NM).to_string()];
   for a in &p{row.push(a.absorption[i].to_string());row.push(a.scattering[i].to_string());}
   row.push(half[i].to_string());csv.push_str(&row.join(","));csv.push('\n');
 }
 std::fs::write(format!("{prefix}-spectra.csv"),csv).unwrap();
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral pigment art fixture"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let shader=r#"
 @group(0) @binding(0) var<storage,read> palette:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> phase:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn hash(p:vec2<f32>)->f32{return fract(sin(dot(p,vec2<f32>(12.9898,78.233)))*43758.5453);}
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
   let W=960u;let H=720u;
   if id.x>=W||id.y>=H{return;}
   let column=id.x/192u;let row=id.y/180u;
   let group=(id.y%180u)/90u;let pix=vec2<f32>(f32(id.x%192u),f32(id.y%90u));
   let uv=(pix-vec2<f32>(96.,45.))/vec2<f32>(86.,35.);
   let q=abs(uv)-vec2<f32>(.9,.84);
   let sdf=length(max(q,vec2<f32>(0.)))+min(max(q.x,q.y),0.)-.13;
   let bg=vec3<f32>(.035,.042,.048);
   var rgb=bg;
   if sdf<0. {
       let pigment=palette[row*10u+column*2u+group].rgb;
       // Rounded art tile: a shallow rim falls off, and neutral grain +
       // subtle shape illumination is identical across treatments.
       let rim=smoothstep(-.12,0.,sdf);
       let h=hash(vec2<f32>(f32(id.x%192u),f32(id.y%90u)));
       let light=.88+.08*uv.y+.05*(h-.5);
       let shade=light*(1.-rim*.31);
       rgb=pigment*shade+vec3<f32>(.013)*pow(max(0.,1.-abs(uv.y+.5)),6.);
       // Small central flat audit chip: exact palette data, separate from
       // illustrative shading. No tone curve other than sRGB transfer.
       if pix.x>=87.&&pix.x<105.&&pix.y>=35.&&pix.y<55.{rgb=pigment;}
       rgb=mix(rgb,bg,smoothstep(-.018,0.,sdf));
   }
   let c=vec3<u32>(round(srgb(clamp(rgb,vec3<f32>(0.),vec3<f32>(1.)))*255.));
   out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(shader.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*720*4;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let palette=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:640,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[
    wgpu::BindGroupEntry{binding:0,resource:palette.as_entire_binding()},
    wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()}]});
 for (i,colors) in all.iter().enumerate(){
    queue.write_buffer(&palette,0,bytemuck::cast_slice(colors));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,90,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,720,&data).unwrap();
 }
}

//! Standalone native atmospheric art visualization. The sky/hills are
//! artistic context; bow angle and relative ray density come from LUT.
use wiel_engine::art_rainbow::*;
use wiel_engine::art_pigments::{BANDS,FIRST_NM,STEP_NM};
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let t=std::time::Instant::now();
 let a=build(16384,Dispersion::Constant550).unwrap();
 let b=build(16384,Dispersion::Water20C).unwrap();
 let c=build(32768,Dispersion::Water20C).unwrap();
 let start=(36./BIN_DEGREES) as usize;let end=(57./BIN_DEGREES)as usize;
 let mut convergence=0.;let mut total=0.;
 for i in start..end{for j in 0..3{
    convergence+=(b.primary[i][j]-c.primary[i][j]).abs()+(b.secondary[i][j]-c.secondary[i][j]).abs();
    total+=c.primary[i][j].abs()+c.secondary[i][j].abs();
 }}
 println!("relative L1 LUT refinement 16384→32768 within36–57deg {:.8} time {:.3}s",convergence/total,t.elapsed().as_secs_f64());
 let max=c.primary[start..end].iter().map(|v|v[0]*0.2126+v[1]*0.7152+v[2]*0.0722).fold(0.,f64::max);
 println!("max primary luminance density={max:.9}");
 let exposure=0.34/max;
 let mut record=String::from("wavelength_nm,n,b_primary,primary_angle,b_secondary,secondary_angle,energy_primary,energy_secondary\n");
 for k in 0..BANDS{
    let w=FIRST_NM+k as f64*STEP_NM;let n=water_ior(w).unwrap();
    let (p,r)=stationary(n,1).unwrap();let (s,q)=stationary(n,2).unwrap();
    record.push_str(&format!("{w},{n},{p},{r},{s},{q},{},{}\n",c.energy[0][k],c.energy[1][k]));
 }
 std::fs::write(format!("{prefix}-angles.csv"),record).unwrap();
 let mut lut_csv=String::from("radius_deg,primary_constant_r,primary_constant_g,primary_constant_b,secondary_constant_r,secondary_constant_g,secondary_constant_b,primary_water_r,primary_water_g,primary_water_b,secondary_water_r,secondary_water_g,secondary_water_b\n");
 let mut data=Vec::new();
 for i in 0..BINS{
    let mut row=vec![((i as f64+0.5)*BIN_DEGREES).to_string()];
    for q in [a.primary[i],a.secondary[i],c.primary[i],c.secondary[i]]{
        row.extend(q.map(|x|x.to_string()));
        data.push([(q[0]*exposure)as f32,(q[1]*exposure)as f32,(q[2]*exposure)as f32,0.]);
    }
    lut_csv.push_str(&row.join(","));lut_csv.push('\n');
 }
 std::fs::write(format!("{prefix}-lut.csv"),lut_csv).unwrap();
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("atmospheric art witness"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> lut:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(vec3<f32>(0.),c),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn hash(p:vec2<f32>)->f32{return fract(sin(dot(p,vec2<f32>(12.9898,78.233)))*43758.5453);}
 fn noise(p:vec2<f32>)->f32{
    let i=floor(p);let f=fract(p);let u=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2<f32>(1.,0.)),u.x),mix(hash(i+vec2<f32>(0.,1.)),hash(i+vec2<f32>(1.,1.)),u.x),u.y);
 }
 fn sample_lut(a:f32,mode:u32)->vec3<f32>{
    let u=clamp(a/.05-.5,0.,3599.);let i=u32(floor(u));let j=min(i+1u,3599u);let t=fract(u);
    let k=mode*2u;
    let p=mix(lut[i*4u+k].rgb,lut[j*4u+k].rgb,t);
    let s=mix(lut[i*4u+k+1u].rgb,lut[j*4u+k+1u].rgb,t);
    return p+s;
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
    let W=960u;let H=540u;if id.x>=W||id.y>=H{return;}
    let uv=(vec2<f32>(f32(id.x),f32(id.y))+.5)/vec2<f32>(f32(W),f32(H));
    let az=radians((uv.x-.5)*130.);
    let el_deg=53.-uv.y*62.;let el=radians(el_deg);
    let anti=radians(-5.);
    let alpha=degrees(acos(clamp(cos(el)*cos(az)*cos(anti)+sin(el)*sin(anti),-1.,1.)));
    let rain=sample_lut(alpha,params.x);
    let warp=vec2<f32>(noise(uv*4.+vec2<f32>(3.,7.)),noise(uv*4.+vec2<f32>(8.,2.)));
    let q=uv*vec2<f32>(6.,9.)+warp*.83;
    let cloud=.48*noise(q)+.27*noise(q*2.1)+.15*noise(q*4.2)+.07*noise(q*8.1);
    let billow=smoothstep(.28,.72,cloud);
    let sky=mix(vec3<f32>(.18,.24,.29),vec3<f32>(.035,.072,.13),clamp(el_deg/53.,0.,1.));
    let overcast=vec3<f32>(.102,.122,.15)+vec3<f32>(.11,.115,.12)*billow;
    var bg=mix(sky,overcast,billow*.70);
    let rain_haze=noise(vec2<f32>(uv.x*17.,uv.y*1.7));
    bg+=vec3<f32>(.03,.033,.038)*rain_haze*(1.-smoothstep(4.,39.,el_deg));
    // Artistic mountain layers. Behind the angular optics; not simulated
    // weather or scene visibility. Fixed background between A and B.
    let ridge=1.5+5.*noise(vec2<f32>(uv.x*8.,2.)) + 1.2*noise(vec2<f32>(uv.x*21.,7.));
    let near=-3.+5.*noise(vec2<f32>(uv.x*6.,19.))+2.*noise(vec2<f32>(uv.x*18.,5.));
    let terrain=smoothstep(ridge-.25,ridge+.25,el_deg);
    let foreground=smoothstep(near-.15,near+.15,el_deg);
    bg=mix(vec3<f32>(.039,.062,.076),bg,terrain);
    bg=mix(vec3<f32>(.013,.028,.036),bg,foreground);
    let atmosphere=(0.77+0.23*rain_haze)*terrain*foreground;
    var rgb=bg+max(rain,vec3<f32>(0.))*atmosphere;
    // neutral display shoulder; common exposure for both physical models
    rgb=rgb/(1.+rgb);
    let c=vec3<u32>(round(srgb(clamp(rgb,vec3<f32>(0.),vec3<f32>(1.)))*255.));
    out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }"#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*540*4;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let lut=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(BINS*4*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&lut,0,bytemuck::cast_slice(&data));
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[
    wgpu::BindGroupEntry{binding:0,resource:lut.as_entire_binding()},
    wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},
    wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..2u32{
    queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,68,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,540,&data).unwrap();
 }
}

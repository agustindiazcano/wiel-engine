//! Neutral decorative mirror-polished dielectric film. Standalone native
//! swatches on a curved form, no existing renderer integration.
use wiel_engine::art_thinfilm::{Film,reflectance,rgb,point_rgb};
const NX:usize=80;
const NY:usize=128;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");let f=Film::default();let t=std::time::Instant::now();
 let mut data=Vec::with_capacity(NX*NY*3);
 for j in 0..NY{for i in 0..NX{
    let d=1200.*j as f64/(NY-1)as f64;let c=0.01+0.99*i as f64/(NX-1)as f64;
    for a in [rgb(f,c,0.,61).unwrap(),point_rgb(f,c,d).unwrap(),rgb(f,c,d,61).unwrap()]{
        data.push([a[0]as f32,a[1]as f32,a[2]as f32,0.]);
    }
 }}
 println!("offline LUT {:.3}s bytes={}",t.elapsed().as_secs_f64(),data.len()*16);
 let mut csv=String::from("cosine,thickness_nm,wavelength_nm,reflectance\n");
 for c in [0.15,0.3,0.5,0.7,0.9,1.] {
    for d in [0.,150.,300.,450.,600.,900.,1200.]{
      for w in (400..=700).step_by(5){let r=reflectance(f,c,d,w as f64).unwrap();csv.push_str(&format!("{c},{d},{w},{r}\n"));}
    }
 }
 std::fs::write(format!("{prefix}-reflectance.csv"),csv).unwrap();
 let mut sum=[0.;3];let mut max=[0f64;3];let mut samples=0;
 for j in 0..21{for i in 0..21{
    let d=1200.*j as f64/20.;let c=0.03+0.97*i as f64/20.;
    let a=point_rgb(f,c,d).unwrap();let b=rgb(f,c,d,61).unwrap();let r=rgb(f,c,d,301).unwrap();
    let ux=(c-0.01)/0.99*(NX-1)as f64;let uy=d/1200.*(NY-1)as f64;
    let (x,y)=(ux.floor()as usize,uy.floor()as usize);let (xx,yy)=((x+1).min(NX-1),(y+1).min(NY-1));
    let (tx,ty)=(ux.fract(),uy.fract());
    let get=|x:usize,y:usize|data[(y*NX+x)*3+2].map(|x|x as f64);
    let q=[get(x,y),get(xx,y),get(x,yy),get(xx,yy)];
    let lut=std::array::from_fn::<_,3,_>(|k|(1.-ty)*((1.-tx)*q[0][k]+tx*q[1][k])+ty*((1.-tx)*q[2][k]+tx*q[3][k]));
    for (z,v) in [a,b,lut].into_iter().enumerate(){for k in 0..3{let err=(v[k]-r[k]).abs();sum[z]+=err;max[z]=max[z].max(err);}}
    samples+=3;
 }}
 println!("comparison 301-band reference samples={samples} MAE={:?} max={max:?}",sum.map(|x|x/samples as f64));
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral thin-film optics"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read> lut:array<vec4<f32>>;
 @group(0) @binding(1) var<storage,read_write> out:array<u32>;
 @group(0) @binding(2) var<uniform> params:vec4<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 fn at(x:u32,y:u32,m:u32)->vec3<f32>{return lut[(y*80u+x)*3u+m].rgb;}
 fn color(c:f32,d:f32,m:u32)->vec3<f32>{
    let x=clamp((c-.01)/.99,0.,1.)*79.;
    let y=clamp(d/1200.,0.,1.)*127.;
    let i=u32(floor(x));let j=u32(floor(y));
    let u=min(i+1u,79u);let v=min(j+1u,127u);
    return mix(mix(at(i,j,m),at(u,j,m),fract(x)),mix(at(i,v,m),at(u,v,m),fract(x)),fract(y));
 }
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
    let W=960u;let H=420u;if id.x>=W||id.y>=H{return;}
    let m=id.x/320u;
    let p=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5)-vec2<f32>(160.,210.))/132.;
    let q=p/vec2<f32>(.95,1.22);
    let r2=dot(q,q);
    let bg=vec3<f32>(.014,.021,.032)+vec3<f32>(.011)*max(0.,1.-abs(p.y));
    var result=bg;
    if r2<1.{
      // Orthographic ellipsoid, normal from gradient. Specular reflection
      // of an artistic white studio environment; no roughness convolution.
      let z=sqrt(max(0.,1.-r2));
      let n=normalize(vec3<f32>(q.x/.95,-q.y/1.22,z/.72));
      let phi=select(-.65,.60,params.x==1u);
      let material=vec3<f32>(q.x*cos(phi)+z*sin(phi),q.y,-q.x*sin(phi)+z*cos(phi));
      let d=470.+225.*material.y+105.*sin(material.x*2.5+material.y*3.)+18.*sin(material.x*9.-material.y*7.);
      let r=reflect(vec3<f32>(0.,0.,-1.),n);
      let softbox=exp(-pow((r.x+.36)*3.5,2.)-pow((r.y-.45)*1.15,2.));
      let fill=exp(-pow((r.x-.65)*3.2,2.)-pow((r.y+.10)*1.6,2.));
      let env=.08+2.1*softbox+.72*fill+.22*max(r.y,0.);
      let spectral=color(n.z,d,m);
      result=max(spectral,vec3<f32>(0.))*env*2.25+vec3<f32>(.005,.007,.009);
      result=mix(result,bg,smoothstep(.988,1.,r2));
    }
    if params.x==2u {
      // Diagnostic false-colour-free film lookup: horizontal 0-1200nm,
      // vertical incidence cosine 1 to .01; no surface shape.
      let uv=(vec2<f32>(f32(id.x%320u)+.5,f32(id.y)+.5))/vec2<f32>(320.,420.);
      result=max(color(1.-uv.y*.99,uv.x*1200.,m),vec3<f32>(0.))*2.25;
    }
    result=result/(1.+result);
    let c=vec3<u32>(round(srgb(clamp(result,vec3<f32>(0.),vec3<f32>(1.)))*255.));
    out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*420*4;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let lut=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:(data.len()*16)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 queue.write_buffer(&lut,0,bytemuck::cast_slice(&data));
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[
    wgpu::BindGroupEntry{binding:0,resource:lut.as_entire_binding()},
    wgpu::BindGroupEntry{binding:1,resource:out.as_entire_binding()},
    wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()}]});
 for i in 0..3u32 {
    queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,53,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,420,&data).unwrap();
 }
}

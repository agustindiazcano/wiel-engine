//! Native orthographic decorative swatch. Same yarn silhouette and palette
//! in flat and relief controls. Front light directions are explicit.
use wiel_engine::art_weave::Weave;
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");let w=Weave::default();
 println!("clearance={:.8} coverage={:.8}",w.clearance().unwrap(),w.coverage().unwrap());
 let inst=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=inst.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("woven art swatch"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let code=r#"
 @group(0) @binding(0) var<storage,read_write> out:array<u32>;
 @group(0) @binding(1) var<uniform> params:vec4<u32>;
 struct Yarn { n:vec3<f32>, h:f32, axis:u32 };
 fn yarn(a:f32,b:f32,axis:u32)->Yarn {
    let i=floor(b+.5);let v=(b-i)/.36;
    if abs(v)>=1. {return Yarn(vec3<f32>(0.,0.,1.),-1e5,2u);}
    let sg=select(-1.,1.,i-2.*floor(i*.5)==0.)*select(-1.,1.,axis==0u);
    let q=sqrt(max(0.,1.-v*v));let h=.27*sg*cos(3.14159265*a)+.11*q;
    let along=-.27*sg*3.14159265*sin(3.14159265*a);
    let n=vec3<f32>(-along*q,.11*v/.36,q);
    return Yarn(normalize(select(n.yxz,n,axis==0u)),h,axis);
 }
 fn top(p0:vec2<f32>)->Yarn{
    let p=p0-2.*floor(p0*.5);
    let a=yarn(p.x,p.y,0u);let b=yarn(p.y,p.x,1u);
    if a.h>b.h{return a;}return b;
 }
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(12.92*c,1.055*pow(max(c,vec3<f32>(0.)),vec3<f32>(1./2.4))-.055,c>vec3<f32>(.0031308));}
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
    let W=960u;let H=448u;if id.x>=W||id.y>=H{return;}
    let m=id.x/480u;
    let uv=(vec2<f32>(f32(id.x%480u)+.5,f32(id.y)+.5)-vec2<f32>(240.,224.))/45.;
    // Both panels have the exact same coverage and material assignment.
    let sw=vec2<f32>(4.7,4.2);let bg=vec3<f32>(.006,.013,.018);
    let yarn=top(uv);
    var color=bg;
    if max(abs(uv.x)/sw.x,abs(uv.y)/sw.y)<1. {
        if yarn.axis<2u{
            var pigment=select(vec3<f32>(.45,.19,.065),vec3<f32>(.064,.25,.27),yarn.axis==0u);
            var n=select(vec3<f32>(0.,0.,1.),yarn.n,m==1u);
            // Analytic helical fibre ridge field, opt-in shading only. The
            // same weave envelope/coverage survives this micro-detail.
            let a=select(uv.y,uv.x,yarn.axis==0u);
            let b=select(uv.x,uv.y,yarn.axis==0u);
            let lane=floor(b+.5);
            let q=6.2831853*(9.1*(b-lane)+.58*a);
            if m==1u {
                let bump=.0038*6.2831853*cos(q);
                let grad=select(vec3<f32>(9.1*bump,.58*bump,0.),vec3<f32>(.58*bump,9.1*bump,0.),yarn.axis==0u);
                n=normalize(n-grad*n.z);
                let striation=.97+.04*sin(q)+.025*sin(2.1*q+sin(a*3.4));
                pigment*=striation;
            }
            let l=normalize(select(vec3<f32>(.88,.12,.36),vec3<f32>(.12,-.88,.36),params.x==1u));
            let h=normalize(l+vec3<f32>(0.,0.,1.));
            let diff=.16+.72*max(0.,dot(n,l));
            let fibre=normalize(select(vec3<f32>(-.064,1.,0.),vec3<f32>(1.,-.064,0.),yarn.axis==0u));
            // Broad approximate diffuse fibre glint (not the Irawan BRDF).
            let cone=pow(max(0.,1.-pow(dot(fibre,h),2.)),14.);
            let spec=.045*pow(max(0.,dot(n,h)),16.)+.035*cone*max(0.,dot(n,l));
            color=pigment*diff+spec;
        }else{color=bg*.55;}
    }
    // Diagnostic height & normal, encoded only for validation.
    if params.x==2u{
        if yarn.axis<2u{color=vec3<f32>(yarn.n.xy*.5+.5,(yarn.h+.4)/.8);}else{color=vec3<f32>(0.);}
        let c=vec3<u32>(round(clamp(color,vec3<f32>(0.),vec3<f32>(1.))*255.));
        out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;return;
    }
    let c=vec3<u32>(round(srgb(clamp(color,vec3<f32>(0.),vec3<f32>(1.)))*255.));
    out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }
 "#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*448*4;
 let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:out.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:params.as_entire_binding()}]});
 for i in 0..3u32 {
    queue.write_buffer(&params,0,bytemuck::cast_slice(&[i,0,0,0]));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,56,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,448,&data).unwrap();
 }
}

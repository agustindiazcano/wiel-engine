//! Audit the exact shader optical coefficient function on the available wgpu adapter.
//! This checks arithmetic and bounds, not atmospheric model accuracy.
fn main(){pollster::block_on(run())}
async fn run(){
    let src=include_str!("../src/shaders/sky.wgsl");
    let start=src.find("fn cloud_optical_coefficients(").unwrap();
    let end=start+src[start..].find("\n}\n").unwrap()+3;
    let code=format!("{}\n{}",&src[start..end],r#"
@group(0) @binding(0) var<storage,read_write> out: array<vec4<f32>>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;
    if(i<4096u){
        let cover=f32(i%16u)/15.0;
        let delta=f32((i/16u)%16u)/15.0-0.5;
        let up=f32((i/256u)%16u)/15.0;
        let sun_y=f32((i*13u)%31u)/30.0;
        let sun_dot=f32((i*7u)%33u)/32.0;
        out[i]=vec4<f32>(cloud_optical_coefficients(cover,delta,up,sun_y,sun_dot),0.0);
    }
}"#);
    let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
    let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
    let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("cloud optical audit"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
    let bytes=4096*16;
    let output=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
    let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
    let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
    let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
    let layout=pipeline.get_bind_group_layout(0);let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:output.as_entire_binding()}]});
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut p=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});p.set_pipeline(&pipeline);p.set_bind_group(0,&group,&[]);p.dispatch_workgroups(64,1,1);}
    encoder.copy_buffer_to_buffer(&output,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let (tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range();let mut max_error=0.0_f64;let mut sums=[0.0;3];let mut max_abs=[0.0_f64;3];let mut clear=0;
    for(i,bytes)in data.chunks_exact(16).enumerate(){
        let c=(i%16) as f64/15.;let delta=((i/16)%16) as f64/15.-0.5;let up=((i/256)%16) as f64/15.;
        let sy=((i*13)%31) as f64/30.;let sd=((i*7)%33) as f64/32.;
        let tv=2.6*c*(1.+0.55*(1.-up));let ts=(3.8*c+11.*delta).max(0.)*(1.15-0.35*sy);
        let t=((up-0.015)/(0.22-0.015)).clamp(0.,1.);let fade=t*t*(3.-2.*t);
        // Independent f64 reference evaluates 1-exp(-tau) via expm1.
        let expected=[-(-tv).exp_m1()*fade,(-ts).exp(),0.39*sd.powi(10)*(-0.75*ts).exp()];
        for j in 0..3{
            let x=f32::from_le_bytes(bytes[4*j..4*j+4].try_into().unwrap()) as f64;
            assert!(x.is_finite()&&x>=0.0&&x<=if j==2{0.390001}else{1.000001});
            if c==0.||up==0.{if j==0{assert_eq!(x,0.0);clear+=1;}}
            let e=(x-expected[j]).abs();max_error=max_error.max(e);max_abs[j]=max_abs[j].max(e);sums[j]+=e*e;
        }
    }
    println!("adapter={} cases=4096 clear_opacity_checks={clear} max_abs={max_abs:?} rms={:?}",adapter.get_info().name,sums.map(|s|(s/4096.).sqrt()));
    assert!(max_error<2e-6);
}

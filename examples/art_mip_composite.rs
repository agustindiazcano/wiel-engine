//! Synthetic ornament PNG and GPU texture sampling/compositing witness.
//! No production renderer or default material integration.
use wiel_engine::art_mips::{linear_premultiplied_mips,ArtMip,srgb_decode,srgb_encode};
const SIDE:u32=512;
fn byte(x:f64)->u8{(x.clamp(0.,1.)*255.).round() as u8}
fn artwork()->Vec<u8>{
    let mut bytes=Vec::with_capacity((SIDE*SIDE*4)as usize);
    for y in 0..SIDE{for x in 0..SIDE{
        let px=(x as f64+0.5)/SIDE as f64*2.-1.;let py=(y as f64+0.5)/SIDE as f64*2.-1.;
        let r=px.hypot(py);let a=py.atan2(px);
        // Eightfold ornamental botanical motif in translucent red/gold,
        // narrow inlaid lines and secondary tiny marks. Synthetic art.
        let shape=0.42+0.23*(8.*a).cos().powi(2);
        let petal=(r-shape).abs();
        let ring=(r-0.81).abs();
        let inlay=(r-(0.36+0.19*(8.*a).cos().powi(2))).abs();
        let line=(r-0.14).abs();
        let vein=(8.*a).sin().abs()*r;
        let coverage=|d:f64,width:f64|((width+0.004-d)/0.008).clamp(0.,1.);
        let gold=coverage(petal,0.017).max(coverage(ring,0.010)).max(coverage(line,0.022)).max(coverage(inlay,0.007)*0.8);
        let ruby=coverage(petal,0.06)*0.78;
        let teal=coverage(vein,0.009)*coverage((r-0.49).abs(),0.29)*0.75;
        let detail=coverage((r-0.9).abs(),0.021)*coverage((32.*a).sin().abs()*0.04,0.011)*0.88;
        let pts=[([225.,175.,52.],gold),([231.,64.,74.],ruby),([34.,181.,169.],teal),([250.,210.,112.],detail)];
        let mut c=[0.;3];let mut alpha=0.;
        for (rgb,op) in pts{let w=op*(1.-alpha);for k in 0..3{c[k]+=srgb_decode(rgb[k]/255.)*w;}alpha+=w;}
        if alpha>1e-8{for k in 0..3{bytes.push(byte(srgb_encode(c[k]/alpha)));}bytes.push(byte(alpha));}
        else{bytes.extend_from_slice(&[0,0,0,0]);}
    }}
    bytes
}
fn baseline(src:&[u8],linear:bool)->Vec<ArtMip>{
    let mut out=Vec::new();
    let mut cur=src.chunks_exact(4).map(|p|{
        let a=[p[0],p[1],p[2],p[3]].map(|x|x as f64/255.);
        if linear{[srgb_decode(a[0]),srgb_decode(a[1]),srgb_decode(a[2]),a[3]]}else{a}
    }).collect::<Vec<_>>();
    let mut n=SIDE as usize;
    loop{
        let rgba=cur.iter().flat_map(|p|{
            let c=if linear{[srgb_encode(p[0]),srgb_encode(p[1]),srgb_encode(p[2]),p[3]]}else{*p};
            c.map(byte)
        }).collect();
        out.push(ArtMip{width:n as u32,height:n as u32,rgba});
        if n==1{break;}
        let mut next=Vec::with_capacity(n*n/4);
        for y in 0..n/2{for x in 0..n/2{
            let a=[cur[2*y*n+2*x],cur[2*y*n+2*x+1],cur[(2*y+1)*n+2*x],cur[(2*y+1)*n+2*x+1]];
            next.push(std::array::from_fn(|k|a.iter().map(|p|p[k]).sum::<f64>()*0.25));
        }}
        cur=next;n/=2;
    }
    out
}
fn main(){pollster::block_on(run());}
async fn run(){
 let prefix=std::env::args().nth(1).expect("prefix");
 let src=artwork();
 wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-source.png")),SIDE,SIDE,&src).unwrap();
 let start=std::time::Instant::now();
 let a=baseline(&src,false);let t1=start.elapsed().as_secs_f64();
 let b=baseline(&src,true);let t2=start.elapsed().as_secs_f64()-t1;
 let c=linear_premultiplied_mips(SIDE,SIDE,&src).unwrap();let t3=start.elapsed().as_secs_f64()-t1-t2;
 println!("mip generation sec straight sRGB={t1:0.5} linear straight={t2:0.5} linear premul={t3:0.5}, bytes each={}",c.iter().map(|m|m.rgba.len()).sum::<usize>());
 // Compare each emitted mip directly to original source integration, in
 // linear premultiplied colour. This is not a baseline-self reference.
 for level in 1..=7{
    let n=SIDE>>level;let scale=1u32<<level;
    let mut total=[0.;3];let mut edge=[0.;3];let mut count=0u64;let mut ec=0u64;let mut maxa=0f64;
    for y in 0..n{for x in 0..n{
        let mut exact=[0.;4];
        for j in 0..scale{for i in 0..scale{
            let p=&src[(((y*scale+j)*SIDE+x*scale+i)*4)as usize..];
            let al=p[3]as f64/255.;
            for k in 0..3{exact[k]+=srgb_decode(p[k]as f64/255.)*al;}
            exact[3]+=al;
        }}
        exact=exact.map(|v|v/(scale*scale)as f64);
        let off=((y*n+x)*4)as usize;
        for (k,mip) in [&a[level],&b[level],&c[level]].into_iter().enumerate(){
            let al=mip.rgba[off+3]as f64/255.;maxa=maxa.max((al-exact[3]).abs());
            let e=(0..3).map(|j|{
                let q=srgb_decode(mip.rgba[off+j]as f64/255.)*if k<2{al}else{1.};
                (exact[j]-q).abs()
            }).sum::<f64>()/3.;
            total[k]+=e;
            if exact[3]>0.02&&exact[3]<0.98{edge[k]+=e;}
        }
        count+=1;if exact[3]>0.02&&exact[3]<0.98{ec+=1;}
    }}
    println!("level={level} side={n} all_mae={:?} edge_mae={:?} edge_count={ec} alpha_max={maxa:0.7}",total.map(|v|v/count as f64),edge.map(|v|v/ec.max(1) as f64));
    assert!(total[2]<total[0]&&total[2]<total[1]&&maxa<0.002);
 }
 let instance=wgpu::Instance::new(&wgpu::InstanceDescriptor{backends:wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
 let adapter=instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("native adapter");
 let (device,queue)=adapter.request_device(&wgpu::DeviceDescriptor{label:Some("neutral art mip fixture"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults(),memory_hints:wgpu::MemoryHints::default()},None).await.unwrap();
 println!("adapter={}",adapter.get_info().name);
 let load=|mips:&[ArtMip]|{
    let tex=device.create_texture(&wgpu::TextureDescriptor{label:None,size:wgpu::Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1},mip_level_count:mips.len()as u32,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8UnormSrgb,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
    for (level,m) in mips.iter().enumerate(){
      queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&tex,mip_level:level as u32,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},&m.rgba,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(m.width*4),rows_per_image:Some(m.height)},wgpu::Extent3d{width:m.width,height:m.height,depth_or_array_layers:1});
    }
    tex
 };
 let tex=[load(&a),load(&b),load(&c)];
 let views=tex.iter().map(|t|t.create_view(&Default::default())).collect::<Vec<_>>();
 let sampler=device.create_sampler(&wgpu::SamplerDescriptor{mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::FilterMode::Linear,..Default::default()});
 let code=r#"
 @group(0) @binding(0) var tex0:texture_2d<f32>;
 @group(0) @binding(1) var tex1:texture_2d<f32>;
 @group(0) @binding(2) var tex2:texture_2d<f32>;
 @group(0) @binding(3) var sam:sampler;
 @group(0) @binding(4) var<uniform> params:vec4<u32>;
 @group(0) @binding(5) var<storage,read_write> out:array<u32>;
 fn srgb(c:vec3<f32>)->vec3<f32>{return select(c*12.92,1.055*pow(c,vec3<f32>(1./2.4))-0.055,c>vec3<f32>(0.0031308));}
 @compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
    let W=960u;let H=640u;
    if id.x>=W||id.y>=H{return;}
    let panel=id.x/320u;let row=id.y/320u;
    let pixel=vec2<f32>(f32(id.x%320u),f32(id.y%320u));
    var uv=(pixel+0.5)/320.;
    var lod=f32(params.x)*0.5;
    var inside=true;
    if params.y==2u{
        var center=vec2<f32>(160.,128.);
        var extent=128.;
        if pixel.y>=200. {extent=32.;center=vec2<f32>(128.,250.);}
        if pixel.y>=200.&&pixel.x>=160. {extent=16.;center=vec2<f32>(205.,250.);}
        uv=(pixel+0.5-center)/extent+0.5;
        lod=log2(512./extent);
        inside=all(uv>=vec2<f32>(0.))&&all(uv<vec2<f32>(1.));
    }
    var q:vec4<f32>;
    if params.y==0u {
        // Native exact mip texel witness (enlarged for inspection).
        let n=512u>>u32(lod);
        let ij=vec2<i32>(uv*f32(n));
        if panel==0u{q=textureLoad(tex0,ij,i32(lod));}
        else if panel==1u{q=textureLoad(tex1,ij,i32(lod));}
        else{q=textureLoad(tex2,ij,i32(lod));}
    }else{
        // Native bilinear + fractional trilinear sampling, same footprint.
        if panel==0u{q=textureSampleLevel(tex0,sam,uv,lod);}
        else if panel==1u{q=textureSampleLevel(tex1,sam,uv,lod);}
        else{q=textureSampleLevel(tex2,sam,uv,lod);}
    }
    let bg=select(vec3<f32>(0.22,0.27,0.31),vec3<f32>(0.008,0.011,0.016),row==1u);
    if !inside{q=vec4<f32>(0.);}
    let p=select(q.rgb*q.a,q.rgb,panel==2u);
    let rgb=srgb(clamp(p+bg*(1.-q.a),vec3<f32>(0.),vec3<f32>(1.)));
    let c=vec3<u32>(round(rgb*255.));
    out[id.y*W+id.x]=c.x|(c.y<<8u)|(c.z<<16u)|0xff000000u;
 }"#;
 let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(code.into())});
 let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:None,layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
 let bytes=960*640*4;let out=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
 let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
 let params=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
 let layout=pipeline.get_bind_group_layout(0);
 let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[
    wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&views[0])},
    wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&views[1])},
    wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(&views[2])},
    wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::Sampler(&sampler)},
    wgpu::BindGroupEntry{binding:4,resource:params.as_entire_binding()},
    wgpu::BindGroupEntry{binding:5,resource:out.as_entire_binding()}]});
 for (i,(lod,filter)) in [(4u32,0u32),(8,0),(10,0),(9,1),(0,1),(0,2)].into_iter().enumerate(){
    queue.write_buffer(&params,0,bytemuck::cast_slice(&[lod,filter,0,0]));
    let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.dispatch_workgroups(120,80,1);}
    encoder.copy_buffer_to_buffer(&out,0,&read,0,bytes);queue.submit(Some(encoder.finish()));
    let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    let _=device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=slice.get_mapped_range().to_vec();read.unmap();
    wiel_engine::png::write_rgba_png(std::path::Path::new(&format!("{prefix}-{i}.png")),960,640,&data).unwrap();
 }
}

//! Photographic albedo modulation of neutral static decorative GI. No shared shaders.
use glam::{Mat4, Vec3};
use std::{
    fs,
    io::{BufWriter, Write},
    time::Instant,
};
use wgpu::util::DeviceExt;

const WGSL: &str = r#"
struct Material { norm:vec4<f32>, layer:vec4<u32> };
struct Camera { vp:mat4x4<f32>, params:vec4<f32>, material:array<Material,16>, eye:vec4<f32> };
@group(0) @binding(0) var<uniform> cam:Camera;
@group(0) @binding(1) var albedo: texture_2d_array<f32>;
@group(0) @binding(2) var tex_sampler: sampler;
struct VI { @location(0) p:vec3<f32>, @location(1) df:vec4<f32>, @location(2) db:vec4<f32>, @location(3) ff:vec4<f32>, @location(4) fb:vec4<f32>, @location(5) uv:vec2<f32>, @location(6) mat:u32 };
struct VO { @builtin(position) pos:vec4<f32>, @location(0) front:vec3<f32>, @location(1) back:vec3<f32>, @location(2) uv:vec2<f32>, @location(3) @interpolate(flat) mat:u32, @location(4) world:vec3<f32> };
@vertex fn vs(v:VI)->VO {
 var o:VO; o.pos=cam.vp*vec4<f32>(v.p,1.0);
 o.front=mix(v.df.rgb,v.ff.rgb,cam.params.x);o.back=mix(v.db.rgb,v.fb.rgb,cam.params.x);
 o.uv=v.uv;o.mat=v.mat;o.world=v.p;return o;
}

fn g1(n:f32,a2:f32)->f32 {return 2.0*n/max(n+sqrt(a2+(1.0-a2)*n*n),1e-5);}
fn reflected(v:VO,front:bool)->vec3<f32>{
 let gx=dpdx(v.uv);let gy=dpdy(v.uv);let px=dpdx(v.world);let py=dpdy(v.world);
 if v.mat!=1u {return max(select(v.back,v.front,front),vec3<f32>(0.0));}
 let photographic=cam.params.z>0.25;let mapped=cam.params.z>0.75;let corrected=cam.params.z>1.5;
 let al=textureSampleGrad(albedo,tex_sampler,v.uv,0,gx,gy).rgb;
 let code=textureSampleGrad(albedo,tex_sampler,v.uv,1,gx,gy).rgb*2.0-vec3<f32>(1.0);
 let nt=normalize(vec3<f32>(code.xy,max(code.z,0.001)));
 let rt=textureSampleGrad(albedo,tex_sampler,v.uv,2,gx,gy).r;
 let det=gx.x*gy.y-gy.x*gx.y;
 if abs(det)<1e-12 {return vec3<f32>(1.0,0.0,1.0);}
 let du=(px*gy.y-py*gx.y)/det;let dv=(-px*gy.x+py*gx.x)/det;
 let T=normalize(du);let B=normalize(-dv-T*dot(-dv,T));let N=normalize(cross(T,B));
 if N.z<0.0 || dot(nt,N)<=0.0 {return vec3<f32>(1.0,0.0,1.0);}
 let naive=normalize(T*nt.x+B*nt.y+N*nt.z);
 let res=vec3<f32>(dot(T,nt),dot(B,nt),dot(N,nt));
 let recovered=normalize(T*res.x+B*res.y+N*res.z);
 let final_target=select(recovered,nt,cam.params.z>2.5);
 let n=select(N,select(naive,final_target,corrected),mapped);
 let rho=select(cam.material[1].norm.rgb,al,photographic);let r=clamp(select(cam.material[1].norm.a,rt,mapped),0.08,1.0);
 let l=normalize(vec3<f32>(-0.70,0.55,0.40));let eye=normalize(cam.eye.xyz-v.world);let h=normalize(l+eye);
 let nl=max(dot(n,l),0.0);let nv=max(dot(n,eye),0.0);let nh=max(dot(n,h),0.0);let vh=clamp(dot(eye,h),0.0,1.0);
 let a2=r*r*r*r;let denom=nh*nh*(a2-1.0)+1.0;let D=a2/(3.14159265*denom*denom);let G=g1(nl,a2)*g1(nv,a2);let F=0.04+0.96*pow(1.0-vh,5.0);
 let spec=D*G*F/max(4.0*nl*nv,1e-5);let direct=3.5*nl*((1.0-F)*rho/3.14159265+vec3<f32>(spec));
 return max(0.18*rho+direct,vec3<f32>(0.0));
}
struct Output { @location(0) linear:vec4<f32>, @location(1) display:vec4<f32> };
fn display_transfer(x:vec3<f32>)->vec3<f32>{
 let q=min(max(x,vec3<f32>(0.0)),vec3<f32>(1.0e20))*cam.params.y;
 let y=q/(vec3<f32>(1.0)+q);
 return select(1.055*pow(y,vec3<f32>(1.0/2.4))-0.055,12.92*y,y<=vec3<f32>(0.0031308));
}
@fragment fn fs(v:VO,@builtin(front_facing) front:bool)->Output{
 let linear=reflected(v,front);var o:Output;o.linear=vec4<f32>(linear,1.0);
 o.display=vec4<f32>(display_transfer(linear),1.0);return o;
}
@fragment fn fs_display(v:VO,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 return vec4<f32>(display_transfer(reflected(v,front)),1.0);
}
"#;
const STRIDE: usize = 56;
struct Mesh<'a> {
    vertices: &'a [u8],
    indices: Option<&'a [u8]>,
    vertex_count: u32,
    index_count: u32,
    index_format: wgpu::IndexFormat,
}
fn check_vertices(bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() || bytes.len() % STRIDE != 0 || bytes.len() > 120_000_000 {
        return Err("invalid vertex buffer size".into());
    }
    for v in bytes.chunks_exact(STRIDE) {
        for p in v[..12].chunks_exact(4).chain(v[44..52].chunks_exact(4)) {
            let x = f32::from_le_bytes(p.try_into().unwrap());
            if !x.is_finite() || x.abs() > 1.0e6 {
                return Err("invalid positions/UV".into());
            }
        }
        for (i, p) in v[12..44].chunks_exact(2).enumerate() {
            let x = u16::from_le_bytes(p.try_into().unwrap());
            if (x & 0x7c00) == 0x7c00
                || (x & 0x8000 != 0 && x & 0x7fff != 0)
                || (i % 4 == 3 && x != 0x3c00)
            {
                return Err("invalid packed radiance".into());
            }
        }
        if u32::from_le_bytes(v[52..56].try_into().unwrap()) >= 16 {
            return Err("invalid material selector".into());
        }
    }
    Ok(())
}
fn parse_mesh(bytes: &[u8]) -> Result<Mesh<'_>, String> {
    if !bytes.starts_with(b"NTL1") || bytes.len() < 28 {
        return Err("invalid NTL1 header".into());
    }
    let read = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let (version, st, nv, ni, iw, flags) = (
        read(4),
        read(8) as usize,
        read(12),
        read(16),
        read(20) as usize,
        read(24),
    );
    if version != 1
        || st != STRIDE
        || nv < 3
        || ni < 3
        || ni % 3 != 0
        || !matches!(iw, 2 | 4)
        || flags != 0
        || nv > 2_000_000
        || ni > 6_000_000
    {
        return Err("invalid indexed header".into());
    }
    let vlen = (nv as usize).checked_mul(STRIDE).ok_or("vertex overflow")?;
    let ilen = (ni as usize).checked_mul(iw).ok_or("index overflow")?;
    if vlen > 120_000_000
        || 28usize.checked_add(vlen).and_then(|x| x.checked_add(ilen)) != Some(bytes.len())
    {
        return Err("invalid indexed payload length".into());
    }
    let v = &bytes[28..28 + vlen];
    let idx = &bytes[28 + vlen..];
    check_vertices(v)?;
    let mut tags = [0u32; 3];
    for (j, p) in idx.chunks_exact(iw).enumerate() {
        let x = if iw == 2 {
            u16::from_le_bytes(p.try_into().unwrap()) as u32
        } else {
            u32::from_le_bytes(p.try_into().unwrap())
        };
        if x >= nv {
            return Err("index out of range".into());
        }
        let start = x as usize * STRIDE + 52;
        tags[j % 3] = u32::from_le_bytes(v[start..start + 4].try_into().unwrap());
        if j % 3 == 2 && (tags[0] != tags[1] || tags[0] != tags[2]) {
            return Err("material discontinuity inside triangle".into());
        }
    }
    Ok(Mesh {
        vertices: v,
        indices: Some(idx),
        vertex_count: nv,
        index_count: ni,
        index_format: if iw == 2 {
            wgpu::IndexFormat::Uint16
        } else {
            wgpu::IndexFormat::Uint32
        },
    })
}
fn pose(view: &str,u:f32)->(Vec3,Vec3){
 let a=Vec3::new(1.37,1.35,1.55);let b=Vec3::new(-1.70,1.40,1.35);let target=Vec3::new(0.,1.05,-0.80);
 match view {
  "main"=>(a,target),"holdout"=>(b,target),"orbit"=>(a.lerp(b,u),target),
  "close"=>(Vec3::new(0.55,1.38,0.10),Vec3::new(0.15,1.10,-0.80)),
  "grazing"=>(Vec3::new(1.65,1.15,-0.18),Vec3::new(0.15,1.10,-0.80)),
  _=>panic!("unsupported brick witness view")
 }
}
fn camera(view:&str,u:f32,w:u32,h:u32)->Mat4 {
 let (eye,look)=pose(view,u);let aspect=w as f32/h as f32;
 let fovy=2.0f32*((36.0f32/24.0)/(2.0*aspect)).atan();
 Mat4::perspective_rh(fovy,aspect,0.01,100.)*Mat4::look_at_rh(eye,look,Vec3::Y)
}
fn main() {
    pollster::block_on(run());
}
async fn run() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len()==8||a.len()==11,"usage textured_bake mesh.ntl textures.bin normalization.bin out-prefix main|holdout|orbit|close|grazing|floor-orbit matte|textured|both|sequence-matte|sequence-textured|bench-matte|bench-textured[-display] anisotropy [width height frames]");
    assert!(
        fs::metadata(&a[1]).expect("mesh metadata").len() <= 144_000_028,
        "mesh file exceeds bound"
    );
    let bytes = fs::read(&a[1]).unwrap();
    let mesh = parse_mesh(&bytes).expect("invalid mesh");
    let nv = mesh.vertex_count;
    let nidx = mesh.index_count;
    assert!(fs::metadata(&a[2]).expect("atlas metadata").len() <= 44_739_200);
    assert_eq!(
        fs::metadata(&a[3]).expect("normalization metadata").len(),
        512
    );
    let texbytes = fs::read(&a[2]).expect("linear mips");
    let normbytes = fs::read(&a[3]).expect("normalization");
    let per_layer = (0..11)
        .map(|i| {
            let n = 1024usize >> i;
            n * n * 4
        })
        .sum::<usize>();
    assert_eq!(texbytes.len() % per_layer, 0);
    let layers = texbytes.len() / per_layer;
    assert!((1..=8).contains(&layers));
    assert_eq!(normbytes.len(), 512);
    for (j, material) in normbytes.chunks_exact(32).enumerate() {
        for (i, p) in material[..16].chunks_exact(4).enumerate() {
            let x = f32::from_le_bytes(p.try_into().unwrap());
            assert!(
                x.is_finite()
                    && if i == 3 {
                        (0.0..=1.0).contains(&x) && (j != 0 || x == 0.)
                    } else {
                        x >= 0.001 && x <= 1.0
                    }
            );
        }
        let layer = u32::from_le_bytes(material[16..20].try_into().unwrap());
        assert!((layer as usize) < layers);
        assert!(material[20..].iter().all(|x| *x == 0));
    }
    let aniso: u16 = a[7].parse().unwrap();
    assert!([1, 2, 4, 8, 16].contains(&aniso));
    let (w, h, frames): (u32, u32, u32) = if a.len() == 11 {
        (
            a[8].parse().unwrap(),
            a[9].parse().unwrap(),
            a[10].parse().unwrap(),
        )
    } else {
        (800, 540, 24)
    };
    assert!((1..=2048).contains(&w) && (1..=2048).contains(&h) && (1..=240).contains(&frames));
    let req = a[6].as_str();
    let (mode, dual_target) = if let Some(m) = req.strip_suffix("-display") {
        (m, false)
    } else {
        (req, true)
    };
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..Default::default()
    });
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("native adapter");
    let linear_format = wgpu::TextureFormat::Rgba32Float;
    let display_format = wgpu::TextureFormat::Rgba8Unorm;
    let use_tex = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    assert!(
        !dual_target
            || adapter
                .get_texture_format_features(linear_format)
                .allowed_usages
                .contains(use_tex),
        "RGBA32Float render target unavailable"
    );
    let features = adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
    let (device, queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some("neutral precomputed radiance viewer"),
                required_features: features,
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        )
        .await
        .unwrap();
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("static corner radiance"),
        contents: mesh.vertices,
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ib = mesh.indices.map(|contents| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("static corner index"),
            contents,
            usage: wgpu::BufferUsages::INDEX,
        })
    });
    let ub = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("camera + blend"),
        size: 608,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(WGSL.into()),
    });
    // Texture channels are already decoded linear values; no sRGB texture format.
    let texture_atlas = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("neutral linear photographic detail"),
        size: wgpu::Extent3d {
            width: 1024,
            height: 1024,
            depth_or_array_layers: layers as u32,
        },
        mip_level_count: 11,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut offset = 0usize;
    for level in 0..11 {
        let n = 1024u32 >> level;
        let length = n as usize * n as usize * 4 * layers;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture_atlas,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &texbytes[offset..offset + length],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n * 4),
                rows_per_image: Some(n),
            },
            wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: layers as u32,
            },
        );
        offset += length;
    }
    assert_eq!(offset, texbytes.len());
    let av = texture_atlas.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: aniso,
        ..Default::default()
    });
    let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float16x4,2=>Float16x4,3=>Float16x4,4=>Float16x4,5=>Float32x2,6=>Uint32];
    let mut targets = vec![Some(wgpu::ColorTargetState {
        format: display_format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    if dual_target {
        targets.insert(
            0,
            Some(wgpu::ColorTargetState {
                format: linear_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
        );
    }
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("neutral static bake"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: STRIDE as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attrs,
            }],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(if dual_target { "fs" } else { "fs_display" }),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let layout = pipe.get_bind_group_layout(0);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ub.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&av),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let texture = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let lin = dual_target.then(|| texture("linear RGBA32F", linear_format, use_tex));
    let display = texture("display RGBA8", display_format, use_tex);
    let dep = texture(
        "depth",
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let lv = lin.as_ref().map(|t| t.create_view(&Default::default()));
    let cv = display.create_view(&Default::default());
    let dv = dep.create_view(&Default::default());
    let padded_l = (w * 16 + 255) & !255;
    let padded_c = (w * 4 + 255) & !255;
    let read_l = dual_target.then(|| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(padded_l) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    });
    let read_c = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded_c) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let info = adapter.get_info();
    println!("adapter={} backend={:?} device={:?} vertices={} triangles={} vertex_bytes={} index_bytes={} texture_bytes={} aniso={}",info.name,info.backend,info.device_type,nv,nidx/3,mesh.vertices.len(),mesh.indices.map_or(0,|x|x.len()),texbytes.len(),aniso);
    let requests: Vec<(String, f32, f32, bool)> = match mode {
        "matte" => vec![("matte".into(), 0.0, 0.0, true)],
        "textured" => vec![("textured".into(), 1.0, 0.0, true)],
        "photo" => vec![("photo".into(), 0.5, 0.0, true)],
        "corrected" => vec![("corrected".into(), 2.0, 0.0, true)],
        "target-direct" => vec![("target-direct".into(), 3.0, 0.0, true)],
        "both" => vec![
            ("matte".into(), 0.0, 0.0, true),
            ("textured".into(), 1.0, 0.0, true),
        ],
        "sequence-matte" | "sequence-textured" => (0..frames)
            .map(|i| {
                let t = i as f32 / (frames.saturating_sub(1).max(1)) as f32;
                (
                    format!("{i:04}"),
                    if mode == "sequence-matte" { 0.0 } else { 1.0 },
                    t,
                    true,
                )
            })
            .collect(),
        "bench-matte" | "bench-textured" => (0..frames + 4)
            .map(|i| {
                let t = (i % frames) as f32 / (frames.saturating_sub(1).max(1)) as f32;
                (
                    format!("{i:04}"),
                    if mode == "bench-matte" { 0.0 } else { 1.0 },
                    t,
                    false,
                )
            })
            .collect(),
        _ => panic!("unknown mode"),
    };
    let mut timings = vec![];
    for (i, (name, blend, u, capture)) in requests.iter().enumerate() {
        let vp = camera(&a[5], *u, w, h);
        let mut uni = Vec::with_capacity(608);
        for x in vp
            .to_cols_array()
            .into_iter()
            .chain([1.0, 1.2, *blend, 0.0])
        {
            uni.extend(x.to_le_bytes());
        }
        uni.extend_from_slice(&normbytes);
        let (eye,_) = pose(&a[5], *u);
        for x in [eye.x,eye.y,eye.z,1.0] {uni.extend(x.to_le_bytes());}
        queue.write_buffer(&ub, 0, &uni);
        let t = Instant::now();
        let mut enc =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let attachment = |view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })
            };
            let mut attachments = vec![attachment(&cv)];
            if let Some(v) = &lv {
                attachments.insert(0, attachment(v));
            }
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("single neutral draw"),
                color_attachments: &attachments,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &dv,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            if let Some(b) = &ib {
                pass.set_index_buffer(b.slice(..), mesh.index_format);
                pass.draw_indexed(0..nidx, 0, 0..1);
            } else {
                pass.draw(0..nv, 0..1);
            }
        }
        if *capture {
            if let (Some(tex), Some(buf)) = (&lin, &read_l) {
                enc.copy_texture_to_buffer(
                    tex.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: buf,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(padded_l),
                            rows_per_image: Some(h),
                        },
                    },
                    size,
                );
            }
            enc.copy_texture_to_buffer(
                display.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &read_c,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded_c),
                        rows_per_image: Some(h),
                    },
                },
                size,
            );
        }
        let sub = queue.submit(Some(enc.finish()));
        let _ = device.poll(wgpu::Maintain::WaitForSubmissionIndex(sub));
        let draw_ms = t.elapsed().as_secs_f64() * 1000.0;
        if mode.starts_with("bench") && i >= 4 {
            timings.push(draw_ms);
        }
        if *capture {
            let t_read = Instant::now();
            let sl = read_l.as_ref().map(|b| b.slice(..));
            let sc = read_c.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            if let Some(s) = &sl {
                let tx2 = tx.clone();
                s.map_async(wgpu::MapMode::Read, move |r| tx2.send(r).unwrap());
            }
            sc.map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            let _ = device.poll(wgpu::Maintain::Wait);
            for _ in 0..if dual_target { 2 } else { 1 } {
                rx.recv().unwrap().unwrap();
            }
            let dl = sl.as_ref().map(|s| s.get_mapped_range());
            let dc = sc.get_mapped_range();
            let prefix = format!("{}-{name}", a[4]);
            let mut raw = dual_target
                .then(|| BufWriter::new(fs::File::create(format!("{prefix}.rgbf32")).unwrap()));
            let mut ppm = BufWriter::new(fs::File::create(format!("{prefix}.ppm")).unwrap());
            write!(ppm, "P6\n{w} {h}\n255\n").unwrap();
            let mut covered = 0usize;
            for y in 0..h as usize {
                let rc = &dc[y * padded_c as usize..y * padded_c as usize + w as usize * 4];
                if let (Some(d), Some(r)) = (&dl, &mut raw) {
                    let row = &d[y * padded_l as usize..y * padded_l as usize + w as usize * 16];
                    for p in row.chunks_exact(16) {
                        for x in p[..12].chunks_exact(4) {
                            let x = f32::from_le_bytes(x.try_into().unwrap());
                            assert!(x.is_finite() && x >= 0.0);
                        }
                        r.write_all(&p[..12]).unwrap();
                    }
                }
                for c in rc.chunks_exact(4) {
                    if c[3] > 127 {
                        covered += 1;
                    }
                    ppm.write_all(&c[..3]).unwrap();
                }
            }
            if let Some(r) = &mut raw {
                r.flush().unwrap();
            }
            ppm.flush().unwrap();
            drop(dl);
            drop(dc);
            if let Some(b) = &read_l {
                b.unmap();
            }
            read_c.unmap();
            println!("view={} mode={} blend={:.5} size={}x{} draw_calls=1 covered={} submit_wait_copy_ms={:.4} map_write_ms={:.4}",a[5],name,blend,w,h,covered,draw_ms,t_read.elapsed().as_secs_f64()*1000.0);
        }
    }
    if !timings.is_empty() {
        timings.sort_by(f64::total_cmp);
        println!(
            "bench_ms_software_without_readback p50={:.4} p95={:.4} samples={}",
            timings[timings.len() / 2],
            timings[((timings.len() - 1) as f64 * 0.95).ceil() as usize],
            timings.len()
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_header() {
        assert!(parse_mesh(&[]).is_err());
        assert!(parse_mesh(b"NLB1").is_err());
    }
    #[test]
    fn camera_geometry() {
        let m = camera("main", 0.0, 800, 540);
        let p = m * Vec3::new(-0.65, 0.85, -0.77).extend(1.0);
        assert!((p.x / p.w).abs() < 1e-5 && (p.y / p.w).abs() < 1e-5);
    }
}

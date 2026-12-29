//! Independent neutral decorative radiance viewer. No live lighting, no shared shaders.
use glam::{Mat4, Vec3};
use std::{
    fs,
    io::{BufWriter, Write},
    time::Instant,
};
use wgpu::util::DeviceExt;

const WGSL: &str = r#"
struct Cam { vp:mat4x4<f32>, params:vec4<f32> };
@group(0) @binding(0) var<uniform> cam:Cam;
struct V32 { @location(0) p:vec3<f32>, @location(1) df:vec3<f32>, @location(2) db:vec3<f32>, @location(3) ff:vec3<f32>, @location(4) fb:vec3<f32> };
struct V16 { @location(0) p:vec3<f32>, @location(1) df:vec4<f32>, @location(2) db:vec4<f32>, @location(3) ff:vec4<f32>, @location(4) fb:vec4<f32> };
struct VO { @builtin(position) pos:vec4<f32>, @location(0) front:vec3<f32>, @location(1) back:vec3<f32> };
fn vertex(p:vec3<f32>,df:vec3<f32>,db:vec3<f32>,ff:vec3<f32>,fb:vec3<f32>)->VO {
 var o:VO; o.pos=cam.vp*vec4<f32>(p,1.0);
 o.front=mix(df,ff,cam.params.x);o.back=mix(db,fb,cam.params.x);return o;
}
@vertex fn vs32(v:V32)->VO{return vertex(v.p,v.df,v.db,v.ff,v.fb);}
@vertex fn vs16(v:V16)->VO{return vertex(v.p,v.df.rgb,v.db.rgb,v.ff.rgb,v.fb.rgb);}
struct Output { @location(0) linear:vec4<f32>, @location(1) display:vec4<f32> };
fn display_transfer(x:vec3<f32>)->vec3<f32>{
 let q=min(max(x,vec3<f32>(0.0)),vec3<f32>(1.0e20))*cam.params.y;
 let y=q/(vec3<f32>(1.0)+q);
 return select(1.055*pow(y,vec3<f32>(1.0/2.4))-0.055,12.92*y,y<=vec3<f32>(0.0031308));
}
@fragment fn fs(v:VO,@builtin(front_facing) front:bool)->Output{
 let linear=max(select(v.back,v.front,front),vec3<f32>(0.0));
 var o:Output;o.linear=vec4<f32>(linear,1.0);
 o.display=vec4<f32>(display_transfer(linear),1.0);
 return o;
}
@fragment fn fs_display(v:VO,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 return vec4<f32>(display_transfer(max(select(v.back,v.front,front),vec3<f32>(0.0))),1.0);
}
"#;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Storage {
    F32,
    F16,
}
impl Storage {
    fn stride(self) -> usize {
        if self == Self::F32 {
            60
        } else {
            44
        }
    }
    fn name(self) -> &'static str {
        if self == Self::F32 {
            "f32"
        } else {
            "f16"
        }
    }
}
struct Mesh<'a> {
    vertices: &'a [u8],
    indices: Option<&'a [u8]>,
    vertex_count: u32,
    index_count: u32,
    index_format: wgpu::IndexFormat,
}
fn check_vertices(bytes: &[u8], kind: Storage) -> Result<(), String> {
    let stride = kind.stride();
    if bytes.is_empty() || bytes.len() % stride != 0 || bytes.len() > 120_000_000 {
        return Err("invalid vertex buffer size".into());
    }
    for v in bytes.chunks_exact(stride) {
        for p in v[..12].chunks_exact(4) {
            let x = f32::from_le_bytes(p.try_into().unwrap());
            if !x.is_finite() {
                return Err("nonfinite position".into());
            }
        }
        if kind == Storage::F32 {
            for p in v[12..].chunks_exact(4) {
                let x = f32::from_le_bytes(p.try_into().unwrap());
                if !x.is_finite() || x < 0.0 || x > 1.0e30 {
                    return Err("invalid radiance".into());
                }
            }
        } else {
            for (i, p) in v[12..].chunks_exact(2).enumerate() {
                let x = u16::from_le_bytes(p.try_into().unwrap());
                if (x & 0x7c00) == 0x7c00
                    || (x & 0x8000 != 0 && x & 0x7fff != 0)
                    || (i % 4 == 3 && x != 0x3c00)
                {
                    return Err("invalid packed radiance or padding".into());
                }
            }
        }
    }
    Ok(())
}
fn parse_mesh(bytes: &[u8], kind: Storage) -> Result<Mesh<'_>, String> {
    let stride = kind.stride();
    if !bytes.starts_with(b"NLB1") {
        if bytes.len() % (stride * 3) != 0 {
            return Err("invalid triangle count".into());
        }
        check_vertices(bytes, kind)?;
        let n = (bytes.len() / stride) as u32;
        return Ok(Mesh {
            vertices: bytes,
            indices: None,
            vertex_count: n,
            index_count: n,
            index_format: wgpu::IndexFormat::Uint16,
        });
    }
    if bytes.len() < 28 {
        return Err("truncated NLB1 header".into());
    }
    let read = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let version = read(4);
    let st = read(8) as usize;
    let nv = read(12);
    let ni = read(16);
    let iw = read(20) as usize;
    let flags = read(24);
    if version != 1
        || st != stride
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
    let vlen = (nv as usize).checked_mul(stride).ok_or("vertex overflow")?;
    let ilen = (ni as usize).checked_mul(iw).ok_or("index overflow")?;
    if vlen > 120_000_000
        || 28usize.checked_add(vlen).and_then(|x| x.checked_add(ilen)) != Some(bytes.len())
    {
        return Err("invalid indexed payload length".into());
    }
    let v = &bytes[28..28 + vlen];
    let idx = &bytes[28 + vlen..];
    check_vertices(v, kind)?;
    for p in idx.chunks_exact(iw) {
        let x = if iw == 2 {
            u16::from_le_bytes(p.try_into().unwrap()) as u32
        } else {
            u32::from_le_bytes(p.try_into().unwrap())
        };
        if x >= nv {
            return Err("index out of range".into());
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
fn camera(view: &str, u: f32, w: u32, h: u32) -> Mat4 {
    let eye_a = Vec3::new(2.05, 1.68, 1.60);
    let look_a = Vec3::new(-0.65, 0.85, -0.77);
    let eye_b = Vec3::new(-2.05, 1.10, 1.48);
    let look_b = Vec3::new(0.75, 0.86, -0.95);
    let (eye, look) = match view {
        "main" => (eye_a, look_a),
        "holdout" => (eye_b, look_b),
        "orbit" => (eye_a.lerp(eye_b, u), look_a.lerp(look_b, u)),
        _ => panic!("unknown view"),
    };
    let aspect = w as f32 / h as f32;
    let fovy = 2.0f32 * ((36.0f32 / 24.0) / (2.0 * aspect)).atan();
    Mat4::perspective_rh(fovy, aspect, 0.01, 100.0) * Mat4::look_at_rh(eye, look, Vec3::Y)
}
fn main() {
    pollster::block_on(run());
}
async fn run() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len()==6||a.len()==9,"usage baked_viewer vertices.bin out-prefix main|holdout|orbit direct|full|both|sequence|bench f32|f16 [width height frames]");
    let kind = match a[5].as_str() {
        "f32" => Storage::F32,
        "f16" => Storage::F16,
        _ => panic!("storage must be f32 or f16"),
    };
    assert!(
        fs::metadata(&a[1]).expect("mesh metadata").len() <= 144_000_028,
        "mesh file exceeds supported bound"
    );
    let bytes = fs::read(&a[1]).expect("vertex buffer");
    let mesh = parse_mesh(&bytes, kind).expect("invalid mesh buffer");
    let nv = mesh.vertex_count;
    let nidx = mesh.index_count;
    let (w, h, frames): (u32, u32, u32) = if a.len() == 9 {
        (
            a[6].parse().unwrap(),
            a[7].parse().unwrap(),
            a[8].parse().unwrap(),
        )
    } else {
        (800, 540, 24)
    };
    assert!((1..=1920).contains(&w) && (1..=1080).contains(&h) && (1..=240).contains(&frames));
    let requested_mode = a[4].as_str();
    let (mode, dual_target) = if let Some(m) = requested_mode.strip_suffix("-display") {
        (m, false)
    } else {
        (requested_mode, true)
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
        size: 80,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(WGSL.into()),
    });
    let attrs32 =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32x3];
    let attrs16 =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float16x4,2=>Float16x4,3=>Float16x4,4=>Float16x4];
    let (entry, attrs) = if kind == Storage::F32 {
        ("vs32", &attrs32[..])
    } else {
        ("vs16", &attrs16[..])
    };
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
            entry_point: Some(entry),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: kind.stride() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: attrs,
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
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: ub.as_entire_binding(),
        }],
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
    println!("adapter={} backend={:?} device={:?} format={} indexed={} vertices={} vertex_bytes={} index_bytes={} triangles={} linear_readback_bytes={} display_readback_bytes={}",info.name,info.backend,info.device_type,kind.name(),mesh.indices.is_some(),nv,mesh.vertices.len(),mesh.indices.map_or(0,|x|x.len()),nidx/3,if dual_target{padded_l*h}else{0},padded_c*h);
    let requests: Vec<(String, f32, f32, bool)> = match mode {
        "direct" => vec![("direct".into(), 0.0, 0.0, true)],
        "full" => vec![("full".into(), 1.0, 0.0, true)],
        "both" => vec![
            ("direct".into(), 0.0, 0.0, true),
            ("half".into(), 0.5, 0.0, true),
            ("full".into(), 1.0, 0.0, true),
        ],
        "sequence" | "sequence-direct" | "sequence-full" => (0..frames)
            .map(|i| {
                let t = i as f32 / (frames.saturating_sub(1).max(1)) as f32;
                let blend = if mode == "sequence-direct" {
                    0.0
                } else if mode == "sequence-full" {
                    1.0
                } else {
                    t
                };
                (format!("{i:04}"), blend, t, true)
            })
            .collect(),
        "bench" => (0..frames + 4)
            .map(|i| {
                let t = (i % frames) as f32 / (frames.saturating_sub(1).max(1)) as f32;
                (format!("{i:04}"), t, t, false)
            })
            .collect(),
        _ => panic!("unknown mode"),
    };
    let mut timings = vec![];
    for (i, (name, blend, u, capture)) in requests.iter().enumerate() {
        let vp = camera(&a[3], *u, w, h);
        let mut uni = Vec::with_capacity(80);
        for x in vp
            .to_cols_array()
            .into_iter()
            .chain([*blend, 1.2, 0.0, 0.0])
        {
            uni.extend(x.to_le_bytes());
        }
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
        if mode == "bench" && i >= 4 {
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
            let prefix = format!("{}-{name}", a[2]);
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
            println!("view={} mode={} blend={:.5} size={}x{} draw_calls=1 covered={} submit_wait_copy_ms={:.4} map_write_ms={:.4}",a[3],name,blend,w,h,covered,draw_ms,t_read.elapsed().as_secs_f64()*1000.0);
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
    fn malformed_buffers_rejected() {
        assert!(parse_mesh(&[], Storage::F32).is_err());
        assert!(parse_mesh(&vec![0; 179], Storage::F32).is_err());
        let mut x = vec![0; 180];
        x[12..16].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse_mesh(&x, Storage::F32).is_err());
    }
    #[test]
    fn indexed_identity_and_invalid_index() {
        let mut bytes = b"NLB1".to_vec();
        for x in [1u32, 60, 3, 3, 2, 0] {
            bytes.extend(x.to_le_bytes());
        }
        bytes.extend([0u8; 180]);
        bytes.extend([0, 0, 1, 0, 2, 0]);
        let m = parse_mesh(&bytes, Storage::F32).unwrap();
        assert_eq!(m.vertex_count, 3);
        assert_eq!(m.index_count, 3);
        let last = bytes.len() - 2;
        bytes[last] = 3;
        assert!(parse_mesh(&bytes, Storage::F32).is_err());
    }
    #[test]
    fn camera_maps_eye_forward() {
        let m = camera("main", 0.0, 800, 540);
        assert!(m.is_finite());
        let p = m * Vec3::new(-0.65, 0.85, -0.77).extend(1.0);
        assert!(
            (p.x / p.w).abs() < 1e-5
                && (p.y / p.w).abs() < 1e-5
                && p.z / p.w > 0.0
                && p.z / p.w < 1.0
        );
    }
}

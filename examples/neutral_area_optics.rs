//! Standalone, unoccluded, direct-only dielectric rectangular-light study.
//! This is not an importer or integration into any scene renderer. IOR fixed 1.5.
use glam::DVec3;
use std::{fs, io::Write, path::Path, time::Instant};
use wgpu::util::DeviceExt;
const ORDERS: [usize; 6] = [4, 8, 12, 16, 24, 32];
const N_R: usize = 65;
const N_MU: usize = 193;
const LUT_FLOATS: usize = N_R * N_MU + N_R;
const MAX_POINTS: usize = 1_000_000;
const S: &str = r#"
struct Point { p:vec4<f32>,v:vec4<f32>,n:vec4<f32>,g:vec4<f32>,c:vec4<f32> };
struct Light { center_order:vec4<f32>,half_u:vec4<f32>,half_v:vec4<f32>,radiance:vec4<f32> };
struct Output { full:vec4<f32>,spec:vec4<f32>,plain:vec4<f32> };
@group(0)@binding(0)var<storage,read> inputs:array<Point>;
@group(0)@binding(1)var<storage,read> lut:array<f32>;
@group(0)@binding(2)var<storage,read> quad:array<f32>;
@group(0)@binding(3)var<storage,read_write> outputs:array<Output>;
@group(0)@binding(4)var<uniform> light:Light;
fn r_index(r:f32)->vec2<f32>{
 let s=clamp((r-.18)/.8,0.,1.);let i0=sqrt(s)*64.;
 let i=min(u32(floor(i0)),63u);
 let lo=f32(i)/64.;let hi=f32(i+1u)/64.;
 return vec2<f32>(f32(i),clamp((s-lo*lo)/(hi*hi-lo*lo),0.,1.));
}
fn albedo(r:f32,mu:f32)->f32{
 let ri=r_index(r);let i=u32(ri.x);let a=ri.y;
 let s=clamp(mu,0.,1.);let j0=sqrt(s)*192.;let j=min(u32(floor(j0)),191u);
 let lo=f32(j)/192.;let hi=f32(j+1u)/192.;
 let b=clamp((s-lo*lo)/(hi*hi-lo*lo),0.,1.);
 return mix(mix(lut[i*193u+j],lut[i*193u+j+1u],b),
            mix(lut[(i+1u)*193u+j],lut[(i+1u)*193u+j+1u],b),a);
}
fn abar(r:f32)->f32{
 let ri=r_index(r);let i=u32(ri.x);
 return mix(lut[12545u+i],lut[12546u+i],ri.y);
}
fn fresnel(c:f32)->f32{
 let v=clamp(c,0.,1.);let ct=sqrt(max(0.,1.-(1.-v*v)/2.25));
 let rs=(v-1.5*ct)/(v+1.5*ct);let rp=(1.5*v-ct)/(1.5*v+ct);
 return .5*(rs*rs+rp*rp);
}
// Clip only the mathematical emitter parameter domain at receiving material
// hemispheres. This does not query scene occlusion or runtime visibility.
struct Polygon { uv:array<vec2<f32>,8>, count:u32 };
fn clip_polygon(poly:Polygon, coef:vec3<f32>)->Polygon {
 var src=poly;var dst:Polygon;dst.count=0u;
 if src.count==0u{return dst;}
 for(var i=0u;i<src.count;i++){
   let j=(i+1u)%src.count;let a=src.uv[i];let b=src.uv[j];
   let fa=coef.x+dot(coef.yz,a);let fb=coef.x+dot(coef.yz,b);
   if fa>=0.{dst.uv[dst.count]=a;dst.count+=1u;}
   if (fa>=0.)!=(fb>=0.){dst.uv[dst.count]=a+(b-a)*(fa/(fa-fb));dst.count+=1u;}
 }
 return dst;
}
fn sample_response(p:Point,delta:vec3<f32>,area:f32,ne:vec3<f32>,nv:f32,av:f32,mean:f32,aa:f32,dv:f32,r:f32)->vec3<f32>{
 let d2=dot(delta,delta);let l=delta*inverseSqrt(d2);
 let nl=clamp(dot(p.n.xyz,l),0.,1.);let ce=max(dot(ne,-l),0.);
 if nl<=0.||nv<=0.||ce<=0.||dot(p.g.xyz,l)<=0.{return vec3<f32>(0.);}
 let hv=l+p.v.xyz;let h=hv*inverseSqrt(max(dot(hv,hv),1e-20));
 let nh=clamp(dot(p.n.xyz,h),0.,1.);let vh=clamp(dot(p.v.xyz,h),0.,1.);
 let d0=(1.-nh*nh)+aa*nh*nh;let D=aa/(3.141592653589793*d0*d0);
 let dl=nl+sqrt(aa+(1.-aa)*nl*nl);let w=area*ce/d2*nl;
 return vec3<f32>(albedo(r,nl)*av/mean*w,fresnel(vh)*D/(dl*dv)*w,w);
}
@compute @workgroup_size(64) fn compute(@builtin(global_invocation_id) id:vec3<u32>){
 let i=id.x;if i>=arrayLength(&inputs){return;}
 let p=inputs[i];let r=clamp(p.c.w,.18,.98);let n=p.n.xyz;let v=p.v.xyz;
 let nv=clamp(dot(n,v),0.,1.);let av=albedo(r,nv);let mean=abar(r);
 let aa=r*r*r*r;let dv=nv+sqrt(aa+(1.-aa)*nv*nv);
 let cross_uv=cross(light.half_u.xyz,light.half_v.xyz);
 let jac=length(cross_uv);let ne=cross_uv/jac;
 let delta=light.center_order.xyz-p.p.xyz;
 let cn=vec3<f32>(dot(delta,n),dot(light.half_u.xyz,n),dot(light.half_v.xyz,n));
 let cg=vec3<f32>(dot(delta,p.g.xyz),dot(light.half_u.xyz,p.g.xyz),dot(light.half_v.xyz,p.g.xyz));
 let en=abs(cn.y)+abs(cn.z);let eg=abs(cg.y)+abs(cg.z);
 var accum=vec3<f32>(0.);
 if dot(delta,ne)<0.&&cn.x+en>0.&&cg.x+eg>0. {
   var count=u32(light.center_order.w);var tier=0u;
   if count==0u{
     let radius=max(length(light.half_u.xyz),length(light.half_v.xyz));
     let distance=abs(dot(delta,ne));
     let ratio=(radius/distance)/(r*r*(.4+.6*nv));
     count=4u;if ratio>1.65{count=8u;}if ratio>3.25{count=12u;}if ratio>4.5{count=16u;}if ratio>6.0{count=24u;}if ratio>8.0{count=32u;}
   }
   switch count {case 4u:{tier=0u;}case 8u:{tier=1u;}case 12u:{tier=2u;}
     case 16u:{tier=3u;}case 24u:{tier=4u;}default:{tier=5u;}}
   if cn.x>=en&&cg.x>=eg{
     // Fast tensor quadrature for a wholly supported rectangle.
     for(var j=0u;j<count;j++){for(var k=0u;k<count;k++){
       let ray=delta+light.half_u.xyz*quad[tier*64u+j]+light.half_v.xyz*quad[tier*64u+k];
       let a=quad[tier*64u+32u+j]*quad[tier*64u+32u+k]*jac;
       accum+=sample_response(p,ray,a,ne,nv,av,mean,aa,dv,r);
     }}
   }else{
     var poly:Polygon;poly.count=4u;
     poly.uv[0]=vec2<f32>(-1.,-1.);poly.uv[1]=vec2<f32>(1.,-1.);poly.uv[2]=vec2<f32>(1.,1.);poly.uv[3]=vec2<f32>(-1.,1.);
     poly=clip_polygon(poly,cn);poly=clip_polygon(poly,cg);
     // Exact half-plane clip, then Duffy transformation on each fan triangle.
     for(var t=1u;t+1u<poly.count;t++){
       let va=poly.uv[0];let vb=poly.uv[t]-va;let vc=poly.uv[t+1u]-va;
       let det=abs(vb.x*vc.y-vb.y*vc.x);if det==0.{continue;}
       for(var j=0u;j<count;j++){for(var k=0u;k<count;k++){
         let s=.5*(quad[tier*64u+j]+1.);let h=.5*(quad[tier*64u+k]+1.);
         let uv=va+s*vb+(1.-s)*h*vc;
         let ray=delta+light.half_u.xyz*uv.x+light.half_v.xyz*uv.y;
         let a=quad[tier*64u+32u+j]*quad[tier*64u+32u+k]*(1.-s)*det*.25*jac;
         accum+=sample_response(p,ray,a,ne,nv,av,mean,aa,dv,r);
       }}
     }
   }
 }
 let le=light.radiance.xyz;
 outputs[i].spec=vec4<f32>(accum.y*le,0.);
 outputs[i].full=vec4<f32>((p.c.xyz*accum.x/3.141592653589793+vec3<f32>(accum.y))*le,0.);
 outputs[i].plain=vec4<f32>(p.c.xyz*accum.z/3.141592653589793*le,0.);
}

"#;

fn decode(b: &[u8]) -> Result<Vec<f32>, String> {
    if b.len() % 4 != 0 {
        return Err("unaligned binary data".into());
    }
    let v: Vec<f32> = b
        .chunks_exact(4)
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect();
    if !v.iter().all(|x| x.is_finite()) {
        return Err("non-finite input".into());
    }
    Ok(v)
}
fn vec3(v: &[f32]) -> DVec3 {
    DVec3::new(v[0] as f64, v[1] as f64, v[2] as f64)
}
fn load(path: &str, max: usize) -> Result<Vec<u8>, String> {
    let p = Path::new(path);
    if fs::metadata(p).map_err(|e| e.to_string())?.len() > max as u64 {
        return Err(format!("input exceeds bound: {path}"));
    }
    fs::read(p).map_err(|e| e.to_string())
}
fn validate_light(c: &[f32]) -> Result<(DVec3, DVec3, f64, usize), String> {
    if c.len() != 16 || !c.iter().all(|x| x.is_finite()) || c[7] != 0. || c[11] != 0. || c[15] != 0.
    {
        return Err("invalid rectangle/config".into());
    }
    let center = vec3(&c[0..3]);
    let u = vec3(&c[4..7]);
    let v = vec3(&c[8..11]);
    let radiance = vec3(&c[12..15]);
    let (a, b) = (u.length(), v.length());
    if center.abs().max_element() > 1e4
        || !(0.001..=100.).contains(&a)
        || !(0.001..=100.).contains(&b)
        || u.dot(v).abs() > 1e-5 * a * b
        || radiance.min_element() < 0.
        || radiance.max_element() > 1e4
    {
        return Err("rectangle/radiance outside contract".into());
    }
    let order = c[3] as usize;
    if c[3] != order as f32 || !(order == 0 || ORDERS.contains(&order)) {
        return Err("invalid quadrature order".into());
    }
    Ok((center, u.cross(v).normalize(), a.max(b), order))
}
fn validate_points(p: &[f32], config: &[f32]) -> Result<(), String> {
    let (c, ne, radius, order) = validate_light(config)?;
    if p.is_empty() || p.len() % 20 != 0 || p.len() / 20 > MAX_POINTS {
        return Err("point count or stride invalid".into());
    }
    for x in p.chunks_exact(20) {
        if !x.iter().all(|z| z.is_finite()) || [3, 7, 11, 15].iter().any(|i| x[*i] != 0.) {
            return Err("nonfinite point or padding".into());
        }
        let pp = vec3(&x[0..3]);
        let v = vec3(&x[4..7]);
        let n = vec3(&x[8..11]);
        let g = vec3(&x[12..15]);
        if pp.abs().max_element() > 1e4 || [v, n, g].iter().any(|a| (a.length() - 1.).abs() > 2e-5)
        {
            return Err("position or unit direction invalid".into());
        }
        if v.dot(n) <= 1e-5 || v.dot(g) <= 1e-5 || n.dot(g) <= 1e-5 {
            return Err("receiving directions below horizon".into());
        }
        if x[16..19].iter().any(|z| !(0.0..=1.0).contains(z))
            || x[19] < 0.18 - 1e-7
            || x[19] > 0.98 + 1e-7
        {
            return Err("material out of range".into());
        }
        let d = (pp - c).dot(ne).abs();
        if d < 1e-4_f64.max(0.05 * radius) || (order == 0 && d < 3. * radius) {
            return Err("receiver too close to emitter plane for requested policy".into());
        }
    }
    Ok(())
}
fn integrated_remaining(a: &[f32]) -> f64 {
    (0..N_MU - 1)
        .map(|j| {
            let lo = (j as f64 / 192.).powi(2);
            let hi = ((j + 1) as f64 / 192.).powi(2);
            let h = hi - lo;
            let a0 = a[j] as f64;
            let da = a[j + 1] as f64 - a0;
            2. * h * (lo * a0 + (a0 * h + da * lo) / 2. + da * h / 3.)
        })
        .sum()
}
fn validate_lut(a: &[f32]) -> Result<(), String> {
    if a.len() != LUT_FLOATS || a.iter().any(|x| !x.is_finite() || *x < 0. || *x > 1.) {
        return Err("invalid directional albedo table".into());
    }
    for i in 0..N_R {
        let z = a[N_R * N_MU + i];
        if z < 1e-3 || (integrated_remaining(&a[i * N_MU..(i + 1) * N_MU]) - z as f64).abs() > 2e-6
        {
            return Err("inconsistent cosine average".into());
        }
    }
    Ok(())
}
fn node_bytes() -> Vec<u8> {
    GAUSS.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn main() {
    if let Err(e) = pollster::block_on(run()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let sequence = a.len() == 6 && a[5] == "--sequence";
    if a.len() != 5 && !sequence {
        return Err("usage: neutral_area_optics points.bin light.bin albedo.bin output.bin [--sequence: concatenated light configs and new output directory]".into());
    }
    let data = load(&a[1], MAX_POINTS * 80)?;
    let cfg = load(&a[2], if sequence { 64 * 120 } else { 64 })?;
    if cfg.is_empty() || cfg.len() % 64 != 0 {
        return Err("invalid light sequence length".into());
    }
    let lut = load(&a[3], LUT_FLOATS * 4)?;
    let pvals = decode(&data)?;
    let cvals = decode(&cfg)?;
    let lvals = decode(&lut)?;
    for light in cvals.chunks_exact(16) {
        validate_points(&pvals, light)?;
    }
    validate_lut(&lvals)?;
    let nodes = node_bytes();
    let count = pvals.len() / 20;
    if count
        .checked_mul(cfg.len() / 64)
        .and_then(|n| n.checked_mul(48))
        .ok_or("sequence size overflow")?
        > 2_000_000_000usize
    {
        return Err("sequence output exceeds 2GB bound".into());
    }
    if sequence {
        fs::create_dir(&a[4]).map_err(|e| e.to_string())?;
    } else if Path::new(&a[4]).exists() {
        return Err("output already exists".into());
    }
    let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        ..Default::default()
    });
    let adapter = inst
        .request_adapter(&Default::default())
        .await
        .ok_or("no compatible native adapter")?;
    let (device, queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some("neutral unoccluded area optics"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        )
        .await
        .map_err(|e| e.to_string())?;
    let read = |label, contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        })
    };
    let p = read("points", &data, wgpu::BufferUsages::STORAGE);
    let l = read("directional albedo", &lut, wgpu::BufferUsages::STORAGE);
    let q = read("Gauss nodes", &nodes, wgpu::BufferUsages::STORAGE);
    let c = read(
        "rectangle",
        &cfg[..64],
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    );
    let size = (count * 48) as u64;
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("BRDF outputs"),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let rb = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("output read"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("unoccluded neutral dielectric"),
        source: wgpu::ShaderSource::Wgsl(S.into()),
    });
    let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("compute"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: p.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: l.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: q.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: out.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: c.as_entire_binding(),
            },
        ],
    });
    let dispatch = |copy: bool| {
        let start = Instant::now();
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups((count as u32).div_ceil(64), 1, 1);
        }
        if copy {
            enc.copy_buffer_to_buffer(&out, 0, &rb, 0, size);
        }
        queue.submit(Some(enc.finish()));
        device.poll(wgpu::Maintain::Wait);
        start.elapsed().as_secs_f64() * 1000.
    };
    let save = |dest: &Path| -> Result<(), String> {
        let slice = rb.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |x| {
            let _ = tx.send(x);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let v = slice.get_mapped_range();
        let f = decode(&v)?;
        if f.iter()
            .enumerate()
            .any(|(i, x)| *x < 0. || (i % 4 == 3 && *x != 0.))
        {
            return Err("invalid output".into());
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)
            .map_err(|e| e.to_string())?
            .write_all(&v)
            .map_err(|e| e.to_string())?;
        drop(v);
        rb.unmap();
        Ok(())
    };
    let info = adapter.get_info();
    if sequence {
        let t = Instant::now();
        for (i, config) in cfg.chunks_exact(64).enumerate() {
            queue.write_buffer(&c, 0, config);
            dispatch(true);
            save(&Path::new(&a[4]).join(format!("{i:04}.bin")))?;
        }
        println!("adapter {:?} {:?} points {} sequence {} ms including compute/readback/files (excludes input validation & setup)",info.device_type,info.name,count,t.elapsed().as_secs_f64()*1000.);
    } else {
        let mut times = vec![];
        for i in 0..9 {
            let t = dispatch(i == 8);
            if i > 1 && i < 8 {
                times.push(t);
            }
        }
        save(Path::new(&a[4]))?;
        times.sort_by(f64::total_cmp);
        println!("adapter {:?} {:?} points {} warm compute-submit median {:0.3} ms (not full-frame timing)",info.device_type,info.name,count,times[times.len()/2]);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn light() -> [f32; 16] {
        [
            0., 3., 0., 0., 1., 0., 0., 0., 0., 0., 0.5, 0., 2., 2., 2., 0.,
        ]
    }
    fn point() -> [f32; 20] {
        [
            0., 0., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.5, 0.6, 0.4, 0.4,
        ]
    }
    #[test]
    fn input_contract() {
        let c = light();
        let p = point();
        assert!(validate_points(&p, &c).is_ok());
        let mut d = p;
        d[9] = 0.;
        assert!(validate_points(&d, &c).is_err());
        d = p;
        d[19] = 0.;
        assert!(validate_points(&d, &c).is_err());
        d = p;
        d[3] = 1.;
        assert!(validate_points(&d, &c).is_err());
        d = p;
        d[1] = 1.;
        assert!(validate_points(&d, &c).is_err());
    }
    #[test]
    fn light_contract() {
        let mut l = light();
        l[8] = 0.1;
        assert!(validate_light(&l).is_err());
        l = light();
        l[12] = -1.;
        assert!(validate_light(&l).is_err());
        l = light();
        l[3] = 48.;
        assert!(validate_light(&l).is_err());
    }
    #[test]
    fn lut_integral_contract() {
        let mut a = vec![0.75; LUT_FLOATS];
        assert!(validate_lut(&a).is_ok());
        a[LUT_FLOATS - 1] = 0.8;
        assert!(validate_lut(&a).is_err());
    }
    #[test]
    fn gauss_nodes_conserve_constant() {
        for (i, k) in ORDERS.iter().enumerate() {
            let n = &GAUSS[i * 64..i * 64 + 32];
            let w = &GAUSS[i * 64 + 32..i * 64 + 64];
            assert!((w[..*k].iter().sum::<f32>() - 2.).abs() < 1e-6);
            assert!(n[..*k].windows(2).all(|x| x[0] < x[1]));
            assert!(
                (n[..*k]
                    .iter()
                    .zip(&w[..*k])
                    .map(|(x, w)| x * x * w)
                    .sum::<f32>()
                    - 2. / 3.)
                    .abs()
                    < 1e-6
            );
        }
    }
}

// Canonical orders 4,8,12,16,24,32; generated by numpy.polynomial.legendre.leggauss.
const GAUSS: [f32; 384] = [
    -8.611363173e-01_f32,
    -3.399810493e-01_f32,
    3.399810493e-01_f32,
    8.611363173e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    3.478548527e-01_f32,
    6.521451473e-01_f32,
    6.521451473e-01_f32,
    3.478548527e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    -9.602898359e-01_f32,
    -7.966665030e-01_f32,
    -5.255324244e-01_f32,
    -1.834346354e-01_f32,
    1.834346354e-01_f32,
    5.255324244e-01_f32,
    7.966665030e-01_f32,
    9.602898359e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    1.012285352e-01_f32,
    2.223810405e-01_f32,
    3.137066364e-01_f32,
    3.626837730e-01_f32,
    3.626837730e-01_f32,
    3.137066364e-01_f32,
    2.223810405e-01_f32,
    1.012285352e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    -9.815606475e-01_f32,
    -9.041172266e-01_f32,
    -7.699026465e-01_f32,
    -5.873179436e-01_f32,
    -3.678314984e-01_f32,
    -1.252334118e-01_f32,
    1.252334118e-01_f32,
    3.678314984e-01_f32,
    5.873179436e-01_f32,
    7.699026465e-01_f32,
    9.041172266e-01_f32,
    9.815606475e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    4.717533663e-02_f32,
    1.069393232e-01_f32,
    1.600783318e-01_f32,
    2.031674236e-01_f32,
    2.334925383e-01_f32,
    2.491470426e-01_f32,
    2.491470426e-01_f32,
    2.334925383e-01_f32,
    2.031674236e-01_f32,
    1.600783318e-01_f32,
    1.069393232e-01_f32,
    4.717533663e-02_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    -9.894009233e-01_f32,
    -9.445750117e-01_f32,
    -8.656312227e-01_f32,
    -7.554044127e-01_f32,
    -6.178762317e-01_f32,
    -4.580167830e-01_f32,
    -2.816035450e-01_f32,
    -9.501250833e-02_f32,
    9.501250833e-02_f32,
    2.816035450e-01_f32,
    4.580167830e-01_f32,
    6.178762317e-01_f32,
    7.554044127e-01_f32,
    8.656312227e-01_f32,
    9.445750117e-01_f32,
    9.894009233e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    2.715246007e-02_f32,
    6.225352362e-02_f32,
    9.515850991e-02_f32,
    1.246289685e-01_f32,
    1.495959908e-01_f32,
    1.691565216e-01_f32,
    1.826034188e-01_f32,
    1.894506067e-01_f32,
    1.894506067e-01_f32,
    1.826034188e-01_f32,
    1.691565216e-01_f32,
    1.495959908e-01_f32,
    1.246289685e-01_f32,
    9.515850991e-02_f32,
    6.225352362e-02_f32,
    2.715246007e-02_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    -9.951872230e-01_f32,
    -9.747285843e-01_f32,
    -9.382745624e-01_f32,
    -8.864155412e-01_f32,
    -8.200019598e-01_f32,
    -7.401241660e-01_f32,
    -6.480936408e-01_f32,
    -5.454214811e-01_f32,
    -4.337935150e-01_f32,
    -3.150426745e-01_f32,
    -1.911188662e-01_f32,
    -6.405689567e-02_f32,
    6.405689567e-02_f32,
    1.911188662e-01_f32,
    3.150426745e-01_f32,
    4.337935150e-01_f32,
    5.454214811e-01_f32,
    6.480936408e-01_f32,
    7.401241660e-01_f32,
    8.200019598e-01_f32,
    8.864155412e-01_f32,
    9.382745624e-01_f32,
    9.747285843e-01_f32,
    9.951872230e-01_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    1.234123018e-02_f32,
    2.853138931e-02_f32,
    4.427743703e-02_f32,
    5.929858610e-02_f32,
    7.334648073e-02_f32,
    8.619016409e-02_f32,
    9.761865437e-02_f32,
    1.074442714e-01_f32,
    1.155056655e-01_f32,
    1.216704696e-01_f32,
    1.258374602e-01_f32,
    1.279381961e-01_f32,
    1.279381961e-01_f32,
    1.258374602e-01_f32,
    1.216704696e-01_f32,
    1.155056655e-01_f32,
    1.074442714e-01_f32,
    9.761865437e-02_f32,
    8.619016409e-02_f32,
    7.334648073e-02_f32,
    5.929858610e-02_f32,
    4.427743703e-02_f32,
    2.853138931e-02_f32,
    1.234123018e-02_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    0.000000000e+00_f32,
    -9.972638488e-01_f32,
    -9.856114984e-01_f32,
    -9.647622705e-01_f32,
    -9.349060655e-01_f32,
    -8.963211775e-01_f32,
    -8.493676186e-01_f32,
    -7.944837809e-01_f32,
    -7.321821451e-01_f32,
    -6.630442739e-01_f32,
    -5.877157450e-01_f32,
    -5.068998933e-01_f32,
    -4.213512838e-01_f32,
    -3.318685889e-01_f32,
    -2.392873615e-01_f32,
    -1.444719583e-01_f32,
    -4.830766469e-02_f32,
    4.830766469e-02_f32,
    1.444719583e-01_f32,
    2.392873615e-01_f32,
    3.318685889e-01_f32,
    4.213512838e-01_f32,
    5.068998933e-01_f32,
    5.877157450e-01_f32,
    6.630442739e-01_f32,
    7.321821451e-01_f32,
    7.944837809e-01_f32,
    8.493676186e-01_f32,
    8.963211775e-01_f32,
    9.349060655e-01_f32,
    9.647622705e-01_f32,
    9.856114984e-01_f32,
    9.972638488e-01_f32,
    7.018609904e-03_f32,
    1.627439447e-02_f32,
    2.539206482e-02_f32,
    3.427386284e-02_f32,
    4.283589870e-02_f32,
    5.099805817e-02_f32,
    5.868409202e-02_f32,
    6.582222134e-02_f32,
    7.234579325e-02_f32,
    7.819389552e-02_f32,
    8.331192285e-02_f32,
    8.765209466e-02_f32,
    9.117387980e-02_f32,
    9.384439886e-02_f32,
    9.563872218e-02_f32,
    9.654008597e-02_f32,
    9.654008597e-02_f32,
    9.563872218e-02_f32,
    9.384439886e-02_f32,
    9.117387980e-02_f32,
    8.765209466e-02_f32,
    8.331192285e-02_f32,
    7.819389552e-02_f32,
    7.234579325e-02_f32,
    6.582222134e-02_f32,
    5.868409202e-02_f32,
    5.099805817e-02_f32,
    4.283589870e-02_f32,
    3.427386284e-02_f32,
    2.539206482e-02_f32,
    1.627439447e-02_f32,
    7.018609904e-03_f32,
];

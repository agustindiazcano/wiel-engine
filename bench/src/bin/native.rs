//! Native Wiel control run (wgpu/Vulkan, offscreen). Usage:
//!   wiel_bench_native <scene> <n> <mode: sim|render|full> <runs> <out.csv> [opts=bloom,shadows] [cam=0] [preset=day] [shot=file.png]
//! One CSV row per measured frame. `render` replays a pre-recorded state; `full` steps the solver every frame.
use std::io::Write;
use std::time::Instant;
use wiel_bench::api::*;
use wiel_bench::render::{Renderer, Target};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let scene = a.get(1).cloned().unwrap_or("ref".into());
    let n: u32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(48);
    let mode = a.get(3).cloned().unwrap_or("full".into());
    let runs: u32 = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(3);
    let out = a.get(5).cloned().unwrap_or("native.csv".into());
    let opts = a.get(6).cloned().unwrap_or("bloom,shadows".into());
    let cam: usize = a.get(7).and_then(|s| s.parse().ok()).unwrap_or(0);
    let preset = a.get(8).cloned().unwrap_or("day".into());
    let shot = a.get(9).cloned();
    let has = |k: &str| opts.split(',').any(|o| o == k);
    let opts_csv = opts.replace(',', "+");

    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).unwrap());
    writeln!(f, "engine,backend,scene,n,mode,opts,cam,run,step,phase,sim_ms,submit_ms,wait_ms,frame_ms,draws,shadow_draws,visible,culled,triangles,upload_bytes,bodies,active,contacts").unwrap();
    for run in 0..runs {
        let mut b = Bench::new(&scene, &preset, n, 1).expect("scene");
        let total = b.scene.total_steps();
        if mode == "render" {
            b.record(total);
        }
        let mut r = pollster::block_on(Renderer::new(Target::Offscreen, b.spec.clone(), &b.meshes, has("bloom")));
        r.opt.dirty_upload = has("dirty_upload");
        r.opt.tight_shadow_cull = has("tight_shadow_cull");
        r.opt.shadow_cache = has("shadow_cache");
        r.opt.skip_water = has("nowater");
        setup_renderer_geometry(&mut r, &b);
        if run == 0 {
            eprintln!("adapter: {:?}", r.adapter_info);
        }
        if mode == "shot" {
            for _ in 0..b.capture_step() {
                b.step();
            }
            let st = draw_scene(&mut r, &b, cam, b.capture_step() as f32 / 60.0, has("shadows"));
            r.wait_idle();
            let px = r.read_pixels();
            write_png(shot.as_deref().expect("shot path"), r.width, r.height, &px);
            eprintln!("shot: draws={} visible={} tris={}", st.draw_calls, st.instances_visible, st.triangles);
            return;
        }
        let plan = b.plan();
        let shadows = has("shadows");
        for step in 0..total {
            let (do_render, record, ph) = plan[step as usize];
            let t0 = Instant::now();
            let mut sim_ms = 0.0;
            if mode == "render" {
                b.use_replay(Some(step as usize));
            } else {
                b.step();
                sim_ms = t0.elapsed().as_secs_f64() * 1000.0;
            }
            if mode == "sim" {
                // sim mode times every step of the timeline
                let s = b.stats();
                let ph = b.scene.phases().iter().find(|p| step >= p.start && step < p.end).map(|p| p.name).unwrap_or("warmup");
                writeln!(f, "wiel,native,{scene},{n},{mode},{opts_csv},{cam},{run},{step},{ph},{sim_ms:.4},0,0,{sim_ms:.4},0,0,0,0,0,0,{},{},{}", s.bodies, s.active, s.contacts).unwrap();
                continue;
            }
            if !do_render {
                continue;
            }
            let t1 = Instant::now();
            let st = draw_scene(&mut r, &b, cam, step as f32 / 60.0, shadows);
            let submit_ms = t1.elapsed().as_secs_f64() * 1000.0;
            let t2 = Instant::now();
            r.wait_idle();
            let wait_ms = t2.elapsed().as_secs_f64() * 1000.0;
            let frame_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let s = b.stats();
            if record {
                writeln!(f, "wiel,native,{scene},{n},{mode},{opts_csv},{cam},{run},{step},{ph},{sim_ms:.4},{submit_ms:.4},{wait_ms:.4},{frame_ms:.4},{},{},{},{},{},{},{},{},{}", st.draw_calls, st.shadow_draw_calls, st.instances_visible, st.instances_culled, st.triangles, st.upload_bytes, s.bodies, s.active, s.contacts).unwrap();
            }
        }
            }
}

fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    // minimal PNG writer (stored deflate blocks) to avoid extra dependencies
    fn crc(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for i in 0..256u32 {
            let mut c = i;
            for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; }
            table[i as usize] = c;
        }
        let mut c = 0xFFFFFFFFu32;
        for &b in data { c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8); }
        c ^ 0xFFFFFFFF
    }
    fn chunk(out: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = ty.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((w * h * 4 + h) as usize);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize]);
    }
    let mut z = vec![0x78, 0x01];
    let mut i = 0;
    while i < raw.len() {
        let n = (raw.len() - i).min(65535);
        z.push(if i + n == raw.len() { 1 } else { 0 });
        z.extend_from_slice(&(n as u16).to_le_bytes());
        z.extend_from_slice(&(!(n as u16)).to_le_bytes());
        z.extend_from_slice(&raw[i..i + n]);
        i += n;
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).unwrap();
}

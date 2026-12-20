//! Native, render-free simulation benchmark. Usage:
//!   sim_bench <scene> <n> <runs> <out.csv> [seed]
//! Writes one CSV row per measured step: raw samples for every run.
use std::io::Write;
use std::time::Instant;
use wiel_bench::sim::make_scene;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let scene = a.get(1).map(String::as_str).unwrap_or("balls");
    let n: u32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(250);
    let runs: u32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let out = a.get(4).cloned().unwrap_or_else(|| "sim.csv".into());
    let seed: u32 = a.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).unwrap());
    writeln!(f, "scene,n,run,step,phase,sim_ms,bodies,active,contacts,state_hash").unwrap();
    for run in 0..runs {
        let mut s = make_scene(scene, n, seed).expect("unknown scene");
        let phases = s.phases();
        let total = s.total_steps();
        let mut hash = 0u64;
        for step in 0..total {
            let t = Instant::now();
            s.step();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let st = s.stats();
            let ph = phases.iter().find(|p| step >= p.start && step < p.end).map(|p| p.name).unwrap_or("warmup");
            for g in s.groups() {
                for v in &g.mats {
                    hash = hash.rotate_left(5) ^ (v.to_bits() as u64).wrapping_mul(0x9E3779B97F4A7C15);
                }
            }
            writeln!(f, "{scene},{n},{run},{step},{ph},{ms:.4},{},{},{},{hash:016x}", st.bodies, st.active, st.contacts).unwrap();
        }
        eprintln!("{scene} n={n} run={run} final_hash={hash:016x}");
    }
}

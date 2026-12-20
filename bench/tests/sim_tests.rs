use wiel_bench::sim::*;

fn positions(s: &dyn Scene) -> Vec<[f32; 3]> {
    let mut v = Vec::new();
    for g in s.groups() {
        for i in (g.n_static as usize)..g.count() {
            v.push([g.mats[i * 16 + 12], g.mats[i * 16 + 13], g.mats[i * 16 + 14]]);
        }
    }
    v
}

fn run(name: &str, n: u32, seed: u32, steps: u32) -> Box<dyn Scene> {
    let mut s = make_scene(name, n, seed).unwrap();
    for _ in 0..steps {
        s.step();
    }
    s
}

#[test]
fn deterministic_across_runs() {
    for (name, n) in [("balls", 100), ("boxes", 200), ("ragdolls", 4)] {
        let a = positions(run(name, n, 7, 200).as_ref());
        let b = positions(run(name, n, 7, 200).as_ref());
        assert_eq!(a, b, "{name} not deterministic");
    }
}

#[test]
fn different_seeds_differ() {
    let a = positions(run("balls", 100, 1, 50).as_ref());
    let b = positions(run("balls", 100, 2, 50).as_ref());
    assert_ne!(a, b);
}

#[test]
fn box_stack_stands_before_impulse() {
    let s0 = run("boxes", 200, 1, 1);
    let s = run("boxes", 200, 1, 290);
    let (p0, p) = (positions(s0.as_ref()), positions(s.as_ref()));
    assert_eq!(p0.len(), 200);
    let max_drift = p0.iter().zip(&p).map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()).fold(0.0f32, f32::max);
    assert!(max_drift < 0.15, "stack drifted {max_drift} m before impulse");
}

#[test]
fn box_stack_collapses_after_impulse() {
    let s = run("boxes", 200, 1, 420);
    let p = positions(s.as_ref());
    let top = p.iter().map(|q| q[1]).fold(0.0f32, f32::max);
    assert!(top < 3.0, "stack still tall after impulse: {top}");
}

#[test]
fn balls_stay_inside_arena() {
    let s = run("balls", 500, 1, 600);
    for q in positions(s.as_ref()) {
        assert!(q[0].abs() < 5.5 && q[2].abs() < 5.5 && q[1] > -0.1, "ball escaped: {q:?}");
    }
}

#[test]
fn ragdoll_joints_stay_connected() {
    // Group 0 (sphere) holds heads, group 1 (cube) holds the other 10 parts of every figure.
    for n in [4u32, 12, 24] {
        let s = run("ragdolls", n, 1, 450);
        let g = s.groups();
        let heads = &g[0];
        let boxes = &g[1];
        let ns = boxes.n_static as usize;
        let n = n as usize;
        assert_eq!(heads.count() - heads.n_static as usize, n);
        assert_eq!(boxes.count() - ns, n * 10);
        for f in 0..n {
            let h = [heads.mats[f * 16 + 12], heads.mats[f * 16 + 13], heads.mats[f * 16 + 14]];
            for k in 0..10 {
                let i = ns + f * 10 + k;
                let q = [boxes.mats[i * 16 + 12], boxes.mats[i * 16 + 13], boxes.mats[i * 16 + 14]];
                let d = ((h[0] - q[0]).powi(2) + (h[1] - q[1]).powi(2) + (h[2] - q[2]).powi(2)).sqrt();
                assert!(d < 1.9, "figure {f} part {k} detached: {d} m from head");
                assert!(q[1] > -0.05, "figure {f} part {k} below floor: {}", q[1]);
            }
        }
    }
}

#[test]
fn water_conserves_volume_and_evolves() {
    use wiel_bench::sim::water::WaterScene;
    let mut w = WaterScene::new(128, 1);
    let v0 = w.volume();
    let m0 = w.dynamic_vertices().unwrap().to_vec();
    for _ in 0..480 {
        w.step();
    }
    let v1 = w.volume();
    assert!(((v1 - v0) / v0).abs() < 1e-3, "volume drift {v0} -> {v1}");
    let m1 = w.dynamic_vertices().unwrap();
    let moved = m0.iter().zip(m1).filter(|(a, b)| (**a - **b).abs() > 1e-3).count();
    assert!(moved > 1000, "surface did not evolve");
    assert!(m1.iter().all(|v| v.is_finite()));
}

#[test]
fn sea_is_finite_deterministic_and_stateful() {
    let mk = || {
        let mut s = make_scene("sea", 128, 3).unwrap();
        for _ in 0..300 {
            s.step();
        }
        s
    };
    let (a, b) = (mk(), mk());
    assert_eq!(a.dynamic_vertices().unwrap(), b.dynamic_vertices().unwrap());
    assert!(a.dynamic_vertices().unwrap().iter().all(|v| v.is_finite()));
    // ripple state must be non-zero (stateful part contributes)
    let v = a.dynamic_vertices().unwrap();
    let foam_max = v.chunks(9).map(|c| c[7]).fold(0.0f32, f32::max);
    assert!(foam_max > 0.0);
}

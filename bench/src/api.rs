//! Glue shared by the native binary and the WASM exports: scene + replay + mesh table + draw loop.
use crate::engine::types::MeshData;
use crate::sim::*;
use crate::spec::{scene_spec, SceneSpec};

pub struct Snapshot {
    mats: Vec<Vec<f32>>,
    dynv: Option<Vec<f32>>,
    stats: SimStats,
}

pub struct Bench {
    pub name: String,
    pub scene: Box<dyn Scene>,
    pub replay: Vec<Snapshot>,
    pub replay_idx: Option<usize>,
    pub meshes: Vec<MeshData>,
    pub bounds: Vec<([f32; 3], f32)>,
    pub spec: SceneSpec,
    pub n: u32,
}

impl Bench {
    pub fn new(name: &str, preset: &str, n: u32, seed: u32) -> Option<Self> {
        let scene = make_scene(name, n, seed)?;
        let meshes = crate::meshes::build();
        let bounds = meshes
            .iter()
            .map(|m| {
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for v in &m.vertices {
                    for k in 0..3 {
                        lo[k] = lo[k].min(v.position[k]);
                        hi[k] = hi[k].max(v.position[k]);
                    }
                }
                let c = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
                let r = m.vertices.iter().map(|v| ((v.position[0] - c[0]).powi(2) + (v.position[1] - c[1]).powi(2) + (v.position[2] - c[2]).powi(2)).sqrt()).fold(0.0f32, f32::max);
                (c, r)
            })
            .collect();
        Some(Self { name: name.into(), scene, replay: Vec::new(), replay_idx: None, meshes, bounds, spec: scene_spec(name, preset, n), n })
    }

    pub fn step(&mut self) {
        self.scene.step();
    }

    /// Canonical capture instant (step index after which both engines render the screenshot).
    pub fn capture_step(&self) -> u32 {
        match self.name.as_str() {
            "balls" => 270,
            "boxes" => 330,
            "ragdolls" => 150,
            "water" => 300,
            "sea" => 300,
            "ref" => 200,
            _ => 200,
        }
    }

    /// Measurement plan shared by every harness: per step -> (render?, record?, phase). Frames are
    /// rendered/recorded only inside the first `WINDOW` steps of each phase (plus an unrecorded
    /// `WARMUP` render lead-in before the first window); everything else is fast-forwarded.
    pub fn plan(&self) -> Vec<(bool, bool, &'static str)> {
        const WINDOW: u32 = 60;
        const WARMUP: u32 = 30;
        let total = self.scene.total_steps();
        let phases = self.scene.phases();
        let mut plan = vec![(false, false, "ff"); total as usize];
        if let Some(first) = phases.first() {
            for s in first.start.saturating_sub(WARMUP)..first.start {
                plan[s as usize] = (true, false, "warmup");
            }
        }
        for p in &phases {
            for s in p.start..p.end.min(p.start + WINDOW).min(total) {
                plan[s as usize] = (true, true, p.name);
            }
        }
        plan
    }

    /// Pre-simulate `frames` steps (untimed) and keep every state for deterministic replay.
    pub fn record(&mut self, frames: u32) {
        self.replay.clear();
        for _ in 0..frames {
            self.scene.step();
            self.replay.push(Snapshot {
                mats: self.scene.groups().iter().map(|g| g.mats.clone()).collect(),
                dynv: self.scene.dynamic_vertices().map(|v| v.to_vec()),
                stats: self.scene.stats(),
            });
        }
    }

    pub fn use_replay(&mut self, k: Option<usize>) {
        self.replay_idx = k.map(|k| k.min(self.replay.len().saturating_sub(1)));
    }

    pub fn n_groups(&self) -> usize {
        self.scene.groups().len()
    }
    pub fn group_mats(&self, g: usize) -> &[f32] {
        match self.replay_idx {
            Some(k) => &self.replay[k].mats[g],
            None => &self.scene.groups()[g].mats,
        }
    }
    pub fn dynamic(&self) -> Option<&[f32]> {
        match self.replay_idx {
            Some(k) => self.replay[k].dynv.as_deref(),
            None => self.scene.dynamic_vertices(),
        }
    }
    pub fn stats(&self) -> SimStats {
        match self.replay_idx {
            Some(k) => self.replay[k].stats,
            None => self.scene.stats(),
        }
    }
}

#[cfg(feature = "render")]
pub fn draw_scene(r: &mut crate::render::Renderer, b: &Bench, cam_idx: usize, time: f32, shadows: bool) -> crate::render::FrameStats {
    use glam::Vec3;
    let cam = b.spec.cameras[cam_idx].clone();
    if b.spec.sea.is_some() {
        // orb positions must be known before begin_frame writes the sea uniform
        for (gi, g) in b.scene.groups().iter().enumerate() {
            if g.mesh == 0 {
                r.set_orbs(b.group_mats(gi), &g.colors);
            }
        }
    }
    r.begin_frame(&cam, time);
    if let Some(d) = b.dynamic() {
        r.set_dynamic(d);
    }
    let groups = b.scene.groups();
    for (gi, g) in groups.iter().enumerate() {
        let mats = b.group_mats(gi);
        let (c, rad) = b.bounds[g.mesh as usize];
        let n = mats.len() / 16;
        for i in 0..n {
            let m = &mats[i * 16..i * 16 + 16];
            let sx = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
            let sy = (m[4] * m[4] + m[5] * m[5] + m[6] * m[6]).sqrt();
            let sz = (m[8] * m[8] + m[9] * m[9] + m[10] * m[10]).sqrt();
            let center = Vec3::new(
                m[0] * c[0] + m[4] * c[1] + m[8] * c[2] + m[12],
                m[1] * c[0] + m[5] * c[1] + m[9] * c[2] + m[13],
                m[2] * c[0] + m[6] * c[1] + m[10] * c[2] + m[14],
            );
            let col = &g.colors[i * 4..i * 4 + 4];
            r.submit(g.mesh as usize, m, [col[0], col[1], col[2], col[3]], center, rad * sx.max(sy).max(sz));
        }
    }
    r.render(shadows)
}

#[cfg(feature = "render")]
pub fn setup_renderer_geometry(r: &mut crate::render::Renderer, b: &Bench) {
    if b.spec.name == "water" || b.spec.name == "sea" {
        let n = if b.spec.name == "water" { b.n.max(32).min(254) } else { b.n.max(32).min(254) };
        r.set_grid(n);
    }
    if let Some(f) = b.scene.static_vertices() {
        r.set_floor(f);
    }
}

pub fn spec_json(name: &str, preset: &str, n: u32) -> String {
    serde_json::to_string(&scene_spec(name, preset, n)).unwrap()
}

#[cfg(target_arch = "wasm32")]
pub mod web {
    use super::*;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct SimHandle {
        b: Bench,
    }

    #[wasm_bindgen]
    impl SimHandle {
        #[wasm_bindgen(constructor)]
        pub fn new(name: &str, preset: &str, n: u32, seed: u32) -> Result<SimHandle, JsValue> {
            console_error_panic_hook::set_once();
            Bench::new(name, preset, n, seed).map(|b| SimHandle { b }).ok_or_else(|| JsValue::from_str("unknown scene"))
        }
        pub fn step(&mut self) {
            self.b.step();
        }
        pub fn record(&mut self, frames: u32) {
            self.b.record(frames);
        }
        pub fn use_replay(&mut self, k: i32) {
            self.b.use_replay(if k < 0 { None } else { Some(k as usize) });
        }
        pub fn step_index(&self) -> u32 {
            self.b.scene.step_index()
        }
        pub fn total_steps(&self) -> u32 {
            self.b.scene.total_steps()
        }
        pub fn phases_json(&self) -> String {
            let v: Vec<_> = self.b.scene.phases().iter().map(|p| serde_json::json!({"name": p.name, "start": p.start, "end": p.end})).collect();
            serde_json::to_string(&v).unwrap()
        }
        pub fn plan_json(&self) -> String {
            let v: Vec<_> = self.b.plan().iter().map(|p| serde_json::json!([p.0, p.1, p.2])).collect();
            serde_json::to_string(&v).unwrap()
        }
        pub fn capture_step(&self) -> u32 {
            self.b.capture_step()
        }
        /// [bodies, active, contacts]
        pub fn stats(&self) -> Vec<u32> {
            let s = self.b.stats();
            vec![s.bodies, s.active, s.contacts]
        }
        pub fn n_groups(&self) -> usize {
            self.b.n_groups()
        }
        pub fn group_mesh(&self, g: usize) -> u32 {
            self.b.scene.groups()[g].mesh
        }
        pub fn group_count(&self, g: usize) -> usize {
            self.b.scene.groups()[g].count()
        }
        pub fn group_n_static(&self, g: usize) -> u32 {
            self.b.scene.groups()[g].n_static
        }
        /// Zero-copy view into WASM memory (valid until the next call that can grow memory).
        pub fn group_mats(&self, g: usize) -> js_sys::Float32Array {
            unsafe { js_sys::Float32Array::view(self.b.group_mats(g)) }
        }
        pub fn group_colors(&self, g: usize) -> js_sys::Float32Array {
            unsafe { js_sys::Float32Array::view(&self.b.scene.groups()[g].colors) }
        }
        pub fn dynamic_vertices(&self) -> Option<js_sys::Float32Array> {
            self.b.dynamic().map(|d| unsafe { js_sys::Float32Array::view(d) })
        }
        pub fn static_vertices(&self) -> Option<js_sys::Float32Array> {
            self.b.scene.static_vertices().map(|d| unsafe { js_sys::Float32Array::view(d) })
        }
        pub fn mesh_count(&self) -> usize {
            self.b.meshes.len()
        }
        pub fn mesh_vertices(&self, i: usize) -> js_sys::Uint8Array {
            unsafe { js_sys::Uint8Array::view(bytemuck::cast_slice(&self.b.meshes[i].vertices)) }
        }
        pub fn mesh_indices(&self, i: usize) -> js_sys::Uint16Array {
            unsafe { js_sys::Uint16Array::view(&self.b.meshes[i].indices) }
        }
        pub fn mesh_bounds(&self, i: usize) -> Vec<f32> {
            let (c, r) = self.b.bounds[i];
            vec![c[0], c[1], c[2], r]
        }
        pub fn spec_json(&self) -> String {
            serde_json::to_string(&self.b.spec).unwrap()
        }
        pub fn grid_indices(&self, n: u32) -> js_sys::Uint16Array {
            let g = crate::geom::grid(n);
            js_sys::Uint16Array::from(&g.indices[..])
        }
    }

    #[cfg(feature = "render")]
    #[wasm_bindgen]
    pub struct WielApp {
        r: crate::render::Renderer,
        b: Bench,
        shadows: bool,
    }

    #[cfg(feature = "render")]
    #[wasm_bindgen]
    impl WielApp {
        /// `opts`: bit0 bloom, bit1 shadows, bit2 dirty_upload, bit3 tight_shadow_cull, bit4 shadow_cache, bit5 nowater
        pub async fn create(canvas: web_sys::HtmlCanvasElement, name: String, preset: String, n: u32, seed: u32, opts: u32) -> Result<WielApp, JsValue> {
            console_error_panic_hook::set_once();
            let b = Bench::new(&name, &preset, n, seed).ok_or_else(|| JsValue::from_str("unknown scene"))?;
            let mut r = crate::render::Renderer::new(crate::render::Target::Canvas(canvas), b.spec.clone(), &b.meshes, opts & 1 != 0).await;
            r.opt.dirty_upload = opts & 4 != 0;
            r.opt.tight_shadow_cull = opts & 8 != 0;
            r.opt.shadow_cache = opts & 16 != 0;
            r.opt.skip_water = opts & 32 != 0;
            setup_renderer_geometry(&mut r, &b);
            Ok(WielApp { r, b, shadows: opts & 2 != 0 })
        }
        pub fn adapter(&self) -> String {
            format!("{:?}", self.r.adapter_info)
        }
        pub fn step(&mut self) {
            self.b.step();
        }
        pub fn record(&mut self, frames: u32) {
            self.b.record(frames);
        }
        pub fn use_replay(&mut self, k: i32) {
            self.b.use_replay(if k < 0 { None } else { Some(k as usize) });
        }
        pub fn step_index(&self) -> u32 {
            self.b.scene.step_index()
        }
        pub fn total_steps(&self) -> u32 {
            self.b.scene.total_steps()
        }
        pub fn phases_json(&self) -> String {
            let v: Vec<_> = self.b.scene.phases().iter().map(|p| serde_json::json!({"name": p.name, "start": p.start, "end": p.end})).collect();
            serde_json::to_string(&v).unwrap()
        }
        pub fn plan_json(&self) -> String {
            let v: Vec<_> = self.b.plan().iter().map(|p| serde_json::json!([p.0, p.1, p.2])).collect();
            serde_json::to_string(&v).unwrap()
        }
        pub fn capture_step(&self) -> u32 {
            self.b.capture_step()
        }
        pub fn sim_stats(&self) -> Vec<u32> {
            let s = self.b.stats();
            vec![s.bodies, s.active, s.contacts]
        }
        /// Encodes and submits a frame. Returns [draws, shadow_draws, visible, total, culled, triangles, upload_bytes].
        pub fn render(&mut self, cam: usize, time: f32) -> Vec<f64> {
            let s = draw_scene(&mut self.r, &self.b, cam, time, self.shadows);
            vec![s.draw_calls as f64, s.shadow_draw_calls as f64, s.instances_visible as f64, s.instances_total as f64, s.instances_culled as f64, s.triangles as f64, s.upload_bytes as f64]
        }
        pub async fn wait_idle(&self) {
            self.r.wait_idle().await;
        }
        pub fn spec_json(&self) -> String {
            serde_json::to_string(&self.b.spec).unwrap()
        }
    }
}

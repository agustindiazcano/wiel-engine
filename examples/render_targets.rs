//! Memory of the images that each preset draws to, with nothing left behind by the one before.
//!
//! `cargo run --profile iter --example render_targets` prints the table at 1280x720 and fails if
//! switching presets or resizing leaves something resident or breaks a rule of `wgpu` (which panics).

use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4, Vec3};
use wiel_engine::lighting::{Lighting, SceneLook, Sky, View};
use wiel_engine::math::Frustum;
use wiel_engine::mesh::builder::{v3, MeshBuilder};
use wiel_engine::mesh::{optimize, MeshTraits};
use wiel_engine::quality::{AaMode, GiMode, Quality};
use wiel_engine::renderer::{Options, Renderer};
use wiel_engine::types::{GraphicsMode, InstanceRaw, MeshIndex, MAT_WOOD};

fn draw(r: &mut Renderer, mode: GraphicsMode) {
    let look = SceneLook {
        lighting: Lighting {
            sun_dir: Vec3::new(0.55, 0.60, 0.40).normalize(),
            sun_color: [1.05, 0.96, 0.82],
            ambient: 0.44,
            sky_color: [0.48, 0.60, 0.78],
            ground_color: [0.24, 0.19, 0.13],
            fog_color: [0.58, 0.64, 0.70],
            fog_start: 40.0,
            fog_end: 120.0,
            flashlight: 0.0,
        },
        sky: Sky::default(),
        clear_water: false,
        waves: 0.0,
        sea: None,
        view: View::Eye,
        scene: 0,
    };
    let (w, h) = r.size();
    let eye = Vec3::new(4.0, 3.0, 6.0);
    let view_proj = Mat4::perspective_rh(1.0, w as f32 / h as f32, 0.1, 300.0) * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
    // Enough for both images of the history to be used.
    for n in 0..3 {
        r.begin_frame(eye, Vec3::ZERO, view_proj, Frustum::from_view_proj(view_proj), mode, &look, n as f32 * 0.016, Vec3::ZERO, Vec3::Z, 0.0);
        r.submit_static(MeshIndex(0), InstanceRaw::new(Mat4::IDENTITY, [1.0; 4]), Vec3::ZERO, 2.0);
        r.render();
    }
}

fn main() {
    let mut b = MeshBuilder::new(MAT_WOOD);
    b.rbox(v3(0.0, 0.5, 0.0), v3(1.0, 1.0, 1.0), 0.05, [0.42, 0.28, 0.15]);
    let meshes = [optimize(b.finish(), MeshTraits::default())];
    let content = Content { meshes: &meshes, rigs: &[], creatures: &[], characters: &[] };
    let mut r = pollster::block_on(Renderer::new(None, &content, &Options { lazy: true, ..Options::default() }));

    use GraphicsMode::{Photoreal, Toaster};
    let odd = Quality { aa: AaMode::Fxaa, taa: false, gi_mode: GiMode::Off, render_scale: 0.73, ..Quality::medium() };
    let presets = [
        ("TOASTER", Toaster, Quality::default()),
        ("CLASSIC", Photoreal, Quality::default()),
        ("ULTRA (CLASSIC)", Photoreal, Quality::classic_ultra()),
        ("LOW", Photoreal, Quality::low()),
        ("MEDIUM", Photoreal, Quality::medium()),
        ("HIGH", Photoreal, Quality::high()),
        ("ULTRA", Photoreal, Quality::ultra()),
        ("OVERDRIVE", Photoreal, Quality::overdrive()),
        ("FXAA at 73 %", Photoreal, odd),
        ("no screen effects", Photoreal, Quality { aa: AaMode::Off, taa: false, bloom_levels: 0, ..Quality::low() }),
    ];
    let verbose = std::env::args().any(|a| a == "-v");
    let show = |r: &mut Renderer, i: usize| {
        let (_, mode, q) = presets[i];
        r.set_quality(q);
        draw(r, mode);
        r.render_target_bytes()
    };
    println!("{:<20}{:>12}{:>12}", "1280x720", "screen MB", "shadows MB");
    let bytes: Vec<u64> = (0..presets.len())
        .map(|i| {
            let all = show(&mut r, i);
            let shadows: u64 = r.render_targets().filter(|t| t.label.contains("shadow_map")).map(|t| t.key.bytes()).sum();
            println!("{:<20}{:>12.2}{:>12.2}", presets[i].0, (all - shadows) as f64 / 1e6, shadows as f64 / 1e6);
            if verbose {
                r.render_targets().for_each(|t| println!("    {:<20}{:>5}x{:<5}{:?} x{}", t.label, t.key.width, t.key.height, t.key.format, t.images));
            }
            all
        })
        .collect();
    for from in 0..presets.len() {
        for to in 0..presets.len() {
            show(&mut r, from);
            assert_eq!(show(&mut r, to), bytes[to], "{} after {}", presets[to].0, presets[from].0);
        }
    }
    for i in 0..presets.len() {
        show(&mut r, i);
        for (w, h) in [(1919, 1009), (333, 777), (1, 1), (1280, 720)] {
            r.resize(w, h);
            show(&mut r, i);
        }
        assert_eq!(r.render_target_bytes(), bytes[i], "{} after resizing", presets[i].0);
    }
    r.set_gpu_culling(true);
    if r.can_gpu_cull() {
        for i in (0..presets.len()).chain((0..presets.len()).rev()) {
            for (w, h) in [(1280, 720), (1919, 1009), (1, 1), (1280, 720)] {
                r.resize(w, h);
                show(&mut r, i);
            }
        }
        r.set_gpu_culling(false);
        show(&mut r, 0);
        assert_eq!(r.render_target_bytes(), bytes[0], "after culling on the GPU");
    }
    println!("every switch and resize ends with the same images");
}

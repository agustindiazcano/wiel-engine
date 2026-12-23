//! Smallest scene: hills, a few boxes and an orbiting camera, with nothing from any game.
//!
//! `cargo run --release --example hello` opens a window (Tab switches the graphics mode).
//! `cargo run --release --example hello -- shot.png` draws one frame offscreen instead.

use std::sync::Arc;
use std::time::Instant;

use toaster_engine::camera::TacticalCamera;
use toaster_engine::content::Content;
use toaster_engine::glam::{Mat4, Quat, Vec3};
use toaster_engine::lighting::{Lighting, SceneLook, Sky, View};
use toaster_engine::mesh::builder::{v3, MeshBuilder};
use toaster_engine::mesh::grid::grid;
use toaster_engine::mesh::{optimize, MeshKind, MeshTraits, OptimizedMesh};
use toaster_engine::renderer::{Options, Renderer};
use toaster_engine::types::{GraphicsMode, InstanceRaw, MeshIndex, MAT_TERRAIN, MAT_WOOD};
use toaster_engine::winit::application::ApplicationHandler;
use toaster_engine::winit::event::{ElementState, WindowEvent};
use toaster_engine::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use toaster_engine::winit::keyboard::{KeyCode, PhysicalKey};
use toaster_engine::winit::window::{Window, WindowId};

// Positions in the list returned by `meshes`.
const GROUND: MeshIndex = MeshIndex(0);
const CRATE: MeshIndex = MeshIndex(1);

fn height(x: f32, z: f32) -> f32 {
    ((x * 0.07).sin() + (z * 0.09).cos() + 2.0) * 0.6
}

fn meshes() -> Vec<OptimizedMesh> {
    let ground = grid(120.0, MAT_TERRAIN, height, |_, y, _, _| [0.20 + y * 0.05, 0.26, 0.12]);
    let mut b = MeshBuilder::new(MAT_WOOD);
    b.rbox(v3(0.0, 0.5, 0.0), v3(1.0, 1.0, 1.0), 0.05, [0.42, 0.28, 0.15]);
    vec![
        optimize(ground, MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() }),
        optimize(b.finish(), MeshTraits::default()),
    ]
}

fn look() -> SceneLook {
    SceneLook {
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
        view: View::Eye,
        scene: 0,
    }
}

struct Scene {
    renderer: Renderer,
    camera: TacticalCamera,
    mode: GraphicsMode,
}

impl Scene {
    fn new(window: Option<Arc<Window>>) -> Self {
        let meshes = meshes();
        let content = Content { meshes: &meshes, rigs: &[], creatures: &[], characters: &[] };
        let renderer = pollster::block_on(Renderer::new(window, &content, &Options::default()));
        let (w, h) = renderer.size();
        let mut camera = TacticalCamera::new(w as f32 / h as f32);
        camera.target = Vec3::new(0.0, 1.5, 0.0);
        Self { renderer, camera, mode: GraphicsMode::default() }
    }

    fn draw(&mut self, time: f32) {
        self.camera.yaw = time * 0.3;
        let camera = &self.camera;
        self.renderer.begin_frame(
            camera.eye_position(),
            camera.target,
            camera.view_proj(),
            camera.frustum(),
            self.mode,
            &look(),
            time,
            Vec3::ZERO,
            Vec3::Z,
            0.0,
        );
        self.renderer.submit_static(GROUND, InstanceRaw::new(Mat4::IDENTITY, [1.0; 4]), Vec3::ZERO, 0.0);
        for i in 0..9 {
            let angle = i as f32 * 0.7;
            let (x, z) = (angle.cos() * (3.0 + i as f32 * 0.6), angle.sin() * (3.0 + i as f32 * 0.6));
            let at = Vec3::new(x, height(x, z) - 0.05, z);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(1.0 + (i % 3) as f32 * 0.4), Quat::from_rotation_y(angle), at);
            self.renderer.submit(CRATE, InstanceRaw::new(model, [1.0; 4]), at + Vec3::Y, 2.0);
        }
        self.renderer.render();
    }
}

#[derive(Default)]
struct App {
    state: Option<(Arc<Window>, Scene, Instant)>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            let window = Arc::new(event_loop.create_window(Window::default_attributes().with_title("Hello")).expect("window"));
            self.state = Some((window.clone(), Scene::new(Some(window)), Instant::now()));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some((_, scene, start)) = &mut self.state else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                scene.renderer.resize(size.width, size.height);
                scene.camera.resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && event.physical_key == PhysicalKey::Code(KeyCode::Tab) => {
                scene.mode = scene.mode.toggle();
            }
            WindowEvent::RedrawRequested => match scene.renderer.acquire() {
                Ok(true) => scene.draw(start.elapsed().as_secs_f32()),
                Ok(false) => {}
                Err(_) => event_loop.exit(),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some((window, ..)) = &self.state {
            window.request_redraw();
        }
    }
}

fn main() {
    if let Some(path) = std::env::args().nth(1) {
        let mut scene = Scene::new(None);
        scene.renderer.screenshot_request = Some(path.into());
        return scene.draw(2.0);
    }
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut App::default()).expect("event loop");
}

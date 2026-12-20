mod engine;
mod game;

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

use crate::engine::mesh::build_all_meshes;
use crate::engine::renderer::Renderer;
use crate::engine::types::RenderStats;
use crate::game::Game;

struct AppState {
    window: Arc<Window>,
    renderer: Renderer,
    game: Game,
    last_frame: Instant,
    title_timer: f32,
    frame_count: u32,
    frame_time_acc: f32,
    last_stats: RenderStats,
}

#[derive(Default)]
struct App {
    state: Option<AppState>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("Toaster Engine 3D — Men of War Zombie Prototype")
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            .with_resizable(true);

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let size = window.inner_size();
        let meshes = build_all_meshes();
        let renderer = pollster::block_on(Renderer::new(window.clone(), &meshes));
        let game = Game::new(size.width.max(1) as f32, size.height.max(1) as f32);

        self.state = Some(AppState {
            window,
            renderer,
            game,
            last_frame: Instant::now(),
            title_timer: 0.0,
            frame_count: 0,
            frame_time_acc: 0.0,
            last_stats: RenderStats::default(),
        });
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    state.renderer.resize(new_size.width, new_size.height);
                    state.game.resize(new_size.width, new_size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    state.game.input.handle_key(code, pressed);
                }
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                state
                    .game
                    .input
                    .handle_mouse_button(button, btn_state == ElementState::Pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                state
                    .game
                    .input
                    .handle_cursor_moved(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 40.0,
                };
                state.game.input.handle_scroll(scroll);
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - state.last_frame).as_secs_f32().clamp(0.0001, 0.1);
                state.last_frame = now;

                let (sw, sh) = state.renderer.size();
                state.game.update(dt, sw as f32, sh as f32);
                if state.game.should_exit {
                    event_loop.exit();
                    return;
                }
                match state.game.render(&mut state.renderer) {
                    Ok(stats) => state.last_stats = stats,
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        let (w, h) = state.renderer.size();
                        state.renderer.resize(w, h);
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => {
                        event_loop.exit();
                        return;
                    }
                    Err(wgpu::SurfaceError::Timeout | wgpu::SurfaceError::Other) => {}
                }

                state.title_timer += dt;
                state.frame_time_acc += dt;
                state.frame_count += 1;

                if state.title_timer >= 0.25 {
                    let avg_dt = (state.frame_time_acc / state.frame_count.max(1) as f32).max(1e-5);
                    let fps = (1.0 / avg_dt).round() as u32;
                    let ms = avg_dt * 1000.0;
                    let s = state.last_stats;
                    let mode_tag = match state.game.graphics_mode() {
                        crate::engine::types::GraphicsMode::Toaster => "TOASTER",
                        crate::engine::types::GraphicsMode::Photoreal => "PHOTOREAL",
                    };
                    let tod_tag = state.game.time_of_day().label();
                    let title = format!(
                        "Toaster Engine 3D [{mode_tag} | {tod_tag}] | FPS: {fps} ({ms:.1}ms) | DC: {} | Inst: {} (Culled: {}) | Wave {} | Zombies: {} | Kills: {} | HP: {} | Ammo: {} | ESC: Menu",
                        s.draw_calls,
                        s.total_instances,
                        s.culled_instances,
                        state.game.wave(),
                        state.game.alive_zombies(),
                        state.game.kills(),
                        state.game.player_hp(),
                        state.game.player_ammo(),
                    );
                    state.window.set_title(&title);

                    state.title_timer = 0.0;
                    state.frame_time_acc = 0.0;
                    state.frame_count = 0;
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    event_loop.run_app(&mut app).expect("event loop error");
}

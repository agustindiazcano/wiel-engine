mod game;

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize, Size};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Window, WindowId};

use toaster_engine::frame_clock::FrameClock;
use crate::game::models::build_all_meshes;
use toaster_engine::renderer::{Options, Renderer};
use toaster_engine::types::RenderStats;
use crate::game::console::DebugConsole;
use crate::game::content::content;
use crate::game::Game;

struct AppState {
    window: Arc<Window>,
    renderer: Renderer,
    game: Game,
    last_frame: Instant,
    clock: FrameClock,
    title_timer: f32,
    frame_count: u32,
    frame_time_acc: f32,
    last_stats: RenderStats,
    cursor_locked: bool,
    console: DebugConsole,
}

/// Seconds between title updates. Each one blocks the frame loop for about 2 ms.
const TITLE_PERIOD: f32 = 1.0;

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
            .with_inner_size(arg_size().map_or(Size::from(LogicalSize::new(1280.0, 720.0)), Size::from))
            .with_resizable(true);

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        let size = window.inner_size();
        let meshes = build_all_meshes();
        let renderer = pollster::block_on(Renderer::new(Some(window.clone()), &content(&meshes), &options()));
        let mut game = Game::new(size.width.max(1) as f32, size.height.max(1) as f32);
        // `lv426`, `city`... start on that map. A game without arguments opens with LV-2.
        let playing = std::env::args().len() == 1;
        if let Some(map) = map_from_args().or(playing.then_some(crate::game::ids::MapId::Refinery)) {
            game.switch_map(map);
        }
        game.start_sound();

        self.state = Some(AppState {
            window,
            renderer,
            game,
            last_frame: Instant::now(),
            clock: FrameClock::default(),
            title_timer: 0.0,
            frame_count: 0,
            frame_time_acc: 0.0,
            last_stats: RenderStats::default(),
            cursor_locked: false,
            console: DebugConsole::from_args(),
        });
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(state) = self.state.as_mut() {
            if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
                state
                    .game
                    .input
                    .handle_raw_mouse_motion(dx as f32, dy as f32);
            }
        }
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
                let Ok(drawable) = state.renderer.acquire() else {
                    event_loop.exit();
                    return;
                };
                let now = Instant::now();
                let raw = (now - state.last_frame).as_secs_f32();
                let dt = raw.clamp(0.0001, 0.1);
                let steady = state.clock.step(raw);
                state.last_frame = now;

                let (sw, sh) = state.renderer.size();
                state.console.tick(
                    dt,
                    &mut state.game,
                    &mut state.renderer,
                    state.last_stats,
                    1.0 / dt,
                );
                let t_update = Instant::now();
                if let Some(sim_dt) = state.console.sim_dt(steady) {
                    state.game.update(sim_dt, sw as f32, sh as f32);
                }
                let update_ms = t_update.elapsed().as_secs_f64() * 1000.0;
                if state.game.should_exit || state.console.quit {
                    event_loop.exit();
                    return;
                }

                // Sync cursor lock/visibility for First-Person mode vs menus/3rd-person
                let want_lock = state.game.wants_cursor_lock();
                if want_lock != state.cursor_locked {
                    if want_lock {
                        let _ = state
                            .window
                            .set_cursor_grab(CursorGrabMode::Locked)
                            .or_else(|_| state.window.set_cursor_grab(CursorGrabMode::Confined));
                        state.window.set_cursor_visible(false);
                    } else {
                        let _ = state.window.set_cursor_grab(CursorGrabMode::None);
                        state.window.set_cursor_visible(true);
                    }
                    state.cursor_locked = want_lock;
                }
                let t_render = Instant::now();
                if drawable {
                    state.last_stats = state.game.render(&mut state.renderer);
                }
                let render_ms = t_render.elapsed().as_secs_f64() * 1000.0;
                state.console.record_frame(dt, steady, update_ms as f32, render_ms as f32, &state.renderer);

                state.title_timer += dt;
                state.frame_time_acc += dt;
                state.frame_count += 1;

                if state.title_timer >= TITLE_PERIOD {
                    let avg_dt = (state.frame_time_acc / state.frame_count.max(1) as f32).max(1e-5);
                    let fps = (1.0 / avg_dt).round() as u32;
                    let ms = avg_dt * 1000.0;
                    let s = state.last_stats;
                    let mode_tag = match state.game.graphics_mode() {
                        toaster_engine::types::GraphicsMode::Toaster => "TOASTER",
                        toaster_engine::types::GraphicsMode::Photoreal => "PHOTOREAL",
                    };
                    let tod_tag = state.game.time_of_day().label();
                    let cam_tag = if state.game.camera.is_fps() {
                        "FPS"
                    } else {
                        "3RD"
                    };
                    let title = format!(
                        "Toaster Engine 3D [{mode_tag} | {tod_tag} | {cam_tag}] | FPS: {fps} ({ms:.1}ms) | DC: {} | W{} Z:{} K:{} | {}G LV{} | Squad:{} | {} {}/{} | C:Cam B:Shop ESC:Menu",
                        s.draw_calls,
                        state.game.wave(),
                        state.game.alive_zombies(),
                        state.game.kills(),
                        state.game.player.gold,
                        state.game.player.level,
                        state.game.allies.count(),
                        state.game.player.inventory.active_stats().name,
                        state.game.player_ammo(),
                        state.game.player.max_ammo,
                    );
                    state.window.set_title(&title);

                    state.title_timer = 0.0;
                    state.frame_time_acc = 0.0;
                    state.frame_count = 0;
                }
                // Wait for the display now: events that arrive meanwhile reach the next frame.
                // A failure here is reported by the call at the start of that frame.
                let _ = state.renderer.acquire();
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

fn run_headless() {
    assert!(std::env::args().any(|a| a == "--script"), "--headless requires --script");
    let mut console = DebugConsole::from_args();
    let mut renderer = pollster::block_on(Renderer::new(None, &content(&build_all_meshes()), &options()));
    let (w, h) = renderer.size();
    let mut game = Game::new(w as f32, h as f32);
    if let Some(map) = map_from_args() {
        game.switch_map(map);
    }
    let mut stats = RenderStats::default();
    let mut last = Instant::now();
    loop {
        let dt = last.elapsed().as_secs_f32().max(0.0001);
        last = Instant::now();
        console.tick(dt, &mut game, &mut renderer, stats, 1.0 / dt);
        if console.quit || game.should_exit {
            break;
        }
        let start = Instant::now();
        if let Some(step) = console.sim_dt(dt.min(0.1)) {
            game.update(step, w as f32, h as f32);
        }
        let update = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        stats = game.render(&mut renderer);
        console.record_frame(dt, dt, update as f32, start.elapsed().as_secs_f32() * 1000.0, &renderer);
    }
}

fn main() {
    if std::env::args().any(|a| a == "--headless") {
        return run_headless();
    }
    toaster_engine::os::prioritize_frame_loop();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    event_loop.run_app(&mut app).expect("event loop error");
}

/// Optional start map from the command line (`earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `antarctica`, `jungle`).
fn map_from_args() -> Option<crate::game::ids::MapId> {
    use crate::game::ids::MapId;
    std::env::args().find_map(|a| match a.to_ascii_lowercase().as_str() {
        "earth" => Some(MapId::EarthOutpost),
        "lv426" => Some(MapId::AlienHive),
        "city" | "neon" => Some(MapId::NeonCity),
        "blackstorm" => Some(MapId::Blackstorm),
        "lv2" => Some(MapId::Refinery),
        "jungle" => Some(MapId::Jungle),
        "antarctica" | "ice" => Some(MapId::Antarctica),
        "fortress" | "island" => Some(MapId::Fortress),
        "carrier" | "sea" => Some(MapId::Carrier),
        _ => None,
    })
}

/// Value following `name` on the command line.
fn arg_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.next().and_then(|_| args.next())
}

/// `--size WxH`: window or offscreen size in physical pixels.
fn arg_size() -> Option<PhysicalSize<u32>> {
    let value = arg_value("--size")?;
    let (w, h) = value.split_once('x')?;
    Some(PhysicalSize::new(w.parse().ok()?, h.parse().ok()?))
}

/// `--size`, `--novsync`, `--gpu-timing` and `--shader-dir`.
fn options() -> Options {
    let flag = |name: &str| std::env::args().any(|a| a == name);
    let default = Options::default();
    Options {
        size: arg_size().map_or(default.size, Into::into),
        vsync: !flag("--novsync"),
        gpu_timing: flag("--gpu-timing"),
        shader_dir: arg_value("--shader-dir"),
    }
}

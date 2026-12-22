//! Agent / developer sandbox console.
//!
//! Commands come from a script file (`--script path.txt`) and/or stdin (`--console`), one per line.
//! They run between frames so an agent can drive the game deterministically, take GPU screenshots
//! and read telemetry on stdout (every reply line starts with `[console]`).
//!
//! Zero cost when unused: with no script and no `--console` flag, `tick` returns immediately.

use std::collections::VecDeque;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use glam::{Vec2, Vec3};

use crate::engine::renderer::Renderer;
use crate::game::soldier::Outfit;
use crate::engine::types::{GraphicsMode, MapId, MeshId, RenderStats, TimeOfDay};
use crate::game::weapons::WeaponKind;
use crate::game::Game;

pub const HELP: &str = "\
commands (one per line, '#' comments):
  help                         this list
  map earth|lv426|city|blackstorm  switch map (lv426/blackstorm play a cinematic)
  gfx toaster|photoreal        graphics mode
  tod day|sunset|night         time of day
  cam tactical|fps             camera mode
  cam prop crate|spire|egg|tree|sandbag|barrel|ruinwall N   frame map prop N (zero-based)
  cam hostile N                frame live hostile N (zero-based)
  cam pose EX EY EZ TX TY TZ   lock camera at eye E looking at T
  cam lens FOV_DEG NEAR        field of view and near plane (default 45 0.5)
  cam orbit YAW PITCH DIST     tactical orbit (radians, meters)
  cam free                     release a locked pose
  skip                         skip the cinematic
  wait SECONDS                 let the simulation run
  frames N                     let N frames run
  screenshot PATH.png          save the next presented frame
  stats                        print telemetry
  bench SECONDS                measure frame / update / render CPU times (use --novsync)
  god on|off                   ignore player damage
  hud on|off                   show or hide the HUD (clean captures)
  freeze on|off                pause simulation (rendering continues)
  timescale F                  simulation speed multiplier
  fixeddt SECONDS|off          fixed simulation step (deterministic runs)
  tp X Z                       teleport the player
  gold N | weapon 1-5          economy / unlock + equip weapon
  outfit marine|officer        player character model
  models textured|procedural   soldier meshes: converted Rocketbox or built in code
  tpose on|off                 show the player unarmed in T-pose
  inspect on|off               show only the active weapon, 1.4 m above the player position
  yaw RADIANS                  turn the player (use with freeze on)
  allies N                     hire N allied soldiers next to the player
  lineup                       spawn four seeded hostile variants near player
  spawn N                      spawn N hostiles at the arena edge
  select all|none | order X Z | follow   RTS squad commands
  menu open|close | restart | quit";

pub struct DebugConsole {
    enabled: bool,
    queue: VecDeque<String>,
    stdin_rx: Option<Receiver<String>>,
    wait_time: f32,
    wait_frames: u32,
    pub frozen: bool,
    pub timescale: f32,
    pub fixed_dt: Option<f32>,
    pub quit: bool,
    exit_when_done: bool,
    bench_left: f32,
    bench_frames: Vec<f32>,
    bench_update_ms: f64,
    bench_render_ms: f64,
    bench_gpu_wait_ms: f64,
}

impl DebugConsole {
    /// Parses `--script PATH`, `--console` and `--exit-after-script` from the process arguments.
    pub fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let mut queue = VecDeque::new();
        let mut enabled = false;
        let mut stdin_rx = None;
        let mut exit_when_done = args.iter().any(|a| a == "--headless");

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--script" if i + 1 < args.len() => {
                    enabled = true;
                    match std::fs::read_to_string(&args[i + 1]) {
                        Ok(text) => queue.extend(text.lines().map(|l| l.to_string())),
                        Err(e) => println!("[console] cannot read script {}: {e}", args[i + 1]),
                    }
                    i += 1;
                }
                "--console" => {
                    enabled = true;
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let stdin = std::io::stdin();
                        for line in stdin.lock().lines() {
                            let Ok(line) = line else { break };
                            if tx.send(line).is_err() {
                                break;
                            }
                        }
                    });
                    stdin_rx = Some(rx);
                }
                "--exit-after-script" => exit_when_done = true,
                _ => {}
            }
            i += 1;
        }
        if enabled {
            println!("[console] ready ({} queued). type 'help' for commands", queue.len());
        }

        Self {
            enabled,
            queue,
            stdin_rx,
            wait_time: 0.0,
            wait_frames: 0,
            frozen: false,
            timescale: 1.0,
            fixed_dt: None,
            quit: false,
            exit_when_done,
            bench_left: 0.0,
            bench_frames: Vec::new(),
            bench_update_ms: 0.0,
            bench_render_ms: 0.0,
            bench_gpu_wait_ms: 0.0,
        }
    }

    /// Records one frame's timings while a `bench` is running (allocation reserved up front).
    pub fn record_frame(&mut self, frame_dt: f32, update_ms: f64, render_ms: f64, gpu_wait_ms: f64) {
        if self.bench_left <= 0.0 {
            return;
        }
        self.bench_frames.push(frame_dt);
        self.bench_update_ms += update_ms;
        self.bench_render_ms += render_ms - gpu_wait_ms;
        self.bench_gpu_wait_ms += gpu_wait_ms;
        self.bench_left -= frame_dt;
        if self.bench_left <= 0.0 {
            let n = self.bench_frames.len().max(1) as f64;
            let total: f64 = self.bench_frames.iter().map(|&d| d as f64).sum();
            self.bench_frames.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            let worst = (self.bench_frames.len() / 100).max(1);
            let low1: f64 = self.bench_frames[..worst].iter().map(|&d| d as f64).sum::<f64>() / worst as f64;
            println!(
                "[console] bench frames={} avg_fps={:.1} avg_frame_ms={:.3} p1_low_fps={:.1} cpu_update_ms={:.3} cpu_render_submit_ms={:.3} swapchain_wait_ms={:.3}",
                self.bench_frames.len(),
                n / total.max(1e-9),
                total / n * 1000.0,
                1.0 / low1.max(1e-9),
                self.bench_update_ms / n,
                self.bench_render_ms / n,
                self.bench_gpu_wait_ms / n
            );
        }
    }

    pub fn benchmarking(&self) -> bool {
        self.bench_left > 0.0
    }

    /// Simulation step to feed into `Game::update` for this frame.
    pub fn sim_dt(&self, real_dt: f32) -> Option<f32> {
        if self.frozen {
            return None;
        }
        Some(self.fixed_dt.unwrap_or(real_dt) * self.timescale)
    }

    /// Runs queued commands until one of them asks to wait. Call once per frame before update.
    pub fn tick(
        &mut self,
        real_dt: f32,
        game: &mut Game,
        renderer: &mut Renderer,
        stats: RenderStats,
        fps: f32,
    ) {
        if !self.enabled {
            return;
        }
        if let Some(rx) = &self.stdin_rx {
            while let Ok(line) = rx.try_recv() {
                self.queue.push_back(line);
            }
        }

        if self.bench_left > 0.0 {
            return;
        }
        if self.wait_frames > 0 {
            self.wait_frames -= 1;
            return;
        }
        if self.wait_time > 0.0 {
            self.wait_time -= self.sim_dt(real_dt).unwrap_or(real_dt);
            return;
        }

        while let Some(line) = self.queue.pop_front() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            println!("[console] > {line}");
            if self.exec(line, game, renderer, stats, fps) {
                break; // command yields (wait / frames / screenshot)
            }
        }

        if self.queue.is_empty()
            && self.wait_time <= 0.0
            && self.wait_frames == 0
            && renderer.screenshot_request.is_none()
            && self.exit_when_done
            && self.stdin_rx.is_none()
        {
            self.quit = true;
        }
    }

    /// Executes one command. Returns `true` when the console should yield frames.
    fn exec(
        &mut self,
        line: &str,
        game: &mut Game,
        renderer: &mut Renderer,
        stats: RenderStats,
        fps: f32,
    ) -> bool {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok());
        let on = |i: usize| matches!(parts.get(i).copied(), Some("on" | "1" | "true"));

        match parts[0] {
            "help" => println!("{HELP}"),
            "map" => match parts.get(1).copied() {
                Some("earth") => game.switch_map(MapId::EarthOutpost),
                Some("lv426" | "alien" | "hive") => game.switch_map(MapId::AlienHive),
                Some("city" | "neon") => game.switch_map(MapId::NeonCity),
                Some("blackstorm" | "storm" | "matrix") => game.switch_map(MapId::Blackstorm),
                _ => println!("[console] usage: map earth|lv426|city|blackstorm"),
            },
            "gfx" => match parts.get(1).copied() {
                Some("toaster") => game.menu.graphics_mode = GraphicsMode::Toaster,
                Some("photoreal") => game.menu.graphics_mode = GraphicsMode::Photoreal,
                _ => println!("[console] usage: gfx toaster|photoreal"),
            },
            "tod" => match parts.get(1).copied() {
                Some("day") => game.menu.time_of_day = TimeOfDay::Day,
                Some("sunset") => game.menu.time_of_day = TimeOfDay::Sunset,
                Some("night") => game.menu.time_of_day = TimeOfDay::Night,
                _ => println!("[console] usage: tod day|sunset|night"),
            },
            "cam" => match parts.get(1).copied() {
                Some("tactical") => {
                    if game.camera.is_fps() {
                        game.camera.toggle_mode(game.player.eye_world_pos(), game.player.yaw);
                    }
                }
                Some("fps") => {
                    if !game.camera.is_fps() {
                        game.camera.toggle_mode(game.player.eye_world_pos(), game.player.yaw);
                    }
                }
                Some("prop") => {
                    let kind = match parts.get(2).copied().and_then(prop_mesh) {
                        Some(kind) => kind,
                        None => {
                            println!("[console] unknown prop");
                            return false;
                        }
                    };
                    let index = parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
                    if let Some(p) = game.world.props.iter().filter(|p| p.mesh == kind).nth(index) {
                        let eye = p.center + Vec3::new(0.87, 0.40, 1.43) * p.radius;
                        game.camera.cinematic = Some((eye, p.center));
                    } else {
                        println!("[console] no such prop");
                    }
                }
                Some("hostile") => {
                    match parts.get(2).and_then(|v| v.parse().ok()).and_then(|i| game.zombies.portrait(i)) {
                        Some(pose) => game.camera.cinematic = Some(pose),
                        None => println!("[console] no such hostile"),
                    }
                }
                Some("pose") => match (num(2), num(3), num(4), num(5), num(6), num(7)) {
                    (Some(ex), Some(ey), Some(ez), Some(tx), Some(ty), Some(tz)) => {
                        game.camera.cinematic =
                            Some((Vec3::new(ex, ey, ez), Vec3::new(tx, ty, tz)));
                    }
                    _ => println!("[console] usage: cam pose EX EY EZ TX TY TZ"),
                },
                Some("orbit") => {
                    if let (Some(y), Some(p), Some(d)) = (num(2), num(3), num(4)) {
                        game.camera.yaw = y;
                        game.camera.pitch = 0.0;
                        game.camera.orbit(0.0, p);
                        game.camera.distance = 0.0;
                        game.camera.zoom(d);
                    }
                }
                Some("lens") => match (num(2), num(3)) {
                    (Some(fov), Some(near)) => {
                        game.camera.fov_y = fov.clamp(5.0, 120.0).to_radians();
                        game.camera.near = near.clamp(0.02, 5.0);
                    }
                    _ => println!("[console] usage: cam lens FOV_DEG NEAR"),
                },
                Some("free") => game.camera.cinematic = None,
                _ => println!("[console] usage: cam tactical|fps|pose|lens|orbit|free"),
            },
            "skip" => game.skip_cinematic(),
            "wait" => {
                self.wait_time = num(1).unwrap_or(1.0);
                return true;
            }
            "frames" => {
                self.wait_frames = num(1).unwrap_or(1.0) as u32;
                return true;
            }
            "screenshot" => {
                let path = parts.get(1).copied().unwrap_or("screenshot.png");
                renderer.screenshot_request = Some(PathBuf::from(path));
                self.wait_frames = 1;
                return true;
            }
            "stats" => {
                let p = game.player.position;
                println!(
                    "[console] stats fps={fps:.1} draw_calls={} tris={} instances={} culled={} map={:?} gfx={:?} tod={:?} wave={} zombies={} kills={} allies={} selected={} player=({:.1},{:.1}) hp={:.0} gold={} cinematic={} frozen={}",
                    stats.draw_calls,
                    stats.triangles,
                    stats.total_instances,
                    stats.culled_instances,
                    game.map_id(),
                    game.menu.graphics_mode,
                    game.menu.time_of_day,
                    game.wave(),
                    game.alive_zombies(),
                    game.kills(),
                    game.allies.count(),
                    game.allies.selected_count(),
                    p.x,
                    p.y,
                    game.player.hp,
                    game.player.gold,
                    game.cinematic_active(),
                    self.frozen
                );
            }
            "bench" => {
                self.bench_left = num(1).unwrap_or(5.0).max(0.1);
                self.bench_frames.clear();
                self.bench_frames.reserve(20_000);
                self.bench_update_ms = 0.0;
                self.bench_render_ms = 0.0;
                self.bench_gpu_wait_ms = 0.0;
                return true;
            }
            "god" => game.god_mode = on(1),
            "hud" => game.hide_hud = !on(1),
            "freeze" => self.frozen = on(1),
            "timescale" => self.timescale = num(1).unwrap_or(1.0).clamp(0.0, 20.0),
            "fixeddt" => self.fixed_dt = num(1).map(|v| v.clamp(0.001, 0.1)),
            "tp" => {
                if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.player.position = game.world.resolve_circle(Vec2::new(x, z), 0.4);
                }
            }
            "gold" => game.player.gold = num(1).unwrap_or(1000.0) as u32,
            "weapon" => {
                let idx = num(1).unwrap_or(1.0) as usize;
                if let Some(w) = WeaponKind::ALL.get(idx.saturating_sub(1)).copied() {
                    game.player.inventory.unlock_and_equip(w);
                    game.player.equip_weapon(w);
                }
            }
            "outfit" => match parts.get(1).copied() {
                Some("marine") => game.player.outfit = Outfit::Marine,
                Some("officer") => game.player.outfit = Outfit::Officer,
                _ => println!("[console] usage: outfit marine|officer"),
            },
            "models" => match parts.get(1).copied() {
                Some("textured") => renderer.procedural_soldiers = false,
                Some("procedural") => renderer.procedural_soldiers = true,
                _ => println!("[console] usage: models textured|procedural"),
            },
            "tpose" => game.player.bind_pose = on(1),
            "inspect" => game.player.inspect_weapon = on(1),
            "yaw" => game.player.yaw = num(1).unwrap_or(0.0),
            "allies" => {
                for _ in 0..num(1).unwrap_or(1.0) as u32 {
                    game.allies.spawn_near(game.player.position, &game.world);
                }
            }
            "lineup" => game.zombies.lineup(game.player.position),
            "spawn" => {
                let n = num(1).unwrap_or(5.0) as u32;
                game.zombies.debug_spawn(n, &game.world, game.player.position);
            }
            "select" => match parts.get(1).copied() {
                Some("none") => game.allies.deselect_all(),
                _ => game.allies.select_all(),
            },
            "order" => {
                if let (Some(x), Some(z)) = (num(1), num(2)) {
                    game.allies.command_move_selected(Vec2::new(x, z));
                }
            }
            "follow" => game.allies.command_follow_selected(),
            "menu" => game.menu.open = matches!(parts.get(1).copied(), Some("open")),
            "restart" => game.restart(),
            "quit" | "exit" => self.quit = true,
            other => println!("[console] unknown command '{other}' (try 'help')"),
        }
        false
    }
}

/// Console name of a map prop (`cam prop NAME N`) to its mesh.
fn prop_mesh(name: &str) -> Option<MeshId> {
    Some(match name {
        "crate" => MeshId::Crate,
        "spire" => MeshId::AlienHiveSpire,
        "egg" => MeshId::AlienEgg,
        "tree" => MeshId::Tree,
        "sandbag" => MeshId::Sandbag,
        "barrel" => MeshId::Barrel,
        "ruinwall" => MeshId::RuinWall,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cam_prop_names_resolve_to_meshes() {
        assert_eq!(prop_mesh("crate"), Some(MeshId::Crate));
        assert_eq!(prop_mesh("tree"), Some(MeshId::Tree));
        assert_eq!(prop_mesh("spire"), Some(MeshId::AlienHiveSpire));
        assert_eq!(prop_mesh("egg"), Some(MeshId::AlienEgg));
        assert_eq!(prop_mesh("sandbag"), Some(MeshId::Sandbag));
        assert_eq!(prop_mesh("barrel"), Some(MeshId::Barrel));
        assert_eq!(prop_mesh("ruinwall"), Some(MeshId::RuinWall));
        assert_eq!(prop_mesh("nope"), None);
    }
}

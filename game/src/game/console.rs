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
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use toaster_engine::audio::write_wav;
use crate::game::allies::Role;
use crate::game::drones::DroneKind;
use crate::game::sound::bank::{self, Loop, Sfx};
use toaster_engine::gpu_timer::{PASSES, PASS_NAMES};
use toaster_engine::renderer::{FrameTimings, Renderer, SKIP_NAMES};
use crate::game::ballistics::Zone;
use crate::game::soldier::Outfit;
use toaster_engine::types::{GraphicsMode, RenderStats, TimeOfDay};
use crate::game::ids::{MapId, MeshId};
use crate::game::weapons::WeaponKind;
use crate::game::Game;

pub const HELP: &str = "\
commands (one per line, '#' comments):
  help                         this list
  map earth|lv426|city|blackstorm|lv2|carrier|antarctica|jungle|fortress  switch map (lv426/blackstorm play a cinematic)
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
  seek SECONDS                 jump to a moment of the assault cinematic (map fortress)
  wait SECONDS                 let the simulation run
  frames N                     let N frames run
  screenshot PATH.png          save the next presented frame
  stats                        print telemetry
  dumpscene DIR                export the frame for bench/realmap
  bench SECONDS [FILE.csv]     frame pacing, CPU and (with --gpu-timing) GPU pass times
  abshaders ROUNDS DIR..       GPU time of shader folders, interleaved (use --gpu-timing --novsync)
  omit PART..                  cost tests: leave out terrain grass props characters creatures sky pixels
  god on|off                   ignore player damage
  hud on|off                   show or hide the HUD (clean captures)
  volume 0-100                 sound level (0 = mute)
  soundcheck                   output level and mixing cost since the last call
  dumpsounds DIR               write every synthesized sound as WAV
  freeze on|off                pause simulation (rendering continues)
  timescale F                  simulation speed multiplier
  fixeddt SECONDS|off          fixed simulation step (deterministic runs)
  tp X Z                       teleport the player
  gold N | weapon 1-5          economy / unlock + equip weapon
  outfit marine|officer|scientist|scientist2|worker   player character model
  models textured|procedural   soldier meshes: converted Rocketbox or built in code
  tpose on|off                 show the player unarmed in T-pose
  inspect on|off               show only the active weapon, 1.4 m above the player position
  yaw RADIANS                  turn the player (use with freeze on)
  look YAW PITCH               first-person view direction (radians)
  aim N head|torso|legs        point the view or the cursor at live hostile N
  sights on|off | fire on|off  hold the right / left mouse button
  key NAME on|off              hold a key (w a s d space shift ctrl c v g h f j m q e x z)
  allies N [ROLE]              hire N soldiers: rifle|smg|gunner|medic, or one of each in turn
  mouse X Y [left|right]       move the cursor (0..1) and hold a button
  wound N | drone gun|missile | shop on|off   wound ally N, get a drone, open the shop
  lineup                       spawn four seeded hostile variants near player
  spawn N                      spawn N hostiles at the arena edge
  select all|none | order X Z | follow   RTS squad commands
  menu open|close | restart | quit";

/// One benchmarked frame, in milliseconds.
#[derive(Copy, Clone)]
struct FrameSample {
    frame: f32,
    /// Simulated time.
    step: f32,
    update: f32,
    render: f32,
    cpu: FrameTimings,
    gpu: [f32; PASSES],
}

/// Alternates shader variants every few frames, so clock and thermal changes hit all of them alike.
struct AbTest {
    names: Vec<String>,
    ms: Vec<Vec<f32>>,
    frame: usize,
    rounds: usize,
}

impl AbTest {
    const FRAMES: usize = 12;
    /// GPU results arrive late: the first frames after a switch belong to the previous variant.
    const SETTLE: usize = 7;

    /// Advances one frame. Returns true once the report is printed.
    fn step(&mut self, renderer: &mut Renderer) -> bool {
        let slot = self.frame / Self::FRAMES;
        let n = self.names.len();
        if self.frame % Self::FRAMES >= Self::SETTLE {
            let ms = renderer.gpu_timer.as_ref().map_or(0.0, |t| t.last_ms[2]);
            self.ms[slot % n].push(ms);
        }
        self.frame += 1;
        if slot >= n * self.rounds {
            for (name, ms) in self.names.iter().zip(&mut self.ms) {
                ms.sort_by(f32::total_cmp);
                let at = |q: usize| ms.get(ms.len() * q / 100).copied().unwrap_or(0.0);
                println!("[console] ab {name} main_ms p50={:.2} p10={:.2} p90={:.2}", at(50), at(10), at(90));
            }
            renderer.variant = None;
            return true;
        }
        renderer.variant = Some(self.frame / Self::FRAMES % n);
        false
    }
}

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
    bench_frames: Vec<FrameSample>,
    bench_csv: Option<PathBuf>,
    ab: Option<AbTest>,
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
            bench_csv: None,
            ab: None,
        }
    }

    /// Records one frame's timings while a `bench` is running (allocation reserved up front).
    /// `frame_dt` closes the previous frame, so it is stored in the previous sample.
    pub fn record_frame(&mut self, frame_dt: f32, step: f32, update: f32, render: f32, renderer: &Renderer) {
        if self.bench_left <= 0.0 {
            return;
        }
        if let Some(prev) = self.bench_frames.last_mut() {
            prev.frame = frame_dt * 1000.0;
            // The wait for the display closes a frame, after its sample was stored.
            prev.cpu.acquire = renderer.timings.acquire;
            self.bench_left -= frame_dt;
        }
        if self.bench_left <= 0.0 {
            self.report_bench();
            return;
        }
        self.bench_frames.push(FrameSample {
            frame: 0.0,
            step: step * 1000.0,
            update,
            render,
            cpu: renderer.timings,
            gpu: renderer.gpu_timer.as_ref().map_or([0.0; PASSES], |t| t.last_ms),
        });
    }

    fn report_bench(&mut self) {
        let frames = &mut self.bench_frames;
        if let Some(path) = self.bench_csv.take() {
            let mut out = format!("i,frame,step,update,render,acquire,encode,submit,present,{}\n", PASS_NAMES.join(","));
            for (i, f) in frames.iter().enumerate() {
                out += &format!("{i},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}", f.frame, f.step, f.update, f.render, f.cpu.acquire, f.cpu.encode, f.cpu.submit, f.cpu.present);
                f.gpu.iter().for_each(|g| out += &format!(",{g:.3}"));
                out.push('\n');
            }
            if let Err(e) = std::fs::write(&path, out) {
                println!("[console] cannot write {}: {e}", path.display());
            }
        }
        let n = frames.len().max(1) as f32;
        let mean = |get: &dyn Fn(&FrameSample) -> f32| frames.iter().map(get).sum::<f32>() / n;
        let avg = mean(&|f| f.frame).max(1e-6);
        let (update, wait) = (mean(&|f| f.update), mean(&|f| f.cpu.acquire));
        let submit = mean(&|f| f.render);
        // Mean change between neighbors: what the eye reads as judder.
        let jitter = |get: fn(&FrameSample) -> f32| {
            frames.windows(2).map(|w| (get(&w[1]) - get(&w[0])).abs()).sum::<f32>() / n
        };
        let (frame_jitter, step_jitter) = (jitter(|f| f.frame), jitter(|f| f.step));
        let gpu: [f32; PASSES] = std::array::from_fn(|p| mean(&|f| f.gpu[p]));
        frames.sort_by(|a, b| b.frame.total_cmp(&a.frame));
        let worst = (frames.len() / 100).max(1).min(frames.len());
        let low1 = frames[..worst].iter().map(|f| f.frame).sum::<f32>() / worst.max(1) as f32;
        let at = |q: f32| frames.get(((1.0 - q) * n) as usize).map_or(0.0, |f| f.frame);
        let p50 = at(0.5);
        println!(
            "[console] bench frames={} avg_fps={:.1} avg_frame_ms={avg:.3} p1_low_fps={:.1} cpu_update_ms={update:.3} cpu_render_submit_ms={submit:.3} swapchain_wait_ms={wait:.3}",
            frames.len(),
            1000.0 / avg,
            1000.0 / low1.max(1e-6),
        );
        println!(
            "[console] pacing p50_ms={p50:.2} p99_ms={:.2} p999_ms={:.2} max_ms={:.2} hitches={} frame_jitter_ms={frame_jitter:.2} step_jitter_ms={step_jitter:.2}",
            at(0.99),
            at(0.999),
            frames.first().map_or(0.0, |f| f.frame),
            frames.iter().filter(|f| f.frame > p50 * 2.0).count(),
        );
        if gpu.iter().any(|&g| g > 0.0) {
            print!("[console] gpu_ms total={:.2}", gpu.iter().sum::<f32>());
            PASS_NAMES.iter().zip(gpu).filter(|(_, g)| *g > 0.0).for_each(|(name, g)| print!(" {name}={g:.2}"));
            println!();
        }
        for f in frames.iter().take(5) {
            let c = f.cpu;
            println!(
                "[console] worst frame={:.1} update={:.1} render={:.1} (acquire={:.1} encode={:.1} submit={:.1} present={:.1}) outside={:.1}",
                f.frame, f.update, f.render, c.acquire, c.encode, c.submit, c.present, f.frame - f.update - f.render - c.acquire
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
        if let Some(ab) = &mut self.ab {
            if ab.step(renderer) {
                self.ab = None;
            }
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
                Some("lv2" | "refinery") => game.switch_map(MapId::Refinery),
                Some("jungle") => game.switch_map(MapId::Jungle),
                Some("antarctica" | "ice") => game.switch_map(MapId::Antarctica),
                Some("carrier" | "sea") => game.switch_map(MapId::Carrier),
                Some("fortress" | "island") => game.switch_map(MapId::Fortress),
                _ => println!("[console] usage: map earth|lv426|city|blackstorm|lv2|carrier|antarctica|jungle|fortress"),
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
                Some("command") => {
                    if !game.camera.is_command() {
                        game.toggle_command();
                    }
                }
                Some("tactical") => {
                    if game.camera.is_command() {
                        game.toggle_command();
                    }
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
            // Any moment of the assault on the island
            "seek" => game.assault.seek(num(1).unwrap_or(0.0), &mut game.flak),
            "abshaders" => {
                let Some(rounds) = num(1) else {
                    println!("[console] usage: abshaders ROUNDS DIR DIR..");
                    return false;
                };
                renderer.variants.clear();
                parts[2..].iter().for_each(|dir| renderer.add_shader_variant(dir));
                self.ab = Some(AbTest {
                    names: parts[2..].iter().map(|s| s.to_string()).collect(),
                    ms: vec![Vec::new(); parts.len() - 2],
                    frame: 0,
                    rounds: rounds as usize,
                });
                return true;
            }
            "volume" => {
                let v = num(1).unwrap_or(70.0).clamp(0.0, 100.0);
                game.menu.volume = (v / 10.0).round() as u8;
                game.menu.muted = v <= 0.0;
            }
            "soundcheck" => {
                let (peak, load) = game.sound.audio.meter();
                println!("[console] sound peak={peak:.3} mix_load={:.2}%", load * 100.0);
            }
            "dumpsounds" => {
                let Some(dir) = parts.get(1).map(std::path::Path::new) else {
                    println!("[console] usage: dumpsounds DIR");
                    return false;
                };
                let bank = bank::build();
                let shots = bank.shots.iter().zip(Sfx::ALL).map(|(v, s)| (format!("{s:?}"), v));
                let loops = bank.loops.iter().zip(Loop::ALL).map(|(v, l)| (format!("Loop{l:?}"), v));
                let result = std::fs::create_dir_all(dir)
                    .and_then(|_| shots.chain(loops).try_for_each(|(name, v)| write_wav(&dir.join(name + ".wav"), v)));
                match result {
                    Ok(()) => println!("[console] sounds written to {}", dir.display()),
                    Err(e) => println!("[console] cannot write sounds: {e}"),
                }
            }
            "omit" => {
                let bit = |name: &&str| SKIP_NAMES.iter().position(|n| n == name).map_or(0, |i| 1 << i);
                renderer.skip = parts[1..].iter().map(bit).fold(0, |a, b| a | b);
            }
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
            "dumpscene" => {
                // Cached shadow casters are only listed on the frame that redraws them.
                renderer.invalidate_static_shadows();
                let dir = PathBuf::from(parts.get(1).copied().unwrap_or("scene_dump"));
                renderer.dump_request = Some((dir, crate::game::models::build_all_meshes()));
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
                self.bench_csv = parts.get(2).map(PathBuf::from);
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
                Some("scientist") => game.player.outfit = Outfit::ScientistM,
                Some("scientist2") => game.player.outfit = Outfit::ScientistF,
                Some("worker") => game.player.outfit = Outfit::Worker,
                _ => println!("[console] usage: outfit marine|officer|scientist|scientist2|worker"),
            },
            "models" => match parts.get(1).copied() {
                Some("textured") => renderer.procedural_soldiers = false,
                Some("procedural") => renderer.procedural_soldiers = true,
                _ => println!("[console] usage: models textured|procedural"),
            },
            "tpose" => game.player.bind_pose = on(1),
            "inspect" => game.player.inspect_weapon = on(1),
            "sights" => game.input.right_down = on(1),
            "fire" => game.input.left_down = on(1),
            "key" => {
                if let Some(code) = parts.get(1).copied().and_then(key_code) {
                    game.input.handle_key(code, on(2));
                }
            }
            "look" => {
                game.camera.fps_yaw = num(1).unwrap_or(0.0);
                game.camera.fps_pitch = num(2).unwrap_or(0.0);
            }
            "aim" => {
                let zone = match parts.get(2).copied() {
                    Some("head") => Zone::Head,
                    Some("legs") => Zone::Legs,
                    _ => Zone::Torso,
                };
                if !game.aim_at(num(1).unwrap_or(0.0) as usize, zone) {
                    println!("[console] no such hostile");
                }
            }
            "yaw" => game.player.yaw = num(1).unwrap_or(0.0),
            "allies" => {
                let role = match parts.get(2).copied() {
                    Some("rifle") => Some(Role::Rifleman),
                    Some("smg") => Some(Role::Smg),
                    Some("gunner") => Some(Role::Gunner),
                    Some("medic") => Some(Role::Medic),
                    _ => None,
                };
                for _ in 0..num(1).unwrap_or(1.0) as u32 {
                    game.allies.spawn_near(role.unwrap_or(Role::ALL[game.allies.allies.len() % 4]), game.player.position, &game.world);
                }
            }
            "mouse" => {
                // Cursor in 0..1 of the screen, and which button is held.
                if let (Some(x), Some(y)) = (num(1), num(2)) {
                    let size = game.screen_size();
                    game.input.handle_cursor_moved(x * size.x, y * size.y);
                }
                let held = parts.get(3).copied();
                game.input.handle_mouse_button(MouseButton::Left, held == Some("left"));
                game.input.handle_mouse_button(MouseButton::Right, held == Some("right"));
            }
            "wound" => {
                game.allies.hurt(num(1).unwrap_or(0.0) as usize, 1e4);
            }
            "drone" => {
                game.spawn_drone(if parts.get(1).copied() == Some("missile") { DroneKind::Missile } else { DroneKind::Gun });
            }
            "shop" => game.shop.open = parts.get(1).copied() != Some("off"),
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

fn key_code(name: &str) -> Option<KeyCode> {
    Some(match name {
        "w" => KeyCode::KeyW,
        "a" => KeyCode::KeyA,
        "s" => KeyCode::KeyS,
        "d" => KeyCode::KeyD,
        "c" => KeyCode::KeyC,
        "v" => KeyCode::KeyV,
        "g" => KeyCode::KeyG,
        "h" => KeyCode::KeyH,
        "f" => KeyCode::KeyF,
        "m" => KeyCode::KeyM,
        "q" => KeyCode::KeyQ,
        "e" => KeyCode::KeyE,
        "x" => KeyCode::KeyX,
        "j" => KeyCode::KeyJ,
        "z" => KeyCode::KeyZ,
        "space" => KeyCode::Space,
        "shift" => KeyCode::ShiftLeft,
        "ctrl" => KeyCode::ControlLeft,
        _ => return None,
    })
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

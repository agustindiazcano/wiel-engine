//! Every sound of the game, synthesized at start-up. Nothing is loaded from disk.

use std::f32::consts::{PI, TAU};

use toaster_engine::audio::{Bank, RATE};

/// One-shot sounds, in bank order.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sfx {
    Pistol,
    Smg,
    Rifle,
    M249,
    Reload,
    HitFlesh,
    HitMetal,
    HitWall,
    Hurt,
    Dash,
    StepDirt,
    StepHard,
    ZombieIdle,
    ZombieAttack,
    ZombieDeath,
    XenoIdle,
    XenoAttack,
    XenoDeath,
    BeastIdle,
    BeastAttack,
    BeastDeath,
    MachineIdle,
    MachineAttack,
    MachineDeath,
    Boom,
    Thunder,
    Click,
    /// Motion tracker contact.
    Blip,
}

impl Sfx {
    pub const ALL: [Sfx; 28] = [
        Self::Pistol,
        Self::Smg,
        Self::Rifle,
        Self::M249,
        Self::Reload,
        Self::HitFlesh,
        Self::HitMetal,
        Self::HitWall,
        Self::Hurt,
        Self::Dash,
        Self::StepDirt,
        Self::StepHard,
        Self::ZombieIdle,
        Self::ZombieAttack,
        Self::ZombieDeath,
        Self::XenoIdle,
        Self::XenoAttack,
        Self::XenoDeath,
        Self::BeastIdle,
        Self::BeastAttack,
        Self::BeastDeath,
        Self::MachineIdle,
        Self::MachineAttack,
        Self::MachineDeath,
        Self::Boom,
        Self::Thunder,
        Self::Click,
        Self::Blip,
    ];
}

/// Continuous sounds, in bank order.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Loop {
    Wind,
    Hive,
    City,
    Storm,
    Siren,
    Engine,
    Flame,
}

impl Loop {
    pub const ALL: [Loop; 7] = [Self::Wind, Self::Hive, Self::City, Self::Storm, Self::Siren, Self::Engine, Self::Flame];
}

pub fn build() -> Bank {
    Bank { shots: Sfx::ALL.map(shot).into(), loops: Loop::ALL.map(looped).into() }
}

struct Noise(u32);

impl Noise {
    /// White noise, -1..1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// State variable filter (Simper). Stable while its cutoff moves.
#[derive(Default, Copy, Clone)]
struct Filter {
    a: f32,
    b: f32,
}

impl Filter {
    /// Returns (low, band, high). The band output has unit gain at the cutoff.
    fn step(&mut self, x: f32, cutoff: f32, q: f32) -> (f32, f32, f32) {
        let g = (PI * cutoff.clamp(10.0, RATE * 0.45) / RATE).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * (self.a + g * v3);
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1 * k, x - k * v1 - v2)
    }

    fn low(&mut self, x: f32, cutoff: f32) -> f32 {
        self.step(x, cutoff, 0.707).0
    }

    fn band(&mut self, x: f32, cutoff: f32, q: f32) -> f32 {
        self.step(x, cutoff, q).1
    }

    fn high(&mut self, x: f32, cutoff: f32) -> f32 {
        self.step(x, cutoff, 0.707).2
    }
}

/// Oscillator phase, 0..1.
#[derive(Default)]
struct Osc(f32);

impl Osc {
    fn step(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / RATE).fract();
        self.0
    }

    fn sine(&mut self, hz: f32) -> f32 {
        (self.step(hz) * TAU).sin()
    }

    fn saw(&mut self, hz: f32) -> f32 {
        self.step(hz) * 2.0 - 1.0
    }
}

fn render(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize).map(|i| f(i as f32 / RATE)).collect()
}

/// Exponential decay that starts at `at` and loses 63% every `life` seconds.
fn decay(t: f32, at: f32, life: f32) -> f32 {
    if t < at { 0.0 } else { (-(t - at) / life).exp() }
}

/// Straight line from `a` to `b` over 0..1.
fn slide(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k.clamp(0.0, 1.0)
}

/// Rises over `attack` and falls over the last `release` seconds of `len`.
fn swell(t: f32, len: f32, attack: f32, release: f32) -> f32 {
    (t / attack).min(1.0) * ((len - t) / release).clamp(0.0, 1.0)
}

/// Removes the offset, fades the last 5 ms and scales the peak to 0.9.
fn finish(mut v: Vec<f32>) -> Vec<f32> {
    let mut dc = Filter::default();
    v.iter_mut().for_each(|s| *s = dc.high(*s, 25.0));
    let fade = (0.005 * RATE) as usize;
    let len = v.len();
    for (i, s) in v[len - fade..].iter_mut().enumerate() {
        *s *= 1.0 - (i + 1) as f32 / fade as f32;
    }
    let peak = v.iter().fold(1e-6_f32, |m, s| m.max(s.abs()));
    v.iter_mut().for_each(|s| *s *= 0.9 / peak);
    v
}

/// Crossfades the end of `v` into its start, so it repeats without a seam, and levels its power.
fn seamless(mut v: Vec<f32>, fade_seconds: f32) -> Vec<f32> {
    let fade = (fade_seconds * RATE) as usize;
    let len = v.len() - fade;
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        // Equal power: both ends are uncorrelated.
        v[i] = v[i] * k.sqrt() + v[len + i] * (1.0 - k).sqrt();
    }
    v.truncate(len);
    let rms = (v.iter().map(|s| s * s).sum::<f32>() / len as f32).sqrt().max(1e-6);
    let peak = v.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let scale = (0.2 / rms).min(0.95 / peak);
    v.iter_mut().for_each(|s| *s *= scale);
    v
}

struct Gun {
    seed: u32,
    /// Lowest pitch of the muzzle thump.
    body: f32,
    /// Life of the blast, in seconds.
    blast: f32,
    /// Cutoff the blast starts from: higher is sharper.
    bright: f32,
    /// Level of the echo that comes back from the field.
    tail: f32,
    len: f32,
}

fn gun(g: Gun) -> Vec<f32> {
    let mut n = Noise(g.seed);
    let (mut crack, mut blast, mut rumble, mut bolt, mut echo) =
        (Filter::default(), Filter::default(), Filter::default(), Filter::default(), Filter::default());
    let mut thump = Osc::default();
    finish(render(g.len, |t| {
        let w = n.next();
        let snap = crack.high(w, 2200.0) * decay(t, 0.0, 0.006) * 1.6;
        let burst = blast.low(w, 350.0 + g.bright * decay(t, 0.0, g.blast * 0.6)) * decay(t, 0.0, g.blast) * 5.0;
        let low = rumble.low(w, 320.0) * decay(t, 0.0, g.blast * 2.2) * 2.4;
        let punch = thump.sine(g.body + 170.0 * decay(t, 0.0, 0.014)) * decay(t, 0.0, 0.040) * 0.7;
        let action = bolt.band(w, 3400.0, 6.0) * decay(t, 0.036, 0.008) * 0.5;
        // Reflections from the field, darker than the shot.
        let back = decay(t, 0.075, 0.07) + 0.6 * decay(t, 0.16, 0.12) + 0.35 * decay(t, 0.27, 0.16);
        let field = echo.low(w, 900.0) * back * g.tail;
        ((snap + burst + low + punch) * 1.5).tanh() + action + field
    }))
}

struct Voice {
    seed: u32,
    len: f32,
    /// Pitch at the start, middle and end.
    pitch: [f32; 3],
    /// Resonances of the throat in Hz.
    throat: [f32; 3],
    /// Share of breath in the source.
    breath: f32,
    /// Speed and depth of the growl.
    growl: (f32, f32),
    attack: f32,
    release: f32,
}

/// Creature voice: a rough pulse and breath through three resonances.
fn voice(v: Voice) -> Vec<f32> {
    let mut n = Noise(v.seed);
    let (mut cord, mut sub, mut beat) = (Osc::default(), Osc::default(), Osc::default());
    let mut throat = [Filter::default(); 3];
    let (mut wobble, mut air) = (Filter::default(), Filter::default());
    finish(render(v.len, |t| {
        let k = t / v.len;
        let w = n.next();
        let base = if k < 0.5 { slide(v.pitch[0], v.pitch[1], k * 2.0) } else { slide(v.pitch[1], v.pitch[2], k * 2.0 - 1.0) };
        // Slow random drift keeps the pitch from sounding electronic.
        let hz = base * (1.0 + wobble.low(w, 14.0) * 5.0).clamp(0.6, 1.6);
        let source = (cord.saw(hz) + 0.6 * sub.saw(hz * 0.5)) * (1.0 - v.breath) + air.high(w, 500.0) * v.breath * 1.4;
        let rough = 1.0 - v.growl.1 * (0.5 + 0.5 * beat.sine(v.growl.0 * (1.0 + 0.3 * (k * 9.0).sin())));
        // The mouth opens and closes once.
        let open = 0.85 + 0.35 * (k * PI).sin();
        let mut out = 0.0;
        for (i, f) in throat.iter_mut().enumerate() {
            out += f.band(source, v.throat[i] * open, 5.0) * [1.0, 0.7, 0.4][i];
        }
        (out * rough * 2.2).tanh() * swell(t, v.len, v.attack, v.release)
    }))
}

struct Servo {
    seed: u32,
    len: f32,
    pitch: [f32; 2],
    /// Level of the electric crackle.
    sparks: f32,
}

/// Machine voice: a detuned motor with metallic sidebands.
fn servo(s: Servo) -> Vec<f32> {
    let mut n = Noise(s.seed);
    let (mut a, mut b, mut ring) = (Osc::default(), Osc::default(), Osc::default());
    let (mut tone, mut spark) = (Filter::default(), Filter::default());
    let mut arc = 0.0_f32;
    finish(render(s.len, |t| {
        let k = t / s.len;
        let w = n.next();
        let hz = slide(s.pitch[0], s.pitch[1], k * (2.0 - k));
        let motor = (a.saw(hz) + b.saw(hz * 1.507)) * (0.6 + 0.4 * ring.sine(hz * 2.76));
        // Rare impulses that ring for a moment.
        arc = if w > 0.9985 { 1.0 } else { arc * 0.9985 };
        let crackle = spark.band(n.next(), 3200.0, 1.0) * arc * s.sparks;
        (tone.low(motor, 700.0 + hz * 3.0) * 0.8 + crackle * 1.5) * swell(t, s.len, 0.02, s.len * 0.45)
    }))
}

fn step(seed: u32, thud: f32, scrape_hz: f32, scrape: f32, click: f32) -> Vec<f32> {
    let mut n = Noise(seed);
    let (mut body, mut grit, mut heel) = (Osc::default(), Filter::default(), Filter::default());
    finish(render(0.2, |t| {
        let w = n.next();
        // Heel first, then the sole.
        let sole = decay(t, 0.0, 0.018) + 0.7 * decay(t, 0.055, 0.03);
        body.sine(thud) * decay(t, 0.0, 0.020) * 0.35
            + grit.band(w, scrape_hz, 0.8) * sole * scrape * 3.0
            + heel.high(w, 3000.0) * decay(t, 0.0, 0.003) * click
    }))
}

fn shot(sfx: Sfx) -> Vec<f32> {
    match sfx {
        Sfx::Pistol => gun(Gun { seed: 11, body: 95.0, blast: 0.030, bright: 5200.0, tail: 0.50, len: 0.60 }),
        Sfx::Smg => gun(Gun { seed: 23, body: 115.0, blast: 0.022, bright: 6200.0, tail: 0.32, len: 0.45 }),
        Sfx::Rifle => gun(Gun { seed: 37, body: 72.0, blast: 0.045, bright: 7000.0, tail: 0.75, len: 0.80 }),
        Sfx::M249 => gun(Gun { seed: 41, body: 58.0, blast: 0.052, bright: 5000.0, tail: 0.60, len: 0.70 }),
        Sfx::Reload => {
            let mut n = Noise(53);
            let (mut metal, mut slide_) = (Filter::default(), Filter::default());
            finish(render(0.85, |t| {
                let w = n.next();
                // Magazine out, magazine in, bolt back and forward.
                let clicks = 0.6 * decay(t, 0.02, 0.012) + decay(t, 0.42, 0.016) + 0.7 * decay(t, 0.66, 0.010) + decay(t, 0.75, 0.014);
                let drag = if (0.66..0.75).contains(&t) { 0.12 } else { 0.0 };
                metal.band(w, 2600.0, 4.0) * clicks + slide_.band(w, 1500.0, 1.5) * drag
            }))
        }
        Sfx::HitFlesh => {
            let mut n = Noise(61);
            let (mut wet, mut body) = (Filter::default(), Filter::default());
            finish(render(0.18, |t| {
                let w = n.next();
                body.low(w, 420.0) * decay(t, 0.0, 0.030) * 3.0 + wet.band(w, 1500.0 - 4500.0 * t, 2.5) * decay(t, 0.008, 0.035)
            }))
        }
        Sfx::HitMetal => {
            let mut n = Noise(67);
            let mut modes: [Osc; 5] = Default::default();
            let mut tick = Filter::default();
            finish(render(0.45, |t| {
                // Inharmonic partials, the higher ones die first.
                let ring: f32 = modes.iter_mut().zip([830.0, 1710.0, 2640.0, 3890.0, 5230.0]).enumerate()
                    .map(|(i, (o, hz))| o.sine(hz) * decay(t, 0.0, 0.13 / (1.0 + i as f32 * 0.6)) * 0.4)
                    .sum();
                ring + tick.high(n.next(), 2500.0) * decay(t, 0.0, 0.004)
            }))
        }
        Sfx::HitWall => {
            let mut n = Noise(71);
            let (mut chip, mut dust) = (Filter::default(), Filter::default());
            finish(render(0.28, |t| {
                let w = n.next();
                chip.band(w, 2100.0, 1.4) * decay(t, 0.0, 0.010) * 2.0 + dust.band(w, 900.0, 0.8) * decay(t, 0.012, 0.060) * 0.5
            }))
        }
        Sfx::Hurt => {
            let grunt = voice(Voice { seed: 73, len: 0.32, pitch: [150.0, 125.0, 90.0], throat: [560.0, 1050.0, 2500.0], breath: 0.25, growl: (31.0, 0.25), attack: 0.01, release: 0.2 });
            let mut thump = Osc::default();
            let mut i = 0;
            finish(render(0.32, |t| {
                i += 1;
                grunt[i - 1] + thump.sine(90.0 + 70.0 * decay(t, 0.0, 0.03)) * decay(t, 0.0, 0.05) * 0.6
            }))
        }
        Sfx::Dash => {
            let mut n = Noise(79);
            let mut air = Filter::default();
            finish(render(0.32, |t| air.band(n.next(), 500.0 + 1500.0 * (t / 0.32 * PI).sin(), 1.3) * (t / 0.32 * PI).sin()))
        }
        Sfx::StepDirt => step(83, 110.0, 850.0, 0.9, 0.05),
        Sfx::StepHard => step(89, 160.0, 1900.0, 0.7, 0.8),
        Sfx::ZombieIdle => voice(Voice { seed: 97, len: 1.4, pitch: [72.0, 84.0, 58.0], throat: [430.0, 880.0, 2100.0], breath: 0.30, growl: (21.0, 0.65), attack: 0.18, release: 0.6 }),
        Sfx::ZombieAttack => voice(Voice { seed: 101, len: 0.65, pitch: [115.0, 165.0, 95.0], throat: [620.0, 1250.0, 2500.0], breath: 0.35, growl: (33.0, 0.5), attack: 0.03, release: 0.25 }),
        Sfx::ZombieDeath => voice(Voice { seed: 103, len: 1.2, pitch: [140.0, 90.0, 45.0], throat: [560.0, 1000.0, 2300.0], breath: 0.40, growl: (19.0, 0.7), attack: 0.02, release: 0.8 }),
        Sfx::XenoIdle => voice(Voice { seed: 107, len: 1.1, pitch: [210.0, 260.0, 190.0], throat: [1900.0, 3600.0, 6400.0], breath: 0.90, growl: (38.0, 0.75), attack: 0.12, release: 0.6 }),
        Sfx::XenoAttack => voice(Voice { seed: 109, len: 0.7, pitch: [620.0, 1250.0, 800.0], throat: [1500.0, 3100.0, 5600.0], breath: 0.45, growl: (47.0, 0.45), attack: 0.02, release: 0.3 }),
        Sfx::XenoDeath => voice(Voice { seed: 113, len: 1.3, pitch: [1500.0, 900.0, 260.0], throat: [1700.0, 2900.0, 5200.0], breath: 0.50, growl: (29.0, 0.6), attack: 0.02, release: 0.8 }),
        Sfx::BeastIdle => voice(Voice { seed: 127, len: 1.5, pitch: [52.0, 64.0, 40.0], throat: [260.0, 620.0, 1300.0], breath: 0.25, growl: (15.0, 0.7), attack: 0.15, release: 0.7 }),
        Sfx::BeastAttack => voice(Voice { seed: 131, len: 1.0, pitch: [90.0, 150.0, 62.0], throat: [420.0, 900.0, 1900.0], breath: 0.30, growl: (27.0, 0.5), attack: 0.03, release: 0.45 }),
        Sfx::BeastDeath => voice(Voice { seed: 137, len: 1.7, pitch: [125.0, 75.0, 34.0], throat: [340.0, 760.0, 1600.0], breath: 0.35, growl: (14.0, 0.7), attack: 0.03, release: 1.1 }),
        Sfx::MachineIdle => servo(Servo { seed: 139, len: 0.7, pitch: [150.0, 205.0], sparks: 0.0 }),
        Sfx::MachineAttack => servo(Servo { seed: 149, len: 0.4, pitch: [190.0, 520.0], sparks: 0.4 }),
        Sfx::MachineDeath => servo(Servo { seed: 151, len: 1.3, pitch: [420.0, 32.0], sparks: 0.9 }),
        Sfx::Boom => {
            let mut n = Noise(157);
            let (mut blast, mut rumble, mut debris) = (Filter::default(), Filter::default(), Filter::default());
            let mut sub = Osc::default();
            finish(render(2.2, |t| {
                let w = n.next();
                let hit = blast.low(w, 200.0 + 3800.0 * decay(t, 0.0, 0.09)) * decay(t, 0.0, 0.20) * 6.0;
                let push = sub.sine(42.0 + 80.0 * decay(t, 0.0, 0.05)) * decay(t, 0.0, 0.18) * 0.7;
                let roll = rumble.low(w, 260.0) * decay(t, 0.05, 0.60) * 4.0;
                let fall = debris.band(n.next(), 1700.0, 1.0) * decay(t, 0.25, 0.35) * 0.14 * (0.5 + 0.5 * (t * 61.0).sin() * (t * 23.0).sin());
                ((hit + push + roll) * 1.2).tanh() + fall
            }))
        }
        Sfx::Thunder => {
            let mut n = Noise(163);
            let (mut tear, mut roll, mut deep) = (Filter::default(), Filter::default(), Filter::default());
            finish(render(4.2, |t| {
                let w = n.next();
                // The bolt tears the air, then the sound of its far end keeps arriving.
                let flicker = 0.5 + 0.5 * (t * 97.0).sin() * (t * 41.0).sin();
                let rip = tear.band(w, 1900.0, 0.6) * decay(t, 0.0, 0.11) * flicker * 2.2;
                let waves: f32 = [(0.03, 1.0), (0.45, 0.6), (0.95, 0.75), (1.7, 0.45), (2.5, 0.25)].iter().map(|&(at, g)| decay(t, at, 0.42) * ((t - at) / 0.05).clamp(0.0, 1.0) * g).sum();
                let body = roll.low(w, 260.0 + 1100.0 * decay(t, 0.0, 0.35)) * waves * 2.6;
                let sub = deep.low(w, 90.0) * waves * 2.5;
                (rip + body + sub).tanh() * swell(t, 4.2, 0.002, 1.2)
            }))
        }
        Sfx::Click => {
            let mut o = Osc::default();
            finish(render(0.05, |t| o.sine(1150.0) * decay(t, 0.0, 0.009)))
        }
        Sfx::Blip => {
            let (mut o, mut high) = (Osc::default(), Osc::default());
            finish(render(0.14, |t| (o.sine(1480.0) + 0.3 * high.sine(2960.0)) * swell(t, 0.14, 0.004, 0.09)))
        }
    }
}

fn looped(l: Loop) -> Vec<f32> {
    match l {
        Loop::Wind => {
            let mut n = Noise(211);
            let (mut body, mut whistle) = (Filter::default(), Filter::default());
            seamless(render(9.0, |t| {
                let w = n.next();
                let gust = 0.6 + 0.25 * (t * TAU / 8.0).sin() + 0.15 * (t * TAU * 3.0 / 8.0).sin();
                body.low(w, 180.0 + 260.0 * gust) * gust * 2.0 + whistle.band(w, 620.0 + 260.0 * gust, 9.0) * gust * gust * 0.22
            }), 1.0)
        }
        Loop::Hive => {
            let mut n = Noise(223);
            let mut hum: [Osc; 4] = Default::default();
            let (mut breath, mut drip) = (Filter::default(), Filter::default());
            let (mut ring, mut pitch) = (0.0_f32, 900.0_f32);
            seamless(render(11.0, |t| {
                let w = n.next();
                let slow = 0.5 + 0.5 * (t * TAU / 5.0).sin();
                let drone = hum[0].sine(43.0) + 0.7 * hum[1].sine(57.5) * slow + 0.35 * hum[2].sine(86.6) * (1.0 - slow);
                // Wet clicks at random moments and pitches.
                if w > 0.99996 {
                    ring = 1.0;
                    pitch = 700.0 + 900.0 * n.next().abs();
                }
                ring *= 0.9992;
                drone * 0.12 + hum[3].saw(86.0) * 0.05 * slow + breath.band(w, 330.0 + 260.0 * slow, 1.5) * (0.4 + slow) * 1.6 + drip.band(w, pitch, 14.0) * ring * 1.2
            }), 1.0)
        }
        Loop::City => {
            let mut n = Noise(227);
            let mut mains: [Osc; 3] = Default::default();
            let (mut traffic, mut air) = (Filter::default(), Filter::default());
            seamless(render(10.0, |t| {
                let w = n.next();
                let pass = 0.7 + 0.3 * (t * TAU / 9.0).sin();
                // Neon transformers over distant traffic.
                let neon = (mains[0].sine(100.0) + 0.5 * mains[1].sine(200.0) + 0.3 * mains[2].sine(300.0)) * 0.07;
                traffic.low(w, 260.0) * pass * 2.0 + air.band(w, 800.0, 0.7) * 0.35 + neon
            }), 1.0)
        }
        Loop::Storm => {
            let mut n = Noise(229);
            let (mut body, mut howl, mut rain) = (Filter::default(), Filter::default(), Filter::default());
            seamless(render(9.0, |t| {
                let w = n.next();
                let gust = 0.65 + 0.25 * (t * TAU / 4.0).sin() + 0.10 * (t * TAU * 5.0 / 8.0).sin();
                body.low(w, 240.0 + 420.0 * gust) * gust * 2.0 + howl.band(w, 420.0 + 380.0 * gust, 8.0) * gust * 0.4 + rain.high(w, 3500.0) * 0.05
            }), 1.0)
        }
        Loop::Siren => {
            let mut o = Osc::default();
            let mut horn = Filter::default();
            // One wail per second: the loop holds four, and the fade hides the phase jump.
            seamless(render(4.05, |t| {
                let wail = 0.5 - 0.5 * (t * TAU).cos();
                horn.band((o.sine(620.0 + 620.0 * wail) * 2.0).tanh(), 1100.0, 1.2)
            }), 0.05)
        }
        Loop::Engine => {
            let mut n = Noise(233);
            let (mut roar, mut hiss) = (Filter::default(), Filter::default());
            let (mut whine, mut upper, mut blade) = (Osc::default(), Osc::default(), Osc::default());
            seamless(render(4.5, |_| {
                let w = n.next();
                let chop = 0.75 + 0.25 * blade.sine(18.0);
                (roar.low(w, 320.0) * 3.0 + hiss.band(w, 2400.0, 0.8) * 0.18) * chop + whine.sine(870.0) * 0.05 + upper.sine(1312.0) * 0.03
            }), 0.5)
        }
        Loop::Flame => {
            let mut n = Noise(239);
            let (mut roar, mut jet, mut crackle) = (Filter::default(), Filter::default(), Filter::default());
            let mut pop = 0.0_f32;
            seamless(render(3.4, |t| {
                let w = n.next();
                pop = if w > 0.9996 { 1.0 } else { pop * 0.997 };
                let flutter = 0.8 + 0.2 * (t * TAU * 11.0).sin() * (t * TAU * 7.0).sin();
                roar.low(w, 520.0) * flutter * 2.0 + jet.band(w, 1700.0, 0.7) * 0.30 + crackle.high(n.next(), 2000.0) * pop * 0.35
            }), 0.4)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shots_are_audible_clean_and_end_in_silence() {
        for sfx in Sfx::ALL {
            let v = shot(sfx);
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 0.901), "{sfx:?}");
            let rms = (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
            assert!(rms > 0.02, "{sfx:?} rms {rms}");
            assert!(v.last().unwrap().abs() < 1e-3, "{sfx:?} ends with a click");
            assert_eq!(Sfx::ALL[sfx as usize], sfx);
        }
    }

    #[test]
    fn loops_have_no_seam_and_no_quiet_sound() {
        for l in Loop::ALL {
            let v = looped(l);
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 0.951), "{l:?}");
            let largest = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0_f32, f32::max);
            assert!((v[0] - v[v.len() - 1]).abs() <= largest, "{l:?} clicks when it repeats");
            let rms = (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
            assert!(rms > 0.08, "{l:?} rms {rms}");
            assert_eq!(Loop::ALL[l as usize], l);
        }
    }
}

//! Software mixer and sound output. The game thread only sends events; a driver thread mixes them.
//! Without a sound device, or outside Windows, everything still works in silence.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

/// Sample rate of the sounds in the bank. The output device may use another one.
pub const RATE: f32 = 48_000.0;
/// Voices reserved for each bus, 32 in total. A crowded bus replaces its own quietest voice, so a
/// firefight never silences footsteps or creatures.
pub const BUS_VOICES: [usize; 5] = [12, 6, 5, 6, 3];
pub const MAX_LOOPS: usize = 8;
const QUEUE: usize = 256;
/// The limiter keeps the sum of all voices under this level.
const CEILING: f32 = 0.95;

/// Mono samples at `RATE`. Loops play end to start without a seam.
pub struct Bank {
    pub shots: Vec<Vec<f32>>,
    pub loops: Vec<Vec<f32>>,
}

/// One sound to start.
#[derive(Copy, Clone, Debug)]
pub struct Play {
    /// Index into `Bank::shots`.
    pub sound: usize,
    pub bus: usize,
    /// Left and right.
    pub gain: [f32; 2],
    pub pitch: f32,
    /// Low-pass cutoff in Hz: distant sounds lose their highs.
    pub cutoff: f32,
    /// Seconds before the sound starts.
    pub delay: f32,
}

/// Values the game changes at any time and the mixer follows smoothly.
struct Controls {
    volume: AtomicU32,
    /// Left gain, right gain and pitch of each loop.
    loops: [[AtomicU32; 3]; MAX_LOOPS],
    peak: AtomicU32,
    /// Share of real time spent mixing.
    load: AtomicU32,
}

fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

fn store(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed);
}

/// Game side of the mixer.
pub struct Audio {
    events: SyncSender<Play>,
    controls: Arc<Controls>,
    /// Taken by `start`.
    mixer: Option<Mixer>,
}

impl Audio {
    pub fn new() -> Self {
        let (events, queue) = sync_channel(QUEUE);
        let controls = Arc::new(Controls {
            volume: AtomicU32::new(1.0_f32.to_bits()),
            loops: std::array::from_fn(|_| [0.0_f32, 0.0, 1.0].map(|v| AtomicU32::new(v.to_bits()))),
            peak: AtomicU32::new(0),
            load: AtomicU32::new(0),
        });
        let mixer = Mixer::new(queue, controls.clone());
        Self { events, controls, mixer: Some(mixer) }
    }

    /// Builds the bank and opens the default output on a background thread.
    pub fn start(&mut self, bank: fn() -> Bank) {
        let Some(mut mixer) = self.mixer.take() else { return };
        let run = move || {
            mixer.bank = bank();
            output::run(Arc::new(Mutex::new(mixer)));
        };
        if let Err(e) = std::thread::Builder::new().name("audio".into()).spawn(run) {
            println!("[audio] no sound: {e}");
        }
    }

    /// Starts a sound. It is dropped when the queue is full: late sounds are worse than missing ones.
    pub fn play(&self, play: Play) {
        let _ = self.events.try_send(play);
    }

    pub fn set_volume(&self, volume: f32) {
        store(&self.controls.volume, volume);
    }

    pub fn set_loop(&self, index: usize, gain: [f32; 2], pitch: f32) {
        for (a, v) in self.controls.loops[index].iter().zip([gain[0], gain[1], pitch]) {
            store(a, v);
        }
    }

    /// Highest output level since the last call, and the share of real time spent mixing.
    pub fn meter(&self) -> (f32, f32) {
        (f32::from_bits(self.controls.peak.swap(0, Relaxed)), load(&self.controls.load))
    }
}

#[derive(Copy, Clone)]
struct Voice {
    play: Play,
    /// Position in samples. Negative while the delay runs.
    at: f64,
    low: f32,
    active: bool,
}

struct LoopVoice {
    at: f64,
    gain: [f32; 2],
}

struct Mixer {
    bank: Bank,
    queue: Receiver<Play>,
    controls: Arc<Controls>,
    voices: Vec<Voice>,
    loops: [LoopVoice; MAX_LOOPS],
    volume: f32,
    envelope: f32,
}

/// Linear interpolation between neighboring samples.
fn sample(data: &[f32], at: f64, next: usize) -> f32 {
    let i = at as usize;
    let f = (at - i as f64) as f32;
    data[i] + (data[next] - data[i]) * f
}

impl Mixer {
    fn new(queue: Receiver<Play>, controls: Arc<Controls>) -> Self {
        let idle = Play { sound: 0, bus: 0, gain: [0.0; 2], pitch: 1.0, cutoff: RATE, delay: 0.0 };
        Self {
            bank: Bank { shots: Vec::new(), loops: Vec::new() },
            queue,
            controls,
            voices: vec![Voice { play: idle, at: 0.0, low: 0.0, active: false }; BUS_VOICES.iter().sum()],
            loops: std::array::from_fn(|_| LoopVoice { at: 0.0, gain: [0.0; 2] }),
            volume: 0.0,
            envelope: 0.0,
        }
    }

    fn begin(&mut self, play: Play) {
        if play.sound >= self.bank.shots.len() {
            return;
        }
        let first: usize = BUS_VOICES[..play.bus].iter().sum();
        let level = |v: &Voice| if v.active { v.play.gain[0] + v.play.gain[1] } else { -1.0 };
        let bus = &mut self.voices[first..first + BUS_VOICES[play.bus]];
        let Some(slot) = bus.iter_mut().min_by(|a, b| level(a).total_cmp(&level(b))) else { return };
        if slot.active && level(slot) > play.gain[0] + play.gain[1] {
            return;
        }
        *slot = Voice { play, at: -f64::from(play.delay * RATE), low: 0.0, active: true };
    }

    /// Fills interleaved output. Never allocates.
    fn fill(&mut self, out: &mut [f32], channels: usize, rate: f32) {
        while let Ok(play) = self.queue.try_recv() {
            self.begin(play);
        }
        let step = f64::from(RATE / rate);
        let follow = 1.0 - (-1.0 / (0.08 * rate)).exp();
        let release = (-1.0 / (0.25 * rate)).exp();
        let volume = load(&self.controls.volume);
        if volume <= 0.0 && self.volume < 1e-4 {
            // Muted: forget what was playing instead of mixing it.
            self.voices.iter_mut().for_each(|v| v.active = false);
            return out.fill(0.0);
        }
        let targets: [[f32; 3]; MAX_LOOPS] = std::array::from_fn(|i| std::array::from_fn(|k| load(&self.controls.loops[i][k])));
        let mut peak = 0.0_f32;
        for frame in out.chunks_mut(channels) {
            let mut mix = [0.0_f32; 2];
            for v in self.voices.iter_mut().filter(|v| v.active) {
                if v.at >= 0.0 {
                    let data = &self.bank.shots[v.play.sound];
                    let next = v.at as usize + 1;
                    if next >= data.len() {
                        v.active = false;
                        continue;
                    }
                    // One-pole low-pass, cheap approximation of its coefficient.
                    let w = std::f32::consts::TAU * v.play.cutoff / rate;
                    v.low += (sample(data, v.at, next) - v.low) * (w / (1.0 + w));
                    mix[0] += v.low * v.play.gain[0];
                    mix[1] += v.low * v.play.gain[1];
                    v.at += step * f64::from(v.play.pitch);
                } else {
                    v.at += step;
                }
            }
            for ((l, data), target) in self.loops.iter_mut().zip(&self.bank.loops).zip(&targets) {
                for side in 0..2 {
                    l.gain[side] += (target[side] - l.gain[side]) * follow;
                }
                if l.gain[0] + l.gain[1] < 1e-4 {
                    continue;
                }
                let s = sample(data, l.at, (l.at as usize + 1) % data.len());
                mix[0] += s * l.gain[0];
                mix[1] += s * l.gain[1];
                l.at = (l.at + step * f64::from(target[2])) % data.len() as f64;
            }
            self.volume += (volume - self.volume) * follow;
            // Peak limiter: turns the whole mix down instead of clipping it.
            let loudest = mix[0].abs().max(mix[1].abs());
            self.envelope = loudest.max(self.envelope * release);
            let gain = self.volume * CEILING / self.envelope.max(CEILING);
            let [left, right] = mix.map(|s| s * gain);
            peak = peak.max(left.abs()).max(right.abs());
            match frame {
                [mono] => *mono = (left + right) * 0.5,
                [l, r, rest @ ..] => {
                    (*l, *r) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
        store(&self.controls.peak, peak.max(load(&self.controls.peak)));
    }
}

#[cfg(windows)]
mod output {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::ErrorKind;

    /// Plays on the default device and reopens it after it is lost.
    pub fn run(mixer: Arc<Mutex<Mixer>>) {
        let mut reported = false;
        loop {
            let (lost, wait) = sync_channel(1);
            match open(&mixer, lost) {
                Ok(_stream) => {
                    reported = false;
                    let _ = wait.recv();
                }
                Err(e) if !reported => {
                    reported = true;
                    println!("[audio] no sound: {e}");
                }
                Err(_) => {}
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }

    fn open(mixer: &Arc<Mutex<Mixer>>, lost: SyncSender<()>) -> Result<cpal::Stream, cpal::Error> {
        let device = cpal::default_host().default_output_device().ok_or(ErrorKind::DeviceNotAvailable)?;
        let config: cpal::StreamConfig = device.default_output_config()?.into();
        let (channels, rate) = (config.channels as usize, config.sample_rate as f32);
        println!("[audio] {rate} Hz, {channels} channels");
        let mixer = mixer.clone();
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let start = std::time::Instant::now();
                // Only one stream exists at a time, so the lock is never contended.
                let Ok(mut mixer) = mixer.lock() else { return out.fill(0.0) };
                mixer.fill(out, channels, rate);
                let budget = (out.len() / channels) as f32 / rate;
                store(&mixer.controls.load, start.elapsed().as_secs_f32() / budget.max(1e-6));
            },
            move |e: cpal::Error| {
                if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
                    let _ = lost.try_send(());
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }
}

#[cfg(not(windows))]
mod output {
    use super::*;

    pub fn run(_mixer: Arc<Mutex<Mixer>>) {}
}

/// Writes mono samples as a 16-bit WAV file.
pub fn write_wav(path: &std::path::Path, samples: &[f32]) -> std::io::Result<()> {
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1_u16.to_le_bytes()); // mono
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    samples.iter().for_each(|s| out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    std::fs::write(path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer() -> (Audio, Mixer) {
        let mut audio = Audio::new();
        let mut mixer = audio.mixer.take().unwrap();
        mixer.bank = Bank { shots: vec![vec![0.8; 4800]], loops: vec![vec![0.5; 4800]] };
        mixer.volume = 1.0;
        (audio, mixer)
    }

    fn shot(bus: usize, gain: [f32; 2]) -> Play {
        Play { sound: 0, bus, gain, pitch: 1.0, cutoff: RATE, delay: 0.0 }
    }

    fn render(m: &mut Mixer, frames: usize) -> Vec<f32> {
        let mut out = vec![1.0; frames * 2];
        m.fill(&mut out, 2, RATE);
        out
    }

    #[test]
    fn nothing_queued_is_silence() {
        let (_audio, mut m) = mixer();
        assert!(render(&mut m, 256).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_sound_plays_on_its_side_and_ends() {
        let (audio, mut m) = mixer();
        audio.play(shot(0, [0.5, 0.0]));
        let out = render(&mut m, 4800);
        assert!(out[2000] > 0.3 && out[2001] == 0.0);
        assert!(m.voices.iter().all(|v| !v.active));
    }

    #[test]
    fn delay_holds_a_sound_back() {
        let (audio, mut m) = mixer();
        audio.play(Play { delay: 0.01, ..shot(0, [0.5; 2]) });
        let out = render(&mut m, 960);
        assert!(out[..900].iter().all(|s| *s == 0.0) && out[1500] > 0.3);
    }

    #[test]
    fn a_crowded_bus_keeps_the_loudest_and_leaves_others_alone() {
        let (audio, mut m) = mixer();
        audio.play(shot(2, [0.1; 2]));
        (0..40).for_each(|i| audio.play(shot(0, [i as f32 * 0.01; 2])));
        render(&mut m, 16);
        assert_eq!(m.voices.iter().filter(|v| v.active).count(), BUS_VOICES[0] + 1);
        assert!(m.voices[..BUS_VOICES[0]].iter().all(|v| v.play.gain[0] > 0.27));
    }

    #[test]
    fn a_loud_mix_is_limited() {
        let (audio, mut m) = mixer();
        (0..12).for_each(|_| audio.play(shot(0, [1.0; 2])));
        assert!(render(&mut m, 4000).iter().all(|s| s.abs() <= CEILING + 1e-4));
    }

    #[test]
    fn mute_drops_sounds_instead_of_postponing_them() {
        let (audio, mut m) = mixer();
        audio.set_volume(0.0);
        render(&mut m, 48_000);
        audio.play(shot(0, [0.5; 2]));
        assert!(render(&mut m, 256).iter().all(|s| *s == 0.0));
        audio.set_volume(1.0);
        assert!(render(&mut m, 4800).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn loops_fade_in_and_never_stop() {
        let (audio, mut m) = mixer();
        audio.set_loop(0, [0.5, 0.5], 1.0);
        let out = render(&mut m, 48_000);
        assert!(out[0] < 0.01 && *out.last().unwrap() > 0.2);
    }
}

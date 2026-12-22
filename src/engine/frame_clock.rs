//! Steady simulation step.
//!
//! The time between two CPU frames is noisy: the driver queues frames and releases them in bursts
//! (1 ms, then 25 ms) while the display shows them evenly. Moving the world by that raw time makes
//! smooth frames look like stutter (A. Ladavac, "The Elusive Frame Timing", GDC 2018). This clock
//! steps by the recent average and pays back any drift slowly, so game time still follows real time.

const WINDOW: usize = 16;
/// Longer gaps are pauses (window drag, breakpoint), not frames: they are dropped, not replayed.
const PAUSE: f32 = 0.25;
/// Share of the drift corrected per frame.
const PAYBACK: f32 = 0.05;

pub struct FrameClock {
    recent: [f32; WINDOW],
    len: usize,
    next: usize,
    /// Real time minus the time already handed out.
    drift: f32,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self { recent: [0.0; WINDOW], len: 0, next: 0, drift: 0.0 }
    }
}

impl FrameClock {
    /// Takes the raw duration of the last frame and returns the step to simulate, in seconds.
    pub fn step(&mut self, raw: f32) -> f32 {
        if raw > PAUSE {
            *self = Self::default();
            return 1.0 / 60.0;
        }
        self.recent[self.next] = raw;
        self.next = (self.next + 1) % WINDOW;
        self.len = (self.len + 1).min(WINDOW);
        let average = self.recent[..self.len].iter().sum::<f32>() / self.len as f32;
        let step = (average + self.drift * PAYBACK).max(average * 0.5);
        self.drift += raw - step;
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spread(steps: &[f32]) -> f32 {
        steps.iter().fold(0.0_f32, |m, s| m.max(*s)) - steps.iter().fold(1.0_f32, |m, s| m.min(*s))
    }

    #[test]
    fn bursts_become_even_steps_without_losing_time() {
        let mut clock = FrameClock::default();
        let raw: Vec<f32> = (0..600).map(|i| if i % 2 == 0 { 0.001 } else { 0.031 }).collect();
        let steps: Vec<f32> = raw.iter().map(|&r| clock.step(r)).collect();
        assert!(spread(&steps[60..]) < 0.002, "spread {}", spread(&steps[60..]));
        assert!((raw.iter().sum::<f32>() - steps.iter().sum::<f32>()).abs() < 0.02);
    }

    #[test]
    fn follows_a_real_change_of_frame_rate() {
        let mut clock = FrameClock::default();
        (0..100).for_each(|_| { clock.step(1.0 / 60.0); });
        let last = (0..100).map(|_| clock.step(1.0 / 30.0)).last().unwrap();
        assert!((last - 1.0 / 30.0).abs() < 0.001, "{last}");
    }

    #[test]
    fn pauses_are_not_replayed() {
        let mut clock = FrameClock::default();
        (0..50).for_each(|_| { clock.step(0.016); });
        assert!(clock.step(3.0) < 0.02);
        assert!(clock.step(0.016) < 0.02);
    }
}

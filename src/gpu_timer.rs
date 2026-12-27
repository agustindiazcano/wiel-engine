//! Optional GPU time per render pass (`--gpu-timing`), read back a few frames late without stalling.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// The last five belong to the advanced renderer.
pub const PASS_NAMES: [&str; 12] = ["static_shadow", "shadow", "main", "bright", "blur_h", "blur_v", "composite", "depth", "occlusion", "shafts", "resolve", "bloom"];
pub const PASSES: usize = PASS_NAMES.len();
/// Resolve offsets must be 256-byte aligned, so every pass gets its own slot.
const SLOT: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
const RING: usize = 4;

const FREE: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    used: [bool; PASSES],
}

pub struct GpuTimer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    ring: Vec<Readback>,
    /// Ring entry receiving this frame's queries, if one was free.
    current: Option<usize>,
    ms_per_tick: f64,
    /// Latest finished frame, in milliseconds per pass.
    pub last_ms: [f32; PASSES],
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: SLOT * PASSES as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("pass_timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: PASSES as u32 * 2,
            }),
            resolve: buffer("timestamp_resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            ring: (0..RING)
                .map(|_| Readback {
                    buffer: buffer("timestamp_readback", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                    state: Arc::new(AtomicU8::new(FREE)),
                    used: [false; PASSES],
                })
                .collect(),
            current: None,
            ms_per_tick: queue.get_timestamp_period() as f64 * 1e-6,
            last_ms: [0.0; PASSES],
        }
    }

    /// Collects finished readbacks and marks the passes this frame will record.
    pub fn begin(&mut self, used: [bool; PASSES]) {
        for r in &mut self.ring {
            if r.state.load(Ordering::Acquire) != READY {
                continue;
            }
            {
                let data = r.buffer.slice(..).get_mapped_range();
                for (p, ms) in self.last_ms.iter_mut().enumerate() {
                    let at = p * SLOT as usize;
                    let t: [u64; 2] = bytemuck::pod_read_unaligned(&data[at..at + 16]);
                    *ms = if r.used[p] { (t[1].saturating_sub(t[0]) as f64 * self.ms_per_tick) as f32 } else { 0.0 };
                }
            }
            r.buffer.unmap();
            r.state.store(FREE, Ordering::Release);
        }
        self.current = self.ring.iter().position(|r| r.state.load(Ordering::Acquire) == FREE);
        if let Some(i) = self.current {
            self.ring[i].used = used;
        }
    }

    pub fn writes(&self, pass: usize) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.span(pass, true, true)
    }

    /// For several render passes measured as one: `first` starts the time and `last` ends it.
    pub fn span(&self, pass: usize, first: bool, last: bool) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.current.filter(|_| first || last)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: first.then_some(pass as u32 * 2),
            end_of_pass_write_index: last.then_some(pass as u32 * 2 + 1),
        })
    }

    /// GPU time of the latest finished frame.
    pub fn total_ms(&self) -> f32 {
        self.last_ms.iter().sum()
    }

    /// Grouped per-stage GPU time: `(shadow, occlusion, main, volumetric, post)` in milliseconds.
    pub fn breakdown(&self) -> (f32, f32, f32, f32, f32) {
        let m = &self.last_ms;
        let shadow = m[0] + m[1];
        let occlusion = m[7] + m[8];
        let main = m[2];
        let volumetric = m[9];
        let post = m[3] + m[4] + m[5] + m[6] + m[10] + m[11];
        (shadow, occlusion, main, volumetric, post)
    }

    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(i) = self.current else { return };
        for p in (0..PASSES).filter(|&p| self.ring[i].used[p]) {
            let q = p as u32 * 2;
            encoder.resolve_query_set(&self.set, q..q + 2, &self.resolve, p as u64 * SLOT);
        }
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.ring[i].buffer, 0, SLOT * PASSES as u64);
    }

    /// Call after the submit that contains `resolve`.
    pub fn end(&mut self) {
        let Some(i) = self.current.take() else { return };
        let r = &self.ring[i];
        r.state.store(PENDING, Ordering::Release);
        let state = r.state.clone();
        r.buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
            state.store(if res.is_ok() { READY } else { FREE }, Ordering::Release);
        });
    }
}

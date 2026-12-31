//! Zero-dependency, zero-allocation persistent thread pool for parallel C17 SIMD range kernels.
//! Eliminates Windows `CreateThread` overhead (~2 ms/frame with `std::thread::scope`) down to
//! a few microseconds per dispatch while preserving bit-for-bit determinism.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

struct Job {
    gen: u64,
    active_workers: usize,
    total: usize,
    chunk: usize,
    func: fn(*const (), usize, usize),
    ctx: usize,
}

struct Shared {
    state: Mutex<Job>,
    wake: Condvar,
    remaining: AtomicUsize,
}

struct Pool {
    shared: &'static Shared,
    max_workers: usize,
}

static POOL: OnceLock<Pool> = OnceLock::new();
// One published context and one completion counter. A competing caller must
// never overwrite either while workers still borrow the previous context.
static DISPATCH: Mutex<()> = Mutex::new(());

fn pool() -> &'static Pool {
    POOL.get_or_init(|| {
        let max_workers = crate::default_threads().saturating_sub(1).max(1);
        let shared: &'static Shared = Box::leak(Box::new(Shared {
            state: Mutex::new(Job {
                gen: 0,
                active_workers: 0,
                total: 0,
                chunk: 0,
                func: |_, _, _| {},
                ctx: 0,
            }),
            wake: Condvar::new(),
            remaining: AtomicUsize::new(0),
        }));
        for wid in 0..max_workers {
            let _ = std::thread::Builder::new()
                .name(format!("wiel-phys-{wid}"))
                .spawn(move || worker_loop(shared, wid));
        }
        Pool { shared, max_workers }
    })
}

fn worker_loop(shared: &'static Shared, wid: usize) {
    let mut seen_gen = 0u64;
    loop {
        let (active, total, chunk, func, ctx) = {
            let mut guard = shared.state.lock().unwrap();
            while guard.gen == seen_gen {
                guard = shared.wake.wait(guard).unwrap();
            }
            seen_gen = guard.gen;
            (guard.active_workers, guard.total, guard.chunk, guard.func, guard.ctx)
        };
        if wid < active {
            let from = (wid + 1) * chunk;
            if from < total {
                let to = (from + chunk).min(total);
                func(ctx as *const (), from, to);
            }
            shared.remaining.fetch_sub(1, Ordering::Release);
        }
    }
}

/// Runs `func(ctx, from, to)` across up to `threads` threads (including the caller), with chunks
/// aligned to `align` (power of two, e.g. `1` or `8`). Zero heap allocations per call.
pub(crate) fn run_parallel<T: Sync>(
    threads: usize,
    total: usize,
    align: usize,
    ctx: &T,
    func: fn(*const (), usize, usize),
) {
    let threads = threads.max(1);
    if threads <= 1 || total == 0 {
        func(ctx as *const T as *const (), 0, total);
        return;
    }
    let p = pool();
    let use_threads = threads.min(p.max_workers + 1);
    let align_mask = align.saturating_sub(1);
    let raw_chunk = (total + use_threads - 1) / use_threads;
    let chunk = (raw_chunk + align_mask) & !align_mask;
    if chunk >= total {
        func(ctx as *const T as *const (), 0, total);
        return;
    }
    // Hold ownership through the last worker's release. Running on the caller
    // also handles nested dispatch without waiting for the parent job.
    let Ok(_owner) = DISPATCH.try_lock() else {
        func(ctx as *const T as *const (), 0, total);
        return;
    };
    let active_workers = ((total - 1) / chunk).min(use_threads - 1);
    p.shared.remaining.store(active_workers, Ordering::Release);
    {
        let mut guard = p.shared.state.lock().unwrap();
        guard.active_workers = active_workers;
        guard.total = total;
        guard.chunk = chunk;
        guard.func = func;
        guard.ctx = ctx as *const T as usize;
        guard.gen = guard.gen.wrapping_add(1);
    }
    p.shared.wake.notify_all();
    // Caller processes chunk 0 immediately.
    func(ctx as *const T as *const (), 0, chunk.min(total));
    // Short spin-wait until workers finish (microseconds).
    while p.shared.remaining.load(Ordering::Acquire) != 0 {
        std::hint::spin_loop();
    }
}

#[cfg(test)]
#[test]
fn busy_dispatch_runs_the_whole_range_on_the_caller() {
    thread_local!(static RANGE: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) });
    let _owner = DISPATCH.lock().unwrap();
    run_parallel(4, 513, 8, &(), |_, from, to| {
        RANGE.set(Some((from, to)));
    });
    assert_eq!(RANGE.take(), Some((0, 513)));
}

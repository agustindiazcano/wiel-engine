//! Mesh building and preparation: procedural builders, glTF import, terrain grids and automatic
//! detail levels.

pub mod builder;
pub mod compact;
pub mod flat;
pub mod gltf;
pub mod grid;
pub mod normals;
pub mod optimize;
pub mod plate;
// Also built for tests, which compare it with `meshopt`.
#[cfg(any(target_arch = "wasm32", test))]
mod simplify_web;

pub use compact::{compact_exact_static_vertices, CompactError, ExactCompaction};
pub use optimize::{optimize, Chunk, Lod, MeshKind, MeshTraits, OptimizedMesh, MAX_LODS};

/// Runs `build` for every id below `count`, spread over all cores, and returns the results in order.
pub fn build_parallel<T: Send + Sync>(count: usize, build: impl Fn(usize) -> T + Sync) -> Vec<T> {
    // Browsers have no threads to give.
    if cfg!(target_arch = "wasm32") {
        return (0..count).map(build).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::OnceLock<T>> = (0..count).map(|_| std::sync::OnceLock::new()).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let id = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(slot) = slots.get(id) else { break };
                let _ = slot.set(build(id));
            });
        }
    });
    slots.into_iter().map(|s| s.into_inner().unwrap_or_else(|| unreachable!("mesh built"))).collect()
}

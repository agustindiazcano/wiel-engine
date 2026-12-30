//! Standalone physics crate for Wiel Engine:
//! - C17 SIMD kernels (`Scalar`, `SSE2`, `AVX2`) for rigid bodies + buoyancy, 8-wide ragdolls,
//!   structural support graphs, water sampling, and radial blasts (behind the `c-kernels` feature,
//!   automatically disabled on `wasm32`).
//! - Pure-Rust fallbacks and game-agnostic data layouts (`ragdoll::Batch`, `struts::Struts`).
//!
//! This crate has no dependency on `wgpu`, `winit`, or `wiel_engine`, so it can be used in
//! headless simulations, dedicated servers, tools, or any game.

pub mod crowd;
pub mod ragdoll;
pub mod space;
pub mod struts;

#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
pub mod ffi;

/// Maximum number of waves supported by `WaterShape` (must match `WK_WAVES` in `wiel_kernels.h`
/// and `wiel_engine::sea::MAX_WAVES`).
pub const MAX_WAVES: usize = 8;
/// Maximum number of whirlpools supported by `WaterShape` (must match `WK_WHIRLPOOLS` in
/// `wiel_kernels.h` and `wiel_engine::sea::MAX_WHIRLPOOLS`).
pub const MAX_WHIRLPOOLS: usize = 2;

/// True when the native C17 SIMD kernels were compiled into this binary.
pub const HAS_C_KERNELS: bool = cfg!(all(feature = "c-kernels", not(target_arch = "wasm32")));

#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
pub use ffi::{
    best_isa, blast, hold, hold_into, ragdolls, sample_water, Blast, Bodies, Box3, Isa, Phys, Step,
    WaterShape, WellAt, Whirl,
};

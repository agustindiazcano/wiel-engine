//! Safe Rust FFI door to the C17 kernels of `csrc/`, built when the `c-kernels` feature is
//! enabled on native targets. The structs mirror `csrc/wiel_kernels.h`: change both, and `WK_ABI`
//! with them.

use std::ptr::NonNull;

use glam::{Quat, Vec3};

use crate::ragdoll::{Batch, Motion};
use crate::{MAX_WAVES, MAX_WHIRLPOOLS};

const ABI: u32 = 6;

/// Instruction sets of the kernels, from the slowest. A processor without the requested one uses
/// the best it supports.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Isa {
    Scalar = 0,
    Sse2 = 1,
    Avx2 = 2,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Box3 {
    pub lo: Vec3,
    pub hi: Vec3,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Whirl {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub depth: f32,
    pub turn: f32,
    pub saturation: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WaterShape {
    pub number_x: [f32; MAX_WAVES],
    pub number_z: [f32; MAX_WAVES],
    pub phase: [f32; MAX_WAVES],
    pub height: [f32; MAX_WAVES],
    pub pressure: [f32; MAX_WAVES],
    pub speed: [f32; MAX_WAVES],
    pub whirlpools: [Whirl; MAX_WHIRLPOOLS],
    pub hooke: f32,
    pub silk: f32,
    pub current: [f32; 2],
    pub density: f32,
    pub gravity: f32,
    pub standard: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WellAt {
    pub at: Vec3,
    pub strength: f32,
    pub reach: f32,
}

#[repr(C)]
struct RawStep {
    dt: f32,
    substeps: u32,
    gravity: f32,
    friction: f32,
    rolling: f32,
    air_drag: f32,
    rest_speed: f32,
    sleep_speed: f32,
    sleep: u32,
    half: f32,
    walker: u32,
    feet: Vec3,
    walker_radius: f32,
    wells: *const WellAt,
    well_count: u32,
    water: *const WaterShape,
}

#[repr(C)]
struct RawBodies {
    count: u32,
    any_fresh: u32,
    pos: *mut Vec3,
    vel: *mut Vec3,
    omega: *mut Vec3,
    rot: *mut [f32; 4],
    anchor: *mut Vec3,
    arm: *const Vec3,
    radius: *const f32,
    volume: *const f32,
    inv_mass: *const f32,
    bounciness: *const f32,
    owner: *const u32,
    slow_for: *mut f32,
    sunk: *mut f32,
    asleep: *mut bool,
    fresh: *mut bool,
}

/// What a step needs besides the bodies.
pub struct Step<'a> {
    pub dt: f32,
    pub substeps: u32,
    pub gravity: f32,
    pub friction: f32,
    pub rolling: f32,
    pub air_drag: f32,
    pub rest_speed: f32,
    pub sleep_speed: f32,
    pub sleep: bool,
    pub half: f32,
    /// Feet and radius.
    pub walker: Option<(Vec3, f32)>,
    pub wells: &'a [WellAt],
    pub water: Option<&'a WaterShape>,
}

/// One entry per sphere in every slice.
pub struct Bodies<'a> {
    pub pos: &'a mut [Vec3],
    pub vel: &'a mut [Vec3],
    pub omega: &'a mut [Vec3],
    pub rot: &'a mut [Quat],
    pub anchor: &'a mut [Vec3],
    /// Half sides of a box without the radius of its spheres. Zero for a ball.
    pub arm: &'a [Vec3],
    pub radius: &'a [f32],
    pub volume: &'a [f32],
    pub inv_mass: &'a [f32],
    pub bounciness: &'a [f32],
    /// First sphere of the body.
    pub owner: &'a [u32],
    pub slow_for: &'a mut [f32],
    pub sunk: &'a mut [f32],
    pub asleep: &'a mut [bool],
    pub fresh: &'a mut [bool],
    pub any_fresh: &'a mut bool,
}

#[repr(C)]
struct RawPhys {
    _private: [u8; 0],
}

#[repr(C)]
struct RawStruts {
    count: u32,
    first: *const u32,
    to: *const u16,
    cost: *const u8,
    limit: *const u8,
}

extern "C" {
    fn wk_struct_hold(
        struts: *const RawStruts,
        feet: *const u8,
        depth: *mut u8,
        queue: *mut u16,
    ) -> u32;
    fn wk_abi() -> u32;
    fn wk_best_isa() -> u32;
    fn wk_phys_create(capacity: u32, boxes: u32, isa: u32) -> *mut RawPhys;
    fn wk_phys_destroy(p: *mut RawPhys);
    fn wk_phys_reset(p: *mut RawPhys);
    fn wk_phys_scene(
        p: *mut RawPhys,
        heights: *const f32,
        side: u32,
        extent: f32,
        boxes: *const Box3,
        count: u32,
    ) -> u32;
    fn wk_phys_step(p: *mut RawPhys, step: *const RawStep, bodies: *mut RawBodies);
    fn wk_ragdoll_step(isa: u32, step: *const Motion, ragdolls: *mut Batch, count: u32);
    fn wk_blast(
        count: u32,
        pos: *const Vec3,
        share: *const f32,
        at: *const Vec3,
        reach: f32,
        power: f32,
        lift: f32,
        max_speed: f32,
        kick: *mut Vec3,
    );
    fn wk_water_sample(
        water: *const WaterShape,
        isa: u32,
        count: u32,
        pos: *const Vec3,
        out: *mut f32,
    );
    fn wk_crowd_sep(isa: u32, crowd: *const RawCrowd, scratch: *mut RawCrowdScratch);
    fn wk_crowd_build(isa: u32, crowd: *const RawCrowd, scratch: *mut RawCrowdScratch);
    fn wk_crowd_sep_range(
        isa: u32,
        crowd: *const RawCrowd,
        scratch: *const RawCrowdScratch,
        from: u32,
        to: u32,
    );
    fn wk_space_step(
        isa: u32,
        params: *const RawSpaceParams,
        bodies: *mut RawSpaceBodies,
        scratch: *mut RawSpaceScratch,
    );
    fn wk_space_integrate_range(
        isa: u32,
        params: *const RawSpaceParams,
        bodies: *mut RawSpaceBodies,
        from: u32,
        to: u32,
    );
    fn wk_space_grid_build(
        isa: u32,
        params: *const RawSpaceParams,
        bodies: *const RawSpaceBodies,
        scratch: *mut RawSpaceScratch,
    );
    fn wk_space_collide_range(
        isa: u32,
        params: *const RawSpaceParams,
        bodies: *mut RawSpaceBodies,
        scratch: *const RawSpaceScratch,
        from: u32,
        to: u32,
    );
}

#[repr(C)]
struct RawCrowd {
    count: u32,
    mode: u32,
    crowd_radius: f32,
    pack_radius: f32,
    height_limit: f32,
    stiffness: f32,
    pos_x: *const f32,
    pos_z: *const f32,
    lift: *const f32,
    radius: *const f32,
    active: *const u8,
    sep_x: *mut f32,
    sep_z: *mut f32,
    crowd_x: *mut f32,
    crowd_z: *mut f32,
    pack_near: *mut u32,
}

#[repr(C)]
struct RawCrowdScratch {
    cell_of: *mut u32,
    cells: *mut u32,
    sorted_id: *mut u32,
    sx: *mut f32,
    sz: *mut f32,
    slift: *mut f32,
    sr: *mut f32,
    sactive: *mut f32,
    inv_cell: f32,
}

#[repr(C)]
struct RawSpaceParams {
    dt: f32,
    gravity: [f32; 3],
    air_drag: f32,
    assist: f32,
    lin_damp: f32,
    ang_damp: f32,
    max_speed: f32,
    bounds_half: f32,
    bounce: f32,
    wells: *const crate::space::SpaceWell,
    well_count: u32,
    collision_mode: u32,
    repel_stiffness: f32,
}

#[repr(C)]
struct RawSpaceBodies {
    count: u32,
    px: *mut f32,
    py: *mut f32,
    pz: *mut f32,
    vx: *mut f32,
    vy: *mut f32,
    vz: *mut f32,
    qx: *mut f32,
    qy: *mut f32,
    qz: *mut f32,
    qw: *mut f32,
    wx: *mut f32,
    wy: *mut f32,
    wz: *mut f32,
    inv_mass: *const f32,
    inv_ix: *const f32,
    inv_iy: *const f32,
    inv_iz: *const f32,
    thrust_x: *const f32,
    thrust_y: *const f32,
    thrust_z: *const f32,
    torque_x: *const f32,
    torque_y: *const f32,
    torque_z: *const f32,
    cmd_x: *const f32,
    cmd_y: *const f32,
    cmd_z: *const f32,
    cmd_rx: *const f32,
    cmd_ry: *const f32,
    cmd_rz: *const f32,
    radius: *const f32,
}

#[repr(C)]
struct RawSpaceScratch {
    cell_of: *mut u32,
    cells: *mut u32,
    sorted_id: *mut u32,
    sx: *mut f32,
    sy: *mut f32,
    sz: *mut f32,
    sr: *mut f32,
    inv_cell: f32,
}

struct SendPtr<T>(*mut T);
impl<T> Copy for SendPtr<T> {}
impl<T> Clone for SendPtr<T> {
    fn clone(&self) -> Self { *self }
}
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}

struct SendConstPtr<T>(*const T);
impl<T> Copy for SendConstPtr<T> {}
impl<T> Clone for SendConstPtr<T> {
    fn clone(&self) -> Self { *self }
}
unsafe impl<T> Send for SendConstPtr<T> {}
unsafe impl<T> Sync for SendConstPtr<T> {}

#[allow(clippy::too_many_arguments)]
pub(crate) fn crowd_sep_raw(
    isa: Isa,
    params: &crate::crowd::CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut crate::crowd::CrowdOut<'_>,
    scratch: &mut crate::crowd::CrowdScratch,
) {
    let raw = RawCrowd {
        count: pos_x.len() as u32,
        mode: params.mode as u32,
        crowd_radius: params.crowd_radius,
        pack_radius: params.pack_radius,
        height_limit: params.height_limit,
        stiffness: params.stiffness,
        pos_x: pos_x.as_ptr(),
        pos_z: pos_z.as_ptr(),
        lift: lift.as_ptr(),
        radius: radius.as_ptr(),
        active: active.as_ptr(),
        sep_x: out.sep_x.as_mut_ptr(),
        sep_z: out.sep_z.as_mut_ptr(),
        crowd_x: out.crowd_x.as_mut_ptr(),
        crowd_z: out.crowd_z.as_mut_ptr(),
        pack_near: out.pack_near.as_mut_ptr(),
    };
    let mut raw_s = RawCrowdScratch {
        cell_of: scratch.cell_of.as_mut_ptr(),
        cells: scratch.cells.as_mut_ptr(),
        sorted_id: scratch.sorted_id.as_mut_ptr(),
        sx: scratch.sx.as_mut_ptr(),
        sz: scratch.sz.as_mut_ptr(),
        slift: scratch.slift.as_mut_ptr(),
        sr: scratch.sr.as_mut_ptr(),
        sactive: scratch.sactive.as_mut_ptr(),
        inv_cell: 0.0,
    };
    // SAFETY: all slices have `count` entries and scratch buffers are padded by +8.
    unsafe {
        debug_assert_eq!(wk_abi(), ABI);
        wk_crowd_sep(isa as u32, &raw, &mut raw_s);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn crowd_sep_parallel_raw(
    isa: Isa,
    threads: usize,
    params: &crate::crowd::CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut crate::crowd::CrowdOut<'_>,
    scratch: &mut crate::crowd::CrowdScratch,
) {
    let n = pos_x.len();
    let threads = threads.max(1);
    if threads <= 1 || n < 256 {
        crowd_sep_raw(isa, params, pos_x, pos_z, lift, radius, active, out, scratch);
        return;
    }
    let raw = RawCrowd {
        count: n as u32,
        mode: params.mode as u32,
        crowd_radius: params.crowd_radius,
        pack_radius: params.pack_radius,
        height_limit: params.height_limit,
        stiffness: params.stiffness,
        pos_x: pos_x.as_ptr(),
        pos_z: pos_z.as_ptr(),
        lift: lift.as_ptr(),
        radius: radius.as_ptr(),
        active: active.as_ptr(),
        sep_x: out.sep_x.as_mut_ptr(),
        sep_z: out.sep_z.as_mut_ptr(),
        crowd_x: out.crowd_x.as_mut_ptr(),
        crowd_z: out.crowd_z.as_mut_ptr(),
        pack_near: out.pack_near.as_mut_ptr(),
    };
    let mut raw_s = RawCrowdScratch {
        cell_of: scratch.cell_of.as_mut_ptr(),
        cells: scratch.cells.as_mut_ptr(),
        sorted_id: scratch.sorted_id.as_mut_ptr(),
        sx: scratch.sx.as_mut_ptr(),
        sz: scratch.sz.as_mut_ptr(),
        slift: scratch.slift.as_mut_ptr(),
        sr: scratch.sr.as_mut_ptr(),
        sactive: scratch.sactive.as_mut_ptr(),
        inv_cell: 0.0,
    };
    // SAFETY: `wk_crowd_build` initializes the read-only CSR grid once; then each thread calls
    // `wk_crowd_sep_range` on a disjoint `[from..to]` output range with zero shared writes.
    unsafe {
        debug_assert_eq!(wk_abi(), ABI);
        wk_crowd_build(isa as u32, &raw, &mut raw_s);
        struct Ctx {
            isa: u32,
            rc: SendConstPtr<RawCrowd>,
            rs: SendConstPtr<RawCrowdScratch>,
        }
        let ctx = Ctx {
            isa: isa as u32,
            rc: SendConstPtr(&raw as *const RawCrowd),
            rs: SendConstPtr(&raw_s as *const RawCrowdScratch),
        };
        crate::pool::run_parallel(threads, n, 1, &ctx, |ptr, from, to| {
            let c = &*(ptr as *const Ctx);
            wk_crowd_sep_range(c.isa, c.rc.0, c.rs.0, from as u32, to as u32);
        });
    }
}

pub(crate) fn space_step_raw(
    isa: Isa,
    params: &crate::space::SpaceParams,
    wells: &[crate::space::SpaceWell],
    fleet: &mut crate::space::SpaceFleet,
) {
    let raw_p = RawSpaceParams {
        dt: params.dt,
        gravity: params.gravity.to_array(),
        air_drag: params.air_drag,
        assist: params.assist,
        lin_damp: params.lin_damp,
        ang_damp: params.ang_damp,
        max_speed: params.max_speed,
        bounds_half: params.bounds_half,
        bounce: params.bounce,
        wells: wells.as_ptr(),
        well_count: wells.len() as u32,
        collision_mode: params.collision_mode as u32,
        repel_stiffness: params.repel_stiffness,
    };
    let mut raw_b = RawSpaceBodies {
        count: fleet.len() as u32,
        px: fleet.px.as_mut_ptr(),
        py: fleet.py.as_mut_ptr(),
        pz: fleet.pz.as_mut_ptr(),
        vx: fleet.vx.as_mut_ptr(),
        vy: fleet.vy.as_mut_ptr(),
        vz: fleet.vz.as_mut_ptr(),
        qx: fleet.qx.as_mut_ptr(),
        qy: fleet.qy.as_mut_ptr(),
        qz: fleet.qz.as_mut_ptr(),
        qw: fleet.qw.as_mut_ptr(),
        wx: fleet.wx.as_mut_ptr(),
        wy: fleet.wy.as_mut_ptr(),
        wz: fleet.wz.as_mut_ptr(),
        inv_mass: fleet.inv_mass.as_ptr(),
        inv_ix: fleet.inv_ix.as_ptr(),
        inv_iy: fleet.inv_iy.as_ptr(),
        inv_iz: fleet.inv_iz.as_ptr(),
        thrust_x: fleet.thrust_x.as_ptr(),
        thrust_y: fleet.thrust_y.as_ptr(),
        thrust_z: fleet.thrust_z.as_ptr(),
        torque_x: fleet.torque_x.as_ptr(),
        torque_y: fleet.torque_y.as_ptr(),
        torque_z: fleet.torque_z.as_ptr(),
        cmd_x: fleet.cmd_x.as_ptr(),
        cmd_y: fleet.cmd_y.as_ptr(),
        cmd_z: fleet.cmd_z.as_ptr(),
        cmd_rx: fleet.cmd_rx.as_ptr(),
        cmd_ry: fleet.cmd_ry.as_ptr(),
        cmd_rz: fleet.cmd_rz.as_ptr(),
        radius: fleet.radius.as_ptr(),
    };
    let mut raw_s = RawSpaceScratch {
        cell_of: fleet.scratch.cell_of.as_mut_ptr(),
        cells: fleet.scratch.cells.as_mut_ptr(),
        sorted_id: fleet.scratch.sorted_id.as_mut_ptr(),
        sx: fleet.scratch.sx.as_mut_ptr(),
        sy: fleet.scratch.sy.as_mut_ptr(),
        sz: fleet.scratch.sz.as_mut_ptr(),
        sr: fleet.scratch.sr.as_mut_ptr(),
        inv_cell: 0.0,
    };
    // SAFETY: all SoA arrays have `count` entries and scratch buffers are padded by +8.
    unsafe {
        debug_assert_eq!(wk_abi(), ABI);
        wk_space_step(isa as u32, &raw_p, &mut raw_b, &mut raw_s);
    }
}

pub(crate) fn space_step_parallel_raw(
    isa: Isa,
    threads: usize,
    params: &crate::space::SpaceParams,
    wells: &[crate::space::SpaceWell],
    fleet: &mut crate::space::SpaceFleet,
) {
    let n = fleet.len();
    let threads = threads.max(1);
    if threads <= 1 || n < 256 {
        space_step_raw(isa, params, wells, fleet);
        return;
    }
    let raw_p = RawSpaceParams {
        dt: params.dt,
        gravity: params.gravity.to_array(),
        air_drag: params.air_drag,
        assist: params.assist,
        lin_damp: params.lin_damp,
        ang_damp: params.ang_damp,
        max_speed: params.max_speed,
        bounds_half: params.bounds_half,
        bounce: params.bounce,
        wells: wells.as_ptr(),
        well_count: wells.len() as u32,
        collision_mode: params.collision_mode as u32,
        repel_stiffness: params.repel_stiffness,
    };
    let mut raw_b = RawSpaceBodies {
        count: n as u32,
        px: fleet.px.as_mut_ptr(),
        py: fleet.py.as_mut_ptr(),
        pz: fleet.pz.as_mut_ptr(),
        vx: fleet.vx.as_mut_ptr(),
        vy: fleet.vy.as_mut_ptr(),
        vz: fleet.vz.as_mut_ptr(),
        qx: fleet.qx.as_mut_ptr(),
        qy: fleet.qy.as_mut_ptr(),
        qz: fleet.qz.as_mut_ptr(),
        qw: fleet.qw.as_mut_ptr(),
        wx: fleet.wx.as_mut_ptr(),
        wy: fleet.wy.as_mut_ptr(),
        wz: fleet.wz.as_mut_ptr(),
        inv_mass: fleet.inv_mass.as_ptr(),
        inv_ix: fleet.inv_ix.as_ptr(),
        inv_iy: fleet.inv_iy.as_ptr(),
        inv_iz: fleet.inv_iz.as_ptr(),
        thrust_x: fleet.thrust_x.as_ptr(),
        thrust_y: fleet.thrust_y.as_ptr(),
        thrust_z: fleet.thrust_z.as_ptr(),
        torque_x: fleet.torque_x.as_ptr(),
        torque_y: fleet.torque_y.as_ptr(),
        torque_z: fleet.torque_z.as_ptr(),
        cmd_x: fleet.cmd_x.as_ptr(),
        cmd_y: fleet.cmd_y.as_ptr(),
        cmd_z: fleet.cmd_z.as_ptr(),
        cmd_rx: fleet.cmd_rx.as_ptr(),
        cmd_ry: fleet.cmd_ry.as_ptr(),
        cmd_rz: fleet.cmd_rz.as_ptr(),
        radius: fleet.radius.as_ptr(),
    };
    let mut raw_s = RawSpaceScratch {
        cell_of: fleet.scratch.cell_of.as_mut_ptr(),
        cells: fleet.scratch.cells.as_mut_ptr(),
        sorted_id: fleet.scratch.sorted_id.as_mut_ptr(),
        sx: fleet.scratch.sx.as_mut_ptr(),
        sy: fleet.scratch.sy.as_mut_ptr(),
        sz: fleet.scratch.sz.as_mut_ptr(),
        sr: fleet.scratch.sr.as_mut_ptr(),
        inv_cell: 0.0,
    };
    // SAFETY: chunks are aligned to 8 lanes (except the last) so SIMD stores never overlap.
    unsafe {
        debug_assert_eq!(wk_abi(), ABI);
        struct IntCtx {
            isa: u32,
            rp: SendConstPtr<RawSpaceParams>,
            rb: SendPtr<RawSpaceBodies>,
        }
        let ictx = IntCtx {
            isa: isa as u32,
            rp: SendConstPtr(&raw_p as *const RawSpaceParams),
            rb: SendPtr(&mut raw_b as *mut RawSpaceBodies),
        };
        crate::pool::run_parallel(threads, n, 8, &ictx, |ptr, from, to| {
            let c = &*(ptr as *const IntCtx);
            wk_space_integrate_range(c.isa, c.rp.0, c.rb.0, from as u32, to as u32);
        });
        if params.collision_mode != crate::space::SpaceCollision::None && n >= 2 {
            wk_space_grid_build(isa as u32, &raw_p, &raw_b, &mut raw_s);
            struct ColCtx {
                isa: u32,
                rp: SendConstPtr<RawSpaceParams>,
                rb: SendPtr<RawSpaceBodies>,
                rs: SendConstPtr<RawSpaceScratch>,
            }
            let cctx = ColCtx {
                isa: isa as u32,
                rp: SendConstPtr(&raw_p as *const RawSpaceParams),
                rb: SendPtr(&mut raw_b as *mut RawSpaceBodies),
                rs: SendConstPtr(&raw_s as *const RawSpaceScratch),
            };
            crate::pool::run_parallel(threads, n, 8, &cctx, |ptr, from, to| {
                let c = &*(ptr as *const ColCtx);
                wk_space_collide_range(c.isa, c.rp.0, c.rb.0, c.rs.0, from as u32, to as u32);
            });
        }
    }
}

/// Steps 8-wide ragdoll batches in parallel across `threads` using the persistent worker pool.
pub fn ragdolls_parallel(isa: Isa, threads: usize, step: &Motion, batches: &mut [Batch]) {
    let n = batches.len();
    let threads = threads.max(1);
    if threads <= 1 || n < 4 {
        ragdolls(isa, step, batches);
        return;
    }
    assert!(batches.iter().all(|b| b.fits()));
    struct RagCtx {
        isa: u32,
        step: SendConstPtr<Motion>,
        ptr: SendPtr<Batch>,
    }
    let ctx = RagCtx {
        isa: isa as u32,
        step: SendConstPtr(step as *const Motion),
        ptr: SendPtr(batches.as_mut_ptr()),
    };
    crate::pool::run_parallel(threads, n, 1, &ctx, |p, from, to| {
        // SAFETY: each worker owns a disjoint `[from..to]` slice of `batches`.
        unsafe {
            let c = &*(p as *const RagCtx);
            wk_ragdoll_step(c.isa, c.step.0, c.ptr.0.add(from), (to - from) as u32);
        }
    });
}

/// The best instruction set supported by this processor.
pub fn best_isa() -> Isa {
    // SAFETY: only queries CPU features.
    match unsafe { wk_best_isa() } {
        2 => Isa::Avx2,
        1 => Isa::Sse2,
        _ => Isa::Scalar,
    }
}

/// Rigid-body / buoyancy solver in C17 with pre-allocated memory (zero allocations per step).
pub struct Phys {
    raw: NonNull<RawPhys>,
    capacity: usize,
}

// SAFETY: the C side has no mutable globals or thread affinity, and only `&mut self` accesses it.
unsafe impl Send for Phys {}

impl Phys {
    pub fn new(capacity: usize, boxes: usize, isa: Isa) -> Self {
        // SAFETY: plain integer arguments; returned pointer is null-checked.
        let raw = unsafe {
            assert_eq!(wk_abi(), ABI, "csrc/wiel_kernels.h and ffi.rs do not match");
            wk_phys_create(capacity as u32, boxes as u32, isa as u32)
        };
        Self { raw: NonNull::new(raw).expect("no memory for physics"), capacity }
    }

    /// Forgets cached contacts when the set of bodies changes.
    pub fn reset(&mut self) {
        // SAFETY: `raw` is live until `drop`.
        unsafe { wk_phys_reset(self.raw.as_ptr()) }
    }

    /// Ground as `side` x `side` heights from `-extent` to `extent`, row by row along x, plus
    /// solid AABB boxes. Returns `false` if something does not fit.
    #[must_use]
    pub fn scene(&mut self, heights: &[f32], side: usize, extent: f32, boxes: &[Box3]) -> bool {
        assert_eq!(heights.len(), side * side);
        // SAFETY: lengths match the slices, which C copies.
        unsafe {
            wk_phys_scene(
                self.raw.as_ptr(),
                heights.as_ptr(),
                side as u32,
                extent,
                boxes.as_ptr(),
                boxes.len() as u32,
            ) != 0
        }
    }

    pub fn step(&mut self, step: &Step, b: Bodies) {
        let n = b.pos.len();
        assert!(n <= self.capacity);
        let sizes = [
            b.vel.len(),
            b.omega.len(),
            b.rot.len(),
            b.anchor.len(),
            b.arm.len(),
            b.radius.len(),
            b.volume.len(),
        ];
        let more = [
            b.inv_mass.len(),
            b.bounciness.len(),
            b.owner.len(),
            b.slow_for.len(),
            b.sunk.len(),
            b.asleep.len(),
            b.fresh.len(),
        ];
        assert!(
            sizes.iter().chain(&more).all(|&len| len == n),
            "every array must have one entry per sphere"
        );
        // C takes the eight spheres of a box together.
        assert!(b.arm.iter().rposition(|a| a.x > 0.0).is_none_or(|k| b.owner[k] as usize + 8 <= n));
        let (feet, walker_radius) = step.walker.unwrap_or_default();
        let raw_step = RawStep {
            dt: step.dt,
            substeps: step.substeps,
            gravity: step.gravity,
            friction: step.friction,
            rolling: step.rolling,
            air_drag: step.air_drag,
            rest_speed: step.rest_speed,
            sleep_speed: step.sleep_speed,
            sleep: step.sleep as u32,
            half: step.half,
            walker: step.walker.is_some() as u32,
            feet,
            walker_radius,
            wells: step.wells.as_ptr(),
            well_count: step.wells.len() as u32,
            water: step.water.map_or(std::ptr::null(), |w| w),
        };
        let mut raw = RawBodies {
            count: n as u32,
            any_fresh: *b.any_fresh as u32,
            pos: b.pos.as_mut_ptr(),
            vel: b.vel.as_mut_ptr(),
            omega: b.omega.as_mut_ptr(),
            rot: b.rot.as_mut_ptr().cast(),
            anchor: b.anchor.as_mut_ptr(),
            arm: b.arm.as_ptr(),
            radius: b.radius.as_ptr(),
            volume: b.volume.as_ptr(),
            inv_mass: b.inv_mass.as_ptr(),
            bounciness: b.bounciness.as_ptr(),
            owner: b.owner.as_ptr(),
            slow_for: b.slow_for.as_mut_ptr(),
            sunk: b.sunk.as_mut_ptr(),
            asleep: b.asleep.as_mut_ptr(),
            fresh: b.fresh.as_mut_ptr(),
        };
        // SAFETY: every array has `count` entries, checked above, and is borrowed for the call.
        // C retains no pointers and only writes 0 or 1 in boolean flags.
        unsafe { wk_phys_step(self.raw.as_ptr(), &raw_step, &mut raw) };
        *b.any_fresh = raw.any_fresh != 0;
    }
}

impl Drop for Phys {
    fn drop(&mut self) {
        // SAFETY: created by `wk_phys_create` and uniquely owned by `self`.
        unsafe { wk_phys_destroy(self.raw.as_ptr()) }
    }
}

/// Steps 8-wide ragdoll batches over each batch's local ground patch and nearby boxes.
pub fn ragdolls(isa: Isa, step: &Motion, batches: &mut [Batch]) {
    assert!(batches.iter().all(|b| b.fits()));
    // SAFETY: `count` batches borrowed for the call; `fits` checked the box count.
    unsafe { wk_ragdoll_step(isa as u32, step, batches.as_mut_ptr(), batches.len() as u32) }
}

/// Power, lift, and top speed of a radial blast.
#[derive(Copy, Clone, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub reach: f32,
    pub power: f32,
    pub lift: f32,
    pub max_speed: f32,
}

/// Computes velocity kick per sphere from a blast. `share` is each sphere's impulse share per kg.
pub fn blast(pos: &[Vec3], share: &[f32], b: Blast, kick: &mut [Vec3]) {
    assert!(share.len() == pos.len() && kick.len() == pos.len());
    // SAFETY: all three slices have `pos.len()` entries.
    unsafe {
        wk_blast(
            pos.len() as u32,
            pos.as_ptr(),
            share.as_ptr(),
            &b.at,
            b.reach,
            b.power,
            b.lift,
            b.max_speed,
            kick.as_mut_ptr(),
        )
    }
}

/// Runs `Struts::hold` in C17, reusing `queue` as scratch space (zero allocations once sized).
pub fn hold_into(
    first: &[u32],
    to: &[u16],
    cost: &[u8],
    limit: &[u8],
    feet: &[u8],
    depth: &mut [u8],
    queue: &mut Vec<u16>,
) -> usize {
    let n = feet.len();
    assert!(
        first.len() == n + 1 && limit.len() == n && depth.len() == n && to.len() == cost.len()
    );
    assert!(
        first[n] as usize == to.len()
            && first.windows(2).all(|w| w[0] <= w[1])
            && to.iter().all(|t| (*t as usize) < n)
    );
    let need = 4 * n.max(1);
    if queue.len() < need {
        queue.resize(need, 0);
    }
    let raw = RawStruts {
        count: n as u32,
        first: first.as_ptr(),
        to: to.as_ptr(),
        cost: cost.as_ptr(),
        limit: limit.as_ptr(),
    };
    // SAFETY: edges stay within bounds and every index is < `n`. A part enters each queue at most
    // twice, so `4 * n` fits both active and next queues.
    unsafe {
        assert_eq!(wk_abi(), ABI, "csrc/wiel_kernels.h and ffi.rs do not match");
        wk_struct_hold(&raw, feet.as_ptr(), depth.as_mut_ptr(), queue.as_mut_ptr()) as usize
    }
}

/// Runs `Struts::hold` in C17.
pub fn hold(
    first: &[u32],
    to: &[u16],
    cost: &[u8],
    limit: &[u8],
    feet: &[u8],
    depth: &mut [u8],
) -> usize {
    let mut queue = Vec::new();
    hold_into(first, to, cost, limit, feet, depth, &mut queue)
}

/// Samples surface height, normal, and flow at each point using the C17 water kernel.
pub fn sample_water(water: &WaterShape, isa: Isa, pos: &[Vec3]) -> Vec<(f32, Vec3, Vec3)> {
    let mut out = vec![0.0f32; pos.len() * 7];
    // SAFETY: seven floats per point.
    unsafe {
        wk_water_sample(water, isa as u32, pos.len() as u32, pos.as_ptr(), out.as_mut_ptr())
    };
    out.chunks_exact(7)
        .map(|w| (w[0], Vec3::new(w[1], w[2], w[3]), Vec3::new(w[4], w[5], w[6])))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_and_best_isa_work() {
        let isa = best_isa();
        assert!(matches!(isa, Isa::Scalar | Isa::Sse2 | Isa::Avx2));
        let mut phys = Phys::new(16, 8, isa);
        phys.reset();
        let heights = vec![0.0f32; 9];
        assert!(phys.scene(&heights, 3, 2.0, &[]));
    }

    #[test]
    fn blast_kicks_nearby_sphere() {
        let pos = [Vec3::new(1.0, 0.5, 0.0), Vec3::new(50.0, 0.5, 0.0)];
        let share = [1.0, 1.0];
        let mut kick = [Vec3::ZERO; 2];
        blast(
            &pos,
            &share,
            Blast { at: Vec3::ZERO, reach: 10.0, power: 100.0, lift: 5.0, max_speed: 40.0 },
            &mut kick,
        );
        assert!(kick[0].length() > 1.0);
        assert_eq!(kick[1], Vec3::ZERO);
    }
}

//! Scheduling hints for the operating system.

/// Keeps background programs from delaying the frame loop. The loop sleeps in the driver most of
/// the time, so a higher priority takes no CPU time from anyone.
#[cfg(windows)]
pub fn prioritize_frame_loop() {
    use windows_sys::Win32::System::Threading::*;

    // Opt out of power throttling, which parks the thread on slow clocks.
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: pseudo handles of the caller are always valid and `state` outlives the call.
    // Both are hints: on failure the game runs with the default scheduling.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_ref(&state).cast(),
            std::mem::size_of_val(&state) as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn prioritize_frame_loop() {}

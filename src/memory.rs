//! Automatic adaptive RAM cache budgeting, decoupled from GPU graphics presets.
//!
//! Uses OS memory queries (zero extra crates) to allocate a safe cache ceiling (~60% of available
//! RAM while always reserving OS headroom) so high-RAM machines (e.g. 32 GB) eliminate streaming
//! stutters and keep world chunks, interiors, and combat persistence resident even on `TOASTER`
//! or `LOW`.

/// How aggressively the engine and game keep world caches resident in system RAM.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CacheMode {
    /// Automatically uses the maximum safe share of available RAM regardless of GPU preset.
    #[default]
    Auto = 0,
    /// Conservative cap (<= 2 GB) for very low-RAM or heavily loaded systems.
    Conservative = 1,
    /// Uses almost all available RAM (leaves 2 GB for the OS).
    Unlimited = 2,
}

impl CacheMode {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Conservative,
            2 => Self::Unlimited,
            _ => Self::Auto,
        }
    }
}

/// Detected OS RAM and computed safe cache budget in megabytes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MemoryBudget {
    pub mode: CacheMode,
    pub total_mb: u64,
    pub available_mb: u64,
    pub target_mb: u64,
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self::detect(CacheMode::Auto)
    }
}

impl MemoryBudget {
    /// Queries system RAM from the OS and computes the safe cache target for `mode`.
    pub fn detect(mode: CacheMode) -> Self {
        let (total_mb, available_mb) = query_system_ram_mb();
        Self::from_system_mb(mode, total_mb, available_mb)
    }

    /// Pure calculation from total and available physical RAM (in MiB).
    pub fn from_system_mb(mode: CacheMode, total_mb: u64, available_mb: u64) -> Self {
        let total = total_mb.max(2048);
        let avail = available_mb.min(total).max(512);
        let target_mb = match mode {
            CacheMode::Conservative => avail.saturating_sub(1024).min(2048).max(512),
            CacheMode::Auto => {
                // Always keep generous OS headroom so Windows/Linux never pages to disk.
                let reserve = if total >= 24_576 {
                    5_120
                } else if total >= 14_336 {
                    4_096
                } else {
                    (total / 4).max(1_536)
                };
                let usable = avail.saturating_sub(reserve);
                ((usable * 65) / 100).max(512)
            }
            CacheMode::Unlimited => avail.saturating_sub(2_048).max(1_024),
        };
        Self { mode, total_mb: total, available_mb: avail, target_mb }
    }

    /// Relative cache scale factor (1.0 on 4–8 GB systems, up to 8.0 on 32 GB+ systems).
    pub fn scale(&self) -> f32 {
        (self.target_mb as f32 / 2048.0).clamp(1.0, 8.0)
    }

    /// Recommended resident block slots for streaming cities (baseline 128, up to 1024 on 32 GB).
    pub fn city_block_slots(&self) -> usize {
        ((128.0 * self.scale()) as usize).clamp(128, 1024)
    }

    /// Recommended undergrowth chunk ring side (odd, baseline 5 -> 25 chunks, up to 15 -> 225 chunks).
    pub fn open_ring_side(&self) -> i32 {
        let side = match self.target_mb {
            0..=2_500 => 5,
            2_501..=5_000 => 7,
            5_001..=10_000 => 11,
            _ => 15,
        };
        side
    }

    /// Recommended maximum lingering corpses on the battlefield.
    pub fn corpse_cap(&self, toaster: bool) -> usize {
        let base = if toaster { 24.0 } else { 48.0 };
        ((base * self.scale().sqrt() * 2.0) as usize).clamp(if toaster { 12 } else { 36 }, 512)
    }

    /// Recommended maximum loot bags kept on the map.
    pub fn loot_cap(&self) -> usize {
        ((128.0 * self.scale().sqrt()) as usize).clamp(128, 512)
    }
}

#[cfg(target_os = "windows")]
fn query_system_ram_mb() -> (u64, u64) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 && status.ull_total_phys > 0 {
        let total = status.ull_total_phys / (1024 * 1024);
        let avail = status.ull_avail_phys / (1024 * 1024);
        (total, avail)
    } else {
        (8192, 4096)
    }
}

#[cfg(target_os = "linux")]
fn query_system_ram_mb() -> (u64, u64) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (8192, 4096);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    if total_kb > 0 {
        (total_kb / 1024, (if avail_kb > 0 { avail_kb } else { total_kb / 2 }) / 1024)
    } else {
        (8192, 4096)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn query_system_ram_mb() -> (u64, u64) {
    (8192, 4096)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_budget_scales_with_system_ram_and_keeps_os_headroom() {
        let ram8 = MemoryBudget::from_system_mb(CacheMode::Auto, 8_192, 5_500);
        let ram16 = MemoryBudget::from_system_mb(CacheMode::Auto, 16_384, 12_000);
        let ram32 = MemoryBudget::from_system_mb(CacheMode::Auto, 32_768, 26_000);
        assert!(ram8.target_mb >= 1_500 && ram8.target_mb < 3_500, "{ram8:?}");
        assert!(ram16.target_mb >= 4_500 && ram16.target_mb < 9_000, "{ram16:?}");
        assert!(ram32.target_mb >= 12_000 && ram32.target_mb < 20_000, "{ram32:?}");
        assert!(ram32.city_block_slots() > ram8.city_block_slots());
        assert!(ram32.open_ring_side() >= 15);
        assert!(ram32.corpse_cap(false) > 200);
    }

    #[test]
    fn conservative_caps_ram_and_unlimited_expands_it() {
        let c = MemoryBudget::from_system_mb(CacheMode::Conservative, 32_768, 28_000);
        let a = MemoryBudget::from_system_mb(CacheMode::Auto, 32_768, 28_000);
        let u = MemoryBudget::from_system_mb(CacheMode::Unlimited, 32_768, 28_000);
        assert_eq!(c.target_mb, 2048);
        assert!(a.target_mb > c.target_mb && u.target_mb > a.target_mb);
    }

    #[test]
    fn live_os_detection_reports_sane_values() {
        let b = MemoryBudget::detect(CacheMode::Auto);
        assert!(b.total_mb >= 2048 && b.target_mb >= 512 && b.target_mb <= b.total_mb, "{b:?}");
    }
}

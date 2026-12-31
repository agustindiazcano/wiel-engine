//! Logical payloads sent to the staging belt and explicit queue writes.
//! With upload-meter, call take() on the rendering thread before and after a sample.
//! Excludes mapped initialization, GPU copies, padding added by drivers and readbacks.

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Staging,
    Buffer,
    Texture,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Writes {
    pub bytes: u64,
    pub calls: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Uploads {
    pub staging: Writes,
    pub buffer: Writes,
    pub texture: Writes,
}

#[cfg(feature = "upload-meter")]
thread_local! {
    static TOTAL: std::cell::Cell<Uploads> = std::cell::Cell::new(Uploads::default());
}

/// Returns and resets this thread's counters.
#[cfg(feature = "upload-meter")]
pub fn take() -> Uploads {
    TOTAL.with(std::cell::Cell::take)
}

#[inline(always)]
pub(crate) fn record(kind: Kind, bytes: u64) {
    #[cfg(not(feature = "upload-meter"))]
    let _ = (kind, bytes);
    #[cfg(feature = "upload-meter")]
    TOTAL.with(|cell| {
        let mut total = cell.get();
        let w = match kind {
            Kind::Staging => &mut total.staging,
            Kind::Buffer => &mut total.buffer,
            Kind::Texture => &mut total.texture,
        };
        w.calls += 1;
        w.bytes += bytes;
        cell.set(total);
    });
}

#[inline(always)]
pub(crate) fn payload(kind: Kind, data: &[u8]) -> &[u8] {
    record(kind, data.len() as u64);
    data
}

#[cfg(all(test, feature = "upload-meter"))]
#[test]
fn counts_by_path_and_resets() {
    take();
    record(Kind::Staging, 256);
    assert_eq!(payload(Kind::Buffer, &[1, 2]), &[1, 2]);
    payload(Kind::Buffer, &[3]);
    payload(Kind::Texture, &[0; 4]);
    let sample = take();
    assert_eq!(sample.staging, Writes { bytes: 256, calls: 1 });
    assert_eq!(sample.buffer, Writes { bytes: 3, calls: 2 });
    assert_eq!(sample.texture, Writes { bytes: 4, calls: 1 });
    assert_eq!(take(), Uploads::default());
}

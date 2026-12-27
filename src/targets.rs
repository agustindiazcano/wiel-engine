//! Pool of the images that a frame draws and reads again.
//!
//! `wgpu` cannot place two textures on the same memory, so images whose lives do not overlap within
//! a frame share a whole texture instead. Every image is asked for with the passes that it lives
//! through, all of them at once (`TargetPool::arrange`), and what nobody asks for any more is dropped
//! before anything new is made.

use std::ops::RangeInclusive;

/// Life of an image that the next frame reads, or that nothing else may write.
pub const WHOLE_FRAME: RangeInclusive<u8> = 0..=u8::MAX;

/// Two images can share a texture only if all of this is the same.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TargetKey {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
    pub mips: u32,
}

impl TargetKey {
    /// An image that is drawn and then read.
    pub fn new((width, height): (u32, u32), format: wgpu::TextureFormat) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            mips: 1,
        }
    }

    /// Bytes of its texels. The driver may round them up.
    pub fn bytes(&self) -> u64 {
        let texel = self.format.block_copy_size(None).unwrap_or(4) as u64;
        (0..self.mips).map(|m| (self.width >> m).max(1) as u64 * (self.height >> m).max(1) as u64 * texel).sum()
    }

    pub fn create(&self, device: &wgpu::Device, label: &str) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
            mip_level_count: self.mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: self.usage,
            view_formats: &[],
        })
    }
}

/// One image of a frame.
#[derive(Clone, Debug)]
pub struct TargetRequest {
    pub label: &'static str,
    pub key: TargetKey,
    /// First and last pass that write or read it.
    pub life: RangeInclusive<u8>,
}

/// One texture that is resident, for telemetry.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TargetInfo {
    /// Name of the first image that uses it.
    pub label: &'static str,
    pub key: TargetKey,
    /// Images that share it.
    pub images: u32,
}

/// Texture of each request, and the textures that are needed.
fn plan(requests: &[TargetRequest]) -> (Vec<usize>, Vec<TargetInfo>) {
    let mut textures: Vec<TargetInfo> = Vec::new();
    let mut owner: Vec<usize> = Vec::with_capacity(requests.len());
    for (n, r) in requests.iter().enumerate() {
        let busy = |t: usize| requests[..n].iter().zip(&owner).any(|(o, &at)| at == t && o.life.start() <= r.life.end() && r.life.start() <= o.life.end());
        let free = (0..textures.len()).find(|&t| textures[t].key == r.key && !busy(t));
        let at = free.unwrap_or_else(|| {
            textures.push(TargetInfo { label: r.label, key: r.key, images: 0 });
            textures.len() - 1
        });
        textures[at].images += 1;
        owner.push(at);
    }
    (owner, textures)
}

/// `T` is the texture, so that the choice can be tested without a GPU.
pub struct TargetPool<T = wgpu::Texture> {
    kept: Vec<(TargetInfo, T)>,
}

impl<T> Default for TargetPool<T> {
    fn default() -> Self {
        Self { kept: Vec::new() }
    }
}

impl<T: Clone> TargetPool<T> {
    /// Gives a texture to each request, in their order. Textures of the last arrangement are used
    /// again where they fit, with whatever they hold; the rest are dropped before `make` is called.
    /// The caller has to let go of its views and bind groups for that memory to be free.
    pub fn arrange(&mut self, requests: &[TargetRequest], mut make: impl FnMut(&TargetInfo) -> T) -> Vec<T> {
        let (owner, wanted) = plan(requests);
        let mut found: Vec<Option<T>> = vec![None; wanted.len()];
        for (info, texture) in self.kept.drain(..) {
            if let Some(at) = (0..wanted.len()).find(|&i| found[i].is_none() && wanted[i].key == info.key) {
                found[at] = Some(texture);
            }
        }
        self.kept.extend(wanted.into_iter().zip(found).map(|(info, texture)| {
            let texture = texture.unwrap_or_else(|| make(&info));
            (info, texture)
        }));
        owner.iter().map(|&at| self.kept[at].1.clone()).collect()
    }

    /// Textures that are resident.
    pub fn textures(&self) -> impl Iterator<Item = &TargetInfo> {
        self.kept.iter().map(|(info, _)| info)
    }

    pub fn bytes(&self) -> u64 {
        self.textures().map(|t| t.key.bytes()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::TextureFormat::{Depth32Float, Rg11b10Ufloat, Rgba16Float};

    const HALF: (u32, u32) = (640, 360);

    fn image(label: &'static str, size: (u32, u32), format: wgpu::TextureFormat, life: RangeInclusive<u8>) -> TargetRequest {
        TargetRequest { label, key: TargetKey::new(size, format), life }
    }

    /// Arranges with numbers for textures. Returns them and how many were made.
    fn arrange(pool: &mut TargetPool<u32>, next: &mut u32, requests: &[TargetRequest]) -> (Vec<u32>, u32) {
        let before = *next;
        let got = pool.arrange(requests, |_| {
            *next += 1;
            *next
        });
        (got, *next - before)
    }

    #[test]
    fn images_share_a_texture_only_when_their_lives_do_not_touch() {
        let (mut pool, mut next) = (TargetPool::default(), 0);
        let (got, made) = arrange(&mut pool, &mut next, &[
            image("a", HALF, Rg11b10Ufloat, 1..=2),
            // Read by the pass that writes this one
            image("b", HALF, Rg11b10Ufloat, 2..=3),
            image("c", HALF, Rg11b10Ufloat, 3..=5),
            image("d", HALF, Rg11b10Ufloat, 4..=6),
        ]);
        assert_ne!(got[0], got[1]);
        assert_eq!(got[0], got[2]);
        assert_eq!(got[1], got[3]);
        assert_eq!(made, 2);
        assert_eq!(pool.bytes(), 2 * 640 * 360 * 4);
        assert!(pool.textures().all(|t| t.images == 2));
    }

    #[test]
    fn another_size_format_or_usage_is_another_texture() {
        let (mut pool, mut next) = (TargetPool::default(), 0);
        let mut drawn_only = image("e", HALF, Rg11b10Ufloat, 4..=4);
        drawn_only.key.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let mut mips = image("f", HALF, Rg11b10Ufloat, 5..=5);
        mips.key.mips = 3;
        let (_, made) = arrange(&mut pool, &mut next, &[
            image("a", HALF, Rg11b10Ufloat, 0..=0),
            image("b", (320, 180), Rg11b10Ufloat, 1..=1),
            image("c", HALF, Rgba16Float, 2..=2),
            image("d", HALF, Depth32Float, 3..=3),
            drawn_only,
            mips,
        ]);
        assert_eq!(made, 6);
    }

    #[test]
    fn what_the_next_frame_reads_is_never_shared() {
        let (mut pool, mut next) = (TargetPool::default(), 0);
        let (got, _) = arrange(&mut pool, &mut next, &[
            image("history", HALF, Rgba16Float, WHOLE_FRAME),
            image("history", HALF, Rgba16Float, WHOLE_FRAME),
            image("other", HALF, Rgba16Float, 3..=3),
        ]);
        assert!(got[0] != got[1] && got[1] != got[2] && got[0] != got[2]);
    }

    #[test]
    fn a_new_arrangement_keeps_what_fits_and_drops_the_rest_first() {
        let mut pool: TargetPool<std::rc::Rc<()>> = TargetPool::default();
        let big = image("big", (2560, 1440), Rg11b10Ufloat, WHOLE_FRAME);
        let small = image("small", HALF, Rg11b10Ufloat, WHOLE_FRAME);
        let first = pool.arrange(&[big, small.clone()], |_| Default::default());
        let old_big = std::rc::Rc::downgrade(&first[0]);
        let kept = std::rc::Rc::as_ptr(&first[1]);
        drop(first);
        let second = pool.arrange(&[image("new", (100, 100), Rg11b10Ufloat, 0..=1), small], |_| {
            assert!(old_big.upgrade().is_none(), "the old texture has to go before the new one is made");
            Default::default()
        });
        assert_eq!(std::rc::Rc::as_ptr(&second[1]), kept);
        assert_eq!(pool.bytes(), (100 * 100 + 640 * 360) * 4);
        pool.arrange(&[], |_| unreachable!());
        assert_eq!(pool.bytes(), 0);
    }

    #[test]
    fn bytes_count_every_mip() {
        let key = TargetKey { mips: 3, ..TargetKey::new((8, 4), Rgba16Float) };
        assert_eq!(key.bytes(), (8 * 4 + 4 * 2 + 2) * 8);
    }
}

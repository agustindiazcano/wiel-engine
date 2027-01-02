use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

use crate::bc7;
use crate::types::*;

pub const TEX_SIZE: usize = 512;
pub const LAYER_COUNT: usize = MAT_COUNT + 7;
/// Leaves in PHOTOREAL: no material id points to it. TOASTER keeps the layer of `MAT_FOLIAGE`.
/// Keep in sync with `fs_photoreal.wgsl`.
pub const CUTICLE_LAYER: u8 = MAT_COUNT as u8;
/// `MAT_SNOW` and `MAT_ICE` with `Quality::snow_ice`. Their ids are not those of their layers.
pub const SNOW_LAYER: u8 = CUTICLE_LAYER + 1;
pub const ICE_LAYER: u8 = SNOW_LAYER + 1;
/// `MAT_SAND` and `MAT_ASPHALT` procedural POM layers (respected alongside partial `hd_pack.wtx` overrides).
pub const SAND_LAYER: u8 = ICE_LAYER + 1;
pub const ASPHALT_LAYER: u8 = SAND_LAYER + 1;
/// `MAT_POLISHED_FLOOR` and `MAT_WOOD_FINE` glossy interior floor layers.
pub const POLISHED_FLOOR_LAYER: u8 = ASPHALT_LAYER + 1;
pub const WOOD_FINE_LAYER: u8 = POLISHED_FLOOR_LAYER + 1;

/// GPU procedural PBR texture arrays generated on startup with zero external files.
/// Layers are independent, so they are synthesized in parallel (one thread per core).
///
/// - `albedo_roughness_view`: D2Array (one layer per `MAT_*`):
///   `rgb` = albedo modulation encoded around `0.5` (`mod = tex.rgb * 2.0`), `a` = roughness.
/// - `normal_height_view`: D2Array:
///   `rg` = tangent-space normal XY (`* 0.5 + 0.5`), `b` = cavity AO, `a` = height for POM.
///
/// Both are `Bc7RgbaUnorm` where the GPU reads it and `Rgba8Unorm`, four times larger, elsewhere.
/// The normals are not BC5 because it only has two channels, and the cavity and the height are read too.
/// Four channels that do not follow each other lose some relief in BC7, so [`Self::prepare`] can keep
/// that array exact.
pub struct ProceduralTextures {
    pub albedo_roughness_view: wgpu::TextureView,
    pub normal_height_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    albedo_roughness: wgpu::Texture,
    normal_height: wgpu::Texture,
    /// Side of a layer: `TEX_SIZE`, or more with a larger [`TexturePack`].
    size: usize,
    /// Format of each array, albedo and normals: RGBA8, BC7, or native BC5.
    formats: [ArrayFormat; 2],
    /// Whether BC compression (BC7/BC5) can be used at all.
    can_compress: bool,
    /// Layers that a scene uses, and which of them are already in each array.
    wanted: [bool; LAYER_COUNT],
    made: [[bool; LAYER_COUNT]; 2],
    pack: Option<TexturePack<'static>>,
    /// Folder that keeps the layers from one start to the next, when BC7 is used.
    cache: Option<PathBuf>,
}

const WTX_HEADER: usize = 16;
const WTX_FLAG_BC3: u32 = 1;
const WTX_FLAG_BC7: u32 = 2;
/// `WTX2` hybrid pack: BC7 albedo+roughness, BC5 (RGTC2) 2-channel tangent normals with full mips.
const WTX_FLAG_BC7_BC5: u32 = 4;
/// Largest side of a layer: what every GPU accepts.
const MAX_TEX_SIZE: usize = 2048;

/// GPU storage format of one material texture array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArrayFormat {
    Rgba8,
    Bc7,
    Bc5,
}

impl ArrayFormat {
    fn is_compressed(self) -> bool {
        !matches!(self, Self::Rgba8)
    }

    fn wgpu_format(self) -> wgpu::TextureFormat {
        match self {
            Self::Rgba8 => wgpu::TextureFormat::Rgba8Unorm,
            Self::Bc7 => wgpu::TextureFormat::Bc7RgbaUnorm,
            Self::Bc5 => wgpu::TextureFormat::Bc5RgUnorm,
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Self::Rgba8 => "rgba",
            Self::Bc7 => "bc7",
            Self::Bc5 => "bc5",
        }
    }
}

/// How the pixels of a pack are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    Rgba8,
    Bc3,
    /// Both arrays in BC7 with their own mips.
    Bc7,
    /// Albedo+roughness in BC7, tangent normals in BC5 (RGTC2) with their own mips.
    Bc7Bc5,
}

/// Optional PBR texture pack that overrides layers of [`ProceduralTextures`].
/// Parsing validates headers and offsets without decoding pixels; that happens
/// on the next frame after [`crate::renderer::Renderer::set_texture_pack`].
///
/// - `WTX1`: 512 pixels, `RGBA8` or BC3, without mips.
/// - `WTX2`: 512, 1024 or 2048 pixels, in BC7 blocks of modes 4, 5 and 6, with every mip down to 1.
///   They go to the GPU as they are.
///
/// Both start with 16 bytes: magic, side (`u16`), layers (`u16`), flags (`u32`: 1 = BC3, 2 = BC7) and zero.
/// Then, for each layer, its id in 4 bytes, the albedo + roughness slice and the normal + height one.
#[derive(Clone, Debug)]
pub struct TexturePack<'a> {
    data: &'a [u8],
    stored: Stored,
    size: usize,
    slice_bytes: usize,
    /// `(layer_id, ar_offset, nh_offset)`
    layers: Vec<(usize, usize, usize)>,
}

impl<'a> TexturePack<'a> {
    /// Parses and validates a `WTX1` or `WTX2` texture pack without allocating pixel buffers.
    pub fn parse(data: &'a [u8]) -> Result<Self, &'static str> {
        if data.len() < WTX_HEADER {
            return Err("texture pack without a header");
        }
        let size = u16::from_le_bytes([data[4], data[5]]) as usize;
        let count = u16::from_le_bytes([data[6], data[7]]) as usize;
        let flags = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        let stored = match (&data[0..4], flags) {
            (b"WTX1", 0) => Stored::Rgba8,
            (b"WTX1", WTX_FLAG_BC3) => Stored::Bc3,
            (b"WTX2", WTX_FLAG_BC7) => Stored::Bc7,
            (b"WTX2", WTX_FLAG_BC7_BC5) => Stored::Bc7Bc5,
            (b"WTX1" | b"WTX2", _) => return Err("unsupported texture pack flags"),
            _ => return Err("not a texture pack"),
        };
        let is_wtx2 = matches!(stored, Stored::Bc7 | Stored::Bc7Bc5);
        let fits = if is_wtx2 { size.is_power_of_two() && (TEX_SIZE..=MAX_TEX_SIZE).contains(&size) } else { size == TEX_SIZE };
        if !fits {
            return Err("unsupported texture pack size");
        }
        let slice_bytes = match stored {
            Stored::Rgba8 => size * size * 4,
            Stored::Bc3 => size * size,
            Stored::Bc7 | Stored::Bc7Bc5 => mip_sizes(size).map(bc7::image_bytes).sum(),
        };
        let entry_bytes = 4 + slice_bytes * 2;
        if data.len() < WTX_HEADER + count * entry_bytes {
            return Err("truncated texture pack");
        }
        let mut layers = Vec::with_capacity(count);
        let mut off = WTX_HEADER;
        for _ in 0..count {
            let layer_id = data[off] as usize;
            if layer_id >= LAYER_COUNT {
                return Err("texture pack layer id out of range");
            }
            let ar_off = off + 4;
            let nh_off = ar_off + slice_bytes;
            off += entry_bytes;
            if stored == Stored::Bc7 && !data[ar_off..off].chunks_exact(16).all(bc7::readable) {
                return Err("texture pack with BC7 modes other than 4, 5 and 6");
            }
            if stored == Stored::Bc7Bc5 && !data[ar_off..nh_off].chunks_exact(16).all(bc7::readable) {
                return Err("texture pack albedo with BC7 modes other than 4, 5 and 6");
            }
            layers.push((layer_id, ar_off, nh_off));
        }
        Ok(Self { data, stored, size, slice_bytes, layers })
    }

    /// Encodes a `WTX2` BC7 texture pack (512, 1024, or 2048 px per layer) with full mipmaps.
    pub fn pack_wtx2(size: usize, layers: &[(u8, &[u8], &[u8])]) -> Result<Vec<u8>, &'static str> {
        if !size.is_power_of_two() || !(TEX_SIZE..=MAX_TEX_SIZE).contains(&size) {
            return Err("unsupported texture pack size");
        }
        let raw_bytes = size * size * 4;
        let slice_bytes: usize = mip_sizes(size).map(bc7::image_bytes).sum();
        let mut out = Vec::with_capacity(WTX_HEADER + layers.len() * (4 + slice_bytes * 2));
        out.extend_from_slice(b"WTX2");
        out.extend_from_slice(&(size as u16).to_le_bytes());
        out.extend_from_slice(&(layers.len() as u16).to_le_bytes());
        out.extend_from_slice(&WTX_FLAG_BC7.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        for &(id, ar, nh) in layers {
            if id as usize >= LAYER_COUNT || ar.len() != raw_bytes || nh.len() != raw_bytes {
                return Err("invalid WTX2 layer dimensions or id");
            }
            out.extend_from_slice(&[id, 0, 0, 0]);
            for src in [ar, nh] {
                for (mip, s) in mip_chain(src.to_vec(), size).into_iter().zip(mip_sizes(size)) {
                    out.extend_from_slice(&bc7::encode(&mip, s));
                }
            }
        }
        Ok(out)
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Side of its layers in pixels.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Every mip of the slices of `layer`, ready for the GPU.
    fn mips(&self, layer: usize, want: Want) -> Option<[Mips; 2]> {
        let &(_, ar, nh) = self.layers.iter().rev().find(|l| l.0 == layer)?;
        let slice = |at: usize, want: Option<ArrayFormat>, is_bc5_normal: bool| {
            let Some(fmt) = want else { return Mips::new() };
            let src = &self.data[at..at + self.slice_bytes];
            match self.stored {
                Stored::Rgba8 => finish(mip_chain(src.to_vec(), self.size), self.size, fmt),
                Stored::Bc3 => finish(mip_chain(decode_bc3(src, self.size, self.size), self.size), self.size, fmt),
                Stored::Bc7 | Stored::Bc7Bc5 => {
                    let mut rest = src;
                    mip_sizes(self.size)
                        .map(|size| {
                            let (mip, after) = rest.split_at(bc7::image_bytes(size));
                            rest = after;
                            if is_bc5_normal {
                                match fmt {
                                    // Native BC5 upload: pass raw RGTC2 blocks straight to the GPU without re-encoding.
                                    ArrayFormat::Bc5 => mip.to_vec(),
                                    ArrayFormat::Rgba8 => decode_bc5(mip, size, size),
                                    ArrayFormat::Bc7 => bc7::encode(&decode_bc5(mip, size, size), size),
                                }
                            } else {
                                match fmt {
                                    ArrayFormat::Bc7 => mip.to_vec(),
                                    ArrayFormat::Rgba8 => bc7::decode(mip, size),
                                    ArrayFormat::Bc5 => encode_bc5(&bc7::decode(mip, size), size),
                                }
                            }
                        })
                        .collect()
                }
            }
        };
        let bc5_nh = self.stored == Stored::Bc7Bc5;
        Some([slice(ar, want[0], false), slice(nh, want[1], bc5_nh)])
    }
}

/// For albedo and normals: `None` if that slice is not needed, or the target GPU format.
type Want = [Option<ArrayFormat>; 2];

/// The bytes of each mip, from the largest.
type Mips = Vec<Vec<u8>>;

fn mip_sizes(size: usize) -> impl Iterator<Item = usize> {
    (0..=size.ilog2()).map(move |m| size >> m)
}

/// Decodes a BC5 (RGTC2) 2-channel normal texture into 4-channel `(nx, ny, cavity=255, height=128)`.
fn decode_bc5(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let bw = w.div_ceil(4);
    let bh = h.div_ceil(4);
    let decode_chan = |b: &[u8]| -> [u8; 16] {
        let (a0, a1) = (b[0] as u32, b[1] as u32);
        let mut pal = [0u8; 8];
        pal[0] = a0 as u8;
        pal[1] = a1 as u8;
        if a0 > a1 {
            for k in 1..7 {
                pal[k + 1] = (((7 - k as u32) * a0 + k as u32 * a1 + 3) / 7) as u8;
            }
        } else {
            for k in 1..5 {
                pal[k + 1] = (((5 - k as u32) * a0 + k as u32 * a1 + 2) / 5) as u8;
            }
            pal[6] = 0;
            pal[7] = 255;
        }
        let bits = u64::from_le_bytes([b[2], b[3], b[4], b[5], b[6], b[7], 0, 0]);
        std::array::from_fn(|i| pal[((bits >> (i * 3)) & 7) as usize])
    };
    for by in 0..bh {
        for bx in 0..bw {
            let off = (by * bw + bx) * 16;
            let r = decode_chan(&src[off..off + 8]);
            let g = decode_chan(&src[off + 8..off + 16]);
            for py in 0..4 {
                let y = by * 4 + py;
                if y >= h { continue; }
                for px in 0..4 {
                    let x = bx * 4 + px;
                    if x >= w { continue; }
                    let dst = (y * w + x) * 4;
                    out[dst] = r[py * 4 + px];
                    out[dst + 1] = g[py * 4 + px];
                    out[dst + 2] = 255;
                    out[dst + 3] = 128;
                }
            }
        }
    }
    out
}

/// Encodes the RG channels of an RGBA8 image into native BC5 (RGTC2) 4x4 blocks (16 bytes/block).
fn encode_bc5(rgba: &[u8], size: usize) -> Vec<u8> {
    let bw = size.div_ceil(4);
    let bh = size.div_ceil(4);
    let mut out = vec![0u8; bw * bh * 16];
    let encode_chan = |vals: [u8; 16], dst: &mut [u8]| {
        let lo = vals.iter().copied().min().unwrap_or(0);
        let hi = vals.iter().copied().max().unwrap_or(0);
        dst[0] = hi;
        dst[1] = lo;
        let span = (hi - lo) as u32;
        let mut bits = 0u64;
        if span > 0 {
            for (i, &v) in vals.iter().enumerate() {
                let step = (((hi - v) as u32 * 7 + span / 2) / span).min(7);
                let idx: u64 = match step {
                    0 => 0,
                    7 => 1,
                    k => k as u64 + 1,
                };
                bits |= idx << (i * 3);
            }
        }
        let b = bits.to_le_bytes();
        dst[2..8].copy_from_slice(&b[0..6]);
    };
    for by in 0..bh {
        for bx in 0..bw {
            let (mut r, mut g) = ([128u8; 16], [128u8; 16]);
            for py in 0..4 {
                let y = (by * 4 + py).min(size - 1);
                for px in 0..4 {
                    let x = (bx * 4 + px).min(size - 1);
                    let src = (y * size + x) * 4;
                    r[py * 4 + px] = rgba[src];
                    g[py * 4 + px] = rgba[src + 1];
                }
            }
            let off = (by * bw + bx) * 16;
            encode_chan(r, &mut out[off..off + 8]);
            encode_chan(g, &mut out[off + 8..off + 16]);
        }
    }
    out
}

/// Level 0 of an RGBA8 image and its box-filtered mips. Without them, minified samples alias into noise.
fn mip_chain(level0: Vec<u8>, size: usize) -> Mips {
    let mut chain = vec![level0];
    for size in mip_sizes(size).take_while(|&s| s > 1) {
        let data = &chain[chain.len() - 1];
        let half = size / 2;
        let mut next = vec![0u8; half * half * 4];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| data[(yy * size + xx) * 4 + c] as u32;
                    let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                    next[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        chain.push(next);
    }
    chain
}

/// Twice the side, for the layers that a larger pack does not have. The image repeats.
fn enlarge(data: &[u8], size: usize) -> Vec<u8> {
    let big = size * 2;
    let mut out = vec![0u8; big * big * 4];
    // Each new pixel is a quarter of the way to the neighbor on its side.
    let near = |v: usize| (v / 2, (if v % 2 == 0 { v / 2 + size - 1 } else { v / 2 + 1 }) % size);
    for y in 0..big {
        let (y0, y1) = near(y);
        for x in 0..big {
            let (x0, x1) = near(x);
            for c in 0..4 {
                let at = |xx: usize, yy: usize| data[(yy * size + xx) * 4 + c] as u32;
                let sum = 9 * at(x0, y0) + 3 * at(x1, y0) + 3 * at(x0, y1) + at(x1, y1);
                out[(y * big + x) * 4 + c] = ((sum + 8) / 16) as u8;
            }
        }
    }
    out
}

/// Compresses the mips into the target GPU format. `size` is the side of the first one.
fn finish(chain: Mips, size: usize, fmt: ArrayFormat) -> Mips {
    match fmt {
        ArrayFormat::Rgba8 => chain,
        ArrayFormat::Bc7 => chain.into_iter().zip(mip_sizes(size)).map(|(mip, size)| bc7::encode(&mip, size)).collect(),
        ArrayFormat::Bc5 => chain.into_iter().zip(mip_sizes(size)).map(|(mip, size)| encode_bc5(&mip, size)).collect(),
    }
}

/// Every mip of the slices of a layer made by code, for a texture of `size`.
fn procedural_mips(layer: usize, size: usize, want: Want) -> [Mips; 2] {
    let bytes = TEX_SIZE * TEX_SIZE * 4;
    let (mut ar, mut nh) = (vec![0u8; bytes], vec![0u8; bytes]);
    build_layer(layer as u8, &mut ar, &mut nh);
    let slice = |level0, want: Option<ArrayFormat>| {
        let Some(fmt) = want else { return Mips::new() };
        let mut chain = mip_chain(level0, TEX_SIZE);
        let mut side = TEX_SIZE;
        while side < size {
            chain.insert(0, enlarge(&chain[0], side));
            side *= 2;
        }
        finish(chain, size, fmt)
    };
    [slice(ar, want[0]), slice(nh, want[1])]
}

/// Changes with the code that makes the layers, so that old ones are never used.
#[allow(long_running_const_eval)]
const BAKE_KEY: u64 = {
    let sources = [include_str!("textures.rs").as_bytes(), include_str!("bc7.rs").as_bytes(), include_str!("types.rs").as_bytes()];
    fnv(fnv(fnv(0xcbf2_9ce4_8422_2325, sources[0]), sources[1]), sources[2])
};

const fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    hash
}

/// Bytes of a mip of `size` in a texture.
fn mip_bytes(size: usize, compressed: bool) -> usize {
    if compressed { bc7::image_bytes(size) } else { size * size * 4 }
}

fn slice_bytes(size: usize, compressed: bool) -> usize {
    mip_sizes(size).map(|s| mip_bytes(s, compressed)).sum()
}

/// What tells apart the files of the cache.
#[derive(Clone, Copy)]
struct BakeId {
    /// 0 for the albedo and 1 for the normals.
    array: usize,
    format: ArrayFormat,
    packed: bool,
    key: u64,
}

impl BakeId {
    fn path(self, folder: &Path) -> PathBuf {
        let of = if self.packed { "pack" } else { "material" };
        folder.join(format!("{of}_{}.{}", ["albedo", "normal"][self.array], self.format.ext()))
    }
}

/// The layers of one array: a key of 8 bytes and every mip of every layer.
struct Baked {
    data: Vec<u8>,
    compressed: bool,
}

impl Baked {
    fn read(folder: &Path, id: BakeId) -> Option<Self> {
        let data = std::fs::read(id.path(folder)).ok()?;
        let compressed = id.format.is_compressed();
        let whole = data.len() == 8 + slice_bytes(TEX_SIZE, compressed) * LAYER_COUNT;
        (whole && data[..8] == id.key.to_le_bytes()).then_some(Self { data, compressed })
    }

    fn write(folder: &Path, id: BakeId, layers: &[Mips]) -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(folder)?;
        // Another copy of the game may be reading it.
        let path = id.path(folder);
        let part = path.with_extension(format!("{}.tmp", std::process::id()));
        let save = || {
            let mut file = std::fs::File::create(&part)?;
            file.write_all(&id.key.to_le_bytes())?;
            layers.iter().flatten().try_for_each(|mip| file.write_all(mip))?;
            drop(file);
            std::fs::rename(&part, &path)
        };
        save().inspect_err(|_| drop(std::fs::remove_file(&part)))
    }

    fn mips(&self, layer: usize) -> Mips {
        let mut rest = &self.data[8 + layer * slice_bytes(TEX_SIZE, self.compressed)..];
        mip_sizes(TEX_SIZE)
            .map(|size| {
                let (mip, after) = rest.split_at(mip_bytes(size, self.compressed));
                rest = after;
                mip.to_vec()
            })
            .collect()
    }
}

/// Builds in every core and hands each result over as soon as it is ready, so that only a few
/// of them are in memory at the same time.
fn build_and_use<T: Send>(count: usize, build: impl Fn(usize) -> T + Sync, mut take: impl FnMut(usize, T)) {
    // Browsers have no threads to give.
    if cfg!(target_arch = "wasm32") {
        return (0..count).for_each(|k| take(k, build(k)));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16).min(count);
    std::thread::scope(|scope| {
        let (sender, ready) = std::sync::mpsc::sync_channel(1);
        for _ in 0..workers {
            let (sender, next, build) = (sender.clone(), &next, &build);
            scope.spawn(move || loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= count || sender.send((k, build(k))).is_err() {
                    break;
                }
            });
        }
        drop(sender);
        for (k, made) in ready {
            take(k, made);
        }
    });
}

/// Decodes DXT5/BC3 4x4 blocks into tightly packed RGBA8 pixels.
fn decode_bc3(src: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let bw = width / 4;
    let bh = height / 4;
    let rgb565 = |c: u16| -> [u32; 3] {
        let r = ((c >> 11) & 31) as u32;
        let g = ((c >> 5) & 63) as u32;
        let b = (c & 31) as u32;
        [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)]
    };
    for by in 0..bh {
        for bx in 0..bw {
            let b = &src[(by * bw + bx) * 16..][..16];
            let (a0, a1) = (b[0] as u32, b[1] as u32);
            let apal: [u8; 8] = if a0 > a1 {
                [
                    a0 as u8,
                    a1 as u8,
                    ((6 * a0 + a1 + 3) / 7) as u8,
                    ((5 * a0 + 2 * a1 + 3) / 7) as u8,
                    ((4 * a0 + 3 * a1 + 3) / 7) as u8,
                    ((3 * a0 + 4 * a1 + 3) / 7) as u8,
                    ((2 * a0 + 5 * a1 + 3) / 7) as u8,
                    ((a0 + 6 * a1 + 3) / 7) as u8,
                ]
            } else {
                [
                    a0 as u8,
                    a1 as u8,
                    ((4 * a0 + a1 + 2) / 5) as u8,
                    ((3 * a0 + 2 * a1 + 2) / 5) as u8,
                    ((2 * a0 + 3 * a1 + 2) / 5) as u8,
                    ((a0 + 4 * a1 + 2) / 5) as u8,
                    0,
                    255,
                ]
            };
            let mut a_bits = 0u64;
            for i in 0..6 {
                a_bits |= (b[2 + i] as u64) << (i * 8);
            }
            let c0 = u16::from_le_bytes([b[8], b[9]]);
            let c1 = u16::from_le_bytes([b[10], b[11]]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let cpal: [[u8; 3]; 4] = if c0 > c1 {
                [
                    [p0[0] as u8, p0[1] as u8, p0[2] as u8],
                    [p1[0] as u8, p1[1] as u8, p1[2] as u8],
                    [((2 * p0[0] + p1[0] + 1) / 3) as u8, ((2 * p0[1] + p1[1] + 1) / 3) as u8, ((2 * p0[2] + p1[2] + 1) / 3) as u8],
                    [((p0[0] + 2 * p1[0] + 1) / 3) as u8, ((p0[1] + 2 * p1[1] + 1) / 3) as u8, ((p0[2] + 2 * p1[2] + 1) / 3) as u8],
                ]
            } else {
                [
                    [p0[0] as u8, p0[1] as u8, p0[2] as u8],
                    [p1[0] as u8, p1[1] as u8, p1[2] as u8],
                    [((p0[0] + p1[0]) / 2) as u8, ((p0[1] + p1[1]) / 2) as u8, ((p0[2] + p1[2]) / 2) as u8],
                    [0, 0, 0],
                ]
            };
            let c_bits = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
            for py in 0..4 {
                let row = (by * 4 + py) * width + bx * 4;
                for px in 0..4 {
                    let i = py * 4 + px;
                    let rgb = cpal[((c_bits >> (i * 2)) & 3) as usize];
                    let a = apal[((a_bits >> (i * 3)) & 7) as usize];
                    let o = (row + px) * 4;
                    out[o] = rgb[0];
                    out[o + 1] = rgb[1];
                    out[o + 2] = rgb[2];
                    out[o + 3] = a;
                }
            }
        }
    }
    out
}

/// One synthesized texel.
struct Texel {
    /// Relief height, 0..1.
    h: f32,
    /// Albedo multiplier, 0..2.
    rgb: [f32; 3],
    rough: f32,
}

type Synth = fn(f32, f32) -> Texel;

/// Per-layer synthesizer and normal strength, indexed by material id.
fn synth_for(layer: u8) -> (Synth, f32) {
    match layer {
        MAT_TERRAIN => (soil, 3.4),
        MAT_STONE => (brick, 5.0),
        MAT_WOOD => (wood, 4.5),
        MAT_CLOTH => (cloth, 1.3),
        MAT_PLAIN => (polymer, 0.30),
        MAT_PAINT => (paint, 2.2),
        MAT_CONCRETE => (concrete, 4.0),
        MAT_FOLIAGE => (foliage, 1.4),
        CUTICLE_LAYER => (cuticle, 1.12),
        MAT_RESIN => (resin, 7.0),
        MAT_SKIN => (skin, 0.9),
        MAT_GUNMETAL => (gunmetal, 0.16),
        MAT_BARK => (bark, 6.0),
        MAT_ROCK => (rock, 4.2),
        MAT_CAMO => (camo, 0.9),
        MAT_TWILL => (twill, 0.5),
        MAT_MOLDED => (molded, 0.22),
        MAT_ANODIZED => (anodized, 0.10),
        MAT_RIPPLE => (ripple, 3.2),
        SNOW_LAYER => (snow, 5.0),
        ICE_LAYER => (ice, 1.2),
        SAND_LAYER => (sand, 3.8),
        ASPHALT_LAYER => (asphalt, 3.6),
        POLISHED_FLOOR_LAYER => (polished_floor, 1.8),
        WOOD_FINE_LAYER => (wood_fine, 1.6),
        _ => (chitin, 3.0),
    }
}

/// Both slices of one layer, one after the other. `None` for materials without a texture.
pub fn layer_pixels(layer: u8) -> Option<Vec<u8>> {
    ((layer as usize) < MAT_COUNT).then(|| both_slices(layer))
}

/// The same for the leaves of PHOTOREAL, which have no material id.
pub fn cuticle_pixels() -> Vec<u8> {
    both_slices(CUTICLE_LAYER)
}

fn both_slices(layer: u8) -> Vec<u8> {
    let bytes = TEX_SIZE * TEX_SIZE * 4;
    let mut out = vec![0u8; bytes * 2];
    let (ar, nh) = out.split_at_mut(bytes);
    build_layer(layer, ar, nh);
    out
}

/// Writes one layer (level 0) into its `albedo_roughness` and `normal_height` slices.
fn build_layer(layer: u8, ar_out: &mut [u8], nh_out: &mut [u8]) {
    let (synth, strength) = synth_for(layer);
    let inv = 1.0 / TEX_SIZE as f32;
    let mask = TEX_SIZE - 1;
    let mut height = vec![0.0f32; TEX_SIZE * TEX_SIZE];
    for y in 0..TEX_SIZE {
        for x in 0..TEX_SIZE {
            let i = y * TEX_SIZE + x;
            let t = synth(x as f32 * inv, y as f32 * inv);
            height[i] = t.h.clamp(0.0, 1.0);
            for c in 0..3 {
                ar_out[i * 4 + c] = to_u8(t.rgb[c] * 0.5);
            }
            ar_out[i * 4 + 3] = to_u8(t.rough);
        }
    }
    let at = |x: usize, y: usize| height[(y & mask) * TEX_SIZE + (x & mask)];
    for y in 0..TEX_SIZE {
        let (ym, yp) = (y + TEX_SIZE - 1, y + 1);
        for x in 0..TEX_SIZE {
            let (xm, xp) = (x + TEX_SIZE - 1, x + 1);
            // Tileable 3x3 Sobel filter for tangent-space normals.
            let dhdx = (at(xp, ym) + 2.0 * at(xp, y) + at(xp, yp)) - (at(xm, ym) + 2.0 * at(xm, y) + at(xm, yp));
            let dhdy = (at(xm, yp) + 2.0 * at(x, yp) + at(xp, yp)) - (at(xm, ym) + 2.0 * at(x, ym) + at(xp, ym));
            let (nx, ny) = (-dhdx * strength, -dhdy * strength);
            let inv_len = 1.0 / (nx * nx + ny * ny + 1.0).sqrt();

            // Cavity AO: how far this texel sits below its neighborhood at two radii.
            let h = at(x, y);
            let mut avg = 0.0;
            for r in [4usize, 10] {
                let (xl, yl) = (x + TEX_SIZE - r, y + TEX_SIZE - r);
                avg += at(x + r, y) + at(xl, y) + at(x, y + r) + at(x, yl);
                avg += at(x + r, y + r) + at(xl, yl) + at(x + r, yl) + at(xl, y + r);
            }
            let ao = (1.0 - (avg / 16.0 - h).max(0.0) * 1.9).clamp(0.25, 1.0);

            let o = (y * TEX_SIZE + x) * 4;
            nh_out[o] = to_u8(nx * inv_len * 0.5 + 0.5);
            nh_out[o + 1] = to_u8(ny * inv_len * 0.5 + 0.5);
            nh_out[o + 2] = to_u8(ao);
            nh_out[o + 3] = to_u8(h);
            // Part of the cavity AO is baked into the albedo so TOASTER (one fetch) sees it too.
            let k = 0.45 + 0.55 * ao;
            for c in 0..3 {
                ar_out[o + c] = (ar_out[o + c] as f32 * k) as u8;
            }
        }
    }
}

/// Level 0 of every albedo + roughness layer, for the scene export.
pub fn albedo_roughness_level0() -> Vec<u8> {
    let layer_bytes = TEX_SIZE * TEX_SIZE * 4;
    let mut out = vec![0u8; layer_bytes * LAYER_COUNT];
    let mut unused = vec![0u8; layer_bytes];
    for (layer, ar) in out.chunks_mut(layer_bytes).enumerate() {
        build_layer(layer as u8, ar, &mut unused);
    }
    out
}

/// Repeating sampler of the materials.
pub(crate) fn material_sampler(device: &wgpu::Device, anisotropy: u16) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("procedural_material_sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        anisotropy_clamp: anisotropy.clamp(1, 16),
        ..Default::default()
    })
}

impl ProceduralTextures {
    /// Wants every layer when `lazy` is false. Otherwise none: `load` asks for the ones a scene uses.
    /// They are made by [`Self::prepare`]. `compress` asks for BC7, which is used if the device can read it,
    /// and `cache` is the folder to keep it in: compressing takes longer than making the layers.
    /// The exact normals are kept there too, so that changing the mode does not stop the game.
    pub fn new(device: &wgpu::Device, lazy: bool, compress: bool, cache: Option<PathBuf>) -> Self {
        let can_compress = compress && device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        let formats = [if can_compress { ArrayFormat::Bc7 } else { ArrayFormat::Rgba8 }; 2];
        let [(albedo_roughness, albedo_roughness_view), (normal_height, normal_height_view)] = [0, 1].map(|k| array(device, k, TEX_SIZE, formats[k]));
        Self {
            albedo_roughness_view,
            normal_height_view,
            sampler: material_sampler(device, 1),
            albedo_roughness,
            normal_height,
            size: TEX_SIZE,
            formats,
            can_compress,
            wanted: [!lazy; LAYER_COUNT],
            made: [[false; LAYER_COUNT]; 2],
            pack: None,
            cache,
        }
    }

    /// Chooses BC7 or RGBA8 from the next [`Self::prepare`] on.
    pub fn set_compressed(&mut self, device: &wgpu::Device, on: bool) {
        self.can_compress = on && device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    }

    /// Asks for more `layers`.
    pub fn load(&mut self, layers: impl Iterator<Item = usize>) {
        for layer in layers.filter(|&l| l < LAYER_COUNT) {
            self.wanted[layer] = true;
        }
    }

    /// Replaces some layers from the next [`Self::prepare`] on, or none of them.
    pub fn set_pack(&mut self, pack: Option<&TexturePack<'static>>) {
        if pack.is_none() && self.pack.is_none() {
            return;
        }
        for &(layer, ..) in pack.iter().flat_map(|p| &p.layers) {
            self.wanted[layer] = true;
        }
        // Whole arrays, which is what the cache keeps.
        self.made = [[false; LAYER_COUNT]; 2];
        self.pack = pack.cloned();
    }

    /// Makes what is missing and sends it to the GPU. `exact_normals` keeps the normals in RGBA8.
    /// `true` if a view is new, because the size or the format of an array changed.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, exact_normals: bool) -> bool {
        let size = self.pack.as_ref().map_or(TEX_SIZE, |p| p.size);
        let albedo_fmt = if self.can_compress { ArrayFormat::Bc7 } else { ArrayFormat::Rgba8 };
        let normal_fmt = if !self.can_compress || exact_normals {
            ArrayFormat::Rgba8
        } else if self.pack.as_ref().is_some_and(|p| p.stored == Stored::Bc7Bc5) {
            ArrayFormat::Bc5
        } else {
            ArrayFormat::Bc7
        };
        let formats = [albedo_fmt, normal_fmt];
        let resized = size != self.size;
        let stale = [0, 1].map(|k| resized || formats[k] != self.formats[k]);
        (self.size, self.formats) = (size, formats);
        for k in (0..2).filter(|&k| stale[k]) {
            let (texture, view) = array(device, k, size, formats[k]);
            if k == 0 {
                (self.albedo_roughness, self.albedo_roughness_view) = (texture, view);
            } else {
                (self.normal_height, self.normal_height_view) = (texture, view);
            }
            self.made[k] = [false; LAYER_COUNT];
        }
        let missing: Vec<(usize, Want)> = (0..LAYER_COUNT)
            .filter(|&l| self.wanted[l])
            .map(|l| (l, [0, 1].map(|k| (!self.made[k][l]).then_some(formats[k]))))
            .filter(|(_, want)| want.iter().any(Option::is_some))
            .collect();
        if !missing.is_empty() {
            self.fill(queue, &missing);
            for &(layer, _) in &missing {
                self.made[0][layer] = true;
                self.made[1][layer] = true;
            }
        }
        stale[0] || stale[1]
    }

    fn fill(&self, queue: &wgpu::Queue, missing: &[(usize, Want)]) {
        let (size, pack) = (self.size, self.pack.as_ref());
        // A pack that is already in BC7 or BC7+BC5 has nothing to keep in the disk cache.
        let cache = self.cache.as_deref().filter(|_| {
            self.can_compress
                && size == TEX_SIZE
                && pack.is_none_or(|p| !matches!(p.stored, Stored::Bc7 | Stored::Bc7Bc5))
        });
        let key = pack.filter(|_| cache.is_some()).map_or(BAKE_KEY, |p| fnv(BAKE_KEY, p.data));
        let id = |array: usize| BakeId { array, format: self.formats[array], packed: pack.is_some(), key };
        let asked = |array: usize| missing.iter().any(|(_, want)| want[array].is_some());
        let baked = [0, 1].map(|array| cache.filter(|_| asked(array)).and_then(|folder| Baked::read(folder, id(array))));
        let build = |k: usize| {
            let (layer, mut want) = missing[k];
            let ready = [0, 1].map(|array| baked[array].as_ref().filter(|_| want[array].is_some()).map(|b| b.mips(layer)));
            for array in 0..2 {
                want[array] = want[array].filter(|_| ready[array].is_none());
            }
            let mut slices = if want == [None; 2] {
                [Mips::new(), Mips::new()]
            } else {
                pack.and_then(|p| p.mips(layer, want)).unwrap_or_else(|| procedural_mips(layer, size, want))
            };
            for (slice, ready) in slices.iter_mut().zip(ready) {
                if let Some(ready) = ready {
                    *slice = ready;
                }
            }
            slices
        };
        let whole = missing.len() == LAYER_COUNT;
        let keep = [0, 1].map(|array| cache.filter(|_| whole && baked[array].is_none() && missing.iter().all(|(_, want)| want[array].is_some())));
        let mut kept = keep.map(|folder| vec![Mips::new(); if folder.is_some() { LAYER_COUNT } else { 0 }]);
        build_and_use(missing.len(), build, |k, slices| {
            let layer = missing[k].0;
            for (array, mips) in slices.into_iter().enumerate() {
                upload(queue, [&self.albedo_roughness, &self.normal_height][array], layer, &mips, size, self.formats[array].is_compressed());
                if let Some(slot) = kept[array].get_mut(layer) {
                    *slot = mips;
                }
            }
            // Sends it now: the copies that wait for the next frame would keep every layer in memory.
            queue.submit([]);
        });
        for array in 0..2 {
            if let Some(Err(error)) = keep[array].map(|folder| Baked::write(folder, id(array), &kept[array])) {
                println!("[renderer] textures not kept for the next start: {error}");
            }
        }
    }

    /// GPU memory of both arrays.
    pub fn bytes(&self) -> u64 {
        self.formats.map(|f| (slice_bytes(self.size, f.is_compressed()) * LAYER_COUNT) as u64).iter().sum()
    }

    /// Mips over those of a layer of `TEX_SIZE`: 0, 1 or 2. The shaders add them to their level.
    pub(crate) fn extra_mips(&self) -> u32 {
        (self.size / TEX_SIZE).ilog2()
    }
}

/// An empty array: 0 for the albedo and 1 for the normals.
fn array(device: &wgpu::Device, which: usize, size: usize, format: ArrayFormat) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(["material_albedo_roughness_array", "material_normal_height_array"][which]),
        size: wgpu::Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: LAYER_COUNT as u32 },
        mip_level_count: size.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: format.wgpu_format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        array_layer_count: Some(LAYER_COUNT as u32),
        ..Default::default()
    });
    (texture, view)
}

fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: usize, mips: &Mips, size: usize, compressed: bool) {
    for (level, (data, size)) in mips.iter().zip(mip_sizes(size)).enumerate() {
        // Whole blocks, also for the mips smaller than one.
        let (side, bytes_per_row, rows) = if compressed { (size.next_multiple_of(4), size.div_ceil(4) * 16, size.div_ceil(4)) } else { (size, size * 4, size) };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                aspect: wgpu::TextureAspect::All,
            },
            crate::uploads::payload(crate::uploads::Kind::Texture, data),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row as u32), rows_per_image: Some(rows as u32) },
            wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        );
    }
}

/// Wind waves: many tileable wave trains around one direction, with sharp crests and flat troughs.
fn ripple(u: f32, v: f32) -> Texel {
    /// Direction of each train in whole waves per tile, so the edges match, and its profile along
    /// one tile. The profile only depends on `kx * x + ky * y` modulo the tile, so it is a table.
    struct Train {
        kx: i32,
        ky: i32,
        profile: Vec<f32>,
    }
    static TRAINS: std::sync::OnceLock<Vec<Train>> = std::sync::OnceLock::new();
    let trains = TRAINS.get_or_init(|| {
        let mut total = 0.0;
        let mut trains: Vec<Train> = (0..26)
            .map(|k| {
                let a = k as f32 * 2.399;
                let size = 2.0 + 21.0 * ((k as f32 + 0.5) / 26.0).powf(1.5);
                let dir = 0.7 + 1.25 * a.sin();
                let (kx, ky) = ((dir.cos() * size).round(), (dir.sin() * size).round());
                let amp = 1.0 / (kx * kx + ky * ky).max(1.0).sqrt().powf(1.05);
                total += amp;
                let at = |n: usize| amp * (1.5 * ((TAU * n as f32 / TEX_SIZE as f32 + a * 5.1).sin() - 1.0)).exp();
                Train { kx: kx as i32, ky: ky as i32, profile: (0..TEX_SIZE).map(at).collect() }
            })
            .collect();
        trains.iter_mut().flat_map(|t| &mut t.profile).for_each(|p| *p *= 1.7 / total);
        trains
    });
    let (x, y) = ((u * TEX_SIZE as f32).round() as i32, (v * TEX_SIZE as f32).round() as i32);
    let h: f32 = trains.iter().map(|t| t.profile[(t.kx * x + t.ky * y).rem_euclid(TEX_SIZE as i32) as usize]).sum();
    Texel { h: h.min(1.0), rgb: [1.0; 3], rough: 0.1 }
}

#[inline]
fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash2(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n = n ^ (n >> 16);
    (n as f32) * (1.0 / 4_294_967_295.0)
}

/// Strictly tileable value noise when `period` is a power of two.
#[inline]
fn tile_noise(u: f32, v: f32, period: u32, seed: u32) -> f32 {
    let mask = period - 1;
    let fx = u * period as f32;
    let fy = v * period as f32;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);

    let ix0 = (x0 as u32) & mask;
    let ix1 = (ix0 + 1) & mask;
    let iy0 = (y0 as u32) & mask;
    let iy1 = (iy0 + 1) & mask;

    let n00 = hash2(ix0, iy0, seed);
    let n10 = hash2(ix1, iy0, seed);
    let n01 = hash2(ix0, iy1, seed);
    let n11 = hash2(ix1, iy1, seed);

    lerp(lerp(n00, n10, sx), lerp(n01, n11, sx), sy)
}

#[inline]
fn tile_fbm(u: f32, v: f32, base_period: u32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut period = base_period;
    for i in 0..octaves {
        sum += tile_noise(u, v, period, seed.wrapping_add(i * 19)) * amp;
        norm += amp;
        amp *= 0.5;
        period <<= 1;
    }
    sum / norm
}

/// Tileable Worley noise: returns (F1, F2, cell hash) with distances in cell units.
fn worley(u: f32, v: f32, period: u32, seed: u32) -> (f32, f32, f32) {
    worley_aniso(u, v, [period, period], seed)
}

/// Worley noise with independent cell counts along U and V.
fn worley_aniso(u: f32, v: f32, period: [u32; 2], seed: u32) -> (f32, f32, f32) {
    let (fx, fy) = (u * period[0] as f32, v * period[1] as f32);
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0.0);
    for oy in -1..=1 {
        for ox in -1..=1 {
            let (cx, cy) = (ix + ox, iy + oy);
            let (wx, wy) = (cx.rem_euclid(period[0] as i32) as u32, cy.rem_euclid(period[1] as i32) as u32);
            let dx = cx as f32 + hash2(wx, wy, seed) - fx;
            let dy = cy as f32 + hash2(wx, wy, seed ^ 0x9E37) - fy;
            let d = (dx * dx + dy * dy).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = hash2(wx, wy, seed ^ 0x51F1);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

#[inline]
fn wrap01(x: f32) -> f32 {
    x - x.floor()
}

/// Ridged fbm: 1 on thin crease lines, 0 elsewhere. `w` = line half-width in noise units.
#[inline]
fn crease(u: f32, v: f32, period: u32, octaves: u32, seed: u32, w: f32) -> f32 {
    1.0 - smoothstep(0.0, w, (tile_fbm(u, v, period, octaves, seed) - 0.5).abs())
}

#[inline]
fn grey(k: f32) -> [f32; 3] {
    [k, k, k]
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

#[inline]
fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// 0: trampled soil: clods, embedded pebbles, dead grass fibers and shallow damp patches.
fn soil(u: f32, v: f32) -> Texel {
    let macro_n = tile_fbm(u, v, 4, 5, 11);
    let fine = tile_fbm(u, v, 32, 4, 37);
    let (c1, c2, cid) = worley(u, v, 22, 71);
    let (p1, _, pid) = worley(u, v, 40, 73);
    let clod = smoothstep(0.02, 0.35, c2 - c1);
    let pebble = if pid > 0.88 { 1.0 - smoothstep(0.14, 0.36, p1) } else { 0.0 };
    // Short fibers: thin creases of two anisotropic noises.
    let fiber = (1.0 - smoothstep(0.0, 0.05, (tile_noise(u, wrap01(v + u), 64, 91) - 0.5).abs()))
        .max(1.0 - smoothstep(0.0, 0.05, (tile_noise(wrap01(u + 2.0 * v), v, 64, 93) - 0.5).abs()))
        * smoothstep(0.45, 0.65, tile_fbm(u, v, 8, 3, 97));
    let damp = 1.0 - smoothstep(0.34, 0.47, macro_n);

    let h = 0.18 + macro_n * 0.36 + clod * 0.12 * (1.0 - damp) + fine * 0.22 + pebble * 0.26 + fiber * 0.07;
    let h = lerp(h, 0.24 + fine * 0.07, damp * 0.8);
    let tone = lerp(0.62, 1.22, fine * 0.80 + macro_n * 0.20) * lerp(0.90, 1.08, cid);
    let mut rgb = [tone * 1.04, tone, tone * 0.93];
    rgb = mix3(rgb, [1.50, 1.42, 0.98], fiber * 0.42);
    rgb = mix3(rgb, scale3([1.42, 1.40, 1.36], lerp(0.70, 1.1, pid)), pebble * 0.45);
    rgb = scale3(rgb, lerp(1.0, 0.84, damp));
    Texel { h, rgb, rough: lerp(0.93 - pebble * 0.2, 0.46 + fine * 0.2, damp * 0.85) }
}

/// 1: running-bond brick with chipped arrises, recessed mortar and salt stains.
fn brick(u: f32, v: f32) -> Texel {
    let (rows, cols) = (12.0f32, 4.0f32);
    let wu = u + (tile_noise(u, v, 32, 151) - 0.5) * 0.010;
    let wv = v + (tile_noise(u, v, 32, 153) - 0.5) * 0.008;
    let rf = wrap01(wv) * rows;
    let row = rf.floor();
    let cf = wrap01(wu) * cols + if row as u32 % 2 == 1 { 0.5 } else { 0.0 };
    let col = cf.floor() as u32 % cols as u32;
    let (fx, fy) = (cf - cf.floor(), rf - row);
    let grain = tile_fbm(u, v, 32, 4, 229);
    let chip = tile_fbm(u, v, 16, 3, 233) * 0.05;
    let ex = fx.min(1.0 - fx) * (rows / cols) - chip;
    let ey = fy.min(1.0 - fy) - chip;
    let face = smoothstep(0.035, 0.12, ex.min(ey));
    let id = hash2(col, row as u32, 211);
    let pits = smoothstep(0.72, 0.9, tile_noise(u, v, 128, 257)) * face;
    let stain = smoothstep(0.52, 0.76, tile_fbm(u, v, 4, 4, 263));

    let h = lerp(0.22 + grain * 0.14, 0.68 + id * 0.12 + (grain - 0.5) * 0.24 - pits * 0.2, face);
    let tone = lerp(0.68, 1.22, id) * lerp(0.78, 1.16, grain);
    let burnt = if id > 0.86 { 0.60 } else { 1.0 };
    let rgb = mix3(scale3([1.10, 1.06, 0.98], 0.92 + grain * 0.3), scale3([1.06, 0.96, 0.92], tone * burnt), face);
    let rgb = mix3(rgb, [1.35, 1.33, 1.28], stain * 0.30);
    Texel { h, rgb, rough: 0.84 + grain * 0.12 }
}

/// 2: weathered planks: flowing grain, knots, splits and nail heads.
fn wood(u: f32, v: f32) -> Texel {
    let planks = 5.0f32;
    let pf = v * planks;
    let id = pf.floor() as u32 % 5;
    let fy = pf - pf.floor();
    let rnd = hash2(id, 13, 307);
    let joint = hash2(id, 29, 317);
    let du = (wrap01(u - joint + 0.5) - 0.5).abs();
    let seam = (1.0 - smoothstep(0.02, 0.055, fy.min(1.0 - fy))).max(1.0 - smoothstep(0.002, 0.006, du));

    let flow = tile_fbm(u, v, 4, 3, 331 + id * 17);
    let rings = ((v * 11.0 + rnd * 7.0 + flow * 2.6) * TAU).sin() * 0.5 + 0.5;
    let fiber = tile_noise(u, v, 8, 353) * 0.2 + tile_noise(wrap01(u * 2.0), wrap01(v * 32.0), 8, 379) * 0.4
        + tile_noise(wrap01(u * 2.0), wrap01(v * 16.0), 16, 383) * 0.4;
    let split = (1.0 - smoothstep(0.0, 0.03, (tile_noise(wrap01(u * 2.0), wrap01(v * 24.0), 4, 389) - 0.5).abs()))
        * smoothstep(0.55, 0.75, tile_noise(u, v, 8, 397));
    let kx = wrap01(u - hash2(id, 5, 401) + 0.5) - 0.5;
    let ky = (fy - 0.5) / planks;
    let kd = (kx * kx + ky * ky * 2.2).sqrt();
    let knot = if rnd > 0.35 { 1.0 - smoothstep(0.012, 0.034, kd) } else { 0.0 };
    let nail_x = (du - 0.022).abs();
    let nail = 1.0 - smoothstep(0.004, 0.006, (nail_x * nail_x + ((fy - 0.5).abs() - 0.28).powi(2) / 25.0).sqrt());

    let h = lerp(0.74 + rnd * 0.1 + (fiber - 0.5) * 0.28 + (rings - 0.5) * 0.07 - split * 0.30 - knot * 0.1, 0.06, seam);
    let tone = lerp(0.74, 1.22, rnd) * lerp(0.72, 1.18, fiber * 0.65 + rings * 0.35);
    let silver = smoothstep(0.4, 0.8, tile_fbm(u, v, 4, 3, 409)) * 0.45;
    let mut rgb = mix3([tone * 1.06, tone, tone * 0.90], grey(tone * 1.10), silver);
    rgb = scale3(rgb, (1.0 - split * 0.55) * (1.0 - knot * 0.55) * lerp(1.0, 0.30, seam));
    rgb = mix3(rgb, [0.50, 0.40, 0.34], nail);
    Texel { h, rgb, rough: lerp(0.72 + (1.0 - fiber) * 0.18, 0.95, seam) - nail * 0.3 }
}

/// 3: heavy woven nylon / burlap with fold creases and ingrained dust.
fn cloth(u: f32, v: f32) -> Texel {
    let (weave, over) = weave(u, v, 64.0);
    let folds = tile_fbm(u, v, 4, 4, 419);
    let dust = tile_fbm(u, v, 8, 4, 421);
    let h = 0.20 + weave * 0.26 + folds * 0.44;
    let tone = lerp(0.72, 1.12, weave) * lerp(0.80, 1.16, folds) * lerp(0.96, 1.04, over);
    let rgb = mix3(grey(tone), [1.30, 1.20, 1.02], smoothstep(0.52, 0.8, dust) * 0.28);
    Texel { h, rgb, rough: 0.90 + (1.0 - weave) * 0.07 }
}

/// 15: uniform twill: diagonal ribs over fine threads, faint wear.
fn twill(u: f32, v: f32) -> Texel {
    const THREADS: f32 = 128.0;
    let rib = 0.5 + 0.5 * ((u + v) * THREADS * 0.5 * std::f32::consts::TAU).sin();
    let thread = 0.5 + 0.5 * (v * THREADS * std::f32::consts::TAU).sin();
    let wear = tile_fbm(u, v, 4, 4, 443);
    let h = 0.30 + rib * 0.20 + thread * 0.08 + wear * 0.20;
    let tone = lerp(0.93, 1.05, rib) * lerp(0.88, 1.12, wear);
    Texel { h, rgb: grey(tone), rough: 0.84 + (1.0 - rib) * 0.08 }
}

/// Plain weave height (0..1) and which thread set is on top.
fn weave(u: f32, v: f32, threads: f32) -> (f32, f32) {
    let (x, y) = (u * threads, v * threads);
    let over = ((x.floor() as i32 + y.floor() as i32) & 1) as f32;
    let (fx, fy) = (x - x.floor() - 0.5, y - y.floor() - 0.5);
    let warp = (1.0 - (2.0 * fx).powi(2)).max(0.0).sqrt() * (0.62 + 0.38 * (fy * std::f32::consts::PI).cos());
    let weft = (1.0 - (2.0 * fy).powi(2)).max(0.0).sqrt() * (0.62 + 0.38 * (fx * std::f32::consts::PI).cos());
    (if over > 0.5 { warp.max(weft * 0.6) } else { weft.max(warp * 0.6) }, over)
}

/// 4: injection-molded polymer / rubber: fine stipple, faint scuffs.
fn polymer(u: f32, v: f32) -> Texel {
    let grain = tile_noise(u, v, 256, 431);
    let wear = tile_fbm(u, v, 4, 4, 433);
    let scuff = crease(u, v, 8, 2, 439, 0.010) * smoothstep(0.5, 0.7, wear);
    let k = 0.90 + grain * 0.12 + wear * 0.10 + scuff * 0.35;
    Texel { h: 0.45 + grain * 0.22 - scuff * 0.1, rgb: grey(k), rough: 0.50 + wear * 0.22 + grain * 0.06 }
}

/// 5: painted sheet metal: chips to primer/steel, rust bleeding, vertical grime streaks.
fn paint(u: f32, v: f32) -> Texel {
    let wear = tile_fbm(u, v, 8, 5, 443);
    let chip = smoothstep(0.700, 0.715, wear);
    let halo = smoothstep(0.63, 0.71, wear) * (1.0 - chip);
    let streak = tile_noise(wrap01(u * 4.0), v, 8, 449) * 0.5 + tile_noise(wrap01(u * 8.0), v, 8, 457) * 0.5;
    let dirt = tile_fbm(u, v, 4, 4, 461);
    let rust_n = tile_fbm(u, v, 32, 3, 463);
    let tone = lerp(0.78, 1.10, dirt) * lerp(0.86, 1.05, streak);
    let mut rgb = mix3(grey(tone), [1.05, 0.62, 0.38], halo * 0.55);
    rgb = mix3(rgb, scale3([0.95, 0.52, 0.30], 0.5 + rust_n), chip * 0.85);
    let h = 0.62 - chip * 0.20 + rust_n * chip * 0.12 + dirt * 0.04;
    Texel { h, rgb, rough: lerp(0.42 + dirt * 0.26, 0.90, (chip + halo * 0.5).min(1.0)) }
}

/// 6: cast concrete: form-board seams, bug holes, hairline cracks, water stains.
fn concrete(u: f32, v: f32) -> Texel {
    let macro_n = tile_fbm(u, v, 4, 5, 467);
    let grain = tile_noise(u, v, 256, 479) * 0.5 + tile_noise(u, v, 128, 487) * 0.5;
    let (f1, _, id) = worley(u, v, 28, 491);
    let hole = if id > 0.70 { 1.0 - smoothstep(0.05, 0.05 + id * 0.16, f1) } else { 0.0 };
    let crack = crease(u, v, 4, 5, 499, 0.0075) * smoothstep(0.42, 0.60, tile_fbm(u, v, 4, 2, 503));
    let board = 1.0 - smoothstep(0.0, 0.006, (wrap01(v * 4.0 + 0.5) - 0.5).abs() * 0.25);
    let stain = smoothstep(0.45, 0.75, tile_fbm(wrap01(u * 2.0), v, 4, 4, 509));
    let h = 0.60 + (macro_n - 0.5) * 0.36 + (grain - 0.5) * 0.12 - hole * 0.42 - crack * 0.45 + board * 0.06;
    let tone = lerp(0.76, 1.20, macro_n) * lerp(0.90, 1.08, grain) * (1.0 - hole * 0.45) * (1.0 - crack * 0.60);
    let rgb = mix3([tone * 1.01, tone, tone * 0.97], scale3([0.74, 0.70, 0.62], tone), stain * 0.55);
    Texel { h, rgb, rough: 0.82 + grain * 0.12 }
}

/// 7: needle / leaf clusters: overlapping strokes with bright tips and dark gaps.
fn foliage(u: f32, v: f32) -> Texel {
    let (a1, a2, id) = worley(u, v, 32, 521);
    let (b1, _, id2) = worley(u, wrap01(v + 0.013), 64, 523);
    let leaf = smoothstep(0.0, 0.30, a2 - a1);
    let tuft = tile_fbm(u, v, 8, 3, 541);
    let h = leaf * 0.55 + (1.0 - b1.min(1.0)) * 0.35;
    let tone = lerp(0.55, 1.35, h) * lerp(0.75, 1.20, tuft) * lerp(0.85, 1.12, id);
    let rgb = mix3([tone * 0.94, tone, tone * 0.82], [1.35, 1.12, 0.60], if id2 > 0.90 { 0.40 } else { 0.0 });
    Texel { h, rgb, rough: 0.70 + (1.0 - leaf) * 0.22 }
}

/// 19 (PHOTOREAL only): leaf tissue: shallow cuticle relief and lower-frequency
/// pigment distribution. The geometry provides the leaf silhouettes, so
/// do not paint a second needle/cluster pattern onto the leaf surface.
/// Tile coordinates are object-space projections, not botanical leaf UVs;
/// these are fine tissue-scale variations, not a model of actual venation.
fn cuticle(u: f32, v: f32) -> Texel {
    let tissue = tile_fbm(u, v, 4, 4, 541);
    let wax = tile_noise(u, v, 32, 547);
    let (f1, f2, _) = worley(u, v, 24, 521);
    let cell = 1.0-smoothstep(0.015,0.17,f2-f1);
    let pigment = (tissue-0.5)*0.43 + (wax-0.5)*0.12 + cell*0.050;
    // Keep mean modulation near prior baked foliage layer; retain
    // authored geometry tint. Small color differences from tissue scale.
    let tone = 0.94+pigment;
    let rgb = [tone*0.95, tone, tone*0.81];
    let h = 0.52+(wax-0.5)*0.14+(tissue-0.5)*0.16+cell*0.055;
    // Rougher than a wet plastic surface, but not uniformly matte.
    let rough = 0.48+0.18*tissue+0.055*cell;
    Texel {h,rgb,rough}
}

/// 8: resin: parallel cable ribs warped by flow, vertebral beads and drool-wet hollows.
fn resin(u: f32, v: f32) -> Texel {
    let warp = tile_fbm(u, v, 4, 3, 547);
    let warp2 = tile_fbm(u, v, 4, 3, 557);
    let r = (((u + warp * 0.20) * 9.0) * TAU).sin() * 0.5 + 0.5;
    let rib = r.powf(0.6);
    let bead = (((v + warp2 * 0.12) * 26.0) * TAU).sin() * 0.5 + 0.5;
    let big = smoothstep(0.42, 0.62, tile_fbm(u, v, 4, 2, 563));
    let fine = tile_fbm(u, v, 32, 3, 569);
    let (f1, f2, _) = worley(u, v, 9, 571);
    let web = 1.0 - smoothstep(0.02, 0.16, f2 - f1);
    let h = lerp(rib * (0.58 + bead * 0.26), 0.30 + web * 0.46, big) + fine * 0.14;
    let tone = lerp(0.42, 1.38, h.min(1.0)) * lerp(0.88, 1.10, fine);
    Texel { h, rgb: [tone * 0.97, tone * 1.01, tone], rough: 0.26 + fine * 0.22 + (1.0 - h).max(0.0) * 0.18 }
}

/// 9: skin: pores, blotches and faint subsurface veins.
fn skin(u: f32, v: f32) -> Texel {
    let (p1, p2, _) = worley(u, v, 80, 577);
    let pore = smoothstep(0.0, 0.25, p2 - p1);
    let blotch = tile_fbm(u, v, 8, 4, 587);
    let vein = crease(u, v, 4, 3, 593, 0.022) * smoothstep(0.45, 0.65, tile_fbm(u, v, 4, 2, 599));
    let tone = lerp(0.84, 1.12, blotch) * lerp(0.90, 1.03, pore);
    let mut rgb = mix3(grey(tone), [1.14, 0.84, 0.78], smoothstep(0.50, 0.72, blotch) * 0.45);
    rgb = mix3(rgb, [0.72, 0.76, 0.88], vein * 0.40);
    Texel { h: 0.4 + pore * 0.24 + blotch * 0.2 + vein * 0.08, rgb, rough: 0.52 + blotch * 0.16 }
}

/// 10: parkerized / anodized steel: brushed micro-lines, handling polish, oil smudges.
fn gunmetal(u: f32, v: f32) -> Texel {
    let brush = tile_noise(wrap01(u * 8.0), v, 8, 601) * 0.3 + tile_noise(u, v, 256, 607) * 0.7;
    let smudge = tile_fbm(u, v, 4, 4, 613);
    let scratch = crease(u, v, 8, 2, 617, 0.006) * smoothstep(0.52, 0.68, smudge);
    let k = 0.86 + brush * 0.12 + smudge * 0.16 + scratch * 0.75;
    Texel { h: 0.5 + brush * 0.12 - scratch * 0.12, rgb: [k, k, k * 1.02], rough: 0.34 + smudge * 0.20 + brush * 0.06 - scratch * 0.1 }
}

/// Weapon polymer: sub-millimeter spark-eroded grain, polished where hands rub it.
fn molded(u: f32, v: f32) -> Texel {
    let grain = tile_noise(u, v, 170, 701) * 0.6 + tile_noise(u, v, 256, 709) * 0.4;
    let rub = tile_fbm(u, v, 3, 4, 719);
    let k = 0.94 + grain * 0.08 + rub * 0.08;
    Texel { h: 0.35 + grain * 0.3, rgb: grey(k), rough: 0.70 - rub * 0.22 + grain * 0.08 }
}

/// Black anodized metal: blasted micro texture, faint handling marks and sparse hairlines.
fn anodized(u: f32, v: f32) -> Texel {
    let blast = tile_noise(u, v, 256, 727);
    let marks = tile_fbm(u, v, 4, 4, 733);
    let hair = smoothstep(0.93, 0.99, tile_fbm(wrap01(u + v), wrap01(v * 24.0), 24, 2, 739));
    let k = 0.92 + blast * 0.07 + marks * 0.12 + hair * 0.35;
    Texel { h: 0.4 + blast * 0.2, rgb: grey(k), rough: 0.56 - marks * 0.18 + blast * 0.05 }
}

/// 11: furrowed conifer bark (furrows run along V).
fn bark(u: f32, v: f32) -> Texel {
    let warp = tile_fbm(u, v, 4, 3, 619);
    let (f1, f2, id) = worley_aniso(wrap01(u + warp * 0.08), v, [14, 5], 631);
    let plate = smoothstep(0.03, 0.30, f2 - f1);
    let flake = tile_fbm(wrap01(u * 2.0), v, 16, 3, 641);
    let h = plate * 0.62 + flake * 0.32;
    let tone = lerp(0.40, 1.22, plate) * lerp(0.76, 1.18, flake) * lerp(0.88, 1.08, id);
    let moss = smoothstep(0.58, 0.76, tile_fbm(u, v, 4, 4, 643)) * plate;
    Texel { h, rgb: mix3([tone * 1.02, tone, tone * 0.95], [0.86, 1.08, 0.56], moss * 0.5), rough: 0.93 }
}

/// 12: fractured volcanic basalt with ash in the joints.
fn rock(u: f32, v: f32) -> Texel {
    let wu = wrap01(u + (tile_fbm(u, v, 8, 3, 647) - 0.5) * 0.09);
    let wv = wrap01(v + (tile_fbm(u, v, 8, 3, 653) - 0.5) * 0.09);
    let (f1, f2, id) = worley(wu, wv, 6, 659);
    let (g1, g2, gid) = worley(wu, wv, 18, 661);
    let joint = smoothstep(0.015, 0.11, f2 - f1);
    let chip = smoothstep(0.0, 0.16, g2 - g1);
    let fine = tile_fbm(u, v, 16, 5, 673);
    let slab = 0.40 + id * 0.24 + gid * 0.12 + chip * 0.07 + (fine - 0.5) * 0.36;
    let h = lerp(0.12 + fine * 0.18, slab, joint);
    let tone = lerp(0.62, 1.28, fine) * lerp(0.84, 1.14, id);
    let ash = (1.0 - joint).max(smoothstep(0.55, 0.78, tile_fbm(u, v, 4, 4, 677)) * 0.55);
    let rgb = mix3([tone * 0.98, tone, tone * 1.02], scale3([1.28, 1.24, 1.16], 0.7 + fine * 0.5), ash * 0.5);
    Texel { h, rgb, rough: lerp(0.90, 0.50 + fine * 0.30, joint * (1.0 - ash)) }
}

/// 13: four-tone woodland camouflage printed on ripstop.
fn camo(u: f32, v: f32) -> Texel {
    let (weave, _) = weave(u, v, 128.0);
    let rip = ((u * 32.0).fract() < 0.05 || (v * 32.0).fract() < 0.05) as u32 as f32;
    let a = tile_fbm(wrap01(u + tile_noise(u, v, 16, 683) * 0.05), v, 4, 4, 691);
    let b = tile_fbm(u, wrap01(v + 0.31), 4, 4, 701);
    let c = tile_fbm(wrap01(u + 0.57), v, 8, 3, 709);
    let mut rgb = [1.04, 1.04, 0.96];
    if a > 0.525 {
        rgb = [0.62, 0.72, 0.50];
    }
    if b > 0.565 {
        rgb = [0.82, 0.62, 0.46];
    }
    if c > 0.64 {
        rgb = [0.27, 0.28, 0.27];
    }
    let folds = tile_fbm(u, v, 4, 4, 719);
    let k = lerp(0.86, 1.06, weave) * lerp(0.82, 1.16, folds) + rip * 0.05;
    Texel { h: 0.22 + weave * 0.14 + rip * 0.08 + folds * 0.46, rgb: scale3(rgb, k), rough: 0.90 }
}

/// 14: wet segmented exoskeleton: smooth plates, fine striations, slime film.
fn chitin(u: f32, v: f32) -> Texel {
    let warp = tile_fbm(u, v, 4, 3, 727);
    let stri = (((v + warp * 0.10) * 22.0) * TAU).sin() * 0.5 + 0.5;
    let (f1, f2, id) = worley(u, v, 10, 733);
    let plate = smoothstep(0.02, 0.14, f2 - f1);
    let slime = tile_fbm(u, v, 8, 3, 739);
    let h = plate * 0.50 + stri * 0.20 * plate + slime * 0.12;
    let tone = lerp(0.50, 1.18, h) * lerp(0.90, 1.10, id);
    Texel { h, rgb: [tone, tone * 1.01, tone * 1.04], rough: 0.20 + slime * 0.16 + (1.0 - plate) * 0.18 }
}

/// Wind-sculpted sand: asymmetric aeolian ripples, gentle dune ridges and fine quartz grains.
fn sand(u: f32, v: f32) -> Texel {
    let warp = (tile_fbm(u, v, 4, 3, 853) - 0.5) * 0.16;
    let phase = (wrap01(v + warp) * 14.0 + (u * TAU).sin() * 0.18) * TAU;
    let ripple = (phase.sin() + 0.30 * (2.0 * phase - 0.6).sin()) * 0.5 + 0.5;
    let drift = tile_fbm(u, v, 6, 4, 857);
    let grain = tile_noise(u, v, 192, 859);
    let sparkle = smoothstep(0.92, 0.99, tile_noise(u, v, 256, 863));
    let h = (ripple * 0.58 + drift * 0.28 + grain * 0.14).clamp(0.0, 1.0);
    let tone = lerp(0.84, 1.16, h) * lerp(0.95, 1.05, grain);
    Texel {
        h,
        rgb: [tone * 1.02, tone * 1.00, tone * 0.94],
        rough: (0.86 - sparkle * 0.32 + (1.0 - ripple) * 0.08).clamp(0.35, 0.96),
    }
}

/// Coarse aggregate asphalt: bitumen binder, crushed mineral flecks and fine alligator cracks.
fn asphalt(u: f32, v: f32) -> Texel {
    let (g1, g2, gid) = worley(u, v, 44, 877);
    let stone = smoothstep(0.02, 0.22, g2 - g1);
    let fine = tile_noise(u, v, 192, 881);
    let patch = tile_fbm(u, v, 6, 4, 883);
    let crack = crease(u, v, 5, 3, 887, 0.016) * smoothstep(0.48, 0.72, patch);
    let h = (0.36 + stone * 0.36 + fine * 0.18 + (patch - 0.5) * 0.16 - crack * 0.42).clamp(0.0, 1.0);
    let tone = lerp(0.76, 1.18, stone * 0.55 + gid * 0.30 + fine * 0.15) * (1.0 - crack * 0.48);
    Texel {
        h,
        rgb: [tone * 0.99, tone * 1.00, tone * 1.02],
        rough: (0.76 + (1.0 - stone) * 0.14 + crack * 0.10 - patch * 0.08).clamp(0.45, 0.96),
    }
}

/// Glossy marble/ceramic interior tile: crisp grout grid in normal/AO, soft veining and clearcoat sheen.
fn polished_floor(u: f32, v: f32) -> Texel {
    let tiles = 4.0f32;
    let fu = wrap01(u) * tiles;
    let fv = wrap01(v) * tiles;
    let cu = fu.floor() as u32 % 4;
    let cv = fv.floor() as u32 % 4;
    let fx = fu - fu.floor();
    let fy = fv - fv.floor();
    let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
    // Crisp recessed grout line with tight micro-bevel onto the tile face.
    let face = smoothstep(0.018, 0.042, edge);
    let tile_id = hash2(cu, cv, 911);
    let tile_rot = hash2(cu, cv, 919);
    let vu = wrap01(u + tile_rot * 0.41);
    let vv = wrap01(v + tile_id * 0.37);
    let warp = tile_fbm(vu, vv, 4, 4, 929) - 0.5;
    let vein = 1.0 - smoothstep(0.0, 0.18, ((vu * 2.0 + vv * 1.5 + warp * 1.3) * TAU).sin().abs());
    let micro = tile_noise(u, v, 64, 937);
    let h = lerp(0.12, 0.88 + (micro - 0.5) * 0.02 - vein * 0.015, face);
    let tone = lerp(0.95, 1.05, tile_id) * lerp(0.93, 1.03, vein * 0.65 + (micro - 0.5) * 0.35);
    let rgb = mix3([tone * 0.72, tone * 0.72, tone * 0.73], [tone * 1.01, tone * 1.01, tone * 1.02], face);
    let rough = lerp(0.78, (0.09 + vein * 0.06 + (micro - 0.5) * 0.03).clamp(0.08, 0.18), face);
    Texel { h, rgb, rough }
}

/// Fine varnished hardwood/parquet floorboards: subtle plank seams, flowing grain and satin polish.
fn wood_fine(u: f32, v: f32) -> Texel {
    let planks = 8.0f32;
    let pf = wrap01(v) * planks;
    let id = pf.floor() as u32 % 8;
    let fy = pf - pf.floor();
    let rnd = hash2(id, 17, 947);
    let joint = hash2(id, 43, 953);
    let du = (wrap01(u - joint + 0.5) - 0.5).abs();
    let long_seam = 1.0 - smoothstep(0.014, 0.042, fy.min(1.0 - fy));
    let end_seam = 1.0 - smoothstep(0.0018, 0.005, du);
    let seam = long_seam.max(end_seam);
    let flow = tile_fbm(u, v, 4, 3, 967 + id * 13);
    let grain = ((fy * 7.0 + rnd * 5.0 + flow * 1.8) * TAU).sin() * 0.5 + 0.5;
    let fiber = tile_noise(wrap01(u * 2.0), wrap01(v * 32.0), 8, 971) * 0.55
        + tile_noise(wrap01(u * 4.0), wrap01(v * 16.0), 16, 977) * 0.45;
    let h = lerp(0.82 + (grain - 0.5) * 0.05 + (fiber - 0.5) * 0.04, 0.36, seam);
    let tone = lerp(0.88, 1.12, rnd) * lerp(0.86, 1.10, grain * 0.55 + fiber * 0.45);
    let rgb = scale3([tone * 1.03, tone * 0.99, tone * 0.94], lerp(1.0, 0.62, seam));
    let rough = lerp((0.19 + (1.0 - grain) * 0.06 + (fiber - 0.5) * 0.04).clamp(0.18, 0.28), 0.62, seam);
    Texel { h, rgb, rough }
}

/// Snow that the wind has cut: long tongues along U with a steep side, and grain. Only its relief is
/// read, at several sizes at once.
fn snow(u: f32, v: f32) -> Texel {
    let warp = tile_fbm(u, v, 4, 3, 811) - 0.5;
    let long = tile_fbm(u, wrap01(v * 3.0 + warp * 0.55), 4, 4, 821);
    // Crusts one over the other, each with its edge.
    let steps = long * 6.0;
    let crust = (steps.floor() + smoothstep(0.45, 1.0, steps.fract())) / 6.0;
    let drift = tile_fbm(wrap01(u + warp * 0.2), v, 4, 3, 823);
    let grain = tile_fbm(u, v, 64, 3, 827);
    let h = 0.5 + (lerp(long, crust, 0.55) - 0.5) * 0.85 + (drift - 0.5) * 0.45 + (grain - 0.5) * 0.10;
    Texel { h, rgb: [1.0; 3], rough: 0.85 }
}

/// What there is inside the ice, one thing per channel: cracks, bubbles and frost.
fn ice(u: f32, v: f32) -> Texel {
    let bend = |seed: u32| (tile_fbm(u, v, 8, 4, seed) - 0.5) * 0.16;
    let (wu, wv) = (wrap01(u + bend(839)), wrap01(v + bend(853)));
    let (a1, a2, _) = worley(wu, wv, 4, 857);
    let (b1, b2, _) = worley(wu, wv, 11, 859);
    let whole = 1.0 - smoothstep(0.006, 0.045, a2 - a1);
    // The small ones only in some places.
    let small = (1.0 - smoothstep(0.01, 0.07, b2 - b1)) * smoothstep(0.48, 0.62, tile_fbm(u, v, 4, 3, 863));
    let haze = (1.0 - smoothstep(0.0, 0.30, a2 - a1)) * 0.16;
    let (d, _, id) = worley(u, v, 40, 877);
    let bubble = (1.0 - smoothstep(0.10, 0.12 + 0.26 * id, d)) * smoothstep(0.50, 0.66, tile_fbm(u, v, 4, 3, 881));
    let frost = smoothstep(0.42, 0.72, tile_fbm(u, v, 4, 6, 883));
    let rgb = [whole.max(small * 0.6).max(haze) * 2.0, bubble * 2.0, frost * 2.0];
    Texel { h: 0.5 + (tile_fbm(u, v, 8, 3, 887) - 0.5) * 0.5, rgb, rough: 0.1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foliage_cuticle_is_low_relief_and_preserves_baked_tint() {
        let count = TEX_SIZE*TEX_SIZE;
        let data = cuticle_pixels();
        assert_eq!(data.len(), count*8);
        let (albedo, normal) = data.split_at(count*4);
        let sums = albedo.chunks_exact(4).fold([0.0f64;4], |mut acc,p| {
            for i in 0..4 { acc[i] += p[i] as f64 / 255.; }
            acc
        });
        let mean = sums.map(|v|v/count as f64);
        assert!((0.40..0.46).contains(&mean[0]));
        assert!((0.42..0.49).contains(&mean[1]));
        assert!((0.33..0.41).contains(&mean[2]));
        // Realistic shallow cuticle: no gravel-scale cavities or tilted
        // microsurface normals dominating the silhouette.
        let mut energy = 0.0;
        let mut ao = 0.0;
        for p in normal.chunks_exact(4) {
            let nx = p[0] as f64 / 255. * 2. - 1.;
            let ny = p[1] as f64 / 255. * 2. - 1.;
            energy += nx*nx + ny*ny;
            ao += p[2] as f64 / 255.;
        }
        assert!(energy/(count as f64) < 0.08);
        assert!(ao/count as f64 > 0.94);
        assert!(mean[3] > 0.52 && mean[3] < 0.67);
        for i in 0..128 {
            let u=i as f32/128.;
            let a=cuticle(u,0.);let b=cuticle(u,1.);
            assert!((a.h-b.h).abs()<1e-5);
            assert!((a.rgb[1]-b.rgb[1]).abs()<1e-5);
        }
    }

    /// The tables give the same waves as adding them up one by one.
    #[test]
    fn ripple_tables_match_the_formula() {
        let direct = |u: f32, v: f32| {
            let (mut h, mut total) = (0.0, 0.0);
            for k in 0..26 {
                let a = k as f32 * 2.399;
                let size = 2.0 + 21.0 * ((k as f32 + 0.5) / 26.0).powf(1.5);
                let dir = 0.7 + 1.25 * a.sin();
                let (kx, ky) = ((dir.cos() * size).round(), (dir.sin() * size).round());
                let amp = 1.0 / (kx * kx + ky * ky).max(1.0).sqrt().powf(1.05);
                h += amp * (1.5 * ((TAU * (kx * u + ky * v) + a * 5.1).sin() - 1.0)).exp();
                total += amp;
            }
            (h / total * 1.7f32).min(1.0)
        };
        for k in 0..4000usize {
            let (u, v) = ((k * 37 % TEX_SIZE) as f32 / TEX_SIZE as f32, (k * 101 % TEX_SIZE) as f32 / TEX_SIZE as f32);
            assert!((ripple(u, v).h - direct(u, v)).abs() < 1e-3);
        }
    }

    #[test]
    fn bc3_decode_roundtrips_solid_block() {
        // Solid block: a0 = a1 = 200, c0 = c1 = RGB565(255, 128, 0) -> (31<<11)|(32<<5)|0 = 0xFC00
        let mut block = [0u8; 16];
        block[0] = 200;
        block[1] = 200;
        let c: u16 = (31 << 11) | (32 << 5);
        block[8..10].copy_from_slice(&c.to_le_bytes());
        block[10..12].copy_from_slice(&c.to_le_bytes());
        let px = decode_bc3(&block, 4, 4);
        assert_eq!(px.len(), 64);
        for p in px.chunks_exact(4) {
            assert_eq!(p[0], 255);
            assert!((p[1] as i32 - 130).abs() <= 2);
            assert_eq!(p[2], 0);
            assert_eq!(p[3], 200);
        }
    }

    /// Root mean square difference of each channel after compressing, in steps of 1/255.
    fn loss(rgba: &[u8], size: usize) -> [f64; 4] {
        let back = bc7::decode(&bc7::encode(rgba, size), size);
        let mut sum = [0.0; 4];
        for (i, (&a, b)) in rgba.iter().zip(back).enumerate() {
            sum[i % 4] += (a as f64 - b as f64).powi(2);
        }
        sum.map(|s| (s / (size * size) as f64).sqrt())
    }

    /// The albedo cannot be told apart in BC7. The normals lose relief where their channels are noise
    /// (skin, leaves), which is why PHOTOREAL without the advanced renderer keeps them exact.
    #[test]
    fn compressed_layers_stay_close() {
        let bytes = TEX_SIZE * TEX_SIZE * 4;
        let made = crate::mesh::build_parallel(LAYER_COUNT, |layer| {
            let slices = both_slices(layer as u8);
            [loss(&slices[..bytes], TEX_SIZE), loss(&slices[bytes..], TEX_SIZE)]
        });
        for (layer, slices) in made.iter().enumerate() {
            for (name, rms) in ["albedo", "normal"].iter().zip(slices) {
                let mean = rms.iter().map(|r| r * r).sum::<f64>() / 4.0;
                let db = 10.0 * (255.0f64.powi(2) / mean.max(1e-9)).log10();
                println!("layer {layer:2} {name} {db:5.1} dB, by channel {rms:.2?}");
                let least = if *name == "albedo" { 40.0 } else { 24.0 };
                assert!(db > least, "layer {layer} {name}: {db:.1} dB");
            }
        }
    }

    /// A pack of one layer whose mips are flat.
    fn small_pack(size: usize) -> Vec<u8> {
        let mut data = b"WTX2".to_vec();
        data.extend((size as u16).to_le_bytes());
        data.extend(1u16.to_le_bytes());
        data.extend(WTX_FLAG_BC7.to_le_bytes());
        data.extend([0; 4]);
        data.extend([MAT_ROCK, 0, 0, 0]);
        for color in [[130u8, 120, 110, 200], [128, 128, 255, 90]] {
            for s in mip_sizes(size) {
                data.extend(bc7::encode(&color.repeat(s * s), s));
            }
        }
        data
    }

    #[test]
    fn baked_layers_come_back_unless_the_code_changed() {
        let folder = std::env::temp_dir().join(format!("wiel_baked_{}", std::process::id()));
        for format in [ArrayFormat::Bc7, ArrayFormat::Rgba8] {
            let compressed = format.is_compressed();
            let id = BakeId { array: 0, format, packed: false, key: 7 };
            let layers: Vec<Mips> = (0..LAYER_COUNT).map(|l| mip_sizes(TEX_SIZE).map(|s| vec![l as u8; mip_bytes(s, compressed)]).collect()).collect();
            assert!(Baked::read(&folder, id).is_none(), "nothing yet");
            Baked::write(&folder, id, &layers).expect("written");
            let baked = Baked::read(&folder, id).expect("there");
            assert!(baked.mips(0) == layers[0] && baked.mips(LAYER_COUNT - 1) == layers[LAYER_COUNT - 1]);
            assert!(Baked::read(&folder, BakeId { key: 8, ..id }).is_none(), "from other code");
            assert!(Baked::read(&folder, BakeId { array: 1, ..id }).is_none(), "the other array");
            assert!(Baked::read(&folder, BakeId { packed: true, ..id }).is_none(), "that of a pack");
        }
        std::fs::remove_dir_all(&folder).expect("removed");
    }

    #[test]
    fn wtx2_packs_bring_their_own_mips() {
        for size in [512, 1024] {
            let data = small_pack(size);
            let pack = TexturePack::parse(&data).expect("valid");
            assert_eq!((pack.size(), pack.layer_count()), (size, 1));
            assert!(pack.mips(MAT_WOOD as usize, [Some(ArrayFormat::Bc7); 2]).is_none());
            let [ar, nh] = pack.mips(MAT_ROCK as usize, [Some(ArrayFormat::Bc7); 2]).expect("in the pack");
            assert_eq!(ar.len(), size.ilog2() as usize + 1);
            assert_eq!(ar.concat(), data[20..20 + pack.slice_bytes], "they reach the GPU as they are");
            assert_eq!(nh[nh.len() - 1].len(), 16);
            let [ar, nh] = pack.mips(MAT_ROCK as usize, [Some(ArrayFormat::Rgba8), None]).expect("in the pack");
            assert!(nh.is_empty(), "nobody asked for it");
            for (mip, s) in ar.iter().zip(mip_sizes(size)) {
                assert_eq!(mip.len(), s * s * 4);
                assert!(mip.chunks_exact(4).all(|p| p.iter().zip([130, 120, 110, 200]).all(|(&a, b)| (a as i32 - b).abs() <= 1)));
            }
        }
    }

    #[test]
    fn broken_packs_are_refused() {
        let good = small_pack(512);
        let broken = |at: usize, value: u8| {
            let mut data = good.clone();
            data[at] = value;
            TexturePack::parse(&data).map(|_| ())
        };
        assert!(TexturePack::parse(&good).is_ok());
        assert!(TexturePack::parse(&good[..good.len() - 1]).is_err(), "short");
        assert!(TexturePack::parse(&good[..10]).is_err(), "no header");
        assert!(broken(0, b'X').is_err(), "magic");
        assert!(broken(3, b'1').is_err(), "BC7 in a WTX1");
        assert!(broken(8, 1).is_err(), "BC3 in a WTX2");
        assert!(broken(5, 1).is_err(), "256 pixels");
        assert!(broken(5, 16).is_err(), "4096 pixels");
        assert!(broken(16, LAYER_COUNT as u8).is_err(), "layer");
        assert!(broken(20, 1).is_err(), "mode 0");
    }

    #[test]
    fn pack_wtx2_and_bc5_decode_roundtrip() {
        let ar = [120u8, 135, 110, 190].repeat(TEX_SIZE * TEX_SIZE);
        let nh = [128u8, 128, 240, 100].repeat(TEX_SIZE * TEX_SIZE);
        let packed = TexturePack::pack_wtx2(TEX_SIZE, &[(MAT_STONE, &ar, &nh)]).expect("packed");
        let parsed = TexturePack::parse(&packed).expect("parsed");
        assert_eq!((parsed.size(), parsed.layer_count()), (TEX_SIZE, 1));
        let mut block = [0u8; 16];
        block[0] = 140; block[1] = 140;
        block[8] = 116; block[9] = 116;
        let dec = decode_bc5(&block, 4, 4);
        assert!(dec.chunks_exact(4).all(|p| p == [140, 116, 255, 128]));

        // Native BC5 upload: WTX2 BC7+BC5 passes raw BC5 blocks verbatim without re-encoding to BC7.
        let mut bc5_data = b"WTX2".to_vec();
        bc5_data.extend((TEX_SIZE as u16).to_le_bytes());
        bc5_data.extend(1u16.to_le_bytes());
        bc5_data.extend(WTX_FLAG_BC7_BC5.to_le_bytes());
        bc5_data.extend([0; 4]);
        bc5_data.extend([MAT_STONE, 0, 0, 0]);
        for s in mip_sizes(TEX_SIZE) {
            bc5_data.extend(bc7::encode(&[120u8, 135, 110, 190].repeat(s * s), s));
        }
        let nh_start = bc5_data.len();
        for s in mip_sizes(TEX_SIZE) {
            bc5_data.extend(encode_bc5(&[140u8, 116, 255, 128].repeat(s * s), s));
        }
        let bc5_pack = TexturePack::parse(&bc5_data).expect("valid BC7+BC5 pack");
        let [_, nh_raw] = bc5_pack.mips(MAT_STONE as usize, [Some(ArrayFormat::Bc7), Some(ArrayFormat::Bc5)]).expect("stone layer");
        assert_eq!(nh_raw.concat(), bc5_data[nh_start..], "BC5 normal blocks upload natively");
        let dec_rt = decode_bc5(&nh_raw[0], TEX_SIZE, TEX_SIZE);
        assert!(dec_rt.chunks_exact(4).all(|p| (p[0] as i32 - 140).abs() <= 1 && (p[1] as i32 - 116).abs() <= 1));
    }

    #[test]
    fn a_larger_layer_is_the_same_image() {
        let slices = both_slices(MAT_ROCK);
        let small = &slices[..TEX_SIZE * TEX_SIZE * 4];
        let back = &mip_chain(enlarge(small, TEX_SIZE), TEX_SIZE * 2)[1];
        let mean = |d: &[u8]| d.iter().map(|&v| v as f64).sum::<f64>() / d.len() as f64;
        assert!((mean(small) - mean(back)).abs() < 0.5);
    }
}

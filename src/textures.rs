use std::f32::consts::TAU;

use crate::types::*;

pub const TEX_SIZE: usize = 512;
pub const LAYER_COUNT: usize = MAT_COUNT + 1;
/// Leaves in PHOTOREAL: no material id points to it. TOASTER keeps the layer of `MAT_FOLIAGE`.
/// Keep in sync with `fs_photoreal.wgsl`.
pub const CUTICLE_LAYER: u8 = MAT_COUNT as u8;
/// Full mip chain 512 -> 1 (10 levels). Without mips, minified samples alias into moire/noise.
const MIP_LEVELS: u32 = 10;

/// GPU procedural PBR texture arrays generated on startup with zero external files.
/// Layers are independent, so they are synthesized in parallel (one thread per core).
///
/// - `albedo_roughness_view`: `Rgba8Unorm` D2Array (one layer per `MAT_*`):
///   `rgb` = albedo modulation encoded around `0.5` (`mod = tex.rgb * 2.0`), `a` = roughness.
/// - `normal_height_view`: `Rgba8Unorm` D2Array:
///   `rg` = tangent-space normal XY (`* 0.5 + 0.5`), `b` = cavity AO, `a` = height for POM.
pub struct ProceduralTextures {
    pub albedo_roughness_view: wgpu::TextureView,
    pub normal_height_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    albedo_roughness: wgpu::Texture,
    normal_height: wgpu::Texture,
    /// Layers that already have their pixels.
    loaded: [bool; LAYER_COUNT],
    /// Layers currently overridden by an external [`TexturePack`].
    overridden: [bool; LAYER_COUNT],
}

const WTX_MAGIC: &[u8; 4] = b"WTX1";
const WTX_HEADER: usize = 16;
const WTX_FLAG_BC3: u32 = 1;

/// Optional PBR texture pack (`WTX1`) that overrides layers of [`ProceduralTextures`].
/// Parsing validates headers and offsets without decoding pixels; decoding happens lazily
/// only when passed to [`crate::renderer::Renderer::set_texture_pack`].
#[derive(Clone, Debug)]
pub struct TexturePack<'a> {
    data: &'a [u8],
    compressed: bool,
    slice_bytes: usize,
    /// `(layer_id, ar_offset, nh_offset)`
    layers: Vec<(usize, usize, usize)>,
}

impl<'a> TexturePack<'a> {
    /// Parses and validates a `WTX1` texture pack without allocating pixel buffers.
    pub fn parse(data: &'a [u8]) -> Result<Self, &'static str> {
        if data.len() < WTX_HEADER || &data[0..4] != WTX_MAGIC {
            return Err("invalid WTX1 header");
        }
        let tex_size = u16::from_le_bytes([data[4], data[5]]) as usize;
        if tex_size != TEX_SIZE {
            return Err("unsupported WTX1 texture size");
        }
        let count = u16::from_le_bytes([data[6], data[7]]) as usize;
        let flags = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        if flags & !WTX_FLAG_BC3 != 0 {
            return Err("unsupported WTX1 flags");
        }
        let compressed = (flags & WTX_FLAG_BC3) != 0;
        let slice_bytes = if compressed { (TEX_SIZE / 4) * (TEX_SIZE / 4) * 16 } else { TEX_SIZE * TEX_SIZE * 4 };
        let entry_bytes = 4 + slice_bytes * 2;
        if data.len() < WTX_HEADER + count * entry_bytes {
            return Err("truncated WTX1 payload");
        }
        let mut layers = Vec::with_capacity(count);
        let mut off = WTX_HEADER;
        for _ in 0..count {
            let layer_id = data[off] as usize;
            if layer_id >= LAYER_COUNT {
                return Err("WTX1 layer id out of range");
            }
            let ar_off = off + 4;
            let nh_off = ar_off + slice_bytes;
            layers.push((layer_id, ar_off, nh_off));
            off += entry_bytes;
        }
        Ok(Self { data, compressed, slice_bytes, layers })
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    fn decode_layer(&self, index: usize) -> (usize, Vec<u8>, Vec<u8>) {
        let (layer_id, ar_off, nh_off) = self.layers[index];
        let ar_src = &self.data[ar_off..ar_off + self.slice_bytes];
        let nh_src = &self.data[nh_off..nh_off + self.slice_bytes];
        if self.compressed {
            (layer_id, decode_bc3(ar_src, TEX_SIZE, TEX_SIZE), decode_bc3(nh_src, TEX_SIZE, TEX_SIZE))
        } else {
            (layer_id, ar_src.to_vec(), nh_src.to_vec())
        }
    }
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
    /// Every layer when `lazy` is false. Otherwise none: `load` makes the ones a scene uses.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, lazy: bool) -> Self {
        let mut made = Self::empty(device);
        if !lazy {
            made.load(queue, 0..LAYER_COUNT);
        }
        made
    }

    /// Synthesizes the missing `layers` and sends them to the GPU.
    pub fn load(&mut self, queue: &wgpu::Queue, layers: impl Iterator<Item = usize>) {
        let missing: Vec<usize> = layers.filter(|&l| l < LAYER_COUNT && !std::mem::replace(&mut self.loaded[l], true)).collect();
        let bytes = TEX_SIZE * TEX_SIZE * 4;
        let made = crate::mesh::build_parallel(missing.len(), |k| {
            let (mut ar, mut nh) = (vec![0u8; bytes], vec![0u8; bytes]);
            build_layer(missing[k] as u8, &mut ar, &mut nh);
            (ar, nh)
        });
        for (&layer, (ar, nh)) in missing.iter().zip(made) {
            upload_with_mips(queue, &self.albedo_roughness, layer, ar);
            upload_with_mips(queue, &self.normal_height, layer, nh);
        }
    }

    /// Applies an optional external [`TexturePack`], or restores the procedural layers when `None`.
    pub fn apply_pack(&mut self, queue: &wgpu::Queue, pack: Option<&TexturePack<'_>>) {
        match pack {
            Some(pack) => {
                let decoded = crate::mesh::build_parallel(pack.layers.len(), |k| pack.decode_layer(k));
                for (layer, ar, nh) in decoded {
                    upload_with_mips(queue, &self.albedo_roughness, layer, ar);
                    upload_with_mips(queue, &self.normal_height, layer, nh);
                    self.loaded[layer] = true;
                    self.overridden[layer] = true;
                }
            }
            None => {
                let restore: Vec<usize> = (0..LAYER_COUNT)
                    .filter(|&l| std::mem::replace(&mut self.overridden[l], false))
                    .collect();
                if restore.is_empty() {
                    return;
                }
                let bytes = TEX_SIZE * TEX_SIZE * 4;
                let made = crate::mesh::build_parallel(restore.len(), |k| {
                    let (mut ar, mut nh) = (vec![0u8; bytes], vec![0u8; bytes]);
                    build_layer(restore[k] as u8, &mut ar, &mut nh);
                    (ar, nh)
                });
                for (&layer, (ar, nh)) in restore.iter().zip(made) {
                    upload_with_mips(queue, &self.albedo_roughness, layer, ar);
                    upload_with_mips(queue, &self.normal_height, layer, nh);
                    self.loaded[layer] = true;
                }
            }
        }
    }

    fn empty(device: &wgpu::Device) -> Self {
        let extent = wgpu::Extent3d {
            width: TEX_SIZE as u32,
            height: TEX_SIZE as u32,
            depth_or_array_layers: LAYER_COUNT as u32,
        };

        let albedo_rough_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("procedural_albedo_roughness_array"),
            size: extent,
            mip_level_count: MIP_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let normal_height_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("procedural_normal_height_array"),
            size: extent,
            mip_level_count: MIP_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let view_desc = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            array_layer_count: Some(LAYER_COUNT as u32),
            ..Default::default()
        };

        let albedo_roughness_view = albedo_rough_tex.create_view(&view_desc);
        let normal_height_view = normal_height_tex.create_view(&view_desc);

        let sampler = material_sampler(device, 1);

        Self {
            albedo_roughness_view,
            normal_height_view,
            sampler,
            albedo_roughness: albedo_rough_tex,
            normal_height: normal_height_tex,
            loaded: [false; LAYER_COUNT],
            overridden: [false; LAYER_COUNT],
        }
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

/// Uploads level 0 and a CPU box-filtered mip chain for every array layer (startup only).
fn upload_with_mips(queue: &wgpu::Queue, tex: &wgpu::Texture, layer: usize, level0: Vec<u8>) {
    let mut size = TEX_SIZE;
    let mut data = level0;
    for mip in 0..MIP_LEVELS {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: mip,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((size * 4) as u32), rows_per_image: Some(size as u32) },
            wgpu::Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        );
        if size == 1 {
            break;
        }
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
        data = next;
        size = half;
    }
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
}

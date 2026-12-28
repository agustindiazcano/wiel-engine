//! BC7 blocks for the material textures: 16 bytes for 4x4 RGBA pixels, a quarter of `Rgba8Unorm`.
//!
//! Only three of the eight modes, which are the ones that suit these textures:
//! - 6: the four channels change together (albedo with its roughness).
//! - 4 and 5: one channel goes on its own (the height, the cavity, a tilt of the normal), and
//!   `rotation` says which one.
//!
//! A pack for this engine uses the same three, so [`decode`] can always read it where the GPU cannot.

const WEIGHTS2: [i32; 4] = [0, 21, 43, 64];
const WEIGHTS3: [i32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
const WEIGHTS4: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// Mean squared error of a channel under which another mode is not worth trying.
const GOOD_ENOUGH: f32 = 0.6;

/// Bytes of an image of `size` x `size`. Below 4 pixels a whole block is still stored.
pub fn image_bytes(size: usize) -> usize {
    size.div_ceil(4) * size.div_ceil(4) * 16
}

/// Whether a block uses one of the modes of this file.
pub fn readable(block: &[u8]) -> bool {
    matches!(block[0].trailing_zeros(), 4..=6)
}

/// Bits from the lowest one up, as the format stores them.
#[derive(Default)]
struct Bits {
    all: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: i32, bits: u32) {
        self.all |= (value as u128) << self.at;
        self.at += bits;
    }

    fn take(&mut self, bits: u32) -> i32 {
        let value = (self.all >> self.at) & ((1 << bits) - 1);
        self.at += bits;
        value as i32
    }
}

fn weights(bits: u32) -> &'static [i32] {
    match bits {
        2 => &WEIGHTS2,
        3 => &WEIGHTS3,
        _ => &WEIGHTS4,
    }
}

fn blend(a: i32, b: i32, weight: i32) -> i32 {
    ((64 - weight) * a + weight * b + 32) >> 6
}

/// Fills 8 bits with a value of `bits`, repeating the high ones.
fn widen(value: i32, bits: u32) -> i32 {
    if bits == 8 { value } else { (value << (8 - bits)) | (value >> (2 * bits - 8)) }
}

/// `N` channels of a block between two ends.
#[derive(Clone, Copy)]
struct Line<const N: usize> {
    /// As they are stored.
    ends: [[i32; N]; 2],
    /// Last bit of each end, for mode 6.
    low: [i32; 2],
    index: [u8; 16],
    error: f32,
}

/// The stored value closest to `v` and what it is read as.
fn quantize<const N: usize>(v: &[f32; N], bits: u32, shared_bit: bool) -> ([i32; N], i32, [f32; N]) {
    let most = (1 << bits) - 1;
    if shared_bit {
        let mut best = ([0; N], 0, [0.0; N]);
        let mut least = f32::MAX;
        for low in 0..2 {
            let stored = v.map(|x| (((x - low as f32) * 0.5 + 0.5) as i32).clamp(0, most));
            let read = stored.map(|s| (s * 2 + low) as f32);
            let error: f32 = (0..N).map(|c| (read[c] - v[c]) * (read[c] - v[c])).sum();
            if error < least {
                least = error;
                best = (stored, low, read);
            }
        }
        best
    } else {
        let scale = most as f32 / 255.0;
        let stored = v.map(|x| ((x * scale + 0.5) as i32).clamp(0, most));
        (stored, 0, stored.map(|s| widen(s, bits) as f32))
    }
}

/// Stores a line from `a` to `b` and picks the closest step for every pixel.
fn lay<const N: usize>(px: &[[f32; 16]; N], a: &[f32; N], b: &[f32; N], bits: u32, shared_bit: bool, index_bits: u32) -> Line<N> {
    let (ea, la, ra) = quantize(a, bits, shared_bit);
    let (eb, lb, rb) = quantize(b, bits, shared_bit);
    let table = weights(index_bits);
    let last = table.len() as i32 - 1;
    let mut along = [0.0f32; 16];
    let mut length = 0.0;
    for c in 0..N {
        let d = rb[c] - ra[c];
        length += d * d;
        for i in 0..16 {
            along[i] += (px[c][i] - ra[c]) * d;
        }
    }
    let scale = if length > 0.0 { last as f32 / length } else { 0.0 };
    let step = along.map(|t| ((t * scale + 0.5) as i32).clamp(0, last));
    let share = step.map(|k| table[k as usize & 15]);
    let mut error = [0.0f32; 16];
    for c in 0..N {
        let (from, to) = (ra[c] as i32, rb[c] as i32);
        for i in 0..16 {
            let d = blend(from, to, share[i]) as f32 - px[c][i];
            error[i] += d * d;
        }
    }
    Line { ends: [ea, eb], low: [la, lb], index: step.map(|k| k as u8), error: error.iter().sum() }
}

/// Direction in which `N` channels change the most, and how much they change across it.
fn main_axis<const N: usize>(cov: &[[f32; N]; N]) -> ([f32; N], f32) {
    let first = (0..N).fold(0, |m, c| if cov[c][c] > cov[m][m] { c } else { m });
    let mut axis = cov[first];
    let trace: f32 = (0..N).map(|c| cov[c][c]).sum();
    let mut along = 0.0;
    for _ in 0..5 {
        let length = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length < 1e-6 {
            return ([0.0; N], trace);
        }
        axis = axis.map(|v| v / length);
        let mut next = [0.0; N];
        for r in 0..N {
            for c in 0..N {
                next[r] += cov[r][c] * axis[c];
            }
        }
        along = (0..N).map(|c| next[c] * axis[c]).sum();
        axis = next;
    }
    let length = axis.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
    (axis.map(|v| v / length), (trace - along).max(0.0))
}

/// Best line through the pixels: along their main axis, and then moved once to fit the steps picked.
fn fit<const N: usize>(px: &[[f32; 16]; N], mean: &[f32; N], axis: &[f32; N], bits: u32, shared_bit: bool, index_bits: u32) -> Line<N> {
    let mut t = [0.0f32; 16];
    for c in 0..N {
        for i in 0..16 {
            t[i] += (px[c][i] - mean[c]) * axis[c];
        }
    }
    let (low, high) = t.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let end = |t: f32| {
        let mut e = [0.0; N];
        for c in 0..N {
            e[c] = (mean[c] + axis[c] * t).clamp(0.0, 255.0);
        }
        e
    };
    let mut best = lay(px, &end(low), &end(high), bits, shared_bit, index_bits);
    // Least squares of both ends, with the steps fixed.
    let table = weights(index_bits);
    let to = best.index.map(|k| table[k as usize & 15] as f32 / 64.0);
    let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    for w in to {
        aa += (1.0 - w) * (1.0 - w);
        ab += (1.0 - w) * w;
        bb += w * w;
    }
    let det = aa * bb - ab * ab;
    if det > 1e-3 {
        let (mut a, mut b) = ([0.0; N], [0.0; N]);
        for c in 0..N {
            let (mut whole, mut pb) = (0.0f32, 0.0f32);
            for i in 0..16 {
                whole += px[c][i];
                pb += to[i] * px[c][i];
            }
            let pa = whole - pb;
            a[c] = ((pa * bb - pb * ab) / det).clamp(0.0, 255.0);
            b[c] = ((pb * aa - pa * ab) / det).clamp(0.0, 255.0);
        }
        let moved = lay(px, &a, &b, bits, shared_bit, index_bits);
        if moved.error < best.error {
            best = moved;
        }
    }
    best
}

/// The first index is stored without its high bit, so that bit has to be 0: turns the line around.
fn anchor<const N: usize>(line: &mut Line<N>, index_bits: u32) {
    let last = (1u8 << index_bits) - 1;
    if line.index[0] > last / 2 {
        line.ends.swap(0, 1);
        line.low.swap(0, 1);
        line.index = line.index.map(|i| last - i);
    }
}

fn put_index(out: &mut Bits, index: &[u8; 16], bits: u32) {
    for (i, &v) in index.iter().enumerate() {
        out.put(v as i32, if i == 0 { bits - 1 } else { bits });
    }
}

/// Channels that go together for each rotation. The other one is channel 3, 0, 1 or 2.
const TOGETHER: [[usize; 3]; 4] = [[0, 1, 2], [3, 1, 2], [0, 3, 2], [0, 1, 3]];
const ALONE: [usize; 4] = [3, 0, 1, 2];

/// One block. `px[c][i]` is channel `c` of pixel `i`, from 0 to 255.
fn encode_block(px: &[[f32; 16]; 4]) -> [u8; 16] {
    let mean = [0, 1, 2, 3].map(|c| px[c].iter().sum::<f32>() / 16.0);
    let mut cov = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in r..4 {
            let sum: f32 = (0..16).map(|i| (px[r][i] - mean[r]) * (px[c][i] - mean[c])).sum();
            cov[r][c] = sum;
            cov[c][r] = sum;
        }
    }
    let (axis, _) = main_axis(&cov);
    let mut whole = fit(px, &mean, &axis, 7, true, 4);

    if whole.error > GOOD_ENOUGH * 64.0 {
        // The channel that leaves the other three closest to a line.
        let mut pick = (0, [0.0; 3], f32::MAX);
        for r in 0..4 {
            let sub = TOGETHER[r].map(|a| TOGETHER[r].map(|b| cov[a][b]));
            let (axis, left) = main_axis(&sub);
            // Its own steps are coarse when it changes a lot.
            let left = left + cov[ALONE[r]][ALONE[r]] * 0.02;
            if left < pick.2 {
                pick = (r, axis, left);
            }
        }
        let (rotation, axis, left) = pick;
        let three = TOGETHER[rotation].map(|c| px[c]);
        let three_mean = TOGETHER[rotation].map(|c| mean[c]);
        let one = [px[ALONE[rotation]]];
        let one_mean = [mean[ALONE[rotation]]];
        let mut found = whole.error;
        let mut best = None;
        // Mode, bits of the ends and bits of the indices, for the three and for the one.
        // Mode 4 gives the finer steps to whichever changes the most.
        let single = cov[ALONE[rotation]][ALONE[rotation]];
        let three_change: f32 = TOGETHER[rotation].iter().map(|&c| cov[c][c]).sum::<f32>() - left;
        let fine = if three_change > single { (4, 5, 6, 3, 2) } else { (4, 5, 6, 2, 3) };
        for (mode, c_bits, a_bits, c_index, a_index) in [(5, 7, 8, 2, 2), fine] {
            let color = fit(&three, &three_mean, &axis, c_bits, false, c_index);
            if color.error >= found {
                continue;
            }
            let alone = fit(&one, &one_mean, &[1.0], a_bits, false, a_index);
            if color.error + alone.error < found {
                found = color.error + alone.error;
                best = Some((mode, c_bits, a_bits, c_index, a_index, color, alone));
            }
        }
        if let Some((mode, c_bits, a_bits, c_index, a_index, mut color, mut alone)) = best {
            anchor(&mut color, c_index);
            anchor(&mut alone, a_index);
            let mut out = Bits::default();
            out.put(1 << mode, mode + 1);
            out.put(rotation as i32, 2);
            if mode == 4 {
                out.put((c_index == 3) as i32, 1);
            }
            for c in 0..3 {
                out.put(color.ends[0][c], c_bits);
                out.put(color.ends[1][c], c_bits);
            }
            out.put(alone.ends[0][0], a_bits);
            out.put(alone.ends[1][0], a_bits);
            // The 2-bit indices always go first.
            if c_index <= a_index {
                put_index(&mut out, &color.index, c_index);
                put_index(&mut out, &alone.index, a_index);
            } else {
                put_index(&mut out, &alone.index, a_index);
                put_index(&mut out, &color.index, c_index);
            }
            return out.all.to_le_bytes();
        }
    }

    anchor(&mut whole, 4);
    let mut out = Bits::default();
    out.put(1 << 6, 7);
    for c in 0..4 {
        out.put(whole.ends[0][c], 7);
        out.put(whole.ends[1][c], 7);
    }
    out.put(whole.low[0], 1);
    out.put(whole.low[1], 1);
    put_index(&mut out, &whole.index, 4);
    out.all.to_le_bytes()
}

/// Compresses a square RGBA8 image. Its last pixels are repeated when it does not fill a block.
pub fn encode(rgba: &[u8], size: usize) -> Vec<u8> {
    let side = size.div_ceil(4);
    let mut out = Vec::with_capacity(image_bytes(size));
    let mut px = [[0.0f32; 16]; 4];
    for by in 0..side {
        for bx in 0..side {
            for i in 0..16 {
                let (x, y) = ((bx * 4 + i % 4).min(size - 1), (by * 4 + i / 4).min(size - 1));
                let p = &rgba[(y * size + x) * 4..][..4];
                for c in 0..4 {
                    px[c][i] = p[c] as f32;
                }
            }
            out.extend_from_slice(&encode_block(&px));
        }
    }
    out
}

/// The 16 pixels of a [`readable`] block.
fn decode_block(block: &[u8]) -> [[u8; 4]; 16] {
    let mut bits = Bits { all: u128::from_le_bytes(block.try_into().expect("16 bytes")), at: 0 };
    let mode = block[0].trailing_zeros();
    bits.take(mode + 1);
    let index = |bits: &mut Bits, n: u32| -> [usize; 16] { std::array::from_fn(|i| bits.take(if i == 0 { n - 1 } else { n }) as usize) };
    let mut out = [[0u8; 4]; 16];
    if mode == 6 {
        let mut ends = [[0i32; 2]; 4];
        for e in &mut ends {
            *e = [bits.take(7), bits.take(7)];
        }
        let low = [bits.take(1), bits.take(1)];
        let steps = index(&mut bits, 4);
        for i in 0..16 {
            for c in 0..4 {
                out[i][c] = blend(ends[c][0] * 2 + low[0], ends[c][1] * 2 + low[1], WEIGHTS4[steps[i]]) as u8;
            }
        }
        return out;
    }
    let rotation = bits.take(2) as usize;
    let swapped = mode == 4 && bits.take(1) == 1;
    let (c_bits, a_bits, second) = if mode == 4 { (5, 6, 3) } else { (7, 8, 2) };
    let mut ends = [[0i32; 2]; 4];
    for (c, e) in ends.iter_mut().enumerate() {
        let n = if c == 3 { a_bits } else { c_bits };
        *e = [widen(bits.take(n), n), widen(bits.take(n), n)];
    }
    let first = (index(&mut bits, 2), 2);
    let second = (index(&mut bits, second), second);
    let (color, alone) = if swapped { (second, first) } else { (first, second) };
    for i in 0..16 {
        for c in 0..4 {
            let (steps, n) = if c == 3 { &alone } else { &color };
            out[i][c] = blend(ends[c][0], ends[c][1], weights(*n)[steps[i]]) as u8;
        }
        if rotation > 0 {
            out[i].swap(3, rotation - 1);
        }
    }
    out
}

/// Back to RGBA8, for GPUs without block compression. Only [`readable`] blocks.
pub fn decode(blocks: &[u8], size: usize) -> Vec<u8> {
    let side = size.div_ceil(4);
    let mut out = vec![0u8; size * size * 4];
    for (b, block) in blocks.chunks_exact(16).enumerate() {
        let (bx, by) = (b % side * 4, b / side * 4);
        for (i, p) in decode_block(block).iter().enumerate() {
            let (x, y) = (bx + i % 4, by + i / 4);
            if x < size && y < size {
                out[(y * size + x) * 4..][..4].copy_from_slice(p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Worst difference between an image and what is read back.
    fn worst(rgba: &[u8], size: usize) -> i32 {
        let blocks = encode(rgba, size);
        assert_eq!(blocks.len(), image_bytes(size));
        assert!(blocks.chunks_exact(16).all(readable));
        rgba.iter().zip(decode(&blocks, size)).map(|(&a, b)| (a as i32 - b as i32).abs()).max().unwrap()
    }

    #[test]
    fn flat_and_tiny_images_survive() {
        for size in [1usize, 2, 4, 8] {
            for color in [[0, 0, 0, 0], [255; 4], [128, 127, 200, 13], [1, 254, 77, 128]] {
                assert!(worst(&color.repeat(size * size), size) <= 1, "{size} {color:?}");
            }
        }
    }

    /// Each channel on its own in turn, so that every rotation is written and read.
    #[test]
    fn a_channel_that_does_not_follow_the_others_is_kept() {
        for alone in 0..4 {
            let image: Vec<u8> = (0..64)
                .flat_map(|i| {
                    let (x, y) = (i % 8, i / 8);
                    std::array::from_fn::<u8, 4, _>(|c| if c == alone { (y % 4 * 60 + 20) as u8 } else { (x % 4 * 40 + 50) as u8 })
                })
                .collect();
            let blocks = encode(&image, 8);
            assert!(blocks.chunks_exact(16).any(|b| b[0].trailing_zeros() != 6), "channel {alone}");
            assert!(worst(&image, 8) <= 4, "channel {alone}");
        }
    }
}

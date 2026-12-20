use crate::engine::types::{MAT_CLOTH, MAT_STONE, MAT_TERRAIN, MAT_WOOD};

const TEX_SIZE: usize = 256;
const LAYER_COUNT: usize = 5;
/// Full mip chain 256 -> 1 (9 levels). Without mips, minified samples alias into moire/noise.
const MIP_LEVELS: u32 = 9;

/// GPU procedural PBR texture arrays generated on startup with zero external files.
///
/// - `albedo_roughness_view`: `Rgba8Unorm` D2Array (5 layers):
///   `rgb` = albedo detail modulation encoded around `0.5` (`mod = tex.rgb * 2.0`),
///   `a`   = linear roughness (`0.0..1.0`).
/// - `normal_height_view`: `Rgba8Unorm` D2Array (5 layers):
///   `rg`  = tangent-space normal XY (`* 0.5 + 0.5`),
///   `b`   = cavity ambient occlusion (`0.0..1.0`),
///   `a`   = tileable relief height map (`0.0..1.0`) used for Parallax Occlusion Mapping.
pub struct ProceduralTextures {
    pub albedo_roughness_view: wgpu::TextureView,
    pub normal_height_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl ProceduralTextures {
    pub fn generate(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let pixels_per_layer = TEX_SIZE * TEX_SIZE;
        let mut albedo_rough_data = vec![0u8; pixels_per_layer * 4 * LAYER_COUNT];
        let mut normal_height_data = vec![0u8; pixels_per_layer * 4 * LAYER_COUNT];

        // Reusable per-layer scratch buffers to avoid repeated allocations.
        let mut height = vec![0.0f32; pixels_per_layer];
        let mut ao = vec![1.0f32; pixels_per_layer];
        let mut ar_layer = vec![[1.0f32; 4]; pixels_per_layer];

        for layer in 0..LAYER_COUNT {
            let normal_strength = match layer as u8 {
                MAT_TERRAIN => {
                    build_terrain(&mut height, &mut ar_layer);
                    2.6
                }
                MAT_STONE => {
                    build_stone(&mut height, &mut ar_layer);
                    4.2
                }
                MAT_WOOD => {
                    build_wood(&mut height, &mut ar_layer);
                    3.4
                }
                MAT_CLOTH => {
                    build_cloth(&mut height, &mut ar_layer);
                    0.82
                }
                4 => {
                    build_chitin(&mut height, &mut ar_layer);
                    1.12
                }
                _ => {
                    build_stone(&mut height, &mut ar_layer);
                    3.0
                }
            };

            compute_cavity_ao(&height, &mut ao);

            let layer_byte_offset = layer * pixels_per_layer * 4;
            for y in 0..TEX_SIZE {
                let ym = (y + TEX_SIZE - 1) & (TEX_SIZE - 1);
                let yp = (y + 1) & (TEX_SIZE - 1);
                for x in 0..TEX_SIZE {
                    let xm = (x + TEX_SIZE - 1) & (TEX_SIZE - 1);
                    let xp = (x + 1) & (TEX_SIZE - 1);

                    // Tileable 3x3 Sobel filter for crisp tangent-space normals.
                    let h_tl = height[ym * TEX_SIZE + xm];
                    let h_t = height[ym * TEX_SIZE + x];
                    let h_tr = height[ym * TEX_SIZE + xp];
                    let h_l = height[y * TEX_SIZE + xm];
                    let h_r = height[y * TEX_SIZE + xp];
                    let h_bl = height[yp * TEX_SIZE + xm];
                    let h_b = height[yp * TEX_SIZE + x];
                    let h_br = height[yp * TEX_SIZE + xp];

                    let dhdx = (h_tr + 2.0 * h_r + h_br) - (h_tl + 2.0 * h_l + h_bl);
                    let dhdy = (h_bl + 2.0 * h_b + h_br) - (h_tl + 2.0 * h_t + h_tr);

                    let mut nx = -dhdx * normal_strength;
                    let mut ny = -dhdy * normal_strength;
                    let inv_len = 1.0 / (nx * nx + ny * ny + 1.0).sqrt();
                    nx *= inv_len;
                    ny *= inv_len;

                    let idx = y * TEX_SIZE + x;
                    let base = layer_byte_offset + idx * 4;
                    let ar = ar_layer[idx];

                    // Encode albedo modulation around 0.5 so values in 0.65..1.15 fit cleanly in Unorm8.
                    albedo_rough_data[base] = to_u8(ar[0] * 0.5);
                    albedo_rough_data[base + 1] = to_u8(ar[1] * 0.5);
                    albedo_rough_data[base + 2] = to_u8(ar[2] * 0.5);
                    albedo_rough_data[base + 3] = to_u8(ar[3]);

                    normal_height_data[base] = to_u8(nx * 0.5 + 0.5);
                    normal_height_data[base + 1] = to_u8(ny * 0.5 + 0.5);
                    normal_height_data[base + 2] = to_u8(ao[idx]);
                    normal_height_data[base + 3] = to_u8(height[idx]);
                }
            }
        }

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

        upload_with_mips(queue, &albedo_rough_tex, albedo_rough_data);
        upload_with_mips(queue, &normal_height_tex, normal_height_data);

        let view_desc = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            array_layer_count: Some(LAYER_COUNT as u32),
            ..Default::default()
        };

        let albedo_roughness_view = albedo_rough_tex.create_view(&view_desc);
        let normal_height_view = normal_height_tex.create_view(&view_desc);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("procedural_material_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            albedo_roughness_view,
            normal_height_view,
            sampler,
        }
    }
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

/// Fast local cavity ambient occlusion estimated from neighbor height average.
fn compute_cavity_ao(height: &[f32], ao_out: &mut [f32]) {
    let offsets: [(isize, isize); 8] = [
        (-2, 0),
        (2, 0),
        (0, -2),
        (0, 2),
        (-4, -4),
        (4, -4),
        (-4, 4),
        (4, 4),
    ];
    let mask = (TEX_SIZE - 1) as isize;
    for y in 0..TEX_SIZE as isize {
        for x in 0..TEX_SIZE as isize {
            let h = height[(y as usize) * TEX_SIZE + (x as usize)];
            let mut sum = 0.0f32;
            for &(ox, oy) in &offsets {
                let nx = ((x + ox) & mask) as usize;
                let ny = ((y + oy) & mask) as usize;
                sum += height[ny * TEX_SIZE + nx];
            }
            let avg = sum * (1.0 / 8.0);
            let cavity = (avg - h).max(0.0);
            let height_ao = lerp(0.68, 1.0, h);
            ao_out[(y as usize) * TEX_SIZE + (x as usize)] =
                (height_ao - cavity * 0.95).clamp(0.32, 1.0);
        }
    }
}

/// Layer 0: Mud / grass / pebble soil grain with damp glossy mud puddles.
fn build_terrain(height: &mut [f32], ar: &mut [[f32; 4]]) {
    let inv = 1.0 / TEX_SIZE as f32;
    for y in 0..TEX_SIZE {
        let v = y as f32 * inv;
        for x in 0..TEX_SIZE {
            let u = x as f32 * inv;
            let macro_n = tile_fbm(u, v, 4, 4, 11);
            let micro_n = tile_fbm(u, v, 16, 3, 37);
            let pebble_n = tile_noise(u, v, 64, 73);
            let grass_n = tile_fbm(u, v, 8, 3, 97);

            // Damp puddles form inside low depressions.
            let puddle = 1.0 - smoothstep(0.28, 0.44, macro_n);
            let pebbles = smoothstep(0.70, 0.94, pebble_n) * (1.0 - puddle * 0.7);
            let grass_patch = smoothstep(0.50, 0.74, grass_n) * (1.0 - puddle);

            let mut h = macro_n * 0.56 + micro_n * 0.28 + pebbles * 0.20;
            // Flatten standing water/mud puddle floor slightly so reflections shimmer cleanly.
            h = lerp(h, 0.22 + micro_n * 0.04, puddle * 0.85);
            h = h.clamp(0.0, 1.0);

            // Earthy modulation in ~0.65..1.15.
            let base_mod = lerp(0.74, 1.08, h * 0.65 + micro_n * 0.35);
            let mut r = base_mod * lerp(1.04, 0.96, grass_patch);
            let mut g = base_mod * lerp(0.99, 1.06, grass_patch);
            let mut b = base_mod * lerp(0.91, 0.88, grass_patch);

            // Slight pale dry edge on raised pebbles.
            r += pebbles * 0.09;
            g += pebbles * 0.08;
            b += pebbles * 0.06;

            // Darken damp mud puddles slightly for wet-soil contrast.
            let fracture = 1.0 - smoothstep(0.0, 0.026, (micro_n + macro_n * 0.25 - 0.53).abs());
            h = (h - 0.098 * fracture).max(0.0);
            let wet_dark = lerp(1.0, 0.74, puddle) * (1.0 - 0.32 * fracture);
            r = (r * wet_dark).clamp(0.60, 1.15);
            g = (g * wet_dark).clamp(0.60, 1.15);
            b = (b * wet_dark).clamp(0.60, 1.15);

            // High roughness on dry soil (~0.85..0.94), noticeably glossier in damp puddles (~0.42..0.52).
            let dry_rough = lerp(0.80, 0.94, micro_n);
            let rough = lerp(dry_rough, 0.43 + micro_n * 0.08, puddle);

            let idx = y * TEX_SIZE + x;
            height[idx] = h;
            ar[idx] = [r, g, b, rough.clamp(0.40, 0.96)];
        }
    }
}

/// Layer 1: Weathered concrete / masonry with crisp recessed mortar seams for dramatic POM.
fn build_stone(height: &mut [f32], ar: &mut [[f32; 4]]) {
    let inv = 1.0 / TEX_SIZE as f32;
    let rows = 4.0f32;
    let cols = 2.0f32;

    for y in 0..TEX_SIZE {
        let v = y as f32 * inv;
        let row_f = v * rows;
        let row_id = row_f.floor() as u32;
        let fy = row_f - row_id as f32;

        // Running-bond stagger on alternate rows.
        let stagger = if (row_id & 1) == 1 { 0.5 } else { 0.0 };
        for x in 0..TEX_SIZE {
            let u = x as f32 * inv;
            let col_f = u * cols + stagger;
            let col_id = (col_f.floor() as u32) & 1;
            let fx = col_f - col_f.floor();

            // Slightly wobble mortar lines for hand-worn masonry feel.
            let warp = (tile_noise(u, v, 16, 151) - 0.5) * 0.028;
            let dy_edge = fy.min(1.0 - fy) + warp * 0.7;
            let dx_edge = fx.min(1.0 - fx) + warp * 0.45;

            let mortar_y = 1.0 - smoothstep(0.030, 0.078, dy_edge);
            let mortar_x = 1.0 - smoothstep(0.020, 0.056, dx_edge);
            let mortar = mortar_x.max(mortar_y);

            let brick_seed = hash2(col_id, row_id, 211);
            let grain = tile_fbm(u, v, 16, 4, 229);
            let pits = tile_noise(u, v, 64, 257);
            let pit_mask = smoothstep(0.76, 0.96, pits) * (1.0 - mortar);

            // Subtle crack line noise.
            let crack_n = (tile_fbm(u, v, 8, 3, 283) - 0.5).abs();
            let crack = (1.0 - smoothstep(0.0, 0.018, crack_n)) * (1.0 - mortar) * 0.45;

            let block_h = 0.78 + (brick_seed - 0.5) * 0.14 + (grain - 0.5) * 0.20 - pit_mask * 0.22 - crack * 0.30;
            let mortar_h = 0.12 + grain * 0.09;
            let h = lerp(block_h, mortar_h, mortar).clamp(0.0, 1.0);

            // Brick tonal variation + darker dusty mortar seams.
            let tint = lerp(0.84, 1.08, brick_seed);
            let surface_mod = tint * lerp(0.82, 1.06, grain) * (1.0 - pit_mask * 0.18 - crack * 0.25);
            let r = lerp(surface_mod * 1.02, 0.64, mortar).clamp(0.55, 1.15);
            let g = lerp(surface_mod * 1.00, 0.63, mortar).clamp(0.55, 1.15);
            let b = lerp(surface_mod * 0.96, 0.60, mortar).clamp(0.55, 1.15);

            // Stone/concrete roughness 0.72..0.92 (rougher in mortar & pits).
            let rough = lerp(
                0.72 + (1.0 - grain) * 0.14 + pit_mask * 0.06,
                0.92,
                mortar,
            )
            .clamp(0.70, 0.94);

            let idx = y * TEX_SIZE + x;
            height[idx] = h;
            ar[idx] = [r, g, b, rough];
        }
    }
}

/// Layer 2: Horizontal wood planks with grain streaks, knots, and deep plank crevices for POM.
fn build_wood(height: &mut [f32], ar: &mut [[f32; 4]]) {
    let inv = 1.0 / TEX_SIZE as f32;
    let planks = 4.0f32;

    for y in 0..TEX_SIZE {
        let v = y as f32 * inv;
        let plank_f = v * planks;
        let plank_id = plank_f.floor() as u32;
        let fy = plank_f - plank_id as f32;
        let plank_rand = hash2(plank_id, 13, 307);

        // Beveled plank seam gap (deep crevice for strong POM).
        let edge_v = fy.min(1.0 - fy);
        let seam_v = 1.0 - smoothstep(0.022, 0.075, edge_v);

        let joint_u = hash2(plank_id, 29, 317);
        for x in 0..TEX_SIZE {
            let u = x as f32 * inv;

            // Staggered vertical plank butt-joint.
            let mut du = (u - joint_u).abs();
            if du > 0.5 {
                du = 1.0 - du;
            }
            let seam_u = 1.0 - smoothstep(0.006, 0.020, du);
            let seam = seam_v.max(seam_u);

            // Anisotropic horizontal wood grain streaks.
            let warp = tile_fbm(u, v, 8, 3, 331_u32.wrapping_add(plank_id * 17)) * 0.22;
            let ring_coord = (v + plank_rand * 0.7) * 30.0 + warp * 12.0;
            let rings = (ring_coord * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let streak = tile_noise(u * 0.5, v, 32, 353) * 0.5 + tile_noise(u, v, 64, 379) * 0.5;
            let fine = rings * 0.62 + streak * 0.38;

            let plank_h = 0.74 + (plank_rand - 0.5) * 0.12 + (fine - 0.5) * 0.18;
            let h = lerp(plank_h, 0.08, seam).clamp(0.0, 1.0);

            let plank_tone = lerp(0.82, 1.12, plank_rand);
            let grain_mod = lerp(0.80, 1.08, fine);
            let r = lerp(plank_tone * grain_mod * 1.05, 0.42, seam).clamp(0.38, 1.15);
            let g = lerp(plank_tone * grain_mod * 0.99, 0.39, seam).clamp(0.35, 1.15);
            let b = lerp(plank_tone * grain_mod * 0.90, 0.34, seam).clamp(0.30, 1.15);

            // Roughness varies along wood grain (~0.55..0.82).
            let rough = lerp(0.55 + (1.0 - fine) * 0.24, 0.88, seam).clamp(0.54, 0.90);

            let idx = y * TEX_SIZE + x;
            height[idx] = h;
            ar[idx] = [r, g, b, rough];
        }
    }
}

/// Layer 3: Tactical woven fabric / ripstop cloth & organic grain.
fn build_cloth(height: &mut [f32], ar: &mut [[f32; 4]]) {
    let inv = 1.0 / TEX_SIZE as f32;
    let freq = 32.0f32 * std::f32::consts::TAU;

    for y in 0..TEX_SIZE {
        let v = y as f32 * inv;
        for x in 0..TEX_SIZE {
            let u = x as f32 * inv;

            // Plain weave warp/weft criss-cross pattern.
            let cell_x = (u * 64.0).floor() as u32;
            let cell_y = (v * 64.0).floor() as u32;
            let checker = ((cell_x ^ cell_y) & 1) as f32;

            let warp = (u * freq).cos() * 0.5 + 0.5;
            let weft = (v * freq).cos() * 0.5 + 0.5;
            let weave = lerp(warp * 0.72 + weft * 0.28, weft * 0.72 + warp * 0.28, checker);

            // Subtle ripstop reinforcement grid every 8 threads.
            let rip_x = ((cell_x & 7) == 0) as u32 as f32;
            let rip_y = ((cell_y & 7) == 0) as u32 as f32;
            let ripstop = rip_x.max(rip_y) * 0.046;

            let organic = tile_fbm(u, v, 8, 3, 409);
            let fiber = tile_noise(u, v, 64, 431);

            let h = (0.48 + weave * 0.094 + ripstop + (organic - 0.5) * 0.16 + (fiber - 0.5) * 0.08)
                .clamp(0.0, 1.0);

            // Broken digital dye over a subdued ripstop weave.
            let dye = tile_noise((u * 32.0).floor() / 32.0, (v * 32.0).floor() / 32.0, 8, 711);
            let tone = lerp(0.76, 1.04, smoothstep(0.39, 0.53, dye)) * lerp(0.96, 1.03, weave + ripstop);
            let r = (tone * 1.00).clamp(0.70, 1.14);
            let g = (tone * 1.00).clamp(0.70, 1.14);
            let b = (tone * 0.98).clamp(0.68, 1.12);

            let rough = (0.78 + (1.0 - weave) * 0.11 + fiber * 0.05 - ripstop * 0.08).clamp(0.76, 0.94);

            let idx = y * TEX_SIZE + x;
            height[idx] = h;
            ar[idx] = [r, g, b, rough];
        }
    }
}

/// Uploads level 0 and a CPU box-filtered mip chain for every array layer (startup only).
fn upload_with_mips(queue: &wgpu::Queue, tex: &wgpu::Texture, level0: Vec<u8>) {
    let mut size = TEX_SIZE;
    let mut data = level0;
    for mip in 0..MIP_LEVELS {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((size * 4) as u32),
                rows_per_image: Some(size as u32),
            },
            wgpu::Extent3d {
                width: size as u32,
                height: size as u32,
                depth_or_array_layers: LAYER_COUNT as u32,
            },
        );
        if size == 1 {
            break;
        }
        let half = size / 2;
        let mut next = vec![0u8; half * half * 4 * LAYER_COUNT];
        for layer in 0..LAYER_COUNT {
            let src = &data[layer * size * size * 4..(layer + 1) * size * size * 4];
            let dst = &mut next[layer * half * half * 4..(layer + 1) * half * half * 4];
            for y in 0..half {
                for x in 0..half {
                    for c in 0..4 {
                        let at = |xx: usize, yy: usize| src[(yy * size + xx) * 4 + c] as u32;
                        let sum = at(2 * x, 2 * y)
                            + at(2 * x + 1, 2 * y)
                            + at(2 * x, 2 * y + 1)
                            + at(2 * x + 1, 2 * y + 1);
                        dst[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
                    }
                }
            }
        }
        data = next;
        size = half;
    }
}

/// Tileable lacquer plates with thin mineral seams for the hunter shader.
fn build_chitin(height: &mut [f32], ar: &mut [[f32; 4]]) {
    for (i, h) in height.iter_mut().enumerate() {
        let u = (i % TEX_SIZE) as f32 / TEX_SIZE as f32;
        let v = (i / TEX_SIZE) as f32 / TEX_SIZE as f32;
        let grain = tile_noise(u, v, 32, 123);
        let flow = tile_noise(u, v, 4, 97);
        let band = (std::f32::consts::TAU * (9.0 * v + 2.0 * u + flow * 1.3)).cos();
        let seam = smoothstep(0.63, 0.99, band);
        *h = 0.51 + grain * 0.08 - seam * 0.105;
        ar[i] = [0.79 - seam * 0.38, 0.92 - seam * 0.25, 0.95 - seam * 0.16, 0.21 + seam * 0.47];
    }
}

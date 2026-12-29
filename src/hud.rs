//! 2D layer: letters, icons and soft shapes, everything in one draw call. Letters and curves come
//! from a distance field, so they are sharp at any size.
use crate::renderer::Renderer;
use crate::types::HudVertex;

pub mod glyphs;
pub use glyphs::Icon;
use glyphs::{DISC, HEIGHT, RING, ROUND, SOFT, SOLID, SPREAD, WIDTH};

pub type Color = [f32; 4];

/// A letter: its cell in the atlas, and its place and size in heights of a capital.
pub struct Glyph {
    pub cell: [u16; 4],
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub advance: f32,
}

/// Texture coordinates of the texels `x`, `y`.
const fn uv(x: f32, y: f32) -> [u16; 2] {
    [(x / WIDTH as f32 * 65535.0) as u16, (y / HEIGHT as f32 * 65535.0) as u16]
}

const FULL: [u16; 2] = uv(SOLID[0] as f32 + 3.0, SOLID[1] as f32 + 3.0);

/// Linear color -> its square root in 8 bits, which keeps the steps of dark tones. The shader squares it.
#[inline]
fn pack([r, g, b, a]: Color) -> [u8; 4] {
    let c = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8;
    [c(r), c(g), c(b), (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
}

fn mix(a: Color, b: Color, k: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// Distance field in the first channel and plain opacity, for shadows, in the second.
pub(crate) fn atlas() -> Vec<u8> {
    let field = include_bytes!("../assets/font/hud.sdf");
    assert_eq!(field.len(), (WIDTH * HEIGHT) as usize);
    let mut texels: Vec<u8> = field.iter().flat_map(|&d| [d, 0]).collect();
    let [x0, y0, w, h] = SOFT.map(usize::from);
    for y in 0..h {
        for x in 0..w {
            let far = ((x * x + y * y) as f32).sqrt() / (w - 2) as f32;
            let k = (1.0 - far).max(0.0);
            texels[((y0 + y) * WIDTH as usize + x0 + x) * 2 + 1] = (k * k * (3.0 - 2.0 * k) * 255.0) as u8;
        }
    }
    texels
}

/// Rectangle with a corner of the atlas at each of its corners.
struct Slices {
    /// Texel at the center of the curve, and at its edge.
    from: [f32; 2],
    to: [f32; 2],
    middle: bool,
}

impl Renderer {
    /// A quad in 0..1 of the screen from its top left. Texture coordinates and colors go top left,
    /// top right, bottom left, bottom right.
    #[inline]
    fn hud_quad(&mut self, [x, y, w, h]: [f32; 4], t: [[u16; 2]; 4], c: [[u8; 4]; 4]) {
        let (x0, x1) = (x * 2.0 - 1.0, (x + w) * 2.0 - 1.0);
        let (y0, y1) = (1.0 - y * 2.0, 1.0 - (y + h) * 2.0);
        let v = |px, py, k: usize| HudVertex { pos: [px, py], color: c[k], uv: t[k] };
        let (a, b, d, e) = (v(x0, y0, 0), v(x1, y0, 1), v(x0, y1, 2), v(x1, y1, 3));
        self.hud_vertices.extend_from_slice(&[a, d, e, a, e, b]);
    }

    #[inline]
    fn hud_cell(&mut self, at: [f32; 4], [x, y, w, h]: [f32; 4], color: [u8; 4]) {
        self.hud_quad(at, [uv(x, y), uv(x + w, y), uv(x, y + h), uv(x + w, y + h)], [color; 4]);
    }

    /// Appends a solid 2D rectangle specified in normalized top-left `(0..1, 0..1)` coordinates.
    #[inline]
    pub fn submit_hud_rect(&mut self, x01: f32, y01: f32, w01: f32, h01: f32, color: Color) {
        self.hud_quad([x01, y01, w01, h01], [FULL; 4], [pack(color); 4]);
    }

    /// Rectangle with a color in each corner: top left, top right, bottom left, bottom right.
    pub fn submit_hud_gradient(&mut self, rect: [f32; 4], colors: [Color; 4]) {
        self.hud_quad(rect, [FULL; 4], colors.map(pack));
    }

    /// Rounded rectangle, from `top` to `bottom`. The radius is a fraction of the height of the screen.
    pub fn submit_hud_round(&mut self, rect: [f32; 4], radius: f32, top: Color, bottom: Color) {
        let at = [DISC[0] as f32 + 0.5, DISC[1] as f32 + 0.5];
        self.hud_slices(rect, radius, top, bottom, Slices { from: at, to: at.map(|v| v + ROUND), middle: true });
    }

    /// Outline of a rounded rectangle. Its line is `glyphs::RING_WIDTH` of the radius.
    pub fn submit_hud_ring(&mut self, rect: [f32; 4], radius: f32, color: Color) {
        let at = [RING[0] as f32 + 0.5, RING[1] as f32 + 0.5];
        self.hud_slices(rect, radius, color, color, Slices { from: at, to: at.map(|v| v + ROUND), middle: false });
    }

    /// Soft shadow or glow around a rectangle. It fades over `spread`, a fraction of the height of the screen.
    pub fn submit_hud_glow(&mut self, [x, y, w, h]: [f32; 4], spread: f32, color: Color) {
        let sx = spread / self.hud_aspect();
        let at = [SOFT[0] as f32 + 0.5, SOFT[1] as f32 + 0.5];
        let to = at.map(|v| v + SOFT[2] as f32 - 2.0);
        // Half of the fade is under the rectangle, as if the light came from a wide lamp
        let rect = [x - sx * 0.5, y - spread * 0.5, w + sx, h + spread];
        self.hud_slices(rect, spread, color, color, Slices { from: at, to, middle: true });
    }

    pub fn submit_hud_icon(&mut self, icon: Icon, [x, y, w, h]: [f32; 4], color: Color) {
        let [cx, cy, cw, ch] = icon.cell().map(f32::from);
        let k = SPREAD / (cw - SPREAD * 2.0);
        self.hud_cell([x - w * k, y - h * k, w * (1.0 + 2.0 * k), h * (1.0 + 2.0 * k)], [cx, cy, cw, ch], pack(color));
    }

    /// Width over height of the screen.
    pub fn hud_aspect(&self) -> f32 {
        let (w, h) = self.size();
        w.max(1) as f32 / h.max(1) as f32
    }

    fn hud_slices(&mut self, [x, y, w, h]: [f32; 4], radius: f32, top: Color, bottom: Color, s: Slices) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let ry = radius.min(h * 0.5).min(w * 0.5 * self.hud_aspect());
        let rx = ry / self.hud_aspect();
        let (xs, ys) = ([x, x + rx, x + w - rx, x + w], [y, y + ry, y + h - ry, y + h]);
        let colors = ys.map(|v| pack(mix(top, bottom, (v - y) / h)));
        // The curve is mirrored: its center is at the inner lines
        let u = |k: usize, axis: usize| if k == 0 || k == 3 { s.to[axis] } else { s.from[axis] };
        for j in 0..3 {
            for i in 0..3 {
                if (i, j) == (1, 1) && !s.middle || xs[i + 1] - xs[i] < 1e-6 || ys[j + 1] - ys[j] < 1e-6 {
                    continue;
                }
                let t = |a: usize, b: usize| uv(u(a, 0), u(b, 1));
                self.hud_quad(
                    [xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]],
                    [t(i, j), t(i + 1, j), t(i, j + 1), t(i + 1, j + 1)],
                    [colors[j], colors[j], colors[j + 1], colors[j + 1]],
                );
            }
        }
    }

    /// One letter with its shadow. `unit` is the size of a capital's height on each axis.
    #[inline]
    pub(crate) fn hud_glyph(&mut self, g: &Glyph, x: f32, y: f32, unit: [f32; 2], color: [u8; 4]) {
        let at = [x + g.at[0] * unit[0], y + g.at[1] * unit[1], g.size[0] * unit[0], g.size[1] * unit[1]];
        self.hud_cell(at, g.cell.map(f32::from), color);
    }

    #[inline]
    pub(crate) fn hud_ink(color: Color) -> [u8; 4] {
        pack(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_are_inside_the_atlas_and_the_shapes_are_full_inside() {
        let texels = atlas();
        let at = |x: u16, y: u16| texels[(y as usize * WIDTH as usize + x as usize) * 2];
        for g in &glyphs::GLYPHS {
            assert!(g.cell[0] + g.cell[2] <= WIDTH as u16 && g.cell[1] + g.cell[3] <= HEIGHT as u16);
            assert!(g.advance > 0.0);
        }
        assert_eq!(at(SOLID[0] + 3, SOLID[1] + 3), 255);
        assert_eq!(at(DISC[0], DISC[1]), 255);
        assert!(at(RING[0], RING[1]) < 128, "the ring is hollow");
        assert_eq!(texels[(SOFT[1] as usize * WIDTH as usize + SOFT[0] as usize) * 2 + 1], 255);
    }

    #[test]
    fn dark_colors_keep_their_steps() {
        let steps: std::collections::HashSet<u8> = (0..20).map(|k| pack([k as f32 * 0.001, 0.0, 0.0, 1.0])[0]).collect();
        assert!(steps.len() > 15);
    }
}

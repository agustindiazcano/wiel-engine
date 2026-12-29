use crate::hud::glyphs::GLYPHS;
use crate::hud::Glyph;
use crate::renderer::Renderer;

/// Letters are asked for by the size of a capital: `char_w` is the width of an average one and
/// `char_h` its height. This turns that width into the units of the atlas, heights of a capital.
const UNIT: f32 = 1.25;
/// Extra room between letters, in heights of a capital.
const TRACK: f32 = 0.03;

#[inline]
fn glyph(ch: char) -> &'static Glyph {
    let code = ch.to_ascii_uppercase() as usize;
    GLYPHS.get(code.wrapping_sub(32)).unwrap_or(&GLYPHS[0])
}

/// Computes the normalized screen width occupied by `text` for a given glyph width.
pub fn measure_width(text: &str, char_w: f32) -> f32 {
    let wide: f32 = text.chars().map(|c| glyph(c).advance + TRACK).sum();
    (wide - TRACK).max(0.0) * char_w * UNIT
}

/// Bytes from the start of `text` that fit in `width`.
pub fn fit(text: &str, char_w: f32, width: f32) -> usize {
    let mut left = width / (char_w * UNIT);
    for (k, c) in text.char_indices() {
        let wide = glyph(c).advance;
        if wide > left + 1e-4 {
            return k;
        }
        left -= wide + TRACK;
    }
    text.len()
}

/// Draws `text` starting at normalized top-left coordinates `(x01, y01)` into the 1-draw-call HUD
/// pass. A faint shadow keeps it readable over the scene.
pub fn draw_text(
    renderer: &mut Renderer,
    text: &str,
    x01: f32,
    y01: f32,
    char_w: f32,
    char_h: f32,
    color: [f32; 4],
) {
    let unit = [char_w * UNIT, char_h];
    let drop = [unit[0] * 0.05, unit[1] * 0.08];
    let ink = Renderer::hud_ink(color);
    let shade = Renderer::hud_ink([0.0, 0.0, 0.0, color[3] * 0.6]);
    let mut x = x01;
    for c in text.chars() {
        let g = glyph(c);
        if g.cell[2] > 0 {
            renderer.hud_glyph(g, x + drop[0], y01 + drop[1], unit, shade);
            renderer.hud_glyph(g, x, y01, unit, ink);
        }
        x += (g.advance + TRACK) * unit[0];
    }
}

/// Draws `text` horizontally centered at `center_x01` with top edge `y01`.
pub fn draw_text_centered(
    renderer: &mut Renderer,
    text: &str,
    center_x01: f32,
    y01: f32,
    char_w: f32,
    char_h: f32,
    color: [f32; 4],
) {
    let start_x = center_x01 - measure_width(text, char_w) * 0.5;
    draw_text(renderer, text, start_x, y01, char_w, char_h, color);
}

/// Fixed-capacity stack string buffer to avoid heap allocations in the HUD hot loop.
pub struct StackText<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackText<N> {
    #[inline]
    pub fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        // SAFETY: only valid UTF-8 is appended via fmt::Write.
        unsafe { std::str::from_utf8_unchecked(&self.buf[..self.len]) }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<const N: usize> std::fmt::Write for StackText<N> {
    #[inline]
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let copy_len = bytes.len().min(avail);
        self.buf[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
        self.len += copy_len;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fits_is_what_is_measured() {
        let text = "RESUME GAME (100%)";
        for k in 0..=text.len() {
            assert_eq!(fit(text, 0.008, measure_width(&text[..k], 0.008)), k);
        }
        assert_eq!(fit(text, 0.008, 1.0), text.len());
        assert_eq!(measure_width("", 0.008), 0.0);
    }

    #[test]
    fn words_take_less_room_than_with_one_width_for_all() {
        for text in ["RESUME GAME", "OPTIMAL BARE-METAL FORWARD RENDERER", "HP: 100/100   ACTIVE: PISTOL"] {
            assert!(measure_width(text, 1.0) < text.len() as f32 * 1.2 - 0.2);
        }
    }
}

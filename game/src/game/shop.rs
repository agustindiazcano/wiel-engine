use core::fmt::{self, Write as _};
use winit::keyboard::KeyCode;

use toaster_engine::font::{draw_text, draw_text_centered, measure_width};
use toaster_engine::input::InputState;
use toaster_engine::renderer::Renderer;
use crate::game::allies::Role;
use crate::game::drones::{DroneKind, MAX_EACH};
use crate::game::weapons::{Inventory, WeaponKind};

pub const XP_COST: u32 = 80;
pub const XP_AMOUNT: u32 = 100;
pub const MEDKIT_COST: u32 = 60;

pub fn drone_cost(kind: DroneKind) -> u32 {
    match kind {
        DroneKind::Gun => 250,
        DroneKind::Missile => 400,
    }
}

/// Left column: weapons 0..5, XP and medkit. Right column: soldiers 7..11 and drones 11..13.
const ITEM_COUNT: usize = 14;
const XP: usize = 5;
const MEDKIT: usize = 6;
const SOLDIERS: usize = 7;
const DRONES: usize = 11;
const CLOSE: usize = 13;

const PANEL_W: f32 = 0.86;
const PANEL_H: f32 = 0.84;
const PANEL_X: f32 = 0.5 - PANEL_W * 0.5;
const PANEL_Y: f32 = 0.08;

const BTN_W: f32 = 0.395;
const BTN_H: f32 = 0.050;
const BTN_X: f32 = 0.5 - 0.0125 - BTN_W;
const BTN_X2: f32 = 0.5 + 0.0125;
const BTN_STEP_Y: f32 = 0.057;
const WEAPONS_START_Y: f32 = 0.242;
const SUPPORT_START_Y: f32 = 0.564;
const DRONES_START_Y: f32 = 0.507;
const CLOSE_BTN_Y: f32 = 0.752;

/// Action emitted by `ShopMenu::update` for the game loop to execute.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShopAction {
    None,
    BuyOrEquipWeapon(WeaponKind),
    Hire(Role),
    BuyDrone(DroneKind),
    BuyXp,
    BuyMedkit,
    Close,
}

/// Tactical Armory & Squad Shop overlay rendered inside the 1-draw-call HUD pass.
#[derive(Clone, Debug)]
pub struct ShopMenu {
    pub open: bool,
    pub selected: usize,
}

impl Default for ShopMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl ShopMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            selected: 0,
        }
    }

    /// Toggles the Armory & Squad Shop open or closed and resets cursor selection.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.selected = 0;
    }

    #[inline]
    fn button_rect(index: usize) -> (f32, f32, f32, f32) {
        let row = |start: f32, k: usize| start + k as f32 * BTN_STEP_Y;
        let (x, y) = match index {
            0..=4 => (BTN_X, row(WEAPONS_START_Y, index)),
            XP..=MEDKIT => (BTN_X, row(SUPPORT_START_Y, index - XP)),
            SOLDIERS..=10 => (BTN_X2, row(WEAPONS_START_Y, index - SOLDIERS)),
            DRONES..=12 => (BTN_X2, row(DRONES_START_Y, index - DRONES)),
            _ => (0.5 - BTN_W * 0.5, CLOSE_BTN_Y),
        };
        (x, y, BTN_W, BTN_H)
    }

    #[inline]
    fn activate(&mut self, index: usize) -> ShopAction {
        match index {
            0..=4 => ShopAction::BuyOrEquipWeapon(WeaponKind::ALL[index]),
            XP => ShopAction::BuyXp,
            MEDKIT => ShopAction::BuyMedkit,
            SOLDIERS..=10 => ShopAction::Hire(Role::ALL[index - SOLDIERS]),
            DRONES => ShopAction::BuyDrone(DroneKind::Gun),
            12 => ShopAction::BuyDrone(DroneKind::Missile),
            CLOSE => {
                self.open = false;
                ShopAction::Close
            }
            _ => ShopAction::None,
        }
    }

    #[inline]
    fn weapon_label(kind: WeaponKind) -> &'static str {
        match kind {
            WeaponKind::Pistol => "PISTOL",
            WeaponKind::Smg => "SMG",
            WeaponKind::AssaultRifle => "ASSAULT RIFLE",
            WeaponKind::Flamethrower => "FLAMETHROWER",
            WeaponKind::M249 => "M249 SAW",
        }
    }

    pub fn update(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> ShopAction {
        if !self.open {
            return ShopAction::None;
        }

        // Keyboard navigation
        if input.is_key_just_pressed(KeyCode::ArrowUp) || input.is_key_just_pressed(KeyCode::KeyW) {
            self.selected = (self.selected + ITEM_COUNT - 1) % ITEM_COUNT;
        }
        if input.is_key_just_pressed(KeyCode::ArrowDown) || input.is_key_just_pressed(KeyCode::KeyS)
        {
            self.selected = (self.selected + 1) % ITEM_COUNT;
        }

        // Left and right change the column
        let across = [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyA, KeyCode::KeyD];
        if self.selected < CLOSE && across.iter().any(|&k| input.is_key_just_pressed(k)) {
            self.selected = if self.selected < SOLDIERS { (self.selected + SOLDIERS).min(CLOSE - 1) } else { self.selected - SOLDIERS };
        }

        // Keyboard confirm
        if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::Space) {
            return self.activate(self.selected);
        }

        // Mouse hover & click
        let mx = input.mouse_pos.x / screen_w.max(1.0);
        let my = input.mouse_pos.y / screen_h.max(1.0);
        let mouse_moved = input.mouse_delta.length_squared() > 0.0;

        for i in 0..ITEM_COUNT {
            let (bx, by, bw, bh) = Self::button_rect(i);
            if mx >= bx && mx <= bx + bw && my >= by && my <= by + bh {
                if mouse_moved || input.left_just_pressed {
                    self.selected = i;
                }
                if input.left_just_pressed {
                    return self.activate(i);
                }
                break;
            }
        }

        ShopAction::None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        renderer: &mut Renderer,
        gold: u32,
        level: u32,
        xp: u32,
        xp_next: u32,
        allies: u32,
        inv: &Inventory,
        player_hp: f32,
        player_max_hp: f32,
        drones: [usize; 2],
    ) {
        if !self.open {
            return;
        }

        // Tactical dark Armory palette
        let backdrop = [0.02, 0.03, 0.04, 0.72];
        let panel_bg = [0.06, 0.07, 0.07, 0.95];
        let header_bg = [0.09, 0.10, 0.09, 0.95];
        let stats_bg = [0.04, 0.05, 0.05, 0.94];
        let border_olive = [0.46, 0.48, 0.30, 0.95];
        let accent_amber = [0.95, 0.72, 0.24, 1.0];
        let divider = [0.36, 0.39, 0.26, 0.65];

        let col_equipped = [0.38, 0.95, 0.46, 1.0];
        let col_owned = [0.36, 0.88, 0.96, 1.0];
        let col_gold = [1.0, 0.82, 0.26, 1.0];
        let col_cant_afford = [0.78, 0.30, 0.28, 0.95];
        let col_full = [0.48, 0.82, 0.68, 0.95];
        let col_exit = [0.88, 0.28, 0.24, 1.0];
        let col_muted = [0.64, 0.67, 0.58, 0.92];

        // Fullscreen translucent backdrop
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, backdrop);

        // Main panel frame + subtle border
        let border_x = 0.0028;
        let border_y = 0.0046;
        renderer.submit_hud_rect(
            PANEL_X - border_x,
            PANEL_Y - border_y,
            PANEL_W + border_x * 2.0,
            PANEL_H + border_y * 2.0,
            border_olive,
        );
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, PANEL_H, panel_bg);
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.132, header_bg);
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.006, accent_amber);

        // Corner tactical brackets
        let corner_w = 0.018;
        let corner_h = 0.028;
        let ct_x = 0.003;
        let ct_y = 0.005;
        let right = PANEL_X + PANEL_W;
        let bottom = PANEL_Y + PANEL_H;
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        renderer.submit_hud_rect(right + border_x - corner_w, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);
        renderer.submit_hud_rect(right + border_x - corner_w, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);

        // Header title
        draw_text_centered(
            renderer,
            "ARMORY & SQUAD SHOP",
            0.5,
            0.104,
            0.0140,
            0.034,
            accent_amber,
        );

        // Live stats bar
        let stats_x = PANEL_X + 0.03;
        let stats_w = PANEL_W - 0.06;
        renderer.submit_hud_rect(stats_x - 0.0015, 0.150, stats_w + 0.003, 0.048, [0.30, 0.34, 0.24, 0.80]);
        renderer.submit_hud_rect(stats_x, 0.152, stats_w, 0.044, stats_bg);

        let mut buf = StackBuf::<96>::new();
        let _ = write!(
            &mut buf,
            "GOLD: {}   LVL: {}   XP: {}/{}   SQUAD: {}",
            gold, level, xp, xp_next, allies
        );
        draw_text_centered(
            renderer,
            buf.as_str(),
            0.5,
            0.165,
            0.0070,
            0.018,
            [0.92, 0.90, 0.78, 1.0],
        );

        // Header divider & section caption
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.212, PANEL_W - 0.06, 0.003, divider);
        draw_text(renderer, "WEAPONS", BTN_X + 0.004, 0.222, 0.0056, 0.013, col_muted);

        let label_cw = 0.0074;
        let label_ch = 0.0185;
        let status_cw = 0.0068;
        let status_ch = 0.0170;

        // 0..5: Weapon rows
        for i in 0..5 {
            let kind = WeaponKind::ALL[i];
            let stats = kind.stats();
            let owned = inv.is_owned(kind);
            let equipped = inv.active == kind;
            let is_selected = self.selected == i;
            let affordable = gold >= stats.cost;

            let (bx, by, bw, bh) = Self::button_rect(i);
            let accent = if is_selected {
                if equipped {
                    col_equipped
                } else if owned {
                    col_owned
                } else {
                    accent_amber
                }
            } else if equipped {
                [0.24, 0.62, 0.30, 0.85]
            } else if owned {
                [0.22, 0.56, 0.64, 0.80]
            } else {
                [0.32, 0.35, 0.24, 0.70]
            };

            let bg = if is_selected {
                if equipped {
                    [0.12, 0.24, 0.14, 0.96]
                } else if owned {
                    [0.11, 0.20, 0.24, 0.96]
                } else {
                    [0.22, 0.22, 0.12, 0.96]
                }
            } else if equipped {
                [0.09, 0.16, 0.10, 0.90]
            } else {
                [0.10, 0.11, 0.10, 0.86]
            };

            draw_row_frame(renderer, bx, by, bw, bh, bg, accent, is_selected);

            let text_y = by + (bh - label_ch) * 0.5;
            let text_col = if is_selected {
                [0.98, 0.96, 0.88, 1.0]
            } else if equipped {
                [0.86, 0.98, 0.88, 0.98]
            } else {
                [0.82, 0.84, 0.76, 0.94]
            };

            // Crisp `[N] WEAPON NAME` on left (square brackets drawn cleanly on HUD grid)
            let mut cursor_x = bx + 0.020;
            if is_selected {
                draw_text(renderer, ">", cursor_x - 0.011, text_y, label_cw, label_ch, accent);
            }
            draw_bracket(renderer, cursor_x, text_y, label_cw, label_ch, accent, true);
            cursor_x += label_cw * 1.2;
            buf.clear();
            let _ = write!(&mut buf, "{}", i + 1);
            draw_text(renderer, buf.as_str(), cursor_x, text_y, label_cw, label_ch, accent);
            cursor_x += label_cw * 1.2;
            draw_bracket(renderer, cursor_x, text_y, label_cw, label_ch, accent, false);
            cursor_x += label_cw * 1.8;
            draw_text(
                renderer,
                Self::weapon_label(kind),
                cursor_x,
                text_y,
                label_cw,
                label_ch,
                text_col,
            );

            // Status / cost badge on right
            buf.clear();
            let status_col = if equipped {
                let _ = buf.write_str("EQUIPPED");
                col_equipped
            } else if owned {
                let _ = buf.write_str("OWNED (EQUIP)");
                col_owned
            } else {
                let _ = write!(&mut buf, "{}G", stats.cost);
                if affordable { col_gold } else { col_cant_afford }
            };
            let sw = measure_width(buf.as_str(), status_cw);
            let sy = by + (bh - status_ch) * 0.5;
            draw_text(renderer, buf.as_str(), bx + bw - sw - 0.020, sy, status_cw, status_ch, status_col);
        }

        // Section divider for Squad & Support
        renderer.submit_hud_rect(BTN_X, 0.534, BTN_W, 0.003, divider);
        draw_text(renderer, "SQUAD", BTN_X2 + 0.004, 0.222, 0.0056, 0.013, col_muted);
        draw_text(renderer, "DRONES", BTN_X2 + 0.004, 0.487, 0.0056, 0.013, col_muted);
        draw_text(renderer, "SUPPORT", BTN_X + 0.004, 0.544, 0.0056, 0.013, col_muted);

        // XP, medkit, soldiers and drones
        let full_hp = player_hp >= player_max_hp - 0.5;
        let hire = |label, k: usize| (label, Role::ALL[k].cost(), None);
        let drone = |label, kind: DroneKind| (label, drone_cost(kind), (drones[kind as usize] >= MAX_EACH).then_some("MAX"));
        let support_items: [(&str, u32, Option<&str>); 8] = [
            ("+100 XP", XP_COST, None),
            ("MEDKIT +50 HP", MEDKIT_COST, full_hp.then_some("FULL HP")),
            hire("RIFLEMAN", 0),
            hire("SMG SOLDIER", 1),
            hire("HEAVY MG", 2),
            hire("MEDIC + SMG", 3),
            drone("GUN DRONE", DroneKind::Gun),
            drone("MISSILE DRONE", DroneKind::Missile),
        ];

        for (offset, &(label, cost, full)) in support_items.iter().enumerate() {
            let idx = XP + offset;
            let is_full = full.is_some();
            let is_selected = self.selected == idx;
            let affordable = gold >= cost;
            let (bx, by, bw, bh) = Self::button_rect(idx);

            let accent = if is_selected {
                if is_full {
                    col_full
                } else if affordable {
                    accent_amber
                } else {
                    col_cant_afford
                }
            } else {
                [0.32, 0.35, 0.24, 0.70]
            };
            let bg = if is_selected {
                [0.20, 0.21, 0.13, 0.96]
            } else {
                [0.10, 0.11, 0.10, 0.86]
            };

            draw_row_frame(renderer, bx, by, bw, bh, bg, accent, is_selected);

            let text_y = by + (bh - label_ch) * 0.5;
            let text_col = if is_selected {
                [0.98, 0.96, 0.88, 1.0]
            } else {
                [0.82, 0.84, 0.76, 0.94]
            };

            let tx = bx + 0.020;
            if is_selected {
                draw_text(renderer, ">", tx - 0.011, text_y, label_cw, label_ch, accent);
            }
            draw_text(renderer, label, tx, text_y, label_cw, label_ch, text_col);

            buf.clear();
            let status_col = if let Some(text) = full {
                let _ = buf.write_str(text);
                col_full
            } else if affordable {
                let _ = write!(&mut buf, "{}G", cost);
                col_gold
            } else {
                let _ = write!(&mut buf, "NEED {}G", cost - gold);
                col_cant_afford
            };
            let sw = measure_width(buf.as_str(), status_cw);
            let sy = by + (bh - status_ch) * 0.5;
            draw_text(renderer, buf.as_str(), bx + bw - sw - 0.020, sy, status_cw, status_ch, status_col);
        }

        // Close Shop button
        {
            let is_selected = self.selected == CLOSE;
            let (bx, by, bw, bh) = Self::button_rect(CLOSE);
            let bg = if is_selected {
                [0.34, 0.11, 0.10, 0.96]
            } else {
                [0.14, 0.08, 0.08, 0.86]
            };
            let edge = if is_selected {
                col_exit
            } else {
                [0.52, 0.22, 0.18, 0.78]
            };
            let text_col = if is_selected {
                [0.98, 0.95, 0.88, 1.0]
            } else {
                [0.92, 0.58, 0.54, 0.95]
            };

            draw_row_frame(renderer, bx, by, bw, bh, bg, edge, is_selected);
            if !is_selected {
                renderer.submit_hud_rect(bx, by, 0.004, bh, col_exit);
            }
            let text_y = by + (bh - label_ch) * 0.5;
            draw_text_centered(renderer, "CLOSE SHOP", 0.5, text_y, label_cw, label_ch, text_col);
            if is_selected {
                let hw = measure_width("CLOSE SHOP", label_cw) * 0.5;
                let pad = label_cw * 1.5;
                draw_text_centered(renderer, ">", 0.5 - hw - pad, text_y, label_cw, label_ch, edge);
                draw_text_centered(renderer, "<", 0.5 + hw + pad, text_y, label_cw, label_ch, edge);
            }
        }

        // Footer divider, live HP readout, and key hints
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.822, PANEL_W - 0.06, 0.003, divider);

        buf.clear();
        let _ = write!(
            &mut buf,
            "HP: {}/{}   ACTIVE: {}",
            player_hp.ceil() as u32,
            player_max_hp.ceil() as u32,
            Self::weapon_label(inv.active)
        );
        draw_text_centered(
            renderer,
            buf.as_str(),
            0.5,
            0.838,
            0.0062,
            0.0155,
            [0.74, 0.78, 0.66, 0.94],
        );

        draw_text_centered(
            renderer,
            "B/TAB/ESC CLOSE  -  WASD OR MOUSE SELECT  -  ENTER/CLICK BUY",
            0.5,
            0.868,
            0.0059,
            0.015,
            [0.62, 0.64, 0.56, 0.92],
        );
    }
}

#[inline]
fn draw_row_frame(
    renderer: &mut Renderer,
    bx: f32,
    by: f32,
    bw: f32,
    bh: f32,
    bg: [f32; 4],
    edge: [f32; 4],
    selected: bool,
) {
    renderer.submit_hud_rect(bx - 0.0016, by - 0.0026, bw + 0.0032, bh + 0.0052, edge);
    renderer.submit_hud_rect(bx, by, bw, bh, bg);
    if selected {
        renderer.submit_hud_rect(bx, by, 0.006, bh, edge);
        renderer.submit_hud_rect(bx + bw - 0.006, by, 0.006, bh, edge);
    }
}

/// Draws crisp `[` or `]` matching the 5x7 glyph proportions in `engine::font`.
#[inline]
fn draw_bracket(
    renderer: &mut Renderer,
    x01: f32,
    y01: f32,
    char_w: f32,
    char_h: f32,
    color: [f32; 4],
    open: bool,
) {
    let px_w = char_w / 5.0;
    let px_h = char_h / 7.0;
    if open {
        renderer.submit_hud_rect(x01 + px_w, y01, px_w, char_h, color);
        renderer.submit_hud_rect(x01 + px_w * 2.0, y01, px_w * 2.0, px_h, color);
        renderer.submit_hud_rect(x01 + px_w * 2.0, y01 + px_h * 6.0, px_w * 2.0, px_h, color);
    } else {
        renderer.submit_hud_rect(x01 + px_w * 3.0, y01, px_w, char_h, color);
        renderer.submit_hud_rect(x01 + px_w, y01, px_w * 2.0, px_h, color);
        renderer.submit_hud_rect(x01 + px_w, y01 + px_h * 6.0, px_w * 2.0, px_h, color);
    }
}

/// Tiny fixed-capacity stack string buffer for zero-allocation HUD formatting.
struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackBuf<N> {
    #[inline]
    const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> fmt::Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let copy_len = bytes.len().min(avail);
        if copy_len > 0 {
            self.buf[self.len..self.len + copy_len].copy_from_slice(&bytes[..copy_len]);
            self.len += copy_len;
        }
        Ok(())
    }
}

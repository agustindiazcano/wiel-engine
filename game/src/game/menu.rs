use winit::keyboard::KeyCode;

use toaster_engine::font::{draw_text_centered, measure_width};
use toaster_engine::input::InputState;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::{GraphicsMode, TimeOfDay};
use crate::game::ids::MapId;

const ITEM_COUNT: usize = 7;
const EXIT_INDEX: usize = ITEM_COUNT - 1;
const SOUND_INDEX: usize = 3;
const MAX_VOLUME: u8 = 10;

const PANEL_W: f32 = 0.54;
const PANEL_H: f32 = 0.746;
const PANEL_X: f32 = 0.5 - PANEL_W * 0.5;
const PANEL_Y: f32 = 0.127;

const BTN_W: f32 = 0.46;
const BTN_H: f32 = 0.056;
const BTN_X: f32 = 0.5 - BTN_W * 0.5;
const BTN_START_Y: f32 = 0.287;
const BTN_STEP_Y: f32 = 0.066;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Resume,
    Restart,
    ChangeMap(MapId),
    Exit,
}

/// Tactical Escape pause & live graphics settings menu rendered inside the 1-draw-call HUD pass.
#[derive(Clone, Debug)]
pub struct PauseMenu {
    pub open: bool,
    pub selected: usize,
    pub graphics_mode: GraphicsMode,
    pub time_of_day: TimeOfDay,
    pub map_id: MapId,
    /// 0..=MAX_VOLUME.
    pub volume: u8,
    pub muted: bool,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl PauseMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            selected: 0,
            graphics_mode: GraphicsMode::Toaster,
            time_of_day: TimeOfDay::Day,
            map_id: MapId::EarthOutpost,
            volume: 7,
            muted: std::env::args().any(|a| a == "--mute"),
        }
    }

    /// Output level of the sound. Squared, because loudness is not linear.
    pub fn gain(&self) -> f32 {
        let v = self.volume as f32 / MAX_VOLUME as f32;
        if self.muted { 0.0 } else { v * v }
    }

    fn change_volume(&mut self, up: bool) {
        self.muted = false;
        self.volume = if up { (self.volume + 1).min(MAX_VOLUME) } else { self.volume.saturating_sub(1) };
    }

    /// Opens or closes the pause menu and resets selection to the top item.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.selected = 0;
    }

    #[inline]
    fn button_rect(index: usize) -> (f32, f32, f32, f32) {
        (BTN_X, BTN_START_Y + index as f32 * BTN_STEP_Y, BTN_W, BTN_H)
    }

    #[inline]
    fn activate(&mut self, index: usize) -> MenuAction {
        match index {
            0 => {
                self.open = false;
                MenuAction::Resume
            }
            1 => {
                self.graphics_mode = self.graphics_mode.toggle();
                MenuAction::None
            }
            2 => {
                self.time_of_day = self.time_of_day.next();
                MenuAction::None
            }
            SOUND_INDEX => {
                self.muted = !self.muted;
                MenuAction::None
            }
            4 => {
                self.map_id = self.map_id.next();
                self.open = false;
                MenuAction::ChangeMap(self.map_id)
            }
            5 => {
                self.open = false;
                MenuAction::Restart
            }
            EXIT_INDEX => MenuAction::Exit,
            _ => MenuAction::None,
        }
    }

    fn item_label(&self, index: usize) -> &'static str {
        match index {
            0 => "RESUME GAME",
            1 => match self.graphics_mode {
                GraphicsMode::Toaster => "GRAPHICS: TOASTER (OPTIMAL)",
                GraphicsMode::Photoreal => "GRAPHICS: PHOTOREAL (EXPERIMENTAL)",
            },
            2 => match self.time_of_day {
                TimeOfDay::Day => "TIME OF DAY: DAY",
                TimeOfDay::Sunset => "TIME OF DAY: SUNSET",
                TimeOfDay::Night => "TIME OF DAY: NIGHT",
            },
            SOUND_INDEX if self.muted => "SOUND: OFF  (ENTER: ON)",
            SOUND_INDEX => [
                "SOUND: 0%",
                "SOUND: 10%  (ENTER: OFF)",
                "SOUND: 20%  (ENTER: OFF)",
                "SOUND: 30%  (ENTER: OFF)",
                "SOUND: 40%  (ENTER: OFF)",
                "SOUND: 50%  (ENTER: OFF)",
                "SOUND: 60%  (ENTER: OFF)",
                "SOUND: 70%  (ENTER: OFF)",
                "SOUND: 80%  (ENTER: OFF)",
                "SOUND: 90%  (ENTER: OFF)",
                "SOUND: 100%  (ENTER: OFF)",
            ][self.volume.min(MAX_VOLUME) as usize],
            4 => match self.map_id {
                MapId::EarthOutpost => "MAP: EARTH OUTPOST  (NEXT: LV-426)",
                MapId::AlienHive => "MAP: LV-426 ALIEN HIVE  (NEXT: NEON SQUARE)",
                MapId::NeonCity => "MAP: NEON SQUARE  (NEXT: BLACKSTORM)",
                MapId::Blackstorm => "MAP: BLACKSTORM FRONT  (NEXT: LV-2)",
                MapId::Refinery => "MAP: LV-2 REFINERY  (NEXT: OPEN SEA)",
                MapId::Carrier => "MAP: OPEN SEA CARRIER  (NEXT: LOST VALLEY)",
                MapId::Jungle => "MAP: LOST VALLEY JUNGLE  (NEXT: ANTARCTICA)",
                MapId::Antarctica => "MAP: ANTARCTICA STATION  (NEXT: FORTRESS)",
                MapId::Fortress => "MAP: FORTRESS ISLAND  (NEXT: EARTH)",
            },
            5 if self.map_id == MapId::Fortress => "RESTART MISSION  (CINEMATIC)",
            5 => "RESTART BATTLE",
            EXIT_INDEX => "EXIT GAME",
            _ => "",
        }
    }

    pub fn update(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> MenuAction {
        if !self.open {
            return MenuAction::None;
        }

        // Keyboard vertical navigation
        if input.is_key_just_pressed(KeyCode::ArrowUp) || input.is_key_just_pressed(KeyCode::KeyW) {
            self.selected = (self.selected + ITEM_COUNT - 1) % ITEM_COUNT;
        }
        if input.is_key_just_pressed(KeyCode::ArrowDown) || input.is_key_just_pressed(KeyCode::KeyS)
        {
            self.selected = (self.selected + 1) % ITEM_COUNT;
        }

        // Keyboard horizontal option cycling
        let left =
            input.is_key_just_pressed(KeyCode::ArrowLeft) || input.is_key_just_pressed(KeyCode::KeyA);
        let right = input.is_key_just_pressed(KeyCode::ArrowRight)
            || input.is_key_just_pressed(KeyCode::KeyD);
        if left || right {
            match self.selected {
                1 => self.graphics_mode = self.graphics_mode.toggle(),
                2 => {
                    self.time_of_day = if left {
                        self.time_of_day.prev()
                    } else {
                        self.time_of_day.next()
                    };
                }
                SOUND_INDEX => self.change_volume(right),
                _ => {}
            }
        }

        // Keyboard confirm
        if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::Space) {
            return self.activate(self.selected);
        }

        // Mouse hover & click navigation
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

        MenuAction::None
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.open {
            return;
        }

        // Palette (olive / tactical amber / crisp dark steel)
        let backdrop = [0.03, 0.04, 0.05, 0.68];
        let panel_bg = [0.07, 0.08, 0.07, 0.94];
        let panel_inner = [0.09, 0.10, 0.09, 0.92];
        let border_olive = [0.46, 0.49, 0.30, 0.95];
        let accent_amber = [0.95, 0.68, 0.22, 1.0];
        let accent_red = [0.88, 0.26, 0.22, 1.0];
        let divider = [0.38, 0.40, 0.28, 0.65];

        // Fullscreen translucent backdrop over the paused 3D scene
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, backdrop);

        // Main panel frame + subtle border
        let border_x = 0.0028;
        let border_y = 0.0048;
        renderer.submit_hud_rect(
            PANEL_X - border_x,
            PANEL_Y - border_y,
            PANEL_W + border_x * 2.0,
            PANEL_H + border_y * 2.0,
            border_olive,
        );
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, PANEL_H, panel_bg);
        // Subtle recessed inner band for title header
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.130, panel_inner);
        // Top amber accent strip
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.006, accent_amber);

        // Corner tactical brackets
        let corner_w = 0.018;
        let corner_h = 0.030;
        let ct_x = 0.003;
        let ct_y = 0.005;
        let right = PANEL_X + PANEL_W;
        let bottom = PANEL_Y + PANEL_H;
        // Top-left
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        // Top-right
        renderer.submit_hud_rect(right + border_x - corner_w, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        // Bottom-left
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);
        // Bottom-right
        renderer.submit_hud_rect(right + border_x - corner_w, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);

        // Title & subtitle
        draw_text_centered(
            renderer,
            "TOASTER ENGINE 3D",
            0.5,
            0.167,
            0.0155,
            0.038,
            accent_amber,
        );
        draw_text_centered(
            renderer,
            "PAUSE & GRAPHICS SETTINGS",
            0.5,
            0.221,
            0.0080,
            0.019,
            [0.74, 0.77, 0.64, 0.95],
        );

        // Header divider
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.261, PANEL_W - 0.06, 0.003, divider);

        // Interactive tactical buttons
        let btn_char_w = 0.0080;
        let btn_char_h = 0.0205;
        for i in 0..ITEM_COUNT {
            let (bx, by, bw, bh) = Self::button_rect(i);
            let is_selected = i == self.selected;
            let is_exit = i == EXIT_INDEX;

            let bg = if is_selected {
                if is_exit {
                    [0.34, 0.11, 0.10, 0.96]
                } else {
                    [0.24, 0.25, 0.14, 0.96]
                }
            } else if is_exit {
                [0.14, 0.08, 0.08, 0.85]
            } else {
                [0.11, 0.12, 0.10, 0.86]
            };

            let edge = if is_selected {
                if is_exit { accent_red } else { accent_amber }
            } else if is_exit {
                [0.52, 0.20, 0.18, 0.75]
            } else {
                [0.34, 0.37, 0.24, 0.72]
            };

            let text_color = if is_selected {
                [0.98, 0.96, 0.88, 1.0]
            } else if is_exit {
                [0.92, 0.56, 0.52, 0.95]
            } else {
                [0.80, 0.82, 0.72, 0.92]
            };

            // Button outline + fill
            renderer.submit_hud_rect(bx - 0.0018, by - 0.0030, bw + 0.0036, bh + 0.0060, edge);
            renderer.submit_hud_rect(bx, by, bw, bh, bg);

            // Crisp side highlight bar when selected
            if is_selected {
                renderer.submit_hud_rect(bx, by, 0.007, bh, edge);
                renderer.submit_hud_rect(bx + bw - 0.007, by, 0.007, bh, edge);
            } else if is_exit {
                renderer.submit_hud_rect(bx, by, 0.004, bh, accent_red);
            }

            let label = self.item_label(i);
            let text_y = by + (bh - btn_char_h) * 0.5;
            draw_text_centered(renderer, label, 0.5, text_y, btn_char_w, btn_char_h, text_color);

            if is_selected {
                let half_w = measure_width(label, btn_char_w) * 0.5;
                let pad = btn_char_w * 1.6;
                draw_text_centered(
                    renderer,
                    ">",
                    0.5 - half_w - pad,
                    text_y,
                    btn_char_w,
                    btn_char_h,
                    edge,
                );
                draw_text_centered(
                    renderer,
                    "<",
                    0.5 + half_w + pad,
                    text_y,
                    btn_char_w,
                    btn_char_h,
                    edge,
                );
            }
        }

        // Footer divider
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.755, PANEL_W - 0.06, 0.003, divider);

        // Live hint explaining active graphics mode
        let (mode_hint, mode_color) = match self.graphics_mode {
            GraphicsMode::Toaster => (
                "OPTIMAL BARE-METAL FORWARD RENDERER",
                [0.64, 0.88, 0.44, 0.96],
            ),
            GraphicsMode::Photoreal => (
                "EXPERIMENTAL PBR + PARALLAX + HDR BLOOM",
                [0.96, 0.68, 0.28, 0.96],
            ),
        };
        draw_text_centered(renderer, mode_hint, 0.5, 0.777, 0.0074, 0.0185, mode_color);

        // Bottom control hint
        draw_text_centered(
            renderer,
            "ESC RESUME  -  ARROWS/MOUSE SELECT  -  ENTER CONFIRM",
            0.5,
            0.825,
            0.0068,
            0.017,
            [0.62, 0.64, 0.56, 0.90],
        );
    }
}

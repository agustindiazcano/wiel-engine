use glam::Vec2;
use std::collections::HashSet;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// Tracks per-frame keyboard and mouse input state.
#[derive(Clone, Debug)]
pub struct InputState {
    pub mouse_pos: Vec2,
    pub mouse_delta: Vec2,
    pub raw_mouse_delta: Vec2,
    pub scroll_delta: f32,
    pub left_down: bool,
    pub right_down: bool,
    pub middle_down: bool,
    pub left_just_pressed: bool,
    keys_down: HashSet<KeyCode>,
    keys_just_pressed: HashSet<KeyCode>,
    has_mouse_pos: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self::new()
    }
}

impl InputState {
    pub fn new() -> Self {
        Self {
            mouse_pos: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            raw_mouse_delta: Vec2::ZERO,
            scroll_delta: 0.0,
            left_down: false,
            right_down: false,
            middle_down: false,
            left_just_pressed: false,
            keys_down: HashSet::new(),
            keys_just_pressed: HashSet::new(),
            has_mouse_pos: false,
        }
    }

    /// Clears transient per-frame deltas and edge-triggered press flags.
    pub fn end_frame(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.raw_mouse_delta = Vec2::ZERO;
        self.scroll_delta = 0.0;
        self.left_just_pressed = false;
        self.keys_just_pressed.clear();
    }

    pub fn handle_key(&mut self, code: KeyCode, pressed: bool) {
        if pressed {
            if self.keys_down.insert(code) {
                self.keys_just_pressed.insert(code);
            }
        } else {
            self.keys_down.remove(&code);
        }
    }

    pub fn handle_mouse_button(&mut self, btn: MouseButton, pressed: bool) {
        match btn {
            MouseButton::Left => {
                if pressed && !self.left_down {
                    self.left_just_pressed = true;
                }
                self.left_down = pressed;
            }
            MouseButton::Right => {
                self.right_down = pressed;
            }
            MouseButton::Middle => {
                self.middle_down = pressed;
            }
            _ => {}
        }
    }

    pub fn handle_cursor_moved(&mut self, x: f32, y: f32) {
        let new_pos = Vec2::new(x, y);
        if self.has_mouse_pos {
            self.mouse_delta += new_pos - self.mouse_pos;
        } else {
            self.has_mouse_pos = true;
        }
        self.mouse_pos = new_pos;
    }

    pub fn handle_raw_mouse_motion(&mut self, dx: f32, dy: f32) {
        self.raw_mouse_delta.x += dx;
        self.raw_mouse_delta.y += dy;
    }

    pub fn handle_scroll(&mut self, delta: f32) {
        self.scroll_delta += delta;
    }

    pub fn is_key_down(&self, code: KeyCode) -> bool {
        self.keys_down.contains(&code)
    }

    pub fn is_key_just_pressed(&self, code: KeyCode) -> bool {
        self.keys_just_pressed.contains(&code)
    }
}

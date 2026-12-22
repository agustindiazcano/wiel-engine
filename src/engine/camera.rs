use crate::engine::math::{Frustum, Ray};
use glam::{Mat4, Vec2, Vec3, Vec4};

const MIN_PITCH: f32 = 0.45;
const MAX_PITCH: f32 = 1.35;
const MIN_DISTANCE: f32 = 10.0;
const MAX_DISTANCE: f32 = 42.0;
/// Zoom and reach of the command view.
const COMMAND_MAX_DISTANCE: f32 = 62.0; // default
const FPS_FOV_DEG: f32 = 70.0;
const FPS_NEAR: f32 = 0.08;
const FPS_MAX_PITCH: f32 = 1.15;
const FPS_DEFAULT_PITCH: f32 = -0.04;
const FPS_SENS_YAW: f32 = 0.0024;
const FPS_SENS_PITCH: f32 = 0.0022;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CameraMode {
    #[default]
    Tactical3rd,
    FirstPerson,
    /// Free camera over the battlefield: every unit, the player included, takes orders.
    Command,
}

/// Men of War style angled tactical third-person/isometric camera with optional first-person mode.
#[derive(Copy, Clone, Debug)]
pub struct TacticalCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    /// How far from the origin the command view can slide.
    pub reach: f32,
    /// Longest zoom of the command view.
    pub command_reach: f32,
    pub shake_time: f32,
    pub shake_intensity: f32,
    pub mode: CameraMode,
    pub fps_eye: Vec3,
    pub fps_yaw: f32,
    pub fps_pitch: f32,
    /// 0 from the hip, 1 aiming down the sights.
    pub sights: f32,
    /// Field of view in degrees with the sights up.
    pub sight_fov: f32,
    /// Recoil that the view still has to give back (yaw, pitch).
    recoil: Vec2,
    /// Scripted `(eye, look_at)` override used by in-engine cinematics.
    pub cinematic: Option<(Vec3, Vec3)>,
}

impl TacticalCamera {
    pub fn new(aspect: f32) -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.88,
            distance: 22.0,
            fov_y: 45.0_f32.to_radians(),
            aspect: aspect.max(0.01),
            near: 0.5,
            far: 220.0,
            reach: 54.0,
            command_reach: COMMAND_MAX_DISTANCE,
            shake_time: 0.0,
            shake_intensity: 0.0,
            mode: CameraMode::Tactical3rd,
            fps_eye: Vec3::new(0.0, 1.52, 0.0),
            fps_yaw: 0.0,
            fps_pitch: 0.0,
            sights: 0.0,
            sight_fov: FPS_FOV_DEG,
            recoil: Vec2::ZERO,
            cinematic: None,
        }
    }

    pub fn is_fps(&self) -> bool {
        self.mode == CameraMode::FirstPerson
    }

    pub fn toggle_mode(&mut self, player_eye: Vec3, player_yaw: f32) {
        match self.mode {
            CameraMode::Tactical3rd | CameraMode::Command => {
                self.mode = CameraMode::FirstPerson;
                self.fps_eye = player_eye;
                self.fps_yaw = player_yaw;
                self.fps_pitch = FPS_DEFAULT_PITCH;
            }
            CameraMode::FirstPerson => {
                self.mode = CameraMode::Tactical3rd;
            }
        }
    }

    pub fn set_fps_eye(&mut self, eye: Vec3) {
        self.fps_eye = eye;
    }

    pub fn fps_look(&mut self, dx: f32, dy: f32) {
        // Right-handed Y-up: yaw=0 faces +Z, right = forward x Y = (-cos(yaw), 0, sin(yaw)).
        // Turning right (dx > 0) decreases yaw; moving mouse up (dy < 0) increases pitch.
        // The same hand movement covers the same part of the screen when zoomed in.
        let zoom = self.fps_fov() / FPS_FOV_DEG;
        self.fps_yaw -= dx * FPS_SENS_YAW * zoom;
        self.fps_pitch = (self.fps_pitch - dy * FPS_SENS_PITCH * zoom).clamp(-FPS_MAX_PITCH, FPS_MAX_PITCH);
    }

    fn fps_fov(&self) -> f32 {
        FPS_FOV_DEG + (self.sight_fov - FPS_FOV_DEG) * self.sights
    }

    /// Recoil: the view jumps and then comes most of the way back by itself.
    pub fn kick(&mut self, yaw: f32, pitch: f32) {
        const RETURNS: f32 = 0.7;
        let before = self.fps_pitch;
        self.fps_yaw += yaw;
        self.fps_pitch = (self.fps_pitch + pitch).min(FPS_MAX_PITCH);
        self.recoil += Vec2::new(yaw, self.fps_pitch - before) * RETURNS;
    }

    pub fn fps_forward(&self) -> Vec3 {
        let cp = self.fps_pitch.cos();
        Vec3::new(
            self.fps_yaw.sin() * cp,
            self.fps_pitch.sin(),
            self.fps_yaw.cos() * cp,
        )
        .normalize()
    }

    pub fn fps_right(&self) -> Vec3 {
        self.fps_forward().cross(Vec3::Y).normalize_or(Vec3::NEG_X)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.aspect = width as f32 / height as f32;
        }
    }

    pub fn update(&mut self, dt: f32) {
        let back = self.recoil * (1.0 - (-7.0 * dt.max(0.0)).exp());
        self.recoil -= back;
        self.fps_yaw -= back.x;
        self.fps_pitch -= back.y;
        if self.shake_time > 0.0 {
            self.shake_time = (self.shake_time - dt.max(0.0)).max(0.0);
            if self.shake_time == 0.0 {
                self.shake_intensity = 0.0;
            }
        }
    }

    fn shake_offset(&self) -> Vec3 {
        if self.shake_time > 0.0 {
            let t = self.shake_time;
            let amp = self.shake_intensity * (t * 4.0).clamp(0.0, 1.0);
            Vec3::new(
                (t * 67.3).sin() * amp,
                (t * 53.7).cos() * amp * 0.6,
                (t * 43.1).sin() * amp,
            )
        } else {
            Vec3::ZERO
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        let shake = self.shake_offset();
        if let Some((eye, _)) = self.cinematic {
            return eye + shake;
        }
        match self.mode {
            CameraMode::FirstPerson => self.fps_eye + shake,
            _ => {
                let cos_p = self.pitch.cos();
                let offset = Vec3::new(
                    cos_p * self.yaw.sin(),
                    self.pitch.sin(),
                    cos_p * self.yaw.cos(),
                ) * self.distance;
                self.target + offset + shake
            }
        }
    }

    /// Forward ground-plane movement vector (XZ mapped to Vec2 x, y).
    pub fn forward_xz(&self) -> Vec2 {
        match self.mode {
            CameraMode::FirstPerson => {
                let f = self.fps_forward();
                Vec2::new(f.x, f.z).normalize_or(Vec2::Y)
            }
            _ => Vec2::new(-self.yaw.sin(), -self.yaw.cos()),
        }
    }

    /// Rightward ground-plane movement vector (XZ mapped to Vec2 x, y).
    pub fn right_xz(&self) -> Vec2 {
        match self.mode {
            CameraMode::FirstPerson => {
                let r = self.fps_right();
                Vec2::new(r.x, r.z).normalize_or(Vec2::NEG_X)
            }
            _ => Vec2::new(self.yaw.cos(), -self.yaw.sin()),
        }
    }

    pub fn view_matrix(&self) -> Mat4 {
        let eye = self.eye_position();
        if let Some((_, look_at)) = self.cinematic {
            return Mat4::look_at_rh(eye, look_at, Vec3::Y);
        }
        match self.mode {
            CameraMode::FirstPerson => Mat4::look_at_rh(eye, eye + self.fps_forward(), Vec3::Y),
            _ => Mat4::look_at_rh(eye, self.target, Vec3::Y),
        }
    }

    pub fn proj_matrix(&self) -> Mat4 {
        if self.cinematic.is_some() {
            return Mat4::perspective_rh(self.fov_y, self.aspect.max(0.01), self.near, self.far);
        }
        match self.mode {
            CameraMode::FirstPerson => Mat4::perspective_rh(
                self.fps_fov().to_radians(),
                self.aspect.max(0.01),
                FPS_NEAR,
                self.far,
            ),
            _ => {
                Mat4::perspective_rh(self.fov_y, self.aspect.max(0.01), self.near, self.far)
            }
        }
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj_matrix() * self.view_matrix()
    }

    pub fn frustum(&self) -> Frustum {
        Frustum::from_view_proj(self.view_proj())
    }

    pub fn follow_target(&mut self, desired: Vec3, dt: f32) {
        let alpha = 1.0 - (-8.0 * dt.max(0.0)).exp();
        self.target = self.target.lerp(desired, alpha);
    }

    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        self.yaw += delta_yaw;
        self.pitch = (self.pitch + delta_pitch).clamp(MIN_PITCH, MAX_PITCH);
    }

    /// Turns the chase view to look along `heading`.
    pub fn chase(&mut self, heading: f32, dt: f32) {
        use std::f32::consts::{PI, TAU};
        let off = (heading + PI - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += off * (1.0 - (-2.6 * dt.max(0.0)).exp());
    }

    pub fn zoom(&mut self, delta: f32) {
        let far = if self.is_command() { self.command_reach } else { MAX_DISTANCE };
        self.distance = (self.distance + delta).clamp(MIN_DISTANCE, far);
    }

    pub fn is_command(&self) -> bool {
        self.mode == CameraMode::Command
    }

    /// Enters or leaves the command view, centered on `player`.
    pub fn toggle_command(&mut self, player: Vec3) {
        self.target = player;
        if self.is_command() {
            self.mode = CameraMode::Tactical3rd;
            self.distance = self.distance.min(MAX_DISTANCE);
        } else {
            self.mode = CameraMode::Command;
            self.distance = self.distance.max(34.0);
            self.pitch = self.pitch.max(1.0);
        }
    }

    /// Slides the command view over the ground. `step` is right and forward, in screen terms.
    pub fn pan(&mut self, step: Vec2) {
        let d = (self.right_xz() * step.x + self.forward_xz() * step.y) * self.distance;
        self.target.x = (self.target.x + d.x).clamp(-self.reach, self.reach);
        self.target.z = (self.target.z + d.y).clamp(-self.reach, self.reach);
    }

    pub fn add_shake(&mut self, intensity: f32, duration: f32) {
        if intensity > self.shake_intensity || self.shake_time <= 0.0 {
            self.shake_intensity = intensity;
        }
        self.shake_time = self.shake_time.max(duration.max(0.0));
    }

    /// Unprojects screen coordinates (top-left origin, in pixels) into a world-space ray.
    pub fn screen_to_ray(&self, mouse_x: f32, mouse_y: f32, screen_w: f32, screen_h: f32) -> Ray {
        let ndc_x = (2.0 * mouse_x / screen_w.max(1.0)) - 1.0;
        let ndc_y = 1.0 - (2.0 * mouse_y / screen_h.max(1.0));

        let inv_vp = self.view_proj().inverse();
        let near_h = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far_h = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);

        let near_pt = near_h.truncate() / near_h.w;
        let far_pt = far_h.truncate() / far_h.w;

        Ray {
            origin: near_pt,
            dir: (far_pt - near_pt).normalize_or_zero(),
        }
    }

    /// Projects a world position to normalized `0..1` screen coordinates (top-left origin).
    /// Returns `None` if the point is behind the camera.
    pub fn world_to_screen01(&self, world_pos: Vec3) -> Option<Vec2> {
        let clip = self.view_proj() * world_pos.extend(1.0);
        if clip.w <= 1e-5 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 {
            return None;
        }
        Some(Vec2::new((ndc.x + 1.0) * 0.5, (1.0 - ndc.y) * 0.5))
    }
}

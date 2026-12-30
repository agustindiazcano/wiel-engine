use crate::math::{Frustum, Ray};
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
    /// Elapsed camera clock (seconds); transitions glide smoothly once ticking.
    clock: f32,
    /// Active perspective transition source `(eye, look_at, fov_y_rad, near)` and progress `0..1`.
    blend_from: Option<(Vec3, Vec3, f32, f32)>,
    blend_t: f32,
    /// Squared-trauma shake accumulator (`0..1`) for punchy explosions with micro-roll.
    trauma: f32,
    /// Smoothed target velocity for subtle follow look-ahead inertia.
    target_vel: Vec3,
    prev_desired: Option<Vec3>,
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
            clock: 0.0,
            blend_from: None,
            blend_t: 1.0,
            trauma: 0.0,
            target_vel: Vec3::ZERO,
            prev_desired: None,
        }
    }

    fn begin_transition(&mut self) {
        if self.clock <= 0.0 || self.cinematic.is_some() {
            return;
        }
        let eye = self.eye_position();
        let look = self.current_look_at(eye);
        let (fov, near) = self.current_fov_near();
        self.blend_from = Some((eye, look, fov, near));
        self.blend_t = 0.0;
    }

    fn blend_weight(&self) -> f32 {
        let t = self.blend_t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        1.0 - inv * inv * inv
    }

    fn raw_eye_position(&self) -> Vec3 {
        match self.mode {
            CameraMode::FirstPerson => self.fps_eye,
            _ => {
                let cos_p = self.pitch.cos();
                let offset = Vec3::new(
                    cos_p * self.yaw.sin(),
                    self.pitch.sin(),
                    cos_p * self.yaw.cos(),
                ) * self.distance;
                self.target + offset
            }
        }
    }

    fn raw_look_at(&self, raw_eye: Vec3) -> Vec3 {
        match self.mode {
            CameraMode::FirstPerson => raw_eye + self.fps_forward() * 8.0,
            _ => self.target,
        }
    }

    fn raw_fov_near(&self) -> (f32, f32) {
        match self.mode {
            CameraMode::FirstPerson => (self.fps_fov().to_radians(), FPS_NEAR),
            _ => (self.fov_y, self.near),
        }
    }

    fn current_look_at(&self, eye: Vec3) -> Vec3 {
        let raw_eye = self.raw_eye_position();
        let dst = self.raw_look_at(raw_eye);
        if let Some((_, from_look, _, _)) = self.blend_from {
            from_look.lerp(dst, self.blend_weight())
        } else if self.mode == CameraMode::FirstPerson {
            eye + self.fps_forward()
        } else {
            self.target
        }
    }

    fn current_fov_near(&self) -> (f32, f32) {
        let (dst_fov, dst_near) = self.raw_fov_near();
        if let Some((_, _, from_fov, from_near)) = self.blend_from {
            let w = self.blend_weight();
            (from_fov + (dst_fov - from_fov) * w, from_near + (dst_near - from_near) * w)
        } else {
            (dst_fov, dst_near)
        }
    }

    pub fn is_fps(&self) -> bool {
        self.mode == CameraMode::FirstPerson
    }

    pub fn toggle_mode(&mut self, player_eye: Vec3, player_yaw: f32) {
        self.begin_transition();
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
        let dt = dt.max(0.0);
        self.clock += dt;
        let back = self.recoil * (1.0 - (-7.0 * dt).exp());
        self.recoil -= back;
        self.fps_yaw -= back.x;
        self.fps_pitch -= back.y;
        if self.blend_from.is_some() {
            self.blend_t = (self.blend_t + dt / 0.28).min(1.0);
            if self.blend_t >= 1.0 {
                self.blend_from = None;
            }
        }
        self.trauma = (self.trauma - dt * 2.2).max(0.0);
        if self.shake_time > 0.0 {
            self.shake_time = (self.shake_time - dt).max(0.0);
            if self.shake_time == 0.0 {
                self.shake_intensity = 0.0;
            }
        }
    }

    fn shake_offset(&self) -> Vec3 {
        let mut out = Vec3::ZERO;
        if self.shake_time > 0.0 {
            let t = self.shake_time;
            let amp = self.shake_intensity * (t * 4.0).clamp(0.0, 1.0);
            out += Vec3::new(
                (t * 67.3).sin() * amp,
                (t * 53.7).cos() * amp * 0.6,
                (t * 43.1).sin() * amp,
            );
        }
        if self.trauma > 0.001 {
            let sq = self.trauma * self.trauma;
            let c = self.clock;
            out += Vec3::new(
                (c * 47.0).sin() * sq * 0.22,
                (c * 59.0).cos() * sq * 0.16,
                (c * 37.0).sin() * sq * 0.22,
            );
        }
        out
    }

    pub fn eye_position(&self) -> Vec3 {
        let shake = self.shake_offset();
        if let Some((eye, _)) = self.cinematic {
            return eye + shake;
        }
        let dst = self.raw_eye_position();
        let base = if let Some((from_eye, _, _, _)) = self.blend_from {
            from_eye.lerp(dst, self.blend_weight())
        } else {
            dst
        };
        base + shake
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
        let look = self.current_look_at(eye);
        let roll = if self.trauma > 0.001 {
            self.trauma * self.trauma * 0.028 * (self.clock * 41.0).sin()
        } else {
            0.0
        };
        let up = if roll.abs() > 1e-5 {
            let fwd = (look - eye).normalize_or(Vec3::Z);
            glam::Quat::from_axis_angle(fwd, roll) * Vec3::Y
        } else {
            Vec3::Y
        };
        Mat4::look_at_rh(eye, look, up)
    }

    pub fn proj_matrix(&self) -> Mat4 {
        if self.cinematic.is_some() {
            return Mat4::perspective_rh(self.fov_y, self.aspect.max(0.01), self.near, self.far);
        }
        let (fov, near) = self.current_fov_near();
        Mat4::perspective_rh(fov, self.aspect.max(0.01), near, self.far)
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj_matrix() * self.view_matrix()
    }

    pub fn frustum(&self) -> Frustum {
        Frustum::from_view_proj(self.view_proj())
    }

    pub fn follow_target(&mut self, desired: Vec3, dt: f32) {
        let dt = dt.max(0.0);
        if dt > 1e-4 {
            if let Some(prev) = self.prev_desired {
                let raw_vel = (desired - prev) / dt;
                // Ignore teleports (> 25 m/s) so velocity look-ahead never overshoots on respawn/map load.
                if raw_vel.length_squared() < 625.0 {
                    let v_alpha = 1.0 - (-6.0 * dt).exp();
                    self.target_vel = self.target_vel.lerp(raw_vel, v_alpha);
                } else {
                    self.target_vel = Vec3::ZERO;
                }
            }
            self.prev_desired = Some(desired);
        }
        let lead = Vec3::new(self.target_vel.x, 0.0, self.target_vel.z).clamp_length_max(1.8) * 0.16;
        let alpha = 1.0 - (-8.5 * dt).exp();
        self.target = self.target.lerp(desired + lead, alpha);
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
        self.begin_transition();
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
        self.trauma = (self.trauma + intensity.clamp(0.0, 1.0) * 0.75).min(1.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perspective_transitions_glide_smoothly_and_converge() {
        let mut cam = TacticalCamera::new(1.6);
        cam.update(0.016); // start clock
        let start_eye = cam.eye_position();
        cam.toggle_mode(Vec3::new(0.0, 1.6, 0.0), 0.0);
        // Right after toggling, eye starts at previous eye instead of teleporting in 1 frame
        assert!((cam.eye_position() - start_eye).length() < 1e-3);
        cam.update(0.14);
        let mid_eye = cam.eye_position();
        assert!(mid_eye.distance(start_eye) > 1.0 && mid_eye.distance(cam.fps_eye) > 0.5);
        cam.update(0.20);
        assert!((cam.eye_position() - cam.fps_eye).length() < 1e-3);
    }

    #[test]
    fn trauma_shake_decays_cleanly() {
        let mut cam = TacticalCamera::new(1.6);
        cam.update(0.016);
        cam.add_shake(0.8, 0.25);
        assert!(cam.trauma > 0.5);
        for _ in 0..40 {
            cam.update(0.02);
        }
        assert!(cam.trauma < 1e-4);
    }
}

//! WASM core of `wiel3d`. `npm/index.js` is the API that pages use; this is the thin layer below.

mod shapes;

use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use wiel_engine::content::Content;
use wiel_engine::glam::{Mat4, Quat, Vec3};
use wiel_engine::lighting::{Lighting, SceneLook, Sky, View};
use wiel_engine::math::Frustum;
use wiel_engine::mesh::OptimizedMesh;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{GraphicsMode, InstanceRaw, MeshIndex, RenderStats, Sprite, TimeOfDay};

/// Floats per instance in the memory shared with the page: position, rotation, scale, color.
pub const STRIDE: usize = 13;

struct Batch {
    /// Meshes that make up the model.
    meshes: Vec<usize>,
    data: Vec<f32>,
    count: usize,
    is_static: bool,
    dirty: bool,
    ready: Vec<(InstanceRaw, Vec3, f32)>,
    /// Instances from near to far.
    order: Vec<u32>,
}

#[wasm_bindgen]
pub struct Engine {
    renderer: Renderer,
    meshes: Vec<OptimizedMesh>,
    /// Center and radius of each mesh.
    bounds: Vec<(Vec3, f32)>,
    new_meshes: bool,
    batches: Vec<Option<Batch>>,
    look: SceneLook,
    mode: GraphicsMode,
    eye: Vec3,
    target: Vec3,
    lens: (f32, f32, f32),
    lights: Vec<[f32; 8]>,
    sprites: Vec<Sprite>,
    stats: RenderStats,
}

fn fail(e: String) -> JsError {
    JsError::new(&e)
}

fn bounds(m: &OptimizedMesh) -> (Vec3, f32) {
    let (lo, hi) = m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
    let c = (lo + hi) * 0.5;
    (c, (hi - lo).length() * 0.5)
}

fn color3(c: &[f32]) -> [f32; 3] {
    std::array::from_fn(|k| c.get(k).copied().unwrap_or(1.0))
}

/// Opens the engine on a canvas: on WebGL2 in the build with that feature, on WebGPU in the other.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn open(canvas: web_sys::HtmlCanvasElement, photoreal: bool) -> Result<Engine, JsError> {
    use wiel_engine::renderer::Options;
    console_error_panic_hook::set_once();
    let size = (canvas.width(), canvas.height());
    let backends = if cfg!(feature = "webgl") { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU };
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| fail(e.to_string()))?;
    let content = Content { meshes: &[], rigs: &[], creatures: &[], characters: &[] };
    let renderer = Renderer::with_surface(&instance, Some(surface), size, &content, &Options { lazy: true, ..Default::default() }).await;
    Ok(Engine::with(renderer, photoreal))
}

/// Texture of a material, 512 x 512 RGBA: color and roughness, then normal XY, occlusion and height.
/// `ripple` is the one of the water.
#[wasm_bindgen]
pub fn material_pixels(name: &str) -> Result<Vec<u8>, JsError> {
    let layer = if name == "ripple" { wiel_engine::types::MAT_RIPPLE } else { shapes::material(name).map_err(fail)? };
    wiel_engine::textures::layer_pixels(layer).ok_or_else(|| fail(format!("\"{name}\" has no texture")))
}

impl Engine {
    pub fn with(renderer: Renderer, photoreal: bool) -> Self {
        let lighting = Lighting {
            sun_dir: Vec3::new(0.55, 0.70, 0.40).normalize(),
            sun_color: [1.05, 0.98, 0.88],
            ambient: 0.46,
            sky_color: [0.50, 0.60, 0.76],
            ground_color: [0.24, 0.21, 0.17],
            fog_color: [0.60, 0.67, 0.75],
            fog_start: 80.0,
            fog_end: 400.0,
            flashlight: 0.0,
        };
        Self {
            renderer,
            meshes: Vec::new(),
            bounds: Vec::new(),
            new_meshes: false,
            batches: Vec::new(),
            look: SceneLook { lighting, sky: Sky::default(), clear_water: false, waves: 0.0, sea: None, view: View::Eye, scene: 0 },
            mode: if photoreal { GraphicsMode::Photoreal } else { GraphicsMode::Toaster },
            eye: Vec3::new(8.0, 6.0, 10.0),
            target: Vec3::ZERO,
            lens: (50f32.to_radians(), 0.1, 1000.0),
            lights: Vec::new(),
            sprites: Vec::new(),
            stats: RenderStats::default(),
        }
    }

    fn add(&mut self, made: Vec<OptimizedMesh>) -> Vec<u32> {
        let first = self.meshes.len();
        self.bounds.extend(made.iter().map(bounds));
        self.meshes.extend(made);
        self.new_meshes = true;
        (first as u32..self.meshes.len() as u32).collect()
    }

    fn batch(&mut self, id: usize) -> Result<&mut Batch, JsError> {
        self.batches.get_mut(id).and_then(Option::as_mut).ok_or_else(|| fail("this batch was removed".into()))
    }
}

#[wasm_bindgen]
impl Engine {
    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
    }

    pub fn set_photoreal(&mut self, on: bool) {
        self.mode = if on { GraphicsMode::Photoreal } else { GraphicsMode::Toaster };
    }

    pub fn cuboid(&mut self, x: f32, y: f32, z: f32, bevel: f32, material: &str, color: &[f32]) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        Ok(self.add(vec![shapes::cuboid(Vec3::new(x, y, z), bevel, mat, color3(color))]))
    }

    pub fn sphere(&mut self, radius: f32, segments: u32, material: &str, color: &[f32]) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        Ok(self.add(vec![shapes::sphere(radius, segments as usize, mat, color3(color))]))
    }

    pub fn cylinder(&mut self, bottom: f32, top: f32, height: f32, sides: u32, material: &str, color: &[f32]) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        Ok(self.add(vec![shapes::cylinder(bottom, top, height, sides as usize, mat, color3(color))]))
    }

    pub fn plane(&mut self, size: f32, material: &str, color: &[f32]) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        Ok(self.add(vec![shapes::plane(size, mat, color3(color))]))
    }

    pub fn terrain(&mut self, size: f32, side: u32, heights: &[f32], material: &str, color: &[f32]) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        Ok(self.add(vec![shapes::terrain(size, side as usize, heights, mat, color3(color)).map_err(fail)?]))
    }

    /// Raw triangles. `normals` and `colors` (linear, 0 to 1) may be empty.
    pub fn geometry(&mut self, positions: &[f32], normals: &[f32], colors: &[f32], indices: &[u32], material: &str) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        let vec3 = |a: &[f32]| a.chunks_exact(3).map(Vec3::from_slice).collect::<Vec<_>>();
        let positions = vec3(positions);
        let count = positions.len();
        let indices = if indices.is_empty() { (0..(count / 3 * 3) as u32).collect() } else { indices.to_vec() };
        if indices.is_empty() || indices.iter().any(|&i| i as usize >= count) {
            return Err(fail("indices are empty or out of range".into()));
        }
        let matching = |a: &[f32]| a.is_empty() || a.len() == count * 3;
        if !matching(normals) || !matching(colors) {
            return Err(fail("normals and colors need three numbers per vertex".into()));
        }
        let colors = if colors.is_empty() { vec![[1.0; 3]; count] } else { colors.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() };
        let mut soup = shapes::Soup { positions, normals: vec3(normals), colors, indices };
        if soup.normals.is_empty() {
            soup.compute_normals();
        }
        Ok(self.add(soup.build(mat)))
    }

    pub fn glb(&mut self, bytes: &[u8], material: &str) -> Result<Vec<u32>, JsError> {
        let mat = shapes::material(material).map_err(fail)?;
        let made = shapes::glb(bytes, mat).map_err(fail)?;
        Ok(self.add(made))
    }

    /// Center and radius of a model.
    pub fn extent(&self, meshes: &[u32]) -> Vec<f32> {
        let (lo, hi) = meshes.iter().filter_map(|&m| self.bounds.get(m as usize)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), (c, r)| (lo.min(*c - *r), hi.max(*c + *r)));
        let c = (lo + hi) * 0.5;
        vec![c.x, c.y, c.z, (hi - lo).max_element() * 0.5]
    }

    /// Room for `max` copies of a model. All start at the origin, white and at full size.
    pub fn add_batch(&mut self, meshes: &[u32], max: u32, is_static: bool) -> Result<u32, JsError> {
        if meshes.is_empty() || meshes.iter().any(|&m| m as usize >= self.meshes.len()) {
            return Err(fail("unknown model".into()));
        }
        let one = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0f32];
        let data = one.repeat(max as usize);
        self.batches.push(Some(Batch { meshes: meshes.iter().map(|&m| m as usize).collect(), data, count: max as usize, is_static, dirty: true, ready: Vec::new(), order: Vec::new() }));
        self.look.scene += is_static as u32;
        Ok(self.batches.len() as u32 - 1)
    }

    /// Address of the instances of a batch in the memory of the module.
    pub fn batch_ptr(&mut self, id: u32) -> Result<*const f32, JsError> {
        Ok(self.batch(id as usize)?.data.as_ptr())
    }

    /// The page changed the instances: use the first `count`.
    pub fn touch(&mut self, id: u32, count: u32) -> Result<(), JsError> {
        let b = self.batch(id as usize)?;
        b.count = (count as usize).min(b.data.len() / STRIDE);
        b.dirty = true;
        if b.is_static {
            self.look.scene += 1;
        }
        Ok(())
    }

    pub fn remove_batch(&mut self, id: u32) {
        if let Some(b) = self.batches.get_mut(id as usize).and_then(Option::take) {
            self.look.scene += b.is_static as u32;
        }
    }

    pub fn camera(&mut self, eye: &[f32], target: &[f32], fov: f32, near: f32, far: f32) {
        (self.eye, self.target) = (Vec3::from_slice(eye), Vec3::from_slice(target));
        self.lens = (fov.clamp(1.0, 170.0).to_radians(), near.max(1e-3), far.max(near + 0.01));
    }

    /// `sun` points to the sun. Colors are linear and may go over 1.
    pub fn light(&mut self, sun: &[f32], sun_color: &[f32], ambient: f32, sky: &[f32], ground: &[f32]) {
        let l = &mut self.look.lighting;
        let mut d = Vec3::from_slice(sun).normalize_or(Vec3::Y);
        // Shadows need the sun over the horizon.
        d.y = d.y.max(0.06);
        l.sun_dir = d.normalize();
        (l.sun_color, l.ambient, l.sky_color, l.ground_color) = (color3(sun_color), ambient, color3(sky), color3(ground));
        // The procedural sky picks stars or clouds by the strength of the light.
        let power = l.sun_color.iter().sum::<f32>() / 3.0;
        self.look.sky.time_of_day = if power < 0.45 { TimeOfDay::Night } else if l.sun_dir.y < 0.32 { TimeOfDay::Sunset } else { TimeOfDay::Day };
    }

    pub fn fog(&mut self, color: &[f32], start: f32, end: f32) {
        let l = &mut self.look.lighting;
        (l.fog_color, l.fog_start, l.fog_end) = (color3(color), start, end.max(start + 0.01));
    }

    /// Everything below y = 0 is seen through clear water.
    pub fn sea(&mut self, on: bool) {
        self.look.clear_water = on;
    }

    /// Moves the clear sea with waves of up to `height` meters.
    pub fn waves(&mut self, height: f32) {
        self.look.waves = height.max(0.0);
    }

    /// Light for the next frame.
    pub fn point_light(&mut self, x: f32, y: f32, z: f32, radius: f32, r: f32, g: f32, b: f32, intensity: f32) {
        self.lights.push([x, y, z, radius, r, g, b, intensity]);
    }

    /// Soft puff for the next frame.
    #[allow(clippy::too_many_arguments)]
    pub fn puff(&mut self, x: f32, y: f32, z: f32, size: f32, r: f32, g: f32, b: f32, opacity: f32, turn: f32, heat: f32, erosion: f32) {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        self.sprites.push(Sprite { pos: [x, y, z], size, color: [byte(r), byte(g), byte(b), byte(opacity)], turn, heat, erosion });
    }

    /// Draws a frame. Returns false when the browser gave no image to draw to.
    pub fn draw(&mut self, time: f32) -> Result<bool, JsError> {
        if std::mem::take(&mut self.new_meshes) {
            self.renderer.set_meshes(&self.meshes);
        }
        let drawable = self.renderer.acquire().map_err(|e| fail(e.to_string()))?;
        if !drawable {
            return Ok(false);
        }
        let (w, h) = self.renderer.size();
        let (fov, near, far) = self.lens;
        let up = if (self.target - self.eye).normalize_or(Vec3::Z).y.abs() > 0.999 { Vec3::Z } else { Vec3::Y };
        let vp = Mat4::perspective_rh(fov, w as f32 / h.max(1) as f32, near, far) * Mat4::look_at_rh(self.eye, self.target, up);
        self.renderer.begin_frame(self.eye, self.target, vp, Frustum::from_view_proj(vp), self.mode, &self.look, time, self.eye, Vec3::Z, 0.0);
        let forward = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
        for b in self.batches.iter_mut().flatten() {
            if std::mem::take(&mut b.dirty) {
                refresh(b, &self.bounds);
            }
            for (k, &mesh) in b.meshes.iter().enumerate() {
                let instances = &b.ready[k * b.count..(k + 1) * b.count];
                near_to_far(instances, self.eye, forward, &mut b.order);
                for &i in &b.order {
                    let (raw, center, radius) = &instances[i as usize];
                    if b.is_static {
                        self.renderer.submit_static(MeshIndex(mesh), *raw, *center, *radius);
                    } else {
                        self.renderer.submit(MeshIndex(mesh), *raw, *center, *radius);
                    }
                }
            }
        }
        for l in self.lights.drain(..) {
            self.renderer.push_point_light(Vec3::new(l[0], l[1], l[2]), l[3], [l[4], l[5], l[6]], l[7]);
        }
        for s in self.sprites.drain(..) {
            self.renderer.submit_sprite(s);
        }
        self.stats = self.renderer.render();
        Ok(true)
    }

    /// Draw calls, instances drawn, instances outside the view and triangles of the last frame.
    pub fn stats(&self) -> Vec<u32> {
        let s = self.stats;
        vec![s.draw_calls, s.total_instances, s.culled_instances, s.triangles]
    }
}

/// Orders instances by distance in coarse steps, so that the GPU skips the lighting of what ends up
/// hidden. A counting sort: its cost does not depend on how mixed they are.
fn near_to_far(instances: &[(InstanceRaw, Vec3, f32)], eye: Vec3, forward: Vec3, order: &mut Vec<u32>) {
    const STEPS: usize = 256;
    order.clear();
    order.resize(instances.len(), 0);
    // Finer steps near the camera, where things cover more pixels.
    let step = |c: &Vec3| ((*c - eye).dot(forward).max(0.0).sqrt() * 12.0).min((STEPS - 1) as f32) as usize;
    let mut starts = [0u32; STEPS + 1];
    instances.iter().for_each(|(_, c, _)| starts[step(c) + 1] += 1);
    for i in 0..STEPS {
        starts[i + 1] += starts[i];
    }
    for (i, (_, c, _)) in instances.iter().enumerate() {
        let slot = &mut starts[step(c)];
        order[*slot as usize] = i as u32;
        *slot += 1;
    }
}

/// Turns the numbers written by the page into instances with their bounds, mesh by mesh.
fn refresh(b: &mut Batch, bounds: &[(Vec3, f32)]) {
    b.ready.clear();
    for &mesh in &b.meshes {
        let (center, radius) = bounds[mesh];
        b.ready.extend(b.data.chunks_exact(STRIDE).take(b.count).map(|d| {
            let scale = Vec3::new(d[7], d[8], d[9]);
            let rotation = Quat::from_xyzw(d[3], d[4], d[5], d[6]);
            let rotation = if rotation.length_squared() > 1e-8 { rotation.normalize() } else { Quat::IDENTITY };
            let m = Mat4::from_scale_rotation_translation(scale, rotation, Vec3::new(d[0], d[1], d[2]));
            // The engine reads a radius of 0 as "never culled".
            (InstanceRaw::new(m, [d[10], d[11], d[12], 1.0]), m.transform_point3(center), (radius * scale.abs().max_element()).max(1e-4))
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_instances_come_first() {
        let at = |z: f32| (InstanceRaw::new(Mat4::IDENTITY, [1.0; 4]), Vec3::new(0.0, 0.0, z), 1.0);
        let instances = [at(-50.0), at(-2.0), at(9.0), at(-400.0), at(-12.0)];
        let mut order = vec![7; 9];
        near_to_far(&instances, Vec3::ZERO, Vec3::NEG_Z, &mut order);
        assert_eq!(order, [2, 1, 4, 0, 3]);
    }
}

//! GPU device studies. A shared orthographic camera projects both geometry and hit targets.
use super::{products::Product, stage};
use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use egui::{PaintCallback, PaintCallbackInfo, Painter, Rect, Vec2, vec2};
use std::sync::{Arc, Mutex};
mod mesh;
mod orbit;
pub use orbit::Orbit;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub origin: [f32; 3],
    pub rotation: [f32; 3],
    pub yaw: f32,
    pub zoom: f32,
    pub orbit: Orbit,
    pub lift: f32,
}

// Physical extents in model space. Used for projection, lighting scale and
// the bounds of rotated landscape previews.
impl Product {
    fn dimensions(self) -> [f32; 3] {
        use Product::*;
        match self {
            Keyboard(layout) => [layout.width(), 166., 26.],
            Extended => [920., 308., 18.],
            Firefly => [355., 270., 18.],
            Mouse(_) => [86., 126., 65.],
            Dock | Cradle => [76., 100., 56.],
            Stand | RoundStand | Mic | DesktopMic { .. } => [130., 130., 230.],
            Headset(_) => [216., 210., 244.],
            Speakers => [252., 116., 166.],
            Soundbar => [394., 72., 68.],
            Earbuds => [128., 60., 87.],
            Keypad => [154., 202., 60.],
            Controller(_) => [162., 110., 68.],
            Laptop => [360., 274., 244.],
            LaptopStand => [286., 202., 80.],
            Hub => [180., 88., 38.],
            Pad => [110., 110., 20.],
            Bungee => [95., 122., 146.],
            Monitor => [500., 158., 352.],
            Tower => [137., 220., 245.],
            Module => [90., 68., 26.],
        }
    }
    fn range(self) -> f32 {
        self.dimensions().into_iter().fold(0., f32::max)
    }
}

impl View {
    // A plan view for desktop devices. Tall devices need an elevation to
    // keep the stand, microphone and ports visible instead of just the cap.
    pub fn still(model: Product) -> (Self, Vec2) {
        let (tilt, zoom, size) = match model {
            Product::BASILISK => (0., 2.32, vec2(224., 326.)),
            Product::Controller(_) => (0., 2.64, vec2(456., 316.)),
            Product::Keyboard(layout) => (0., (520. / layout.width()).min(1.55), vec2(550., 290.)),
            Product::Dock => (0., 2.86, vec2(222., 314.)),
            Product::Stand => (1.34, 1.12, vec2(174., 324.)),
            Product::Mic => (1.46, 1.24, vec2(166., 316.)),
            Product::Firefly => (0., 1.04, vec2(402., 304.)),
            Product::Extended => (0., 0.56, vec2(546., 196.)),
            Product::Laptop => (1.12, 1.12, vec2(444., 382.)),
            _ => {
                let [w, h, d] = model.dimensions();
                let width = if model.wide() { 492. } else { 304. };
                let height = if model.upright() { d } else { h };
                let zoom = (width / w).min(292. / height);
                (
                    if model.upright() {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        0.
                    },
                    zoom,
                    vec2(w * zoom + 24., height * zoom + 24.),
                )
            }
        };
        (
            Self {
                rotation: [0., tilt, 0.],
                yaw: 0.,
                zoom,
                ..Self::hero(model)
            },
            size,
        )
    }

    pub fn hero(model: Product) -> Self {
        let (height, rotation, zoom) = match model {
            Product::BASILISK => (18., [-0.68, 0.51, 0.51], 2.54),
            Product::Keyboard(layout) => {
                (10., [-0.12, 0.55, 0.], (520. / layout.width()).min(1.55))
            }
            Product::Dock => (17., [-0.48, 0.94, 0.32], 3.30),
            Product::Stand => (119., [0., 1.19, 0.], 1.12),
            Product::Mic => (114., [0., 1.34, 0.], 1.24),
            Product::Firefly => (3., [-0.19, 0.84, 0.12], 1.08),
            Product::Extended => (3., [-0.12, 0.56, 0.1], 0.56),
            Product::Mouse(_) => (22., [-0.65, 0.57, 0.49], 2.52),
            Product::Headset(_) => (104., [0., 1.36, 0.], 1.23),
            Product::DesktopMic { mini: true } => (92., [0., 1.31, 0.], 1.42),
            Product::DesktopMic { mini: false } => (106., [0., 1.31, 0.], 1.32),
            Product::RoundStand => (115., [0., 1.20, 0.], 1.16),
            Product::Cradle => (25., [-0.4, 0.84, 0.32], 2.99),
            Product::Speakers => (81., [0., 1.25, 0.], 1.22),
            Product::Soundbar => (33., [0., 1.09, 0.], 1.25),
            Product::Earbuds => (42., [-0.21, 0.82, 0.16], 2.05),
            Product::Keypad => (26., [-0.22, 0.67, 0.16], 1.36),
            Product::Controller(_) => (0., [-0.12, 0.31, 0.12], 2.65),
            Product::Laptop => (106., [0., 1.09, 0.], 1.02),
            Product::LaptopStand => (38., [-0.3, 0.74, 0.1], 1.42),
            Product::Hub => (18., [-0.39, 0.98, 0.19], 2.34),
            Product::Pad => (9., [-0.16, 0.79, 0.16], 2.90),
            Product::Bungee => (69., [0., 1.18, 0.], 1.83),
            Product::Monitor => (172., [0., 1.36, 0.], 0.84),
            Product::Tower => (120., [0., 1.28, 0.], 0.98),
            Product::Module => (13., [-0.49, 0.82, 0.25], 3.08),
        };
        Self {
            origin: [0., 0., height],
            rotation,
            yaw: match model {
                Product::Stand => 0.60,
                Product::Mic | Product::DesktopMic { .. } | Product::Speakers => 0.23,
                Product::Headset(_) => 0.68,
                Product::Tower | Product::Bungee | Product::RoundStand => 0.60,
                Product::Laptop | Product::Monitor | Product::Soundbar => 0.32,
                _ => 0.,
            },
            zoom,
            orbit: Orbit::default(),
            lift: 0.,
        }
    }

    fn basis(self) -> [f32; 9] {
        let [spin, tilt, roll] = self.rotation;
        let (a, b) = spin.sin_cos();
        let (c, d) = tilt.sin_cos();
        let (e, f) = roll.sin_cos();
        // Column-major, identical to the shader. +Y points down the screen.
        let mut basis = [
            b * f - a * c * e,
            a * f + b * c * e,
            -d * e,
            -a * d,
            b * d,
            c,
            b * e + a * c * f,
            a * e - b * c * f,
            d * f,
        ];
        let (si, co) = self.yaw.sin_cos();
        for i in 0..3 {
            let (x, y) = (basis[i], basis[i + 3]);
            basis[i] = x * co + y * si;
            basis[i + 3] = y * co - x * si;
        }
        for column in basis.as_chunks_mut::<3>().0 {
            *column = self.orbit.turn(*column);
        }
        basis
    }

    // Wide objects can turn upright. Keep both ends above the light strip
    // throughout the turn without restricting the range of the drag.
    pub fn fit_wide(&mut self, model: Product) {
        if !model.wide() {
            return;
        }
        let [w, h, d] = model.dimensions().map(|value| value * 0.5);
        let m = self.basis();
        let height = w * m[1].abs() + h * m[4].abs() + d * m[7].abs();
        self.zoom = self.zoom.min(150. / height);
    }

    pub fn project(self, point: [f32; 3]) -> Vec2 {
        let mat = self.basis();
        let component = |i: usize| {
            (0..3)
                .map(|j| mat[3 * j + i] * (point[j] - self.origin[j]))
                .sum::<f32>()
                * self.zoom
        };
        vec2(component(0), component(1) + self.lift)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Scene {
    pub model: Product,
    pub still: bool,
    pub view: View,
    pub phase: f32,
    pub emphasis: (u8, f32),
    pub indicator: Option<[u8; 3]>,
}

impl Scene {
    fn can_reuse(self, next: Self) -> bool {
        // Dragging, changing the Customize camera or hovering a button must
        // update immediately. Automatic sway alone can share a single render
        // across fast UI repaints. The composite still moves on every paint.
        self == next
            || (self.model == next.model
                && !self.still
                && !next.still
                && self.phase > 0.
                && next.phase > 0.
                && (0.0..0.014).contains(&(next.phase - self.phase))
                && self.view.orbit == next.view.orbit
                && self.emphasis == next.emphasis)
    }
}

#[test]
fn cached_motion_never_delays_rotation_or_assignments() {
    let scene = Scene {
        model: Product::BASILISK,
        still: false,
        view: View::hero(Product::BASILISK),
        phase: 1.,
        emphasis: (0, 0.),
        indicator: None,
    };
    let mut next = Scene {
        phase: 1. + 1. / 240.,
        ..scene
    };
    next.view.lift += 0.1;
    assert!(scene.can_reuse(next));
    assert!(!scene.can_reuse(Scene {
        phase: 1. + 1. / 60.,
        ..next
    }));
    assert!(!scene.can_reuse(Scene {
        model: Product::Mic,
        ..next
    }));
    assert!(!scene.can_reuse(Scene {
        emphasis: (1, 0.5),
        ..next
    }));
    assert!(!scene.can_reuse(Scene { phase: 0., ..next }));
    next.view.orbit.drag(vec2(0.01, 0.));
    assert!(!scene.can_reuse(next));
}

// Sample coverage while rasterizing triangles. Sampling the final texture
// alone cannot recover coverage lost along long, nearly horizontal edges.
struct Coverage {
    draw: glow::Framebuffer,
    color: glow::Renderbuffer,
}

impl Coverage {
    unsafe fn new(gl: &glow::Context) -> Option<Self> {
        unsafe {
            if gl.get_parameter_i32(glow::MAX_SAMPLES) < 4 {
                return None;
            }
            let draw = gl.create_framebuffer().ok()?;
            let Ok(color) = gl.create_renderbuffer() else {
                gl.delete_framebuffer(draw);
                return None;
            };
            Some(Self { draw, color })
        }
    }

    unsafe fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.draw);
            gl.delete_renderbuffer(self.color);
        }
    }
}

struct Pipeline {
    surface: glow::Program,
    composite: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    elements: glow::Buffer,
    fbo: glow::Framebuffer,
    color: glow::Texture,
    depth: glow::Renderbuffer,
    coverage: Option<Coverage>,
    model: Option<Product>,
    count: i32,
    size: [i32; 2],
    rendered: Option<(Scene, Vec2, f32)>,
    camera: Option<glow::UniformLocation>,
    origin: Option<glow::UniformLocation>,
    projection: Option<glow::UniformLocation>,
    lighting: Option<glow::UniformLocation>,
    indicator: Option<glow::UniformLocation>,
    density: Option<glow::UniformLocation>,
    bounds: Option<glow::UniformLocation>,
    finish: Option<glow::UniformLocation>,
}

pub struct Renderer(Arc<Mutex<Pipeline>>);

impl Renderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        if gl.version().major < 3 {
            return Err("OpenGL 3 required".into());
        }
        let prefix = if gl.version().is_embedded {
            "#version 300 es\nprecision highp float;\nprecision highp int;\n"
        } else {
            "#version 130\n"
        };
        unsafe {
            let surface = stage::link_pair(
                gl,
                prefix,
                include_str!("surface.vert"),
                include_str!("surface.frag"),
            )?;
            let composite = stage::link_program(gl, prefix, include_str!("composite.frag"))
                .inspect_err(|_| gl.delete_program(surface))?;
            let vao = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            let elements = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(elements));
            for (name, size, offset) in [
                ("point", 3, 0),
                ("normal", 3, 3),
                ("grid", 4, 6),
                ("part", 2, 10),
            ] {
                let location = gl
                    .get_attrib_location(surface, name)
                    .ok_or_else(|| format!("Missing attribute {name}"))?;
                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_pointer_f32(
                    location,
                    size,
                    glow::FLOAT,
                    false,
                    mesh::STRIDE as i32 * 4,
                    offset * 4,
                );
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            let color = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(color));
            for (parameter, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            let mut pipe = Pipeline {
                surface,
                composite,
                vao,
                vertices,
                elements,
                color,
                fbo: gl.create_framebuffer()?,
                depth: gl.create_renderbuffer()?,
                coverage: Coverage::new(gl),
                model: None,
                count: 0,
                size: [0; 2],
                rendered: None,
                camera: gl.get_uniform_location(surface, "camera"),
                origin: gl.get_uniform_location(surface, "origin"),
                projection: gl.get_uniform_location(surface, "projection"),
                lighting: gl.get_uniform_location(surface, "lighting"),
                indicator: gl.get_uniform_location(surface, "indicator"),
                density: gl.get_uniform_location(surface, "density"),
                bounds: gl.get_uniform_location(composite, "bounds"),
                finish: gl.get_uniform_location(composite, "finish"),
            };
            // Reject an unsupported color/depth combination before showing 3D controls.
            let previous = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(pipe.fbo));
            gl.bind_texture(glow::TEXTURE_2D, Some(pipe.color));
            let supported = pipe.resize(gl, [8, 8], false);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, previous);
            let renderer = Self(Arc::new(Mutex::new(pipe)));
            if !supported {
                renderer.destroy(gl);
                return Err("Device preview framebuffer unavailable".to_owned());
            }
            Ok(renderer)
        }
    }

    pub fn draw(&self, p: &Painter, rect: Rect, scene: Scene) {
        let pipeline = self.0.clone();
        let alpha = p.opacity();
        if alpha <= 0. || !rect.intersects(p.clip_rect()) {
            return;
        }
        p.add(PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let mut gpu = pipeline
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                gpu.render(painter.gl(), info, scene, alpha);
            })),
        });
    }

    pub fn destroy(self, gl: &glow::Context) {
        let mut g = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        unsafe {
            gl.delete_buffer(g.vertices);
            gl.delete_buffer(g.elements);
            gl.delete_vertex_array(g.vao);
            gl.delete_program(g.surface);
            gl.delete_program(g.composite);
            if let Some(aa) = g.coverage.take() {
                aa.destroy(gl);
            }
            gl.delete_framebuffer(g.fbo);
            gl.delete_renderbuffer(g.depth);
            gl.delete_texture(g.color);
        }
    }
}

impl Pipeline {
    unsafe fn upload(&mut self, gl: &glow::Context, model: Product) {
        let data = mesh::Mesh::build(model);
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            // Both contiguous arrays consist entirely of initialized 32-bit scalars.
            let vertices = std::slice::from_raw_parts(
                data.vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&data.vertices[..]),
            );
            let indices = std::slice::from_raw_parts(
                data.indices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&data.indices[..]),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vertices, glow::STATIC_DRAW);
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, indices, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        self.count = data.indices.len() as i32;
        self.model = Some(model);
    }

    unsafe fn resize(&mut self, gl: &glow::Context, [w, h]: [i32; 2], still: bool) -> bool {
        unsafe {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.framebuffer_texture_2d(
                glow::DRAW_FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(self.color),
                0,
            );
            if let Some(aa) = &self.coverage {
                if still {
                    // A baked 2D view needs no multisample storage.
                    gl.bind_renderbuffer(glow::RENDERBUFFER, Some(aa.color));
                    gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, 0, 0);
                } else {
                    gl.framebuffer_renderbuffer(
                        glow::DRAW_FRAMEBUFFER,
                        glow::DEPTH_ATTACHMENT,
                        glow::RENDERBUFFER,
                        None,
                    );
                    if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER)
                        != glow::FRAMEBUFFER_COMPLETE
                    {
                        return false;
                    }
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(aa.draw));
                    for (attachment, target, format) in [
                        (glow::COLOR_ATTACHMENT0, aa.color, glow::RGBA8),
                        (glow::DEPTH_ATTACHMENT, self.depth, glow::DEPTH_COMPONENT24),
                    ] {
                        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(target));
                        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, format, w, h);
                        gl.framebuffer_renderbuffer(
                            glow::DRAW_FRAMEBUFFER,
                            attachment,
                            glow::RENDERBUFFER,
                            Some(target),
                        );
                    }
                    gl.bind_renderbuffer(glow::RENDERBUFFER, None);
                    let complete = gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER)
                        == glow::FRAMEBUFFER_COMPLETE;
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.fbo));
                    if complete {
                        self.size = [w, h];
                        return true;
                    }
                    // Fall back to the ordinary supersampled target on drivers
                    // that can't combine these multisample formats.
                    self.coverage.take().unwrap().destroy(gl);
                }
            }
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(self.depth));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
            gl.framebuffer_renderbuffer(
                glow::DRAW_FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::RENDERBUFFER,
                Some(self.depth),
            );
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return false;
            }
        }
        self.size = [w, h];
        true
    }

    fn render(&mut self, gl: &glow::Context, info: PaintCallbackInfo, scene: Scene, opacity: f32) {
        let vp = info.viewport_in_pixels();
        let [w, h] = [vp.width_px, vp.height_px];
        if w <= 0 || h <= 0 {
            return;
        }
        // Use the logical extent, so a subpixel float never reallocates the attachments.
        // The still is a single fixed-resolution image per device. Even
        // resizing the window only resamples it, without rebuilding geometry.
        let (size, density) = if scene.still {
            (View::still(scene.model).1, 2.5)
        } else {
            let size = info.viewport.size();
            // Trade some shading work for much denser silhouette coverage.
            let scale = if self.coverage.is_some() { 1.25 } else { 1.5 };
            (
                size,
                (1024. / size.max_elem()).min(scale * info.pixels_per_point),
            )
        };
        let dims = [size.x, size.y].map(|x| (density * x).round().max(1.) as i32);
        let view = scene.view;
        let [x, y, z] = view.origin;
        let [sx, sy] = [size.x, size.y].map(|v| 2. * view.zoom / v);
        let range = scene.model.range();
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.color));
            // Reuse the finished surface when only the UI or Aurora changes.
            let frame = (scene, size, density);
            if !self.rendered.is_some_and(|(previous, extent, scale)| {
                extent == size && scale == density && previous.can_reuse(scene)
            }) {
                let dst = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
                let was_still = self.rendered.is_some_and(|(s, _, _)| s.still);
                if self.model != Some(scene.model) {
                    self.upload(gl, scene.model);
                }
                self.rendered = None;
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.fbo));
                if (self.size != dims || was_still != scene.still)
                    && !self.resize(gl, dims, scene.still)
                {
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, dst);
                    return;
                }
                let coverage = self.coverage.as_ref().filter(|_| !scene.still);
                if let Some(aa) = coverage {
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(aa.draw));
                }
                gl.viewport(0, 0, dims[0], dims[1]);
                gl.disable(glow::SCISSOR_TEST);
                gl.disable(glow::BLEND);
                gl.enable(glow::DEPTH_TEST);
                gl.depth_mask(true);
                gl.depth_func(glow::LESS);
                gl.clear_buffer_f32_slice(glow::COLOR, 0, &[0.; 4]);
                gl.clear_buffer_f32_slice(glow::DEPTH, 0, &[1.]);
                gl.use_program(Some(self.surface));
                gl.uniform_matrix_3_f32_slice(self.camera.as_ref(), false, &view.basis());
                gl.uniform_3_f32(self.origin.as_ref(), x, y, z);
                gl.uniform_3_f32(self.projection.as_ref(), sx, -sy, -1. / range);
                gl.uniform_4_f32(
                    self.lighting.as_ref(),
                    scene.phase,
                    1. / range,
                    scene.emphasis.0 as f32,
                    scene.emphasis.1,
                );
                gl.uniform_1_f32(self.density.as_ref(), density);
                if let Product::Controller(_) = scene.model {
                    let [r, g, b] = scene
                        .indicator
                        .unwrap_or([95, 232, 255])
                        .map(|v| v as f32 / 255.);
                    gl.uniform_3_f32(self.indicator.as_ref(), r, g, b);
                }
                gl.draw_elements(glow::TRIANGLES, self.count, glow::UNSIGNED_INT, 0);
                gl.disable(glow::DEPTH_TEST);
                if let Some(aa) = coverage {
                    let src = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
                    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(aa.draw));
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.fbo));
                    let [width, height] = dims;
                    gl.blit_framebuffer(
                        0,
                        0,
                        width,
                        height,
                        0,
                        0,
                        width,
                        height,
                        glow::COLOR_BUFFER_BIT,
                        glow::NEAREST,
                    );
                    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, src);
                }
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, dst);
                if scene.still {
                    // Once baked only the color image is needed. Drop the mesh
                    // and depth storage, keeping the GL names for the next view.
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
                    gl.buffer_data_size(glow::ARRAY_BUFFER, 0, glow::STATIC_DRAW);
                    gl.bind_buffer(glow::ARRAY_BUFFER, None);
                    gl.buffer_data_size(glow::ELEMENT_ARRAY_BUFFER, 0, glow::STATIC_DRAW);
                    gl.bind_renderbuffer(glow::RENDERBUFFER, Some(self.depth));
                    gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, 0, 0);
                    gl.bind_renderbuffer(glow::RENDERBUFFER, None);
                    self.model = None;
                    self.size = [0; 2];
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 3);
                    gl.generate_mipmap(glow::TEXTURE_2D);
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR_MIPMAP_LINEAR as i32,
                    );
                } else if was_still {
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR as i32,
                    );
                }
                gl.viewport(vp.left_px, vp.from_bottom_px, w, h);
                gl.enable(glow::BLEND);
                gl.enable(glow::SCISSOR_TEST);
                self.rendered = Some(frame);
            }
            gl.use_program(Some(self.composite));
            gl.uniform_4_f32(
                self.bounds.as_ref(),
                vp.left_px as f32,
                // Keep the viewport fixed. Shift the linearly filtered texture
                // by fractional pixels so even slow floating motion is smooth.
                vp.from_bottom_px as f32 - view.lift * info.pixels_per_point,
                w as f32,
                h as f32,
            );
            gl.uniform_2_f32(self.finish.as_ref(), opacity, f32::from(scene.still));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

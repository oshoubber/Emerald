use std::sync::{Arc, Mutex};

use eframe::{
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use egui::{PaintCallback, PaintCallbackInfo, Painter, Rect};

const VERTEX: &str = r#"
const vec2 corners[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
void main() {
    gl_Position = vec4(corners[gl_VertexID], 0.0, 1.0);
}
"#;
const AURORA: &str = include_str!("stage.glsl");
const GLASS: &str = concat!(include_str!("lamp.glsl"), "\n", include_str!("glass.glsl"));

// Only the soft color field is downsampled. Glass edges and text stay full size.
const RASTER_SCALE: f32 = 0.375;
const MAX_RASTER_SIDE: i32 = 1536;

pub struct Stage {
    pipeline: Arc<Pipeline>,
}

struct Pipeline {
    aurora: glow::Program,
    composite: glow::Program,
    vao: glow::VertexArray,
    target: RenderTarget,
    resolution: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    backdrop: Option<glow::UniformLocation>,
    scene: Option<glow::UniformLocation>,
    pane: Option<glow::UniformLocation>,
    glass: Option<glow::UniformLocation>,
}

struct RenderTarget {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    max_side: i32,
    cache: Mutex<SceneCache>,
}

#[derive(Default)]
struct SceneCache {
    resolution: [i32; 2],
    time: Option<f32>,
    bounds: [f32; 4],
}

#[derive(Clone, Copy)]
enum Layer {
    Scene(f32),
    Lamp(f32),
    Pane { radius: f32, matte: f32 },
}

impl Stage {
    /// Build the pipeline with eframe's OpenGL context current.
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let version = gl.version();
        if version.major < 3 {
            return Err("Soft Aurora requires OpenGL 3.0 or OpenGL ES 3.0".into());
        }
        let prefix = if version.is_embedded {
            "#version 300 es\nprecision highp float;\nprecision highp int;\n"
        } else {
            "#version 130\n"
        };

        let pipeline = unsafe {
            let aurora = link_program(gl, prefix, AURORA)
                .map_err(|error| format!("Soft Aurora shader: {error}"))?;
            let composite = match link_program(gl, prefix, GLASS) {
                Ok(program) => program,
                Err(error) => {
                    gl.delete_program(aurora);
                    return Err(format!("Glass shader: {error}"));
                }
            };
            let resources = gl.create_vertex_array().and_then(|vao| {
                RenderTarget::new(gl)
                    .map(|target| (vao, target))
                    .inspect_err(|_error| {
                        gl.delete_vertex_array(vao);
                    })
            });
            let (vao, target) = match resources {
                Ok(resources) => resources,
                Err(error) => {
                    gl.delete_program(composite);
                    gl.delete_program(aurora);
                    return Err(error);
                }
            };

            Pipeline {
                aurora,
                composite,
                vao,
                target,
                resolution: gl.get_uniform_location(aurora, "uResolution"),
                time: gl.get_uniform_location(aurora, "uTime"),
                backdrop: gl.get_uniform_location(composite, "uBackdrop"),
                scene: gl.get_uniform_location(composite, "uScene"),
                pane: gl.get_uniform_location(composite, "uPane"),
                glass: gl.get_uniform_location(composite, "uGlass"),
            }
        };
        Ok(Self {
            pipeline: Arc::new(pipeline),
        })
    }

    /// Draw the Aurora behind the UI. Queue this before the panes that sample it.
    pub fn draw(&self, painter: &Painter, rect: Rect, time: f32) {
        let time = if time.is_finite() { time.max(0.0) } else { 0.0 };
        self.add(painter, rect, Layer::Scene(time));
    }

    /// Cache a single black texel. Both the scene and the refractive panes sample it.
    pub fn black(&self, p: &Painter, rect: Rect) {
        self.add(p, rect, Layer::Scene(-1.));
    }

    pub fn lamp(&self, p: &Painter, rect: Rect, opening: f32) {
        self.add(p, rect, Layer::Lamp(opening.clamp(0., 1.)));
    }

    pub fn lens(&self, p: &Painter, rect: Rect, matte: f32) {
        self.add(
            p,
            rect,
            Layer::Pane {
                radius: rect.height() * 0.5,
                // Negative to distinguish the lens, above the -1.5 lamp sentinel.
                matte: -0.25 - matte,
            },
        );
    }

    /// Apply the silhouette only in four small squares of the finished framebuffer.
    pub fn clip_window(&self, p: &Painter, rect: Rect, radius: f32) {
        let pipe = Arc::clone(&self.pipeline);
        p.add(PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| unsafe {
                let gl = painter.gl();
                let [w, h] = info.screen_size_px.map(|n| n as i32);
                let r = radius * info.pixels_per_point;
                let n = r.ceil() as i32 + 1;
                // egui_glow resets the program, VAO and blend after each
                // callback, and sets scissor before the next primitive.
                gl.bind_vertex_array(Some(pipe.vao));
                gl.use_program(Some(pipe.composite));
                gl.uniform_4_f32(pipe.pane.as_ref(), 0., 0., w as f32, h as f32);
                gl.uniform_4_f32(pipe.glass.as_ref(), -1., r, 0., 1.);
                gl.blend_func(glow::ZERO, glow::SRC_ALPHA);
                for x in [0, w - n] {
                    for y in [0, h - n] {
                        gl.scissor(x, y, n, n);
                        gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    }
                }
            })),
        });
    }

    /// Draw a refractive pane at the current painter opacity. Matte ranges from 0 to 1.
    pub fn pane(&self, painter: &Painter, rect: Rect, radius: f32, matte: f32) {
        let matte = if matte.is_finite() {
            matte.clamp(0.0, 1.0)
        } else {
            0.18
        };
        self.add(
            painter,
            rect,
            Layer::Pane {
                radius: radius.max(0.0),
                matte,
            },
        );
    }

    fn add(&self, painter: &Painter, rect: Rect, layer: Layer) {
        let opacity = painter.opacity();
        if !rect.is_positive() || !rect.intersects(painter.clip_rect()) || opacity == 0.0 {
            return;
        }
        let pipeline = Arc::clone(&self.pipeline);
        painter.add(PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                pipeline.paint(painter.gl(), info, opacity, layer);
            })),
        });
    }

    /// Release resources during eframe's on_exit with its context current.
    pub fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.pipeline.target.framebuffer);
            gl.delete_texture(self.pipeline.target.texture);
            gl.delete_vertex_array(self.pipeline.vao);
            gl.delete_program(self.pipeline.composite);
            gl.delete_program(self.pipeline.aurora);
        }
    }
}

impl Pipeline {
    fn paint(&self, gl: &glow::Context, info: PaintCallbackInfo, opacity: f32, layer: Layer) {
        let viewport = info.viewport_in_pixels();
        if viewport.width_px <= 0 || viewport.height_px <= 0 {
            return;
        }
        let scale = info.pixels_per_point;
        let rect = info.viewport;
        // Preserve the original coordinates when the active viewport is clipped by egui.
        let left = (rect.left() * scale).round();
        let bottom = info.screen_size_px[1] as f32 - (rect.bottom() * scale).round();
        let width = (rect.right() * scale).round() - left;
        let height = info.screen_size_px[1] as f32 - (rect.top() * scale).round() - bottom;
        let bounds = [left, bottom, width, height];

        let mut cache = self
            .target
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // egui_glow prepares unit zero and restores the program and VAO
        // after callbacks. Each mesh binds its own texture.
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.target.texture));

            let glass = match layer {
                Layer::Scene(time) => {
                    let resolution = if time < 0. {
                        [1, 1]
                    } else {
                        self.target.resolution(rect.width(), rect.height())
                    };
                    self.refresh(
                        gl,
                        &mut cache,
                        resolution,
                        time,
                        [
                            viewport.left_px,
                            viewport.from_bottom_px,
                            viewport.width_px,
                            viewport.height_px,
                        ],
                    );
                    cache.bounds = bounds;
                    // The window clear already supplied black. Keep the
                    // single texel above for panes that need a backdrop.
                    if time < 0. {
                        return;
                    }
                    [0.0, 0.0, 0.0, opacity]
                }
                Layer::Pane { radius, matte } => [scale, radius, matte, opacity],
                Layer::Lamp(opening) => [scale, opening, -2., opacity],
            };
            if cache.time.is_some() {
                gl.use_program(Some(self.composite));
                gl.uniform_1_i32(self.backdrop.as_ref(), 0);
                gl.uniform_4_f32_slice(self.scene.as_ref(), &cache.bounds);
                gl.uniform_4_f32_slice(self.pane.as_ref(), &bounds);
                gl.uniform_4_f32_slice(self.glass.as_ref(), &glass);
                let opaque = matches!(layer, Layer::Scene(_)) && opacity == 1.;
                if opaque {
                    gl.disable(glow::BLEND);
                }
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                if opaque {
                    gl.enable(glow::BLEND);
                }
            }
        }
    }

    /// Update the shared backdrop only when its size or animation phase changes.
    unsafe fn refresh(
        &self,
        gl: &glow::Context,
        cache: &mut SceneCache,
        resolution: [i32; 2],
        time: f32,
        viewport: [i32; 4],
    ) {
        if cache.resolution == resolution
            && cache
                .time
                .is_some_and(|previous| reuse_background(previous, time))
        {
            return;
        }

        unsafe {
            let framebuffer = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.target.framebuffer));
            if cache.resolution != resolution {
                self.target.resize(gl, resolution);
                if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE
                {
                    cache.time = None;
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, framebuffer);
                    return;
                }
                cache.resolution = resolution;
            }

            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            let [width, height] = resolution;
            gl.viewport(0, 0, width, height);
            gl.use_program(Some(self.aurora));
            gl.uniform_2_f32(self.resolution.as_ref(), width as f32, height as f32);
            gl.uniform_1_f32(self.time.as_ref(), time);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, framebuffer);
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
            gl.enable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
            cache.time = Some(time);
        }
    }
}

// At 240 Hz share one Aurora texture over roughly four UI paints. Allow a
// little jitter at idle so a slightly early 60 Hz paint still refreshes it.
fn reuse_background(previous: f32, time: f32) -> bool {
    previous == time || (previous >= 0. && (0.0..0.014).contains(&(time - previous)))
}

#[test]
fn background_cache_preserves_toggles_and_idle_motion() {
    assert!(reuse_background(0., 3. / 240.));
    assert!(!reuse_background(0., 4. / 240.));
    assert!(reuse_background(-1., -1.));
    assert!(!reuse_background(0., -1.));
    assert!(!reuse_background(-1., 0.));
    assert!(!reuse_background(10., 0.));
}

impl RenderTarget {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let framebuffer = gl.create_framebuffer()?;
            let texture = gl.create_texture().inspect_err(|_error| {
                gl.delete_framebuffer(framebuffer);
            })?;
            let max_side = gl
                .get_parameter_i32(glow::MAX_TEXTURE_SIZE)
                .clamp(1, MAX_RASTER_SIDE);
            let previous = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            // The widest glass blur uses log2(23.5 * 0.375 * 1.4) < 4.
            // No need to rebuild the smaller levels down to 1x1 every frame.
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 4);
            for (parameter, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, previous);
            Ok(Self {
                framebuffer,
                texture,
                max_side,
                cache: Mutex::new(SceneCache::default()),
            })
        }
    }

    fn resolution(&self, width: f32, height: f32) -> [i32; 2] {
        let scale = RASTER_SCALE.min(self.max_side as f32 / width.max(height));
        [width, height].map(|side| (side * scale).round().max(1.0) as i32)
    }

    unsafe fn resize(&self, gl: &glow::Context, [width, height]: [i32; 2]) {
        unsafe {
            let unpack = gl.get_parameter_buffer(glow::PIXEL_UNPACK_BUFFER_BINDING);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, unpack);
            gl.framebuffer_texture_2d(
                glow::DRAW_FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(self.texture),
                0,
            );
        }
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    prefix: &str,
    source: &str,
) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, &format!("{prefix}{source}"));
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) {
            Ok(shader)
        } else {
            let error = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            Err(error)
        }
    }
}

pub(crate) unsafe fn link_program(
    gl: &glow::Context,
    prefix: &str,
    source: &str,
) -> Result<glow::Program, String> {
    unsafe { link_pair(gl, prefix, VERTEX, source) }
}

pub(super) unsafe fn link_pair(
    gl: &glow::Context,
    prefix: &str,
    vertex_source: &str,
    source: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let vertex = compile_shader(gl, glow::VERTEX_SHADER, prefix, vertex_source)?;
        let fragment = match compile_shader(gl, glow::FRAGMENT_SHADER, prefix, source) {
            Ok(fragment) => fragment,
            Err(error) => {
                gl.delete_shader(vertex);
                return Err(error);
            }
        };
        let result = gl.create_program().and_then(|program| {
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            if gl.get_program_link_status(program) {
                Ok(program)
            } else {
                let error = gl.get_program_info_log(program);
                gl.delete_program(program);
                Err(error)
            }
        });
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
        result
    }
}

//! Native React Bits CrystalizedBall in the Aurora preset, adapted from Atlas.
//! Copyright (c) 2026 David Haz. See assets/ReactBits-LICENSE.txt.
//! https://github.com/DavidHDev/react-bits/tree/main/src/content/Animations/CrystalizedBall

use eframe::{
    egui_glow::CallbackFn,
    glow::{self, Context, HasContext},
};
use egui::{PaintCallback, PaintCallbackInfo, Painter, Rect};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

const DUST: i32 = 15_000;
const STATE_ROWS: i32 = 59;
const QUAD: &str = r#"#version 330 core
void main(){
    vec2 corner=vec2((gl_VertexID << 1) & 2,gl_VertexID & 2);
    gl_Position=vec4(corner*2.0-1.0,0.0,1.0);
}
"#;

pub struct Crystal(Arc<Mutex<Renderer>>);

impl Crystal {
    pub fn new(gl: &Context) -> Result<Self, String> {
        let v = gl.version();
        if v.is_embedded || (v.major, v.minor) < (3, 3) {
            return Err("The crystal requires OpenGL 3.3.".into());
        }
        unsafe {
            let saved = State::capture(gl);
            let mut objects = Objects::default();
            let result = Renderer::new(gl, &mut objects);
            saved.restore(gl);
            match result {
                Ok(r) => Ok(Self(Arc::new(Mutex::new(r)))),
                Err(error) => {
                    objects.destroy(gl);
                    Err(error)
                }
            }
        }
    }

    pub fn draw(&self, p: &Painter, r: Rect, time: f32, hover: f32) {
        let opacity = p.opacity();
        let side = r.width().min(r.height());
        if side <= 0. || opacity <= 0. || !r.intersects(p.clip_rect()) {
            return;
        }
        let r = Rect::from_center_size(r.center(), egui::Vec2::splat(side));
        let (at, pressed) = p
            .ctx()
            .input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed()));
        let pointer = at
            .filter(|xy| r.contains(*xy) && p.clip_rect().contains(*xy))
            .map(|pos| {
                let d = (pos - r.center()) / (side * DIAMETER * 0.5);
                [d.x, -d.y]
            });
        let renderer = self.0.clone();
        p.add(PaintCallback {
            rect: r,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let Ok(mut r) = renderer.lock() else {
                    return;
                };
                // Hold a frozen frame when the app pauses its animation clock.
                let dt = r.last.map_or(0., |t| time - t);
                r.last = Some(time);
                let m = &mut r.motion;
                if let Some(point) = pointer {
                    m.point(point, hover > 0.);
                } else {
                    m.leave();
                }
                if dt > 0. {
                    if pressed {
                        m.press();
                    }
                    m.step(dt, hover.clamp(0., 1.));
                }
                unsafe {
                    r.paint(painter.gl(), info, opacity, dt > 0.);
                }
            })),
        });
    }

    pub fn destroy(self, gl: &Context) {
        if let Ok(mut renderer) = self.0.lock() {
            unsafe {
                renderer.objects.destroy(gl);
            }
        }
    }
}

// Hold all IDs from the moment they are allocated, including partial startup.
#[derive(Default)]
struct Objects {
    textures: Vec<glow::Texture>,
    targets: Vec<glow::Framebuffer>,
    programs: Vec<glow::Program>,
    vao: Option<glow::VertexArray>,
    vbo: Option<glow::Buffer>,
}
struct Program {
    id: glow::Program,
    locations: HashMap<String, glow::UniformLocation>,
}
impl Program {
    fn loc(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.locations.get(name)
    }
    unsafe fn grain_uniforms(&self, gl: &Context, m: &Motion) {
        unsafe {
            gl.uniform_1_f32(self.loc("uDustTime"), m.dust_time);
            gl.uniform_2_f32_slice(self.loc("uTurn"), &m.turn());
        }
    }
}

struct Target {
    id: glow::Framebuffer,
    color: Vec<glow::Texture>,
}
impl Objects {
    unsafe fn program(&mut self, gl: &Context, vert: &str, frag: &str) -> Result<Program, String> {
        unsafe {
            let id = gl.create_program()?;
            self.programs.push(id);
            for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let err = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    return Err(err);
                }
                gl.attach_shader(id, shader);
                gl.delete_shader(shader); // Deferred until detach or program destruction.
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            let mut locations = HashMap::new();
            for i in 0..gl.get_active_uniforms(id) {
                if let Some(u) = gl.get_active_uniform(id, i) {
                    let name = u.name.trim_end_matches("[0]");
                    if let Some(loc) = gl.get_uniform_location(id, name) {
                        locations.insert(name.to_owned(), loc);
                    }
                }
            }
            Ok(Program { id, locations })
        }
    }

    unsafe fn target(&mut self, gl: &Context, simulation: bool) -> Result<Target, String> {
        unsafe {
            let id = gl.create_framebuffer()?;
            self.targets.push(id);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(id));
            let mut color = vec![];
            let (w, h, format, filter, count) = if simulation {
                (256, STATE_ROWS, glow::RGBA32F, glow::NEAREST, 2)
            } else {
                (1, 1, glow::RGBA16F, glow::LINEAR, 1)
            };
            for i in 0..count {
                let t = gl.create_texture()?;
                self.textures.push(t);
                color.push(t);
                allocate(gl, t, format, w, h);
                for (name, val) in [
                    (glow::TEXTURE_MIN_FILTER, filter),
                    (glow::TEXTURE_MAG_FILTER, filter),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, name, val as i32);
                }
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0 + i,
                    glow::TEXTURE_2D,
                    Some(t),
                    0,
                );
            }
            gl.draw_buffers(&[glow::COLOR_ATTACHMENT0, glow::COLOR_ATTACHMENT1][..count as usize]);
            if gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err("Crystal render target unavailable".into());
            }
            Ok(Target { id, color })
        }
    }

    unsafe fn destroy(&mut self, gl: &Context) {
        unsafe {
            for id in self.programs.drain(..) {
                gl.delete_program(id);
            }
            for id in self.targets.drain(..) {
                gl.delete_framebuffer(id);
            }
            for id in self.textures.drain(..) {
                gl.delete_texture(id);
            }
            if let Some(id) = self.vao.take() {
                gl.delete_vertex_array(id);
            }
            if let Some(id) = self.vbo.take() {
                gl.delete_buffer(id);
            }
        }
    }
}

unsafe fn allocate(gl: &Context, t: glow::Texture, format: u32, w: i32, h: i32) {
    unsafe {
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            glow::RGBA,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
    }
}

// egui supplies a premultiplied-alpha target with depth and culling disabled.
// Restore its target, clipping and blending before compositing into that target.
struct State {
    program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    buffer: Option<glow::Buffer>,
    framebuffer: Option<glow::Framebuffer>,
    viewport: [i32; 4],
    scissor: bool,
    blend: bool,
    blend_func: [u32; 4],
    active: u32,
    texture: [Option<glow::Texture>; 2],
}
impl State {
    unsafe fn capture(gl: &Context) -> Self {
        unsafe {
            let active = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
            let texture = [glow::TEXTURE0, glow::TEXTURE1].map(|slot| {
                gl.active_texture(slot);
                gl.get_parameter_texture(glow::TEXTURE_BINDING_2D)
            });
            gl.active_texture(glow::TEXTURE0);
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            Self {
                program: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                vao: gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
                buffer: gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                framebuffer: gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
                viewport,
                scissor: gl.is_enabled(glow::SCISSOR_TEST),
                blend: gl.is_enabled(glow::BLEND),
                blend_func: [
                    glow::BLEND_SRC_RGB,
                    glow::BLEND_DST_RGB,
                    glow::BLEND_SRC_ALPHA,
                    glow::BLEND_DST_ALPHA,
                ]
                .map(|k| gl.get_parameter_i32(k) as u32),
                active,
                texture,
            }
        }
    }
    unsafe fn output(&self, gl: &Context) {
        unsafe {
            let [x, y, w, h] = self.viewport;
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.framebuffer);
            gl.viewport(x, y, w, h);
            if self.scissor {
                gl.enable(glow::SCISSOR_TEST)
            } else {
                gl.disable(glow::SCISSOR_TEST)
            }
            if self.blend {
                gl.enable(glow::BLEND)
            } else {
                gl.disable(glow::BLEND)
            }
            let [s, d, sa, da] = self.blend_func;
            gl.blend_func_separate(s, d, sa, da);
        }
    }
    unsafe fn restore(&self, gl: &Context) {
        unsafe {
            self.output(gl);
            gl.bind_vertex_array(self.vao);
            gl.bind_buffer(glow::ARRAY_BUFFER, self.buffer);
            gl.use_program(self.program);
            for (n, &texture) in self.texture.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + n as u32);
                gl.bind_texture(glow::TEXTURE_2D, texture);
            }
            gl.active_texture(self.active);
        }
    }
}

struct Renderer {
    field: Program,
    dust: Program,
    stir: Program,
    composite: Program,
    scene: Target,
    states: [Target; 2],
    current: usize,
    stirred: bool,
    side: i32,
    motion: Motion,
    last: Option<f32>,
    objects: Objects,
}
impl Renderer {
    unsafe fn new(gl: &Context, o: &mut Objects) -> Result<Self, String> {
        unsafe {
            let field = o.program(gl, QUAD, include_str!("crystal-field.frag"))?;
            let dust = o.program(
                gl,
                include_str!("crystal-dust.vert"),
                include_str!("crystal-dust.frag"),
            )?;
            let stir = o.program(
                gl,
                include_str!("crystal-stir.vert"),
                include_str!("crystal-stir.frag"),
            )?;
            let composite = o.program(gl, QUAD, include_str!("crystal-composite.frag"))?;
            gl.use_program(Some(stir.id));
            gl.uniform_1_i32(stir.loc("tVelocity"), 1);
            let scene = o.target(gl, false)?;
            let states = [o.target(gl, true)?, o.target(gl, true)?];
            o.vao = Some(gl.create_vertex_array()?);
            o.vbo = Some(gl.create_buffer()?);
            gl.bind_vertex_array(o.vao);
            gl.bind_buffer(glow::ARRAY_BUFFER, o.vbo);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &grains(), glow::STATIC_DRAW);
            for i in 0..2 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, 4, glow::FLOAT, false, 32, i as i32 * 16);
                gl.vertex_attrib_divisor(i, 1);
            }
            Ok(Self {
                field,
                dust,
                stir,
                composite,
                scene,
                states,
                current: 0,
                stirred: false,
                side: 0,
                motion: Motion::default(),
                last: None,
                objects: std::mem::take(o),
            })
        }
    }
    unsafe fn simulate(&mut self, gl: &Context) {
        let m = &self.motion;
        if m.reset {
            self.stirred = false;
            return;
        }
        if m.sim_dt <= 0. {
            return;
        }
        unsafe {
            let src = &self.states[self.current];
            if !self.stirred {
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(src.id));
                gl.clear_buffer_f32_slice(glow::COLOR, 0, &[0.; 4]);
                gl.clear_buffer_f32_slice(glow::COLOR, 1, &[0.; 4]);
            }
            self.current = 1 - self.current;
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.states[self.current].id));
            gl.viewport(0, 0, 256, STATE_ROWS);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(src.color[1]));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(src.color[0]));
            let p = &self.stir;
            gl.use_program(Some(p.id));
            p.grain_uniforms(gl, m);
            gl.uniform_1_f32(p.loc("uDt"), m.sim_dt);
            gl.uniform_4_f32_slice(p.loc("uBrush"), &m.brush);
            gl.uniform_1_f32(p.loc("uBrushPower"), m.brush_power);
            gl.uniform_4_f32_slice(p.loc("uKick"), &m.next_kick);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, DUST);
            self.stirred = true;
        }
    }
    unsafe fn illuminate(&self, gl: &Context) {
        unsafe {
            let s = self.side as f32;
            let c = s * 0.5;
            let radius = c * DIAMETER;
            let m = &self.motion;
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.scene.id));
            gl.viewport(0, 0, self.side, self.side);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.states[self.current].color[0]));
            let p = &self.field;
            gl.use_program(Some(p.id));
            gl.uniform_2_f32(p.loc("uCenter"), c, c);
            gl.uniform_1_f32(p.loc("uRadius"), radius);
            gl.uniform_1_f32(p.loc("uTime"), m.rim_time);
            gl.uniform_4_f32_slice(p.loc("uHeat"), &m.heat());
            gl.uniform_4_f32_slice(p.loc("uArcs"), &m.arcs());
            gl.uniform_1_f32(p.loc("uCrackle"), CRACKLE + m.surge * 0.5);
            gl.uniform_1_f32(p.loc("uGlow"), GLOW * (1. + m.surge * 0.5));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            let p = &self.dust;
            gl.use_program(Some(p.id));
            p.grain_uniforms(gl, m);
            gl.uniform_2_f32(p.loc("uCenter"), c, c);
            gl.uniform_2_f32(p.loc("uViewport"), s, s);
            gl.uniform_1_f32(p.loc("uRadius"), radius);
            gl.uniform_1_f32(p.loc("uStirred"), if self.stirred { 1. } else { 0. });
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, DUST);
        }
    }
    unsafe fn paint(&mut self, gl: &Context, info: PaintCallbackInfo, opacity: f32, advance: bool) {
        let scale = info.pixels_per_point;
        let r = info.viewport;
        let left = (r.left() * scale).round();
        let bottom = (r.bottom() * scale).round();
        let w = (r.right() * scale).round() - left;
        let h = bottom - (r.top() * scale).round();
        if w < 1. || h < 1. || self.objects.vao.is_none() {
            return;
        }
        let side = (w as i32).clamp(1, 1024);
        unsafe {
            let prev = State::capture(gl);
            gl.bind_vertex_array(self.objects.vao);
            if advance || side != self.side {
                gl.disable(glow::SCISSOR_TEST);
                gl.disable(glow::BLEND);
                if side != self.side {
                    allocate(gl, self.scene.color[0], glow::RGBA16F, side, side);
                    self.side = side;
                }
                if advance {
                    self.simulate(gl);
                }
                self.illuminate(gl);
                prev.output(gl);
            }
            gl.use_program(Some(self.composite.id));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene.color[0]));
            gl.uniform_4_f32(
                self.composite.loc("bounds"),
                left,
                info.screen_size_px[1] as f32 - bottom,
                w,
                h,
            );
            gl.uniform_1_f32(self.composite.loc("opacity"), opacity);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            prev.restore(gl);
        }
    }
}

fn random(state: &mut u32) -> f64 {
    *state = state.wrapping_add(0x6d2b79f5);
    let mut n = *state;
    n = (n ^ (n >> 15)).wrapping_mul(n | 1);
    n ^= n.wrapping_add((n ^ (n >> 7)).wrapping_mul(n | 61));
    f64::from(n ^ (n >> 14)) / 4294967296.
}

// Recreate the seeded CrystalizedBall distribution once, at full precision.
// A single immutable instance buffer feeds both the motion and drawing passes.
fn grains() -> Vec<u8> {
    fn smooth(a: f64, b: f64, x: f64) -> f64 {
        let t = ((x - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    let mut seed = 1337;
    let mut rnd = || random(&mut seed);
    let length = DUST as usize * 32;
    let mut data = Vec::with_capacity(length);
    while data.len() < length {
        let (x, y, tone) = if rnd() < 0.28 {
            let angle = rnd() * std::f64::consts::TAU;
            let radius = 0.87 + rnd().sqrt() * 0.105;
            let (x, y) = (angle.cos() * radius, angle.sin() * radius);
            if rnd() > smooth(-0.6, 0.3, -y) {
                continue;
            }
            let q = rnd();
            (
                x,
                y,
                if q < 0.5 {
                    3.
                } else if q < 0.8 {
                    2.
                } else {
                    1.
                },
            )
        } else {
            let (x, y) = (rnd() * 2. - 1., rnd() * 2. - 1.);
            let radius = x.hypot(y);
            if radius > 0.975 {
                continue;
            }
            let band = smooth(0.66, 0.96, radius) * smooth(-0.7, 0.3, -y);
            let weight = smooth(-0.25, 0.85, -y).powf(1.3).max(band * 0.9);
            if rnd() > 0.012 + 0.988 * weight {
                continue;
            }
            let tone = if weight < 0.12 {
                4.
            } else {
                let q = rnd();
                if q < 0.32 {
                    0.
                } else if q < 0.52 {
                    1.
                } else if q < 0.8 {
                    2.
                } else {
                    3.
                }
            };
            (x, y, tone)
        };
        let z = (rnd() * 2. - 1.) * (0.95 - x * x - y * y).max(0.).sqrt();
        let size = if tone == 4. {
            1.8
        } else if rnd() < 0.22 {
            2.1
        } else {
            1.3
        };
        for v in [
            x,
            y,
            z,
            tone,
            size,
            rnd(),
            2.5 + rnd() * 3.5,
            0.16 + rnd() * 0.26,
        ] {
            data.extend_from_slice(&(v as f32).to_ne_bytes());
        }
    }
    data
}

use std::f32::consts::{PI, TAU};

// Inputs are measured in sun radii, with +Y pointing toward the top rim.
const STRENGTH: f32 = 0.7;
const CRACKLE: f32 = 0.6;
const SPARKS: f32 = 0.45;
const GLOW: f32 = 0.8;
const DIAMETER: f32 = 0.78;

const SETTLE: f32 = 7.0;
#[derive(Clone, Copy, Default)]
struct Spring {
    position: f32,
    velocity: f32,
}
impl Spring {
    fn step(&mut self, delta: f32, stiffness: f32, damping: f32, dt: f32) {
        self.velocity += (stiffness * delta - damping * self.velocity) * dt;
        self.position += self.velocity * dt;
    }
}
struct Spark {
    angle: f32,
    span: f32,
    curl: f32,
    age: f32,
    duration: f32,
    drift: f32,
    strength: f32,
}
struct Motion {
    pointer: [f32; 2],
    inside: bool,
    fresh: bool,
    brush_position: [f32; 2],
    brush_velocity: [f32; 2],
    gaze: [Spring; 2],
    angle: Spring,
    power: f32,
    near: f32,
    pub surge: f32,
    pub rim_time: f32,
    pub dust_time: f32,
    sway_time: f32,
    energy: f32,
    settle_time: f32,
    pub brush: [f32; 4],
    pub brush_power: f32,
    kick: [f32; 4],
    pub next_kick: [f32; 4],
    pub sim_dt: f32,
    pub reset: bool,
    arcs: Vec<Spark>,
    next_arc: f32,
    random_state: u32,
}
fn approach(dt: f32, seconds: f32) -> f32 {
    1.0 - (-dt / seconds).exp()
}
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            pointer: [-1.0 / DIAMETER, 1.0 / DIAMETER],
            inside: false,
            fresh: true,
            brush_position: [0.; 2],
            brush_velocity: [0.; 2],
            gaze: [Spring::default(); 2],
            angle: Spring::default(),
            power: 0.,
            near: 0.,
            surge: 0.,
            rim_time: 0.,
            dust_time: 0.,
            sway_time: 0.,
            energy: 0.,
            settle_time: 0.,
            brush: [0.; 4],
            brush_power: 0.,
            kick: [0.; 4],
            next_kick: [0.; 4],
            sim_dt: 0.,
            reset: false,
            arcs: Vec::with_capacity(4),
            next_arc: 0.3,
            random_state: 913,
        }
    }
}
impl Motion {
    pub fn point(&mut self, pos: [f32; 2], allowed: bool) {
        let inside = allowed && pos.iter().all(|p| p.abs() <= 1.0 / DIAMETER);
        self.fresh |= inside && !self.inside;
        self.pointer = pos;
        self.inside = inside;
    }
    pub fn leave(&mut self) {
        self.inside = false;
    }
    fn random(&mut self) -> f32 {
        random(&mut self.random_state) as f32
    }
    fn arc(&mut self, angle: f32, strength: f32) {
        if self.arcs.len() == 4 {
            return;
        }
        let width = 0.05 + self.random() * 0.07;
        let span = if self.random() < 0.5 { -width } else { width };
        let curl = 0.02 + self.random() * 0.04;
        let duration = 0.2 + self.random() * 0.2;
        let drift = (self.random() - 0.5) * 0.3;
        self.arcs.push(Spark {
            angle,
            span,
            curl,
            age: 0.,
            duration,
            drift,
            strength,
        });
    }
    pub fn press(&mut self) {
        let [x, y] = self.pointer;
        if !self.inside || x.hypot(y) > 1.3 {
            return;
        }
        self.kick = [x, y, STRENGTH * 1.2, 0.];
        self.surge = STRENGTH;
        let angle = y.atan2(x);
        let a = angle + (self.random() - 0.5) * 0.5;
        self.arc(a, 1.3);
        let b = angle + PI + (self.random() - 0.5) * 1.2;
        self.arc(b, 1.1);
    }
    pub fn step(&mut self, dt: f32, hover: f32) {
        let dt = dt.clamp(1.0 / 240.0, 0.05);
        let [x, y] = self.pointer;
        let reach = x.hypot(y);
        let target = if self.inside { STRENGTH * hover } else { 0. };
        let angle = y.atan2(x);
        if self.power < 0.02 {
            self.angle = Spring {
                position: angle,
                velocity: 0.,
            };
        }
        self.angle
            .step(wrap(angle - self.angle.position), 120., 19., dt);
        self.angle.position = wrap(self.angle.position);
        self.power +=
            (target - self.power) * approach(dt, if target > self.power { 0.3 } else { 0.55 });
        self.near += ((-((reach - 1.) / 0.45).powi(2)).exp() - self.near) * approach(dt, 0.15);
        self.surge *= (-dt / 0.7).exp();

        if self.fresh || (x - self.brush_position[0]).hypot(y - self.brush_position[1]) > 0.6 {
            self.brush_position = self.pointer;
            self.brush_velocity = [0.; 2];
            self.fresh = false;
        }
        for i in 0..2 {
            let speed = (self.pointer[i] - self.brush_position[i]) / dt;
            self.brush_velocity[i] += (speed - self.brush_velocity[i]) * approach(dt, 0.05);
            self.brush_position[i] = self.pointer[i];
            let goal = self.pointer[i].clamp(-1.6, 1.6) * target;
            self.gaze[i].step(goal - self.gaze[i].position, 40., 11., dt);
        }
        let [vx, vy] = self.brush_velocity;
        let speed = vx.hypot(vy);
        let cap = if speed > 4. { 4. / speed } else { 1. };
        self.brush = [x, y, vx * cap, vy * cap];
        self.brush_power = target * (-6. * (reach - 1.).max(0.)).exp();
        self.energy = self.energy * (-dt / 1.2).exp() + self.brush_power * speed.min(4.) * dt;
        self.next_kick = std::mem::take(&mut self.kick);
        if self.energy > 0.002 || self.next_kick[2] > 0. {
            self.settle_time = SETTLE;
        }
        self.reset = false;
        self.sim_dt = 0.;
        if self.settle_time > 0. {
            self.sim_dt = dt.min(1. / 30.);
            self.settle_time -= dt;
            self.reset = self.settle_time <= 0.;
        }
        let step = dt * 2. * (1. + self.surge * 0.6 + self.power * self.near * 0.3);
        self.rim_time += step;
        self.dust_time += dt * (1. + self.surge * 0.4);
        self.sway_time += dt;
        self.next_arc -= step * SPARKS * 2. * (0.6 + (CRACKLE + self.surge * 0.5) * 0.6);
        if self.next_arc <= 0. {
            let local = self.power * self.near;
            let a = if self.random() < local * 0.7 {
                self.angle.position + (self.random() - 0.5) * 0.8
            } else if self.random() < 0.7 {
                PI / 2. + (self.random() - 0.5) * 1.5
            } else {
                self.random() * TAU
            };
            self.arc(a, 0.8 + local * 0.6 + self.surge * 0.4);
            self.next_arc = 0.15 + self.random() * 0.6;
        }
        self.arcs.retain_mut(|arc| {
            arc.age += step;
            arc.angle += arc.drift * step;
            arc.age < arc.duration
        });
    }
    pub fn turn(&self) -> [f32; 2] {
        [
            0.5 * 0.42 * (self.sway_time * 0.23).sin() + self.gaze[0].position * 0.3,
            0.5 * 0.12 * (self.sway_time * 0.17 + 1.3).sin() - self.gaze[1].position * 0.16,
        ]
    }
    pub fn heat(&self) -> [f32; 4] {
        [self.angle.position, self.near, self.power, 0.]
    }
    pub fn arcs(&self) -> [f32; 16] {
        let mut data = [0.; 16];
        for (arc, slot) in self.arcs.iter().zip(data.as_chunks_mut::<4>().0) {
            slot.copy_from_slice(&[
                arc.angle,
                arc.span,
                arc.curl,
                (PI * arc.age / arc.duration).sin() * arc.strength,
            ]);
        }
        data
    }
}

#[test]
fn mouse_crystal_reacts_then_settles() {
    let mut motion = Motion::default();
    motion.point([0.55, -0.2], true);
    motion.press();
    for _ in 0..12 {
        motion.step(1. / 60., 1.);
    }
    assert!(motion.power > 0. && motion.surge > 0.);
    motion.leave();
    for _ in 0..240 {
        motion.step(1. / 60., 0.);
    }
    assert!(motion.power < 0.01 && motion.surge < 0.01);
    let surge = motion.surge;
    motion.press();
    assert_eq!(motion.surge, surge);
}

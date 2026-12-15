//! Local coordinates are millimetres, with +Y towards the wrist and +Z up.
use super::Product;
use crate::graphics::products::{Board, Headset, Mouse};
mod accessories;
mod audio;
mod controller;
use std::f32::consts::{FRAC_PI_2 as HALF_PI, PI, TAU};
type V = [f32; 3];

pub(super) const STRIDE: usize = 12;
#[derive(Default)]
pub(super) struct Mesh {
    pub vertices: Vec<[f32; STRIDE]>,
    pub indices: Vec<u32>,
}

const SHELL: u8 = 0;
const FRAME: u8 = 1;
const GLOW: u8 = 2;
const DARK: u8 = 3;
const RIB: u8 = 4;
const MINT: u8 = 5;
const KEY: u8 = 6;
const GRID: u8 = 7;
const MESH: u8 = 8;
const THUMB_GRIP: u8 = 9;
const SIDE_MESH: u8 = 10;
const SCREEN: u8 = 11;
const INDICATOR: u8 = 12;

fn diff(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn normal([a, b, c]: V, [x, y, z]: V) -> V {
    let n = [b * z - c * y, c * x - a * z, a * y - b * x];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l > 1e-10 {
        n.map(|v| v / l)
    } else {
        [0., 0., 1.]
    }
}

impl Mesh {
    pub fn build(model: Product) -> Self {
        let mut m = Self::default();
        match model {
            Product::Mouse(shape) => m.mouse(shape),
            Product::Keyboard(layout) => m.keyboard(layout),
            Product::Dock => m.dock(),
            Product::Stand => m.stand(),
            Product::Mic => m.microphone(),
            Product::Firefly => m.mat(false),
            Product::Extended => m.mat(true),
            Product::Headset(style) => m.headset(style),
            Product::DesktopMic { mini } => m.desktop_mic(mini),
            Product::Speakers => m.speakers(),
            Product::Soundbar => m.soundbar(),
            Product::Earbuds => m.earbuds(),
            Product::Keypad => m.keypad(),
            Product::Controller(variant) => m.controller(variant),
            Product::Laptop => m.laptop(),
            Product::Monitor => m.monitor(),
            Product::RoundStand => m.round_stand(),
            Product::Cradle => m.cradle(),
            Product::Pad => m.pad(),
            Product::Hub => m.hub(),
            Product::LaptopStand => m.laptop_stand(),
            Product::Tower => m.tower(),
            Product::Bungee => m.bungee(),
            Product::Module => m.module(),
        }
        m
    }

    // One indexed draw per device. The two UV pairs describe contour spacing and panel boundaries.
    fn patch(
        &mut self,
        steps: [usize; 2],
        material: u8,
        slot: u8,
        wires: [f32; 2],
        point: impl Fn(f32, f32) -> V,
    ) {
        let [w, h] = steps;
        let start = self.vertices.len() as u32;
        let d = 0.0002;
        for row in 0..=h {
            let v = row as f32 / h as f32;
            for col in 0..=w {
                let u = col as f32 / w as f32;
                let [x, y, z] = point(u, v);
                let [a, b, c] = normal(
                    diff(point((u + d).min(1.), v), point((u - d).max(0.), v)),
                    diff(point(u, (v + d).min(1.)), point(u, (v - d).max(0.))),
                );
                self.vertices.push([
                    x,
                    y,
                    z,
                    a,
                    b,
                    c,
                    if wires[0] == 0. { 0.5 } else { u * wires[0] },
                    if wires[1] == 0. { 0.5 } else { v * wires[1] },
                    u,
                    v,
                    material as f32,
                    slot as f32,
                ]);
                if row > 0 && col > 0 {
                    let i = start + (row * (w + 1) + col) as u32;
                    let j = i - 1 - w as u32;
                    self.indices
                        .extend_from_slice(&[j - 1, j, i, i, i - 1, j - 1]);
                }
            }
        }
    }

    // A machined rounded rectangle with a narrow bevel on each face.
    fn slab(&mut self, center: V, size: V, radius: f32, material: u8, slot: u8) {
        let [x, y, z] = center;
        let [w, h, d] = size.map(|a| a * 0.5);
        let r = radius.min(w).min(h);
        let k = (d * 0.54).min(r * 0.48).min(1.2);
        let n = if r > 5. { 12 } else { 4 };
        let edge = |u: f32| {
            let i = u * (4 * n + 4) as f32;
            let q = (i / (n + 1) as f32).floor().min(3.);
            let k = i - q * (n + 1) as f32;
            let t = (k / n as f32).min(1.);
            let straight = (k - n as f32).clamp(0., 1.);
            let (sy, sx) = ((q + 0.5) * HALF_PI).sin_cos();
            let (ny, nx) = ((q + 1.5) * HALF_PI).sin_cos();
            let (dy, dx) = ((q + t) * HALF_PI).sin_cos();
            [
                (w - r) * (sx.signum() + (nx.signum() - sx.signum()) * straight) + dx * r,
                (h - r) * (sy.signum() + (ny.signum() - sy.signum()) * straight) + dy * r,
            ]
        };
        let ring = |u: f32, inset: f32| {
            let [a, b] = edge(u);
            [a * (w - inset) / w, b * (h - inset) / h]
        };
        let steps = 4 * n + 4;
        let start = self.vertices.len();
        self.patch([steps, 3], material, slot, [0., 0.], |u, v| {
            let depth = (2. * v - 1.).clamp(-1., 1.);
            let f = (depth.abs() * 1.5 - 0.5).max(0.);
            let [a, b] = ring(u, k * f);
            [x + a, y + b, z + depth.signum() * (d - k + k * f)]
        });
        // This contour wraps all the way around. It has no left or right edge.
        for vertex in &mut self.vertices[start..] {
            vertex[8] = 0.5;
        }
        for side in [-1., 1.] {
            // A single planar normal and only one boundary at the rim. The
            // spoke through the start of the fan is not a panel seam.
            let center = self.vertices.len() as u32;
            let cap = |a, b, edge| {
                [
                    x + a,
                    y + b,
                    z + side * d,
                    0.,
                    0.,
                    side,
                    0.5,
                    0.5,
                    0.5,
                    edge,
                    material as f32,
                    slot as f32,
                ]
            };
            self.vertices.push(cap(0., 0., 0.5));
            for j in 0..steps {
                let [a, b] = ring(j as f32 / steps as f32, k);
                self.vertices.push(cap(a, b, 1.));
                let p = center + 1 + j as u32;
                let q = center + 1 + ((j + 1) % steps) as u32;
                self.indices.extend(if side > 0. {
                    [center, p, q]
                } else {
                    [center, q, p]
                });
            }
        }
    }
    fn disc(&mut self, center: V, radius: f32, height: f32, material: u8, slot: u8) {
        self.slab(
            center,
            [2. * radius, 2. * radius, height],
            radius,
            material,
            slot,
        );
    }
    fn transform(&mut self, start: usize, basis: impl Fn(V) -> V, offset: V) {
        for v in &mut self.vertices[start..] {
            let [x, y, z] = basis([v[0], v[1], v[2]]);
            let n = basis([v[3], v[4], v[5]]);
            v[..3].copy_from_slice(&[x + offset[0], y + offset[1], z + offset[2]]);
            v[3..6].copy_from_slice(&n);
        }
    }

    fn keyboard(&mut self, layout: Board) {
        let width = layout.width();
        let small = matches!(layout, Board::Mini | Board::Compact65);
        let compact = small || layout == Board::Compact75;
        let height = if small {
            116.
        } else if compact {
            138.
        } else {
            166.
        };
        self.slab([0., 0., 5.], [width, height, 10.], 9., FRAME, 0);
        self.slab([0., 0., 10.], [width - 8., height - 8., 3.], 7., DARK, 0);
        self.slab(
            [0., height / 2. - 4., 8.],
            [width - 23., 2.8, 3.],
            1.2,
            GLOW,
            0,
        );
        let macros = matches!(layout, Board::Macro | Board::MacroPro);
        let dx = 228. - width / 2. + if macros { 24. } else { 0. };
        let dy = if compact && !small { 10. } else { 0. };
        let key = |m: &mut Self, x: f32, y: f32, w: f32, h: f32| {
            let x = x + dx;
            let y = y + dy;
            m.slab([x, y, 14.], [w, h, 4.], 2., GLOW, 0);
            m.slab([x, y, 19.], [w - 1.6, h - 1.6, 7.], 2., KEY, 0);
        };
        if !small {
            for i in 0..13 {
                let x = if i == 0 {
                    -210.
                } else {
                    -174. + ((i - 1) % 4) as f32 * 19. + ((i - 1) / 4) as f32 * 83.
                };
                key(self, x, if compact { -60. } else { -64. }, 17.4, 16.);
            }
        }
        // The ANSI alphanumeric block uses 19 mm pitch across all layouts.
        let arrows = matches!(layout, Board::Compact75 | Board::Compact65);
        for (i, (first, n, last)) in [
            (1., 12, 2.),
            (1.5, 12, 1.5),
            (1.75, 11, 2.25),
            (2.25, 10, if arrows { 1.75 } else { 2.75 }),
        ]
        .into_iter()
        .enumerate()
        {
            let mut x = -219.5;
            for u in std::iter::once(first)
                .chain(std::iter::repeat_n(1., n))
                .chain([last])
            {
                key(
                    self,
                    x + u * 9.5,
                    -37. + i as f32 * 19.,
                    u * 19. - 1.6,
                    17.4,
                );
                x += u * 19.;
            }
        }
        let mut x = -219.5;
        let bottom = if arrows {
            [1.5, 1., 1.5, 6., 1., 1., 1., 1.]
        } else {
            [1.5, 1., 1.5, 6., 1.5, 1., 1., 1.5]
        };
        for u in bottom {
            key(self, x + u * 9.5, 39., u * 19. - 1.6, 17.4);
            x += u * 19.;
        }
        if arrows {
            for row in 0..5 {
                key(self, 75., -37. + row as f32 * 19., 17.4, 17.4);
            }
            for y in [20., 39.] {
                key(self, 56., y, 17.4, 17.4);
            }
            if !small {
                self.disc([75. + dx, -50., 15.], 9., 6., GLOW, 0);
                self.disc([75. + dx, -50., 19.], 8.4, 6., FRAME, 0);
            }
        }
        if compact {
            return;
        }
        if macros {
            for row in 0..5 {
                key(self, -233., -37. + row as f32 * 19., 17., 17.4);
            }
            if layout == Board::MacroPro {
                self.disc([-233. + dx, -64., 15.], 11., 6., GLOW, 0);
                self.disc([-233. + dx, -64., 20.], 10.4, 7., FRAME, 0);
                // Knurled edge of the control dial and three lateral switches.
                self.patch([96, 1], RIB, 0, [32., 0.], |u, v| {
                    [
                        dx - 233. + 10.5 * (u * TAU).cos(),
                        -64. + 10.5 * (u * TAU).sin(),
                        17. + 6. * v,
                    ]
                });
                for y in [-34., -9., 16.] {
                    self.slab([-240., y, 6.], [3., 20., 6.], 1.5, FRAME, 0);
                }
            } else {
                key(self, -233., -64., 17., 16.);
            }
        }
        for row in 0..6 {
            let y = if row == 0 {
                -64.
            } else {
                -56. + row as f32 * 19.
            };
            for col in 0..3 {
                if row <= 2 || row == 5 || (row == 4 && col == 1) {
                    key(self, 84. + col as f32 * 19., y, 17.4, 17.4);
                }
            }
            if row == 0 || layout == Board::Tkl {
                continue;
            }
            for col in 0..4 {
                if (row == 5 && col == 1) || (col == 3 && (row == 3 || row == 5)) {
                    continue;
                }
                let hx = if row == 5 && col == 0 { 9.5 } else { 0. };
                let hy = if col == 3 && (row == 2 || row == 4) {
                    9.5
                } else {
                    0.
                };
                key(
                    self,
                    152. + col as f32 * 19. + hx,
                    y + hy,
                    17.4 + hx * 2.,
                    17.4 + hy * 2.,
                );
            }
        }
        if layout == Board::Elite {
            for i in 0..4 {
                let x = 150. + i as f32 * 19.;
                let r = if i == 3 { 10.5 } else { 7. };
                self.disc([x, -64., 14.], r, 5., GLOW, 0);
                self.disc([x, -64., 18.], r, 5., FRAME, 0);
            }
        } else if macros {
            for x in [149., 164., 179., 194.] {
                key(self, x, -64., 13., 13.);
            }
            self.slab([213. + dx, -64., 17.], [9., 17., 11.], 3., RIB, 0);
        } else if layout == Board::Full {
            for x in [183., 194., 205.] {
                self.disc([x, -64., 12.], 1.6, 1.6, MINT, 0);
            }
        }
        self.slab([0., 62., 13.], [21., 3., 1.], 1., MINT, 0);
    }
    fn mat(&mut self, long: bool) {
        let [w, h] = if long { [920., 294.] } else { [355., 255.] };
        let r = 0.06 * h;
        self.slab([0., 0., 0.], [w, h, 5.], r, GLOW, 0);
        self.slab([0., 0., 3.], [w - 9., h - 9., 1.6], r - 3., GRID, 0);
        self.slab([36. - w * 0.5, -h * 0.5, 4.], [52., 14., 10.], 4., FRAME, 0);
        self.slab([36. - w * 0.5, -h * 0.5, 9.2], [17., 2., 1.], 1., MINT, 0);
    }
    fn dock(&mut self) {
        self.slab([0., 0., 3.], [68., 99., 6.], 33., GLOW, 0);
        // Keep the diffuser level, and slope the top and its bevel as one piece.
        let body = self.vertices.len();
        self.slab([0., 0., 16.], [69., 100., 21.], 33., FRAME, 0);
        for vertex in &mut self.vertices[body..] {
            if vertex[2] > 16. {
                vertex[2] -= 0.20408 * vertex[1];
                vertex[4] += 0.20408 * vertex[5];
            }
        }
        let i = self.vertices.len();
        self.disc([0., -14., 6.4], 29.5, 1.7, MINT, 0);
        self.disc([0., -14., 7.3], 28.6, 1.8, GRID, 0);
        self.disc([0., -14., 8.2], 19., 1., FRAME, 0);
        self.disc([0., -14., 8.8], 17., 0.5, DARK, 0);
        // Two tapered strokes form the charging mark.
        for s in [-1., 1.] {
            self.patch([1, 1], MINT, 0, [0.; 2], |u, v| {
                [
                    s * ((u * 9. - 7.) * (1. - v) + 4. * v),
                    -14. + s * (1.5 - v * 13.5),
                    9.4,
                ]
            });
        }
        self.transform(
            i,
            |[x, y, z]| [x, 0.98 * y + 0.20 * z, -0.20 * y + 0.98 * z],
            [0., 0., 20.8],
        );
    }
    fn stand(&mut self) {
        // The overlapping part of the diffuser must sit INSIDE the chassis.
        // Sharing its front plane caused depth fighting beneath the USB ports.
        self.slab([0., 0., 6.], [125., 118., 12.], 16., GLOW, 0);
        self.slab([0., 0., 18.], [127., 120., 19.], 17., FRAME, 0);
        self.slab([0., 3., 28.], [92., 78., 2.], 12., GRID, 0);
        for x in [-36., 0., 36.] {
            self.slab([x, 60., 18.], [22., 1.5, 9.], 1., DARK, 0);
            self.slab([x, 61., 18.], [15., 1., 2.], 0.5, MINT, 0);
        }
        let i = self.vertices.len();
        self.slab([0.; 3], [27., 16., 213.], 4., FRAME, 0);
        self.slab([0., 8., 0.], [2., 1., 200.], 0.5, MINT, 0);
        self.transform(
            i,
            |[x, y, z]| [x, 0.99 * y + 0.14 * z, -0.14 * y + 0.99 * z],
            [0., -36., 130.],
        );
        self.slab([0., 9., 235.], [34., 88., 11.], 6., FRAME, 0);
        self.slab([0., 11., 241.], [31., 87., 3.], 5., RIB, 0);
    }
    fn microphone(&mut self) {
        self.disc([0., 0., 5.], 51., 10., FRAME, 0);
        self.disc([0., 0., 3.], 51.4, 1.4, GLOW, 0);
        self.disc([0., 0., 34.5], 9., 55., FRAME, 0);
        self.disc([0., 0., 15.], 14., 11., FRAME, 0);
        // The yoke and the capsule share a center of curvature, leaving
        // clearance through the bend. Only the pivot hubs touch the body.
        self.patch([64, 12], FRAME, 0, [0., 0.], |u, v| {
            let t = PI * u;
            let r = 46. + 3. * (v * TAU).cos();
            [r * t.cos(), 7. * (v * TAU).sin(), 108. - r * t.sin()]
        });
        for side in [-1., 1.] {
            self.slab([side * 46., 0., 122.], [6., 14., 31.], 3., FRAME, 0);
            let i = self.vertices.len();
            self.disc([0.; 3], 10., 19., FRAME, 0);
            self.transform(i, |[x, y, z]| [z, x, y], [44. * side, 0., 135.]);
        }
        self.patch([80, 32], FRAME, 0, [0.; 2], capsule);
        self.disc([0., 0., 147.], 37.4, 2., MINT, 0);
        self.patch([80, 32], MESH, 0, [60., 23.], |u, v| {
            let r = 36. - 9. * v.powi(9);
            [r * (TAU * u).sin(), r * (TAU * u).cos(), 148. + v * 79.]
        });
        self.disc([0., 0., 227.], 27., 2., DARK, 0);
        let i = self.vertices.len();
        self.disc([0.; 3], 10., 5., MINT, 0);
        self.disc([0., 0., 3.], 8.6, 4., DARK, 0);
        self.transform(i, |[x, y, z]| [x, z, y], [0., 37., 114.]);
    }
    fn mouse(&mut self, shape: Mouse) {
        let original = shape == Mouse::Basilisk;
        let shell = |u: f32, t: f32| {
            if original {
                return shell(u, t);
            }
            let tail = ((t - 0.63) / 0.37).max(0.);
            let waist = (1. - ((t - 0.40) / 0.35).powi(2)).max(0.).powi(2);
            let (half, curve, crest, lean, round) = match shape {
                Mouse::Symmetric => (31., 3.6, 22., 0., 9.),
                Mouse::Ergonomic => (33., 3.1, 26., 4.5, 12.),
                Mouse::Compact => (30., 0.4, 24., 0., 18.),
                Mouse::Mmo => (35., 1., 27., 2.1, 10.),
                Mouse::Vertical => (32., 2., 26., 5., 14.),
                _ => (31., 2., 24., 0., 12.),
            };
            let width = (half - curve * waist - 4. * (1. - t * 5.).max(0.).powi(2))
                * (1. - tail * tail).max(0.).sqrt();
            let nose = round * u.powi(4) + 5. * (1. - (u / 0.24).powi(2)).max(0.).powi(2);
            let arch = (PI * t).sin();
            [
                width * u + lean * arch,
                126. * t - 62. + nose * (1. - t / 0.4).max(0.).powi(2),
                17. + crest * (2.48 * t).sin()
                    - 24. * t.powi(8)
                    - ((6. + 8. * arch) * (0.48 * u * u + 0.52 * u.powi(6)) + lean * u * arch)
                        * (1. - tail.powi(4)),
            ]
        };
        let shelf_width = match shape {
            Mouse::Basilisk => 12.5,
            Mouse::Mmo | Mouse::Vertical => 7.,
            _ => 0.,
        };
        // The thumb shelf flares from the waist, tapering underneath the left grip.
        let rim = |t: f32, side: f32, f: f32| {
            let [x, y, z] = shell(side, t);
            let waist = (1. - ((t - 0.55) / 0.39).powi(2)).max(0.).powi(2);
            let shelf = if side < 0. { shelf_width * waist } else { 0. };
            [
                x + side * (shelf * (1. - f).powi(5) - 2.8 * waist * (PI * f).sin()),
                y,
                3.8 + (z - 3.8) * f,
            ]
        };
        for side in [-1., 1.] {
            let material = if side < 0. { THUMB_GRIP } else { RIB };
            self.patch([80, 18], material, 0, [0.; 2], |u, v| rim(u, side, v));
            self.patch([80, 3], GLOW, 0, [0., 0.], |u, v| {
                let [x, y, _] = rim(u, side, 0.);
                [x, y, 1.1 + v * 2.7]
            });
            self.patch([80, 2], FRAME, 0, [0., 0.], |u, v| {
                let [x, y, _] = rim(u, side, 0.);
                [x * (0.964 + 0.036 * v), y, v * 1.1]
            });
        }
        // The pointed click plates overhang the softer radius of the base.
        let base_front = |u: f32| -56. + (shell(u.signum(), 0.)[1] + 56.) * u * u;
        self.patch([64, 80], FRAME, 0, [0.; 2], |u, v| {
            let x = rim(v, -1., 0.)[0];
            let right = rim(v, 1., 0.)[0];
            let y =
                126. * v - 62. + (base_front(2. * u - 1.) + 62.) * (1. - v / 0.39).max(0.).powi(2);
            [(x + (right - x) * u) * 0.964, y, 0.]
        });
        self.patch([64, 1], FRAME, 0, [0., 0.], |u, v| {
            let a = u * 2. - 1.;
            [
                shell(a, 0.)[0] * (0.964 + 0.036 * v),
                base_front(a),
                v * 1.1,
            ]
        });
        self.patch([64, 1], GLOW, 0, [0., 0.], |u, v| {
            let a = u * 2. - 1.;
            [shell(a, 0.)[0], base_front(a), 1.1 + v * 2.7]
        });
        self.patch([64, 12], RIB, 0, [0.; 2], |u, v| {
            let a = 2. * u - 1.;
            let [x, y, z] = shell(a, 0.);
            let base = base_front(a);
            let shoulder = v * v * (3. - 2. * v);
            [x, base + (y - base) * shoulder, 3.8 + v * (z - 3.8)]
        });
        self.patch([64, 40], DARK, 0, [0., 0.], |u, v| {
            let [x, y, z] = shell(u * 2. - 1., v);
            [x, y, z - 0.48]
        });
        // Distinct click plates, central wheel channel and curved palm rest.
        let seam = |x: f32| {
            if original {
                0.502 - 0.10 * x - 0.022 * x * x
            } else {
                0.47 - 0.044 * x * x
            }
        };
        for side in [-1., 1.] {
            self.patch(
                [22, 40],
                SHELL,
                if side < 0. { 1 } else { 2 },
                [0.; 2],
                |u, v| {
                    let x = side * (0.184 + 0.816 * u);
                    shell(x, (seam(x) - 0.008) * v)
                },
            );
        }
        self.patch([10, 32], FRAME, 0, [0., 0.], |u, v| {
            let x = (2. * u - 1.) * 0.166;
            shell(x, (seam(x) - 0.008) * v)
        });
        self.patch([48, 52], SHELL, 0, [0.; 2], |u, v| {
            let x = u * 2. - 1.;
            let t = seam(x);
            shell(x, t + (1. - t) * v)
        });
        self.slab([0., -56., 8.], [8.5, 2., 4.], 1.8, FRAME, 0);
        self.slab([0., -57., 8.], [7., 1., 2.5], 1.1, DARK, 0);
        // Axle, illuminated wheel shoulders and tactile bands.
        let start = self.vertices.len();
        self.disc([0.; 3], 13., 9., DARK, 3);
        for side in [-1., 1.] {
            self.disc([0., 0., side * 4.65], 12.8, 0.84, MINT, 3);
            self.disc([0., 0., side * 5.13], 11.6, 0.4, FRAME, 3);
            self.disc([0., 0., side * 5.38], 8.8, 0.35, DARK, 3);
        }
        self.patch([80, 2], RIB, 3, [40., 0.], |u, v| {
            let a = u * TAU;
            [13.1 * a.cos(), 13.1 * a.sin(), v * 7.4 - 3.7]
        });
        self.transform(start, |[x, y, z]| [z, x, y], [0., -33., 28.5]);
        let top = match shape {
            Mouse::Basilisk | Mouse::Mmo => 2,
            Mouse::Compact | Mouse::Vertical => 1,
            _ => 0,
        };
        for (y, slot) in [(-12., 106), (-2., 96)].into_iter().take(top) {
            let z = shell(0., (y + 62.) / 126.)[2];
            self.slab([0., y, z + 0.45], [8.4, 8.3, 2.65], 1.9, FRAME, slot);
            self.slab([0., y, z + 1.85], [4., 0.65, 0.3], 0.32, MINT, slot);
        }
        // Side controls follow the shell contour. Only the Basilisk has a binding map.
        let mut thumb = |slot, y: f32, z, length: f32, high: f32| {
            let x = rim((y + 62.) / 126., -1., 0.72)[0];
            let start = self.vertices.len();
            self.slab([0.; 3], [high, length, 4.], 2., FRAME, slot);
            self.slab([0., 0., -2.1], [0.65, length * 0.52, 0.36], 0.3, MINT, slot);
            self.transform(start, |[x, y, z]| [z, y, x], [x - 1., y, z]);
        };
        if shape == Mouse::Mmo {
            for row in 0..3 {
                for col in 0..4 {
                    thumb(0, -19. + col as f32 * 10., 9. + row as f32 * 6.8, 9.1, 6.);
                }
            }
        } else if shape != Mouse::Standard {
            if original {
                thumb(15, -25., 11., 9., 13.);
            }
            thumb(5, -10., 18., 16., 6.);
            thumb(4, 8., 19., 17., 6.);
        }
        // Underside: low-friction feet, optical sensor, charging cover and profile key.
        for (y, w) in [(-43., 44.), (49., 37.)] {
            self.slab([0., y, -0.48], [w, 10., 1.1], 4., FRAME, 0);
        }
        if original {
            self.disc([0., 24., -0.56], 16.2, 1.5, FRAME, 0);
            self.disc([0., 24., -1.32], 14., 0.5, DARK, 0);
            for x in [-3.4, 3.4] {
                self.disc([x, 24., -1.6], 1.2, 0.35, MINT, 0);
            }
        }
        self.slab([0., -7., -0.5], [15., 19., 1.4], 5., FRAME, 0);
        self.disc([0., -7., -1.27], 4., 0.54, MINT, 0);
        self.disc([0., -7., -1.61], 2.9, 0.35, DARK, 0);
        if original {
            self.disc([-17., -22., -1.], 4.1, 2.1, FRAME, 14);
            self.disc([-17., -22., -2.08], 1.75, 0.47, MINT, 14);
            self.slab([17., -22., -0.8], [6., 15., 1.8], 2., DARK, 0);
            self.slab([17., -20., -1.9], [5., 7., 1.1], 1.8, FRAME, 0);
        }
        if shape == Mouse::Vertical || shape == Mouse::Compact {
            for v in &mut self.vertices {
                if shape == Mouse::Vertical {
                    // Lean the upper shell toward the thumb while the feet stay level.
                    v[0] -= 0.46 * v[2];
                    v[2] *= 1.57;
                    v[5] = (v[5] + 0.46 * v[3]) / 1.57;
                } else {
                    v[1] *= 0.84;
                    v[4] /= 0.84;
                }
            }
        }
    }
}

// A continuous quarter-circle into the straight wall up to the grille.
fn capsule(u: f32, v: f32) -> V {
    let distance = v * (37. * HALF_PI + 39.);
    let arc = (distance / 37.).min(HALF_PI);
    let r = 37. * arc.sin();
    let z = 108. - 37. * arc.cos() + (distance - 37. * HALF_PI).max(0.);
    [r * (TAU * u).sin(), r * (TAU * u).cos(), z]
}

fn shell(u: f32, t: f32) -> V {
    let tail = ((t - 0.69) / 0.31).max(0.);
    let waist = (1. - ((t - 0.43) / 0.33).powi(2)).max(0.).powi(2);
    let width = (31.5 - 4. * waist + 1.1 * t - 4. * (1. - t * 5.).max(0.).powi(2))
        * (1. - tail * tail).max(0.).sqrt();
    // Staggered points by the wheel. The two outside shoulders sweep
    // backwards, while the center channel stops short of both tips.
    let shoulder = ((u.abs() - 0.184) / 0.816).max(0.);
    let notch = ((0.184 - u.abs()) / 0.04).clamp(0., 1.);
    let tip = if u < 0. {
        0.4 + 17. * shoulder
    } else {
        -2.8 + 14. * shoulder
    };
    let front = tip + (6. - tip) * notch;
    let y = 126. * t - 62. + (1. - t / 0.39).max(0.).powi(2) * front;
    let z = 17. + 25. * (t * 2.48).sin() + 4. * shoulder * (1. - t * 3.).max(0.).powi(2)
        - 24. * t.powi(8)
        - (4. + 9. * (PI * t).sin()) * (0.3 * u * u + 0.7 * u.powi(6)) * (1. - tail.powi(4))
        - 1.6 * u * (PI * t).sin() * (1. - tail);
    [u * width, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_diffuser_is_inset_below_the_ports() {
        let m = Mesh::build(Product::Stand);
        let half_depth = |mat: u8| {
            m.vertices
                .iter()
                .filter(|v| v[10] == mat as f32)
                .map(|v| v[1].abs())
                .fold(0., f32::max)
        };
        assert!(half_depth(FRAME) - half_depth(GLOW) >= 0.99);
    }

    #[test]
    fn seiren_capsule_clears_the_yoke_through_the_whole_curve() {
        for i in 0..=100 {
            let [x, _, z] = capsule(0.25, i as f32 / 100.);
            let radius = x.hypot((108. - z).max(0.));
            assert!((radius - 37.).abs() < 0.001);
            assert!(43. - radius > 5.99);
        }
        assert_eq!(capsule(0., 0.), [0., 0., 71.]);
    }

    #[test]
    fn basilisk_blades_extend_past_the_channel_and_shoulders() {
        for side in [-1., 1.] {
            let tip = shell(side * 0.184, 0.)[1];
            assert!(tip + 5. < shell(0., 0.)[1]);
            assert!(tip + 13. < shell(side, 0.)[1]);
        }
    }

    #[test]
    fn still_images_fit_without_cropping_at_the_fixed_projection() {
        for model in Product::samples() {
            let (view, size) = super::super::View::still(model);
            assert_eq!(view.lift, 0.);
            for v in Mesh::build(model).vertices {
                let p = view.project([v[0], v[1], v[2]]).abs();
                assert!(
                    p.x + 2. < size.x * 0.5 && p.y + 2. < size.y * 0.5,
                    "{model:?} {p:?}"
                );
            }
        }
    }

    #[test]
    fn keycaps_stay_inside_the_chassis() {
        for model in Product::samples() {
            if let Product::Keyboard(layout) = model {
                for v in Mesh::build(model).vertices {
                    if v[10] == KEY as f32 {
                        assert!(
                            v[0].abs() < layout.width() * 0.5 - 3.,
                            "{layout:?} {:?}",
                            &v[..3]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rotated_models_stay_inside_the_fixed_viewport() {
        for model in Product::samples() {
            let mesh = Mesh::build(model);
            let mut view = super::super::View::hero(model);
            let zoom = view.zoom;
            let wide = model.wide();
            if !wide {
                // A sphere around the pivot bounds every possible drag direction.
                for v in &mesh.vertices {
                    let delta = diff([v[0], v[1], v[2]], view.origin);
                    let radius = delta.iter().map(|x| x * x).sum::<f32>().sqrt() * zoom;
                    assert!(radius + 5. < 194., "{model:?} radius {radius}");
                }
            }
            for step in 0..32 {
                view.orbit
                    .drag(egui::Vec2::angled(step as f32 * 0.18) * 0.40);
                view.zoom = zoom;
                view.fit_wide(model);
                view.lift = if step % 2 == 0 { 5. } else { -5. };
                for v in &mesh.vertices {
                    let pos = view.project([v[0], v[1], v[2]]).abs();
                    assert!(
                        pos.y < 194. && pos.x < if wide { 305. } else { 202. },
                        "{model:?} {pos:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn all_family_models_fit_their_viewports_with_finite_indexed_geometry() {
        for model in Product::samples() {
            let mesh = Mesh::build(model);
            assert!(!mesh.vertices.is_empty() && !mesh.indices.is_empty());
            assert_eq!(mesh.indices.len() % 3, 0);
            assert!(mesh.vertices.iter().flatten().all(|f| f.is_finite()));
            assert!(
                mesh.indices
                    .iter()
                    .all(|i| (*i as usize) < mesh.vertices.len())
            );
            let view = super::super::View::hero(model);
            let limit = if model.wide() { 305. } else { 202. };
            for v in &mesh.vertices {
                let pt = view.project([v[0], v[1], v[2]]);
                assert!(pt.x.abs() < limit && pt.y.abs() < 194., "{model:?} {pt:?}");
            }
        }
    }

    #[test]
    fn every_rounded_outline_closes() {
        let mut mesh = Mesh::default();
        mesh.slab([0.; 3], [355., 255., 5.], 15., GRID, 0);
        let (rings, remainder) = mesh.vertices.as_chunks::<53>();
        assert!(remainder.is_empty() && !rings.is_empty());
        for loop_vertices in &rings[..4] {
            let a = loop_vertices.first().unwrap();
            let b = loop_vertices.last().unwrap();
            assert!((a[0] - b[0]).abs() < 0.001 && (a[1] - b[1]).abs() < 0.001);
        }
        for fan in &rings[4..] {
            assert_eq!(fan[0][8..10], [0.5, 0.5]);
            assert!(
                fan[1..]
                    .iter()
                    .all(|v| v[3..6] == fan[0][3..6] && v[8..10] == [0.5, 1.])
            );
        }
    }
}

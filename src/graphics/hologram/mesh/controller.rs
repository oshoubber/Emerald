//! A continuous, mirrored grip loft. The two halves share the centreline.
//! Each section runs from the spine to the outer rim and back under the deck.
use super::*;
use crate::graphics::{controller::Control::*, products::Wolverine};

fn bezier(t: f32, a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> [f32; 2] {
    let k = 1. - t;
    std::array::from_fn(|i| {
        k * k * k * a[i] + 3. * k * t * (k * b[i] + t * c[i]) + t * t * t * d[i]
    })
}

fn body(u: f32, a: f32, sign: f32) -> V {
    let t = u * 5.;
    let segment = (t as usize).min(4);
    let v = t - segment as f32;
    let edge = match segment {
        0 => bezier(v, [0., -41.], [19., -41.], [33., -43.], [47., -43.]),
        1 => bezier(v, [47., -43.], [67., -43.], [78., 10.], [78., 35.]),
        2 => bezier(v, [78., 35.], [78., 55.], [61., 56.], [52., 43.]),
        3 => bezier(v, [52., 43.], [42., 29.], [40., 24.], [27., 24.]),
        _ => bezier(v, [27., 24.], [18., 24.], [11., 22.], [0., 22.]),
    };
    let spine = match segment {
        0 | 4 => [41. * if segment == 0 { v } else { 1. - v }, -11.],
        2 => [64., 34.],
        _ => bezier(
            if segment == 1 { v } else { 1. - v },
            [41., -11.],
            [54., -11.],
            [60., 22.],
            [64., 34.],
        ),
    };
    let (s, r) = a.sin_cos();
    let x = spine[0] + (edge[0] - spine[0]) * r;
    let y = spine[1] + (edge[1] - spine[1]) * r;
    let grip = ((y - 8.).max(0.) * 0.026).powi(2);
    let z = 16. * s * (1. + r * r + r.powi(4)).sqrt() - 13. * grip - 0.04 * (x - 32.).max(0.);
    [x * sign, y, z]
}

impl Mesh {
    // Form the shoulder keys directly on the rolled rim. Recess each boundary
    // into the solid so even the outboard tips are seated at every angle.
    fn shoulder(&mut self, side: f32, slot: u8, from: f32, to: f32) {
        for (mat, inset, rise) in [(DARK, 0., 0.65), (KEY, 0.045, 2.15)] {
            self.patch([32, 18], mat, slot, [0.; 2], |u, v| {
                let t = from + (to - from) * (inset + u * (1. - 2. * inset));
                let angle = -0.36 + (inset + v * (1. - 2. * inset)) * 0.83;
                let mut pt = body(t, angle, side);
                let corner = (2. * u - 1.).abs().powi(12) + (2. * v - 1.).abs().powi(10);
                let depth = rise - (rise + 0.65) * corner;
                let turn = ((t - 0.19) * 12.).clamp(0., 0.75);
                pt[0] += side * turn.sin() * depth;
                pt[1] -= turn.cos() * depth;
                pt[2] += angle.sin() * depth;
                pt
            });
        }
    }

    fn controller_shell(&mut self) {
        for side in [-1., 1.] {
            for (lo, hi, mat) in [
                (-HALF_PI, -0.085, FRAME),
                (-0.085, 0.008, DARK),
                (0.008, HALF_PI, SHELL),
            ] {
                let start = self.vertices.len();
                self.patch(
                    [115, if mat == DARK { 1 } else { 18 }],
                    mat,
                    0,
                    [0.; 2],
                    |u, v| body(u, lo + v * (hi - lo), side),
                );
                // The fold and the mirrored centre are internal edges.
                for vert in &mut self.vertices[start..] {
                    // The contact line collapses to a single point at the
                    // grip tip. Use the deck tangent there, not a zero normal.
                    if (hi == HALF_PI && vert[9] == 1.) || (lo == -HALF_PI && vert[9] == 0.) {
                        let slope = 26. * 0.026_f32.powi(2) * (vert[1] - 8.).max(0.);
                        let dx = if vert[0].abs() > 32. { 0.04 * side } else { 0. };
                        let direction = side * hi.signum();
                        vert[3..6].copy_from_slice(&[direction * dx, direction * slope, direction]);
                    }
                    vert[8] = 0.5;
                    vert[9] = 0.5;
                }
            }
        }
    }

    pub(super) fn controller(&mut self, style: Wolverine) {
        self.controller_shell();
        for side in [-1., 1.] {
            // Grip inlay follows the shell, including the rolled underside.
            let span = |u: f32, v: f32| {
                let a = 0.17 + v * 0.74;
                let t = 0.307 + 0.053 * v + u * (0.38 - 0.05 * v);
                let [x, y, z] = body(t, a, side);
                [x + side * 0.22, y, z + 0.32]
            };
            self.patch([54, 10], RIB, 0, [32., 6.], span);
            self.patch(
                [54, 1],
                if style == Wolverine::Chroma {
                    GLOW
                } else {
                    FRAME
                },
                0,
                [0.; 2],
                |u, v| {
                    let [x, y, z] = span(u, 0.93 + v * 0.08);
                    [x + side * 0.1, y, z + 0.19]
                },
            );
            let lb = if side < 0. { Lb } else { Rb };
            let lt = if side < 0. { Lt } else { Rt };
            let extra = if side < 0. { M1 } else { M2 };
            self.shoulder(side, lb as u8, 0.132, 0.242);
            self.shoulder(side, extra as u8, 0.077, 0.129);
            let start = self.vertices.len();
            self.slab([0.; 3], [19., 17., 21.], 7., DARK, lt as u8);
            self.slab([0., 0., -10.], [18., 16., 3.], 6., KEY, lt as u8);
            self.transform(
                start,
                |[x, y, z]| [x, 0.96 * y - 0.28 * z, 0.28 * y + 0.96 * z],
                [side * 46., -33., -13.],
            );
            // Small travel stops on the back.
            self.slab([side * 55., -21., -15.], [6., 12., 3.], 3., DARK, 0);
            self.slab([side * 55., -23., -17.], [4., 6., 2.], 2., FRAME, 0);
        }
        self.slab([0., -41., 0.], [12., 2., 5.], 1., DARK, 0);
        self.slab([0., -42., 0.], [8., 1., 1.], 0.45, FRAME, 0);
        self.slab([0., -11., -15.], [48., 38., 3.], 10., DARK, 0);
        self.slab([0., -11., -16.], [46., 36., 2.], 9., FRAME, 0);
        for &key in &style.controls(true)[6..] {
            let [x, y, z] = key.anchor(style);
            let start = self.vertices.len();
            let (w, h) = if style.modern() {
                (17., 10.)
            } else {
                (12., 14.)
            };
            self.slab([0., 0., 3.], [w + 2., h + 2., 6.], 4., DARK, key as u8);
            self.slab([0., 0., 1.], [w, h, 3.], 3., KEY, key as u8);
            for offset in [-2., 0., 2.] {
                self.slab([offset, 0., -0.6], [0.7, 5., 0.6], 0.3, FRAME, key as u8);
            }
            let (sin, cos) = (x.signum() * if style.modern() { -0.47_f32 } else { 0.16 }).sin_cos();
            self.transform(
                start,
                |[x, y, z]| [cos * x - sin * y, sin * x + cos * y, z],
                [x, y, z],
            );
        }
        for stick in [Left, Right] {
            let [x, y, _] = stick.anchor(style);
            let slot = stick as u8;
            self.disc([x, y, 11.], 13., 11., DARK, slot);
            self.disc([x, y, 16.45], 11.8, 0.9, GLOW, slot);
            self.disc([x, y, 16.8], 11., 1.2, DARK, slot);
            // A tapered stem, knurled rim and shallow concave thumb cup.
            let profile = [
                (9., 17.),
                (6., 20.),
                (4., 21.),
                (4., 25.),
                (9., 26.),
                (9., 29.),
                (8., 30.),
                (7., 30.),
                (5., 29.),
                (0., 28.6),
            ];
            for (i, pair) in profile.windows(2).enumerate() {
                let start = self.vertices.len();
                let mat = match i {
                    4 => RIB,
                    5 | 6 => FRAME,
                    2 => KEY,
                    _ => DARK,
                };
                self.patch(
                    [48, 1],
                    mat,
                    slot,
                    if i == 4 { [48., 0.] } else { [0.; 2] },
                    |u, v| {
                        let (a, b) = (TAU * u).sin_cos();
                        let r = pair[0].0 * (1. - v) + pair[1].0 * v;
                        [x + r * a, y + r * b, pair[0].1 * (1. - v) + pair[1].1 * v]
                    },
                );
                for vert in &mut self.vertices[start..] {
                    vert[8] = 0.5;
                    vert[9] = 0.5;
                }
            }
        }
        let [x, y, _] = Pad.anchor(style);
        self.disc([x, y, 14.], 13., 5., DARK, Pad as u8);
        if style.modern() || style == Wolverine::Ultimate {
            self.disc([x, y, 17.], 11.4, 2.6, KEY, Pad as u8);
        }
        for k in 0..4 {
            let (a, b) = (k as f32 * HALF_PI).sin_cos();
            let size = if k % 2 == 0 {
                [10., 7., 3.5]
            } else {
                [7., 10., 3.5]
            };
            self.slab(
                [x + b * 5.4, y + a * 5.4, 18.2],
                size,
                1.45,
                FRAME,
                Pad as u8,
            );
            self.disc([x + b * 7.9, y + a * 7.9, 20.], 0.76, 0.38, MINT, Pad as u8);
        }
        self.disc([x, y, 18.], 4.6, 3.7, FRAME, Pad as u8);
        for key in [A, B, X, Y] {
            let [x, y, z] = key.anchor(style);
            let slot = key as u8;
            self.disc([x, y, 11.], 6.35, 10.5, DARK, slot);
            self.disc([x, y, z - 3.6], 5.4, 7.2, KEY, slot);
            // Engraved legends are physical strokes so they turn with the cap.
            let strokes: &[[f32; 4]] = match key {
                A => &[
                    [-2., 2.4, 0., -2.4],
                    [0., -2.4, 2., 2.4],
                    [-1.3, 0.6, 1.3, 0.6],
                ],
                B => &[
                    [-1.55, -2.4, -1.55, 2.4],
                    [-1.55, -2.4, 0.9, -2.4],
                    [0.9, -2.4, 1.7, -1.5],
                    [1.7, -1.5, 1.7, -0.8],
                    [1.7, -0.8, 0.9, 0.],
                    [0.9, 0., -1.55, 0.],
                    [0.9, 0., 1.8, 0.85],
                    [1.8, 0.85, 1.8, 1.55],
                    [1.8, 1.55, 0.9, 2.4],
                    [0.9, 2.4, -1.55, 2.4],
                ],
                X => &[[-1.9, -2.3, 1.9, 2.3], [1.9, -2.3, -1.9, 2.3]],
                _ => &[
                    [-2., -2.4, 0., 0.2],
                    [2., -2.4, 0., 0.2],
                    [0., 0.2, 0., 2.4],
                ],
            };
            for &[a, b, c, d] in strokes {
                let start = self.vertices.len();
                self.slab(
                    [0.; 3],
                    [(c - a).hypot(d - b) + 0.6, 0.86, 0.32],
                    0.42,
                    GLOW,
                    slot,
                );
                let (sn, cs) = (d - b).atan2(c - a).sin_cos();
                self.transform(
                    start,
                    |[x, y, z]| [x * cs - y * sn, x * sn + y * cs, z],
                    [x + (a + c) * 0.5, y + (b + d) * 0.5, z + 0.12],
                );
            }
        }
        for &key in &style.controls(false)[7..] {
            let [x, y, z] = key.anchor(style);
            let slot = key as u8;
            if key == Guide {
                self.disc([x, y, 12.], 6.6, 11., DARK, slot);
                self.disc([x, y, 17.4], 5.5, 0.8, GLOW, slot);
                self.disc([x, y, 17.9], 4.8, 0.9, KEY, slot);
            } else {
                self.slab([x, y, z - 1.7], [9., 6., 3.4], 2.95, KEY, slot);
                for i in -1_i32..=1 {
                    if key == Menu || i == 0 {
                        self.slab(
                            [x, y + i as f32 * 1.25, z],
                            [4., 0.66, 0.44],
                            0.3,
                            GLOW,
                            slot,
                        );
                    }
                }
            }
        }
        if matches!(style, Wolverine::Ultimate | Wolverine::Tournament) {
            self.slab([0., -37., 11.], [44., 2., 8.], 0.9, GLOW, 0);
        }
        if style == Wolverine::Ultimate {
            self.slab([0., 21., 3.], [45., 13., 16.], 5., DARK, 0);
            for x in [-15., -5., 5., 15.] {
                self.disc([x, 23., 11.], 3.6, 2., FRAME, 0);
            }
        }
        if style == Wolverine::V3 {
            self.slab([0., -18., 16.], [8., 1.5, 1.2], 0.7, INDICATOR, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Interpolate the top and bottom of the actual housing beneath a vertex.
    // The silhouette slopes away around B, Y and the shoulder buttons, so
    // checking against a flat deck or the bounding box would miss air gaps.
    fn inside(shell: &Mesh, point: &[f32; STRIDE]) -> bool {
        let [x, y, z, ..] = *point;
        let mut above = false;
        let mut below = false;
        for &[a, b, c] in shell.indices.as_chunks::<3>().0 {
            let [a, b, c] = [a, b, c].map(|i| &shell.vertices[i as usize]);
            let det = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if det.abs() < 1e-6 {
                continue;
            }
            let u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / det;
            let v = ((y - a[1]) * (b[0] - a[0]) - (x - a[0]) * (b[1] - a[1])) / det;
            if u >= 0. && v >= 0. && u + v <= 1. {
                let height = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]);
                above |= height > z + 0.1;
                below |= height < z - 0.1;
                if above && below {
                    return true;
                }
            }
        }
        false
    }

    #[test]
    fn every_controller_button_extends_inside_the_shell() {
        let mut shell = Mesh::default();
        shell.controller_shell();
        for model in Product::samples() {
            let Product::Controller(style) = model else {
                continue;
            };
            let mesh = Mesh::build(model);
            for &key in style.controls(false).iter().chain(style.controls(true)) {
                let seated = mesh
                    .vertices
                    .iter()
                    .any(|v| v[11] == key as u8 as f32 && inside(&shell, v));
                assert!(seated, "{style:?} {key:?} floats above the housing");
            }
        }
    }
}

use super::*;

impl Mesh {
    // Wrap a circular surface without a bright start/end meridian.
    fn wrap(
        &mut self,
        steps: [usize; 2],
        material: u8,
        wires: [f32; 2],
        point: impl Fn(f32, f32) -> V,
    ) {
        let start = self.vertices.len();
        self.patch(steps, material, 0, wires, |u, v| point(TAU * u, v));
        for vertex in &mut self.vertices[start..] {
            vertex[8] = 0.5;
        }
    }

    pub(super) fn headset(&mut self, style: Headset) {
        let wire = style == Headset::Aviator;
        let oval = matches!(style, Headset::Aviator | Headset::Oval);
        // Headband, inset underside cushion, and the slim diffuser along the front lip.
        let mut arc = |radius: f32, thickness: f32, depth: f32, front: f32, sweep: f32, mat| {
            self.patch([88, 20], mat, 0, [0.; 2], |u, v| {
                let a = (u - 0.5) * sweep;
                let (s, c) = (TAU * v).sin_cos();
                let r = radius + thickness * c;
                [r * a.sin(), front + depth * s, 104. + r * a.cos()]
            });
        };
        arc(91., 4., 18., 0., PI, FRAME);
        arc(91., 1.6, 1.6, 17.8, 2.84, GLOW);
        arc(83., 6.8, 17., 0., 2.12, DARK);
        for side in [-1., 1.] {
            // Extendable rails terminate at the fork above each ear cup.
            for y in [-9., 9.] {
                self.disc([91. * side, y, 108.], 2.2, 32., FRAME, 0);
            }
            self.slab([91. * side, 0., 112.], [11., 33., 19.], 5., FRAME, 0);
            self.slab([96.7 * side, 0., 111.], [1., 16., 2.], 0.5, GLOW, 0);
            if style == Headset::Kitty {
                let start = self.vertices.len();
                self.patch([44, 22], FRAME, 0, [0.; 2], |u, v| {
                    let a = u * TAU;
                    let r = 1. - v.powf(1.3);
                    [
                        side * (56. + 21. * v) + 26. * a.cos() * r,
                        12. * a.sin() * r,
                        177. + 53. * v,
                    ]
                });
                for v in &mut self.vertices[start..] {
                    v[8] = 0.5;
                }
                self.patch([16, 16], GLOW, 0, [0.; 2], |u, v| {
                    let w = (2. * u - 1.) * 0.63;
                    let f = 0.19 + v * 0.60;
                    let r = 1. - f.powf(1.3);
                    [
                        side * (56. + 21. * f) + 26. * w * r,
                        12. * (1. - w * w).sqrt() * r + 0.5,
                        177. + 53. * f,
                    ]
                });
            }
            let start = self.vertices.len();
            // Cups are built flat from inside to outside then canted together.
            let radius = if oval { 39. } else { 46. };
            self.disc([0., 0., -8.], radius - 3., 10., DARK, 0);
            self.wrap([72, 24], DARK, [0.; 2], |a, v| {
                let r = radius - 10. + 9.8 * (TAU * v).cos();
                [r * a.cos(), r * a.sin(), -16. + 11. * (TAU * v).sin()]
            });
            self.disc([0.; 3], radius, 11., FRAME, 0);
            self.disc([0., 0., 6.], radius - 0.6, 2.3, GLOW, 0);
            self.disc([0., 0., 9.], radius - 1.1, 5., FRAME, 0);
            self.wrap([80, 16], FRAME, [0.; 2], |a, v| {
                let r = radius - 1.3 - 9. * v;
                [r * a.cos(), r * a.sin(), 11. + 7. * (v * HALF_PI).sin()]
            });
            self.disc([0., 0., 17.6], radius - 9.8, 1.4, GLOW, 0);
            self.disc([0., 0., 18.4], radius - 11.2, 1., DARK, 0);
            self.disc(
                [0., 0., 19.],
                radius - 14.,
                1.,
                if wire { FRAME } else { SIDE_MESH },
                0,
            );
            self.transform(start, |[x, y, z]| [side * z, x, y], [80. * side, 0., 58.]);
            if oval {
                for v in &mut self.vertices[start..] {
                    v[2] = 58. + (v[2] - 58.) * 1.22;
                    v[5] /= 1.22;
                }
            }
            // Front and rear hinges meet the band without crossing the cushions.
            for dir in [-1., 1.] {
                self.patch([30, 12], FRAME, 0, [0.; 2], |u, v| {
                    let a = HALF_PI * u;
                    let r = if wire { 1.9 } else { 3.4 };
                    [
                        side * (91. - 10. * u + 4. * (TAU * v).cos()),
                        dir * (radius + 1. + r * (TAU * v).sin()) * a.sin(),
                        58. + (53. + r * (TAU * v).sin()) * a.cos(),
                    ]
                });
                self.slab(
                    [81. * side, dir * radius, 58.],
                    [10., 9., 14.],
                    4.,
                    FRAME,
                    0,
                );
                self.slab([86.2 * side, dir * radius, 58.], [1., 6., 5.], 0.5, MINT, 0);
            }
        }
        if style != Headset::Oval {
            self.wrap([12, 42], FRAME, [0.; 2], |a, t| {
                [
                    -82. + 33. * t * t + 2.3 * a.cos(),
                    28. + 71. * t,
                    37. - 18. * (t * HALF_PI).sin() + 2.3 * a.sin(),
                ]
            });
            self.slab([-47., 99., 19.], [22., 12., 11.], 5.8, DARK, 0);
            self.slab([-47., 99., 19.], [3., 12.5, 11.5], 1.4, GLOW, 0);
        }
    }

    pub(super) fn desktop_mic(&mut self, mini: bool) {
        let r = if mini { 39. } else { 36. };
        let top = if mini { 185. } else { 216. };
        self.disc([0., 0., 4.], 54., 8., GLOW, 0);
        self.disc([0., 0., 9.], 55., 8., FRAME, 0);
        self.disc([0., 0., 34.], 10., 48., FRAME, 0);
        self.disc([0., 0., 52.], 15., 9., DARK, 0);
        self.wrap([64, 22], FRAME, [0.; 2], |a, v| {
            let f = v * HALF_PI;
            [
                r * f.sin() * a.cos(),
                r * f.sin() * a.sin(),
                88. - r * f.cos(),
            ]
        });
        self.disc([0., 0., 101.], r, 27., FRAME, 0);
        self.disc([0., 0., 115.], r + 0.2, 2.6, MINT, 0);
        self.wrap([80, 36], MESH, [54., 24.], |a, v| {
            let angle = ((v - 0.64) / 0.36).max(0.) * HALF_PI;
            [
                r * angle.cos() * a.cos(),
                r * angle.cos() * a.sin(),
                116. + (top - 116. - r * 0.55) * (v / 0.64).min(1.) + 0.55 * r * angle.sin(),
            ]
        });
        if !mini {
            let i = self.vertices.len();
            self.disc([0.; 3], 10., 7., GLOW, 0);
            self.disc([0., 0., 3.], 9., 8., DARK, 0);
            self.transform(i, |[x, y, z]| [x, z, y], [0., r, 93.]);
        }
    }

    pub(super) fn speakers(&mut self) {
        for x in [-70., 70.] {
            self.disc([x, 0., 4.], 50., 7., GLOW, 0);
            self.disc([x, 0., 9.], 51., 6., FRAME, 0);
            self.disc([x, 0., 44.], 10., 70., FRAME, 0);
            let i = self.vertices.len();
            self.disc([0.; 3], 51., 104., FRAME, 0);
            self.disc([0., 0., 52.], 48., 3., GLOW, 0);
            self.disc([0., 0., 53.], 46., 3., DARK, 0);
            self.wrap([64, 16], FRAME, [0.; 2], |a, v| {
                let r = 40. - 26. * v;
                [r * a.cos(), r * a.sin(), 55. + 2.5 * (v * TAU).sin()]
            });
            self.disc([0., 0., 55.], 15., 3., FRAME, 0);
            self.transform(i, |[a, b, c]| [a, c, b], [x, 0., 111.]);
        }
    }

    pub(super) fn soundbar(&mut self) {
        self.slab([0., 0., 6.], [368., 62., 10.], 10., GLOW, 0);
        self.slab([0., 0., 34.], [392., 68., 54.], 18., FRAME, 0);
        let i = self.vertices.len();
        self.slab([0.; 3], [374., 43., 3.], 16., DARK, 0);
        for x in [-148., -94., 94., 148.] {
            self.disc([x, 0., 2.], 17., 2., FRAME, 0);
            self.disc([x, 0., 3.], 8., 2., FRAME, 0);
        }
        self.slab([0., 0., 2.], [19., 2., 2.], 1., MINT, 0);
        self.transform(i, |[x, y, z]| [x, z, y], [0., 34., 34.]);
    }

    pub(super) fn earbuds(&mut self) {
        for s in [-1., 1.] {
            let i = self.vertices.len();
            self.disc([0., 0., -24.], 7., 59., FRAME, 0);
            self.disc([0., 0., -53.], 7.2, 3., GLOW, 0);
            self.wrap([48, 28], FRAME, [0.; 2], |a, v| {
                let r = 19. * (PI * v).sin();
                [r * a.cos(), r * a.sin(), -18. * (PI * v).cos()]
            });
            let j = self.vertices.len();
            self.disc([0.; 3], 12., 5., GLOW, 0);
            self.disc([0., 0., 3.], 10.5, 4., DARK, 0);
            self.transform(j, |[x, y, z]| [x, z, y], [0., 16., 0.]);
            self.transform(
                i,
                |[x, y, z]| [0.96 * x - s * 0.28 * z, y, 0.96 * z + s * 0.28 * x],
                [s * 26., 0., 62.],
            );
        }
    }
}

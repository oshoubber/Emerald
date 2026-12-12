use super::*;

impl Mesh {
    fn screen(&mut self, width: f32, height: f32, offset: V, tilt: f32) {
        let i = self.vertices.len();
        self.slab([0.; 3], [width, height, 10.], 6., FRAME, 0);
        self.slab([0., 0., 5.], [width - 9., height - 11., 1.8], 3., GLOW, 0);
        self.slab(
            [0., 0., 6.],
            [width - 12., height - 14., 1.2],
            2.,
            SCREEN,
            0,
        );
        let (s, c) = tilt.sin_cos();
        self.transform(i, |[x, y, z]| [x, z * c - y * s, y * c + z * s], offset);
    }
    pub(super) fn laptop(&mut self) {
        self.slab([0., 17., 5.], [358., 225., 10.], 10., FRAME, 0);
        self.slab([0., 17., 10.], [353., 222., 2.], 9., GLOW, 0);
        self.slab([0., 17., 12.], [358., 225., 3.], 10., FRAME, 0);
        let i = self.vertices.len();
        self.keyboard(Board::Tkl);
        for v in &mut self.vertices[i..] {
            for j in 0..3 {
                let scale = [0.86, 0.78, 0.31][j];
                v[j] = v[j] * scale + [0., -18., 10.6][j];
                v[j + 3] /= scale;
            }
        }
        self.slab([0., 87., 14.], [128., 69., 1.6], 5., DARK, 0);
        self.slab([0., 87., 14.9], [125., 66., 1.], 4., FRAME, 0);
        self.screen(356., 213., [0., -110., 118.], 0.17);
    }
    pub(super) fn monitor(&mut self) {
        self.slab([0., 0., 4.], [240., 145., 8.], 12., GLOW, 0);
        self.slab([0., 0., 11.], [242., 146., 8.], 12., FRAME, 0);
        self.slab([0., -27., 112.], [49., 38., 200.], 7., FRAME, 0);
        self.slab([0., -7., 201.], [92., 28., 85.], 5., DARK, 0);
        self.screen(498., 287., [0., 9., 203.], 0.04);
    }
    pub(super) fn laptop_stand(&mut self) {
        self.slab([0., 67., 6.], [280., 54., 10.], 9., GLOW, 0);
        self.slab([0., 67., 14.], [282., 55., 9.], 9., FRAME, 0);
        self.slab([0., -74., 59.], [270., 34., 11.], 6., FRAME, 0);
        for x in [-117., 117.] {
            self.slab([x, -77., 33.], [36., 20., 65.], 6., FRAME, 0);
            let i = self.vertices.len();
            self.slab([0.; 3], [38., 186., 9.], 6., FRAME, 0);
            self.slab([0., 0., 5.], [32., 175., 2.], 5., RIB, 0);
            self.slab([0., 86., 9.], [38., 10., 23.], 4., FRAME, 0);
            self.transform(
                i,
                |[x, y, z]| [x, y * 0.96 + z * 0.28, z * 0.96 - y * 0.28],
                [x, 0., 43.],
            );
        }
    }
    pub(super) fn keypad(&mut self) {
        self.slab([-9., 0., 8.], [128., 194., 12.], 25., GLOW, 0);
        self.slab([-9., 0., 16.], [130., 196., 15.], 26., FRAME, 0);
        self.slab([-9., 52., 27.], [122., 79., 15.], 28., DARK, 0);
        for row in 0..4 {
            for col in 0..5 {
                let x = -51. + col as f32 * 21.;
                let y = -75. + row as f32 * 21. + (col as f32 - 2.).abs() * 2.;
                self.slab([x, y, 25.], [19., 19., 5.], 3., GLOW, 0);
                self.slab([x, y, 33.], [18., 18., 11.], 3., KEY, 0);
            }
        }
        self.disc([52., -4., 23.], 24., 14., FRAME, 0);
        self.disc([52., -4., 31.], 16., 4., GLOW, 0);
        self.disc([52., -4., 35.], 14.6, 6., DARK, 0);
        self.disc([52., -4., 39.], 9., 5., FRAME, 0);
    }
    pub(super) fn round_stand(&mut self) {
        self.disc([0., 0., 5.], 63., 9., GLOW, 0);
        self.disc([0., 0., 14.], 64., 12., FRAME, 0);
        self.disc([0., 0., 20.], 60., 2., DARK, 0);
        self.disc([0., -40., 122.], 10., 208., FRAME, 0);
        self.slab([0., -30., 121.], [2., 1., 188.], 0.5, MINT, 0);
        self.slab([0., 1., 224.], [34., 106., 9.], 9., FRAME, 0);
        self.slab([0., 1., 229.], [30., 102., 3.], 8., RIB, 0);
    }
    pub(super) fn cradle(&mut self) {
        self.slab([0., 0., 3.], [68., 87., 6.], 14., GLOW, 0);
        self.slab([0., 0., 11.], [69., 88., 11.], 15., FRAME, 0);
        self.slab([0., -20., 23.], [54., 29., 22.], 8., FRAME, 0);
        let i = self.vertices.len();
        self.slab([0.; 3], [65., 64., 9.], 11., FRAME, 0);
        self.slab([0., 0., 5.], [57., 56., 3.], 9., DARK, 0);
        for x in [-7., 7.] {
            self.disc([x, 0., 7.], 2.3, 4., MINT, 0);
        }
        self.transform(
            i,
            |[x, y, z]| [x, 0.90 * y + 0.436 * z, 0.90 * z - 0.436 * y],
            [0., -8., 40.],
        );
    }
    pub(super) fn pad(&mut self) {
        self.disc([0., 0., 5.], 54., 8., GLOW, 0);
        self.disc([0., 0., 11.], 55., 7., FRAME, 0);
        self.disc([0., 0., 15.], 50., 2., GRID, 0);
        self.disc([0., 0., 16.], 27., 1., MINT, 0);
        self.disc([0., 0., 16.5], 26., 1., DARK, 0);
    }
    pub(super) fn bungee(&mut self) {
        self.disc([0., 0., 5.], 46., 9., GLOW, 0);
        self.disc([0., 0., 14.], 47., 11., FRAME, 0);
        self.disc([0., -8., 27.], 27., 18., FRAME, 0);
        self.patch([26, 56], RIB, 0, [0., 24.], |u, v| {
            let r = 12. - 6. * v;
            [
                r * (TAU * u).cos(),
                -8. - 23. * v + 82. * v * v + r * (TAU * u).sin(),
                35. + 102. * v,
            ]
        });
        self.slab([0., 49., 136.], [23., 20., 13.], 5., FRAME, 0);
        self.slab([0., 49., 143.], [6., 18., 2.], 2., MINT, 0);
    }
    pub(super) fn hub(&mut self) {
        self.slab([0., 0., 4.], [176., 84., 7.], 9., GLOW, 0);
        self.slab([0., 0., 19.], [180., 88., 26.], 10., FRAME, 0);
        for x in [-66., -38., -10., 18.] {
            self.slab([x, 44., 19.], [20., 1., 8.], 0.5, DARK, 0);
            self.slab([x, 45., 19.], [12., 1.2, 1.8], 0.5, MINT, 0);
        }
        self.slab([66., 44., 19.], [5., 1., 4.], 0.5, MINT, 0);
    }
    pub(super) fn tower(&mut self) {
        self.slab([0., 0., 7.], [124., 210., 11.], 9., GLOW, 0);
        self.slab([0., 0., 127.], [130., 216., 232.], 10., FRAME, 0);
        let start = self.vertices.len();
        self.slab([0.; 3], [200., 213., 3.], 6., DARK, 0);
        self.slab([0., 0., 2.], [192., 205., 2.], 4., SIDE_MESH, 0);
        self.transform(start, |[x, y, z]| [z, x, y], [65., 0., 127.]);
        for z in [66., 134., 202.] {
            let start = self.vertices.len();
            self.disc([0.; 3], 30., 2., GLOW, 0);
            self.disc([0., 0., 2.], 27., 3., RIB, 0);
            self.disc([0., 0., 4.], 9., 2., FRAME, 0);
            self.transform(start, |[x, y, z]| [x, z, y], [0., 108., z]);
        }
    }
    pub(super) fn module(&mut self) {
        self.slab([0., 0., 6.], [88., 65., 12.], 12., FRAME, 0);
        self.slab([0., 0., 13.], [87., 64., 3.], 12., GLOW, 0);
        self.slab([0., 0., 19.], [88., 65., 10.], 12., FRAME, 0);
        self.slab([0., 0., 24.], [71., 50., 2.], 8., GRID, 0);
        self.slab([0., 21., 25.], [13., 2., 1.], 1., MINT, 0);
    }
}

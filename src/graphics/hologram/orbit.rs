//! A drag turns the surface towards the pointer in screen coordinates.
//! The preset angles remain independent of this unit quaternion.
use egui::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit([f32; 4]);

impl Default for Orbit {
    fn default() -> Self {
        Self([0., 0., 0., 1.])
    }
}

impl Orbit {
    pub fn drag(&mut self, radians: Vec2) {
        let arc = radians.length();
        if arc < f32::EPSILON {
            return;
        }
        let (s, c) = (0.5 * arc).sin_cos();
        // Front is +Z, screen down is +Y. Pre-multiply so dragging right
        // always moves the front to the right, even after a half turn.
        let a = -radians.y * s / arc;
        let b = radians.x * s / arc;
        let [x, y, z, w] = self.0;
        self.0 = [
            c * x + a * w + b * z,
            c * y + b * w - a * z,
            c * z + a * y - b * x,
            c * w - a * x - b * y,
        ];
        self.normalize();
    }

    pub fn relax(&mut self, dt: f32) {
        if self.0[3] > 0.9999999 {
            *self = Self::default();
            return;
        }
        let keep = (-dt * 9.).exp();
        self.0 = self.0.map(|v| v * keep);
        self.0[3] += 1. - keep;
        self.normalize();
    }

    fn normalize(&mut self) {
        let len = self.0.iter().map(|v| v * v).sum::<f32>().sqrt();
        // Both signs represent the same orientation. Use the shorter return arc.
        let k = len.recip().copysign(self.0[3]);
        self.0 = self.0.map(|v| v * k);
    }

    pub(super) fn turn(self, v: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.0;
        let cross = |[a, b, c]: [f32; 3]| [y * c - z * b, z * a - x * c, x * b - y * a];
        let t = cross(v);
        let u = cross(t);
        std::array::from_fn(|i| v[i] + 2. * (w * t[i] + u[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_follows_the_pointer_from_any_orientation() {
        let mut q = Orbit::default();
        for i in 0..2048 {
            q.drag(Vec2::angled(i as f32 * 0.05) * 0.37);
            let [x, y, z, w] = q.0;
            let front = Orbit([-x, -y, -z, w]).turn([0., 0., 1.]);
            for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let mut r = q;
                r.drag(d * 0.03);
                let [dx, dy, dz] = r.turn(front);
                assert!((Vec2::new(dx, dy) - d * 0.03_f32.sin()).length() < 0.00001);
                assert!((dz - 0.03_f32.cos()).abs() < 0.00001);
            }
        }
        for _ in 0..80 {
            q.relax(1. / 60.);
        }
        assert_eq!(q, Orbit::default());
    }
}

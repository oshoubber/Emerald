//! Display geometry only. LED indices remain in firmware order.
use super::*;
use std::f32::consts::FRAC_PI_2;

/// Use a single physical-pixel pitch for both rows. The second row is
/// wired right to left and inset by one column at each end.
pub(super) fn microphone(center: Pos2, scale: f32, ppp: f32) -> [(Rect, Rect); 10] {
    let unit = scale * ppp;
    let pitch = (5.8 * unit).round().max(2.);
    let width = (3.55 * unit).round().clamp(1., pitch - 1.);
    let height = (11.5 * unit).round().max(2.);
    let gap = (3.1 * unit).round().max(1.);
    let x = (center.x * ppp - (5. * pitch + width) * 0.5).round();
    let y = (center.y * ppp - height - gap * 0.5).round();
    std::array::from_fn(|i| {
        let (column, row) = if i < 6 { (i, 0.) } else { (10 - i, 1.) };
        let min = pos2(x + column as f32 * pitch, y + row * (height + gap)) / ppp;
        let cell = Rect::from_min_size(min, vec2(width, height) / ppp);
        let hit = Rect::from_center_size(cell.center(), vec2(pitch, height + gap) / ppp);
        (cell, hit)
    })
}

/// Distance along a rounded perimeter, starting at bottom center. Mirroring
/// a single quadrant keeps spacing constant on the curves and straight runs.
#[derive(Clone, Copy)]
pub(super) struct Rail {
    rect: Rect,
    radius: f32,
    quadrant: f32,
}

impl Rail {
    pub fn new(rect: Rect, radius: f32) -> Self {
        let radius = radius.min(rect.width().min(rect.height()) * 0.5);
        let quadrant = (rect.width() + rect.height()) * 0.5 + radius * (FRAC_PI_2 - 2.);
        Self {
            rect,
            radius,
            quadrant,
        }
    }

    pub fn point(self, distance: f32) -> Pos2 {
        let q = self.quadrant;
        let d = (distance + 2. * q).rem_euclid(4. * q) - 2. * q;
        let along = d.abs().min(2. * q - d.abs());
        let half = self.rect.size() * 0.5;
        let r = self.radius;
        let flat = half.x - r;
        let (x, y) = if along <= flat {
            (along, half.y)
        } else if along >= flat + r * FRAC_PI_2 {
            (half.x, q - along)
        } else {
            let (sin, cos) = ((along - flat) / r).sin_cos();
            (flat + r * sin, half.y - r + r * cos)
        };
        self.rect.center() + vec2(x.copysign(d), if d.abs() > q { -y } else { y })
    }

    pub fn loop_pitch(self, count: usize) -> f32 {
        4. * self.quadrant / count as f32
    }

    pub fn open_pitch(self, count: usize, above_midpoint: f32) -> f32 {
        2. * (self.quadrant + above_midpoint) / count as f32
    }

    pub fn segment(self, mid: f32, length: f32) -> Vec<Pos2> {
        let a = self.point(mid - length * 0.5);
        let b = self.point(mid + length * 0.5);
        if a.distance(b) >= length - 0.001 {
            // Straight runs need only their end caps, even on a large mat.
            return vec![a, b];
        }
        // A bounded number of vertices even when the user zooms in.
        let steps = (length / (self.radius * 0.13)).ceil().clamp(2., 40.) as usize;
        (0..=steps)
            .map(|i| self.point(mid + length * (i as f32 / steps as f32 - 0.5)))
            .collect()
    }
}

pub(super) fn light_cell(p: &Painter, rect: Rect, ink: C, selected: bool, hover: f32) {
    let pixel = 1. / p.ctx().pixels_per_point();
    let r = rect.width().min(rect.height()) * 0.5;
    let bloom = ink.gamma_multiply(0.20 + hover * 0.20);
    glow(
        p,
        rect.center(),
        rect.width() * 1.15,
        rect.height() * 0.94,
        bloom,
    );
    let accent = if selected {
        ACC
    } else {
        mix(c(0x081319), WHITE, hover)
    };
    let edge = if selected {
        (r * 0.35).max(pixel)
    } else {
        pixel
    };
    p.rect_filled(rect.expand(edge), r + edge, accent);
    p.rect_filled(rect, r, mix(ink, WHITE, hover * 0.28));
    if r >= 3. * pixel {
        let inset = rect.shrink(r * 0.32);
        p.rect_filled(inset, r * 0.68, WHITE.gamma_multiply(0.12));
    }
}

pub(super) fn strip(p: &Painter, path: Vec<Pos2>, width: f32, ink: C, selected: bool, hover: f32) {
    let pixel = 1. / p.ctx().pixels_per_point();
    let r = width * 0.5;
    let rim = if selected {
        ACC
    } else {
        mix(c(0x081319), WHITE, hover)
    };
    let face = mix(ink, WHITE, hover * 0.26);
    let edge = r + (width * 0.16).max(0.78 * pixel);
    let aa = (pixel * 0.5).min(0.42 * r);
    // A swept cross-section with a continuous feather and rounded caps.
    // The halo fades to transparent without stacking circles at the joins.
    let layers = [
        (0., mix(face, WHITE, 0.08)),
        (r - aa, face),
        (r + aa, rim),
        (edge.max(r + aa), rim),
        (edge + aa, ink.gamma_multiply(0.22 + hover * 0.18)),
        (edge + r * 1.25, C::TRANSPARENT),
    ];
    let mut mesh = Mesh::default();
    let n = layers.len() as u32;
    let steps = (r / pixel).ceil().clamp(5., 16.) as usize;
    let count = 2 * (path.len() + steps - 1);
    mesh.vertices.reserve(count * n as usize);
    mesh.indices.reserve(count * (n as usize - 1) * 6);
    let mut spoke = |pt: Pos2, dir: Vec2| {
        let base = mesh.vertices.len() as u32;
        for (radius, color) in layers {
            mesh.colored_vertex(pt + dir * radius, color);
        }
        let next = (base + n) % (count as u32 * n);
        for i in 0..n - 1 {
            mesh.add_triangle(base + i, base + i + 1, next + i);
            mesh.add_triangle(next + i, base + i + 1, next + i + 1);
        }
    };
    for reverse in [false, true] {
        let sample = |i: usize| path[if reverse { path.len() - 1 - i } else { i }];
        for i in 0..path.len() {
            let tangent =
                (sample((i + 1).min(path.len() - 1)) - sample(i.saturating_sub(1))).normalized();
            let normal = vec2(-tangent.y, tangent.x);
            spoke(sample(i), normal);
            if i == path.len() - 1 {
                for j in 1..steps {
                    let (sin, cos) = (std::f32::consts::PI * j as f32 / steps as f32).sin_cos();
                    spoke(sample(i), normal * cos + tangent * sin);
                }
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn microphone_cells_are_aligned_at_fractional_scales() {
        for ppp in [1., 1.25, 1.5, 1.75, 2.] {
            for s in [0.6, 0.94, 1.2, 3.67, 6.3] {
                let cells = microphone(pos2(123.72, 96.15), s, ppp);
                for (i, (cell, hit)) in cells.iter().enumerate() {
                    for n in [cell.left(), cell.right(), cell.top(), cell.bottom()] {
                        assert!((n * ppp - (n * ppp).round()).abs() < 0.001);
                    }
                    assert!((cell.size() - cells[0].0.size()).length() < 0.001);
                    assert!((cell.top() - cells[if i < 6 { 0 } else { 6 }].0.top()).abs() < 0.001);
                    assert!(hit.contains(cell.center()));
                    assert_eq!(
                        cells
                            .iter()
                            .filter(|(_, b)| b.contains(cell.center()))
                            .count(),
                        1
                    );
                    if i >= 6 {
                        assert!((cell.center().x - cells[10 - i].0.center().x).abs() < 0.001);
                    }
                }
            }
        }
    }
    #[test]
    fn straight_strips_and_corner_strips_preserve_their_length() {
        let rail = Rail::new(Rect::from_center_size(Pos2::ZERO, vec2(220., 240.)), 10.);
        assert_eq!(rail.segment(0., 40.).len(), 2);
        for mid in [0., 100., 108., 115., 200., 330., -108.] {
            let path = rail.segment(mid, 40.);
            let measured: f32 = path.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
            assert!((measured - 40.).abs() < 0.03);
        }
    }
    #[test]
    fn paths_are_mirrored_and_uniform_through_corners() {
        for (w, h, r) in [(52., 98., 26.), (223., 237., 12.), (79., 22., 6.)] {
            let rail = Rail::new(Rect::from_center_size(Pos2::ZERO, vec2(w, h)), r);
            for n in 0..1000 {
                let t = n as f32 * rail.loop_pitch(1000);
                let a = rail.point(t);
                let b = rail.point(-t);
                assert!((a.x + b.x).abs() < 0.001 && (a.y - b.y).abs() < 0.001);
                assert!((a.distance(rail.point(t + 0.25)) - 0.25).abs() < 0.001);
            }
        }
    }
}

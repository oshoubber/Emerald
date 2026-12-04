use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Draws the charging dock or the original three-port headset stand as a scalable outline.
pub fn dock(p: &Painter, center: Pos2, size: f32, ink: Color32, stand: bool) {
    if !size.is_finite() || size <= 0.0 {
        return;
    }
    let icon = DockIcon {
        painter: p,
        origin: center - vec2(size, size) * 0.5,
        scale: size / 24.0,
        stroke: Stroke::new((size / 39.0).max(1.3).min(size * 0.12), ink),
    };
    if stand {
        base_station(&icon);
    } else {
        mouse_dock(&icon);
    }
}

const INTERIOR: Color32 = Color32::from_rgb(7, 17, 14);

struct DockIcon<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    stroke: Stroke,
}

impl DockIcon<'_> {
    fn point(&self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    fn line(&self, points: Vec<Pos2>, stroke: Stroke) {
        self.painter.add(Shape::line(
            points.into_iter().map(|point| self.point(point)).collect(),
            stroke,
        ));
    }

    fn body(&self, points: Vec<Pos2>) {
        self.painter.add(Shape::convex_polygon(
            points.into_iter().map(|point| self.point(point)).collect(),
            INTERIOR,
            self.stroke,
        ));
    }
}

fn curve(points: &mut Vec<Pos2>, first: Pos2, second: Pos2, end: Pos2) {
    let start = points[points.len() - 1];
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        let left = start.lerp(first, t).lerp(first.lerp(second, t), t);
        let right = first.lerp(second, t).lerp(second.lerp(end, t), t);
        points.push(left.lerp(right, t));
    }
}

// The front/upper view shows the flared base, its light strip and the raised charging face.
fn mouse_dock(icon: &DockIcon<'_>) {
    let mut body = vec![pos2(8.1, 6.5)];
    curve(&mut body, pos2(9.0, 4.5), pos2(10.6, 3.6), pos2(12.0, 3.6));
    curve(&mut body, pos2(13.4, 3.6), pos2(15.0, 4.5), pos2(15.9, 6.5));
    body.push(pos2(20.2, 15.3));
    curve(
        &mut body,
        pos2(21.0, 17.0),
        pos2(21.2, 18.6),
        pos2(20.1, 19.5),
    );
    curve(
        &mut body,
        pos2(17.7, 21.7),
        pos2(6.3, 21.7),
        pos2(3.9, 19.5),
    );
    curve(&mut body, pos2(2.8, 18.6), pos2(3.0, 17.0), pos2(3.8, 15.3));
    icon.body(body);

    let mut seam = vec![pos2(3.4, 16.7)];
    curve(
        &mut seam,
        pos2(5.1, 19.4),
        pos2(18.9, 19.4),
        pos2(20.6, 16.7),
    );
    icon.line(seam, icon.stroke);

    icon.painter.add(Shape::ellipse_stroke(
        icon.point(pos2(12.0, 9.3)),
        vec2(3.2, 2.75) * icon.scale,
        icon.stroke,
    ));
}

// Vector strokes from assets/headset-stand.svg, in its original viewBox.
// Tessellate at display scale so the large icon never samples a blurred mipmap.
fn base_station(icon: &DockIcon<'_>) {
    let p = icon.painter;
    let ink = icon.stroke.color;
    let unit = 24. * icon.scale / 32.;
    let pixel = 1. / p.ctx().pixels_per_point();
    let stroke = ((1.6 * unit / pixel).round() * pixel).max(pixel);
    let half = stroke * 0.5;
    // Align both sides of the post and the upper hub edge to physical pixels.
    let snap = |n: f32| ((n - half) / pixel).round() * pixel + half;
    let mid = snap(icon.origin.x + 16. * unit);
    let hub = snap(icon.origin.y + 23. * unit);
    let pt = |x: f32, y: f32| pos2(mid + (x - 24.) * unit, hub + (y - 39.) * unit);
    let pen = Stroke::new(stroke, ink);
    p.line_segment([pt(24., 20.), pt(24., 39.)], pen);
    let arc = [
        pt(15., 22.25),
        pt(15., 19.25),
        pt(33., 19.25),
        pt(33., 22.25),
    ];
    p.add(egui::epaint::CubicBezierShape::from_points_stroke(
        arc,
        false,
        Color32::TRANSPARENT,
        pen,
    ));
    for tip in [arc[0], arc[3]] {
        p.circle_filled(tip, half, ink);
    }
    p.rect_stroke(
        Rect::from_min_max(pt(12., 39.), pt(36., 44.5)),
        2. * unit,
        pen,
        egui::StrokeKind::Middle,
    );
    let port = (1.15 * unit).max(pixel);
    for x in [17.75, 24., 30.25] {
        p.rect_filled(
            Rect::from_center_size(pt(x, 41.75), vec2(2.5 * unit + port, port)),
            port / 2.,
            ink,
        );
    }
}

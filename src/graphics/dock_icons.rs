use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};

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
}

const DOCK_RADIUS: f32 = 5.8;
const DOCK_HALF_STRAIGHT: f32 = 5.0;

// Intersect a ray with the capsule so Studio zones follow the same outline.
pub(crate) fn dock_face(angle: f32) -> Pos2 {
    let (sin, cos) = angle.sin_cos();
    let distance = if DOCK_RADIUS * sin.abs() <= DOCK_HALF_STRAIGHT * cos.abs() {
        DOCK_RADIUS / cos.abs()
    } else {
        DOCK_HALF_STRAIGHT * sin.abs()
            + (DOCK_RADIUS.powi(2) - (DOCK_HALF_STRAIGHT * cos).powi(2)).sqrt()
    };
    pos2(12.0 + distance * cos, 12.0 + distance * sin)
}

fn mouse_dock(icon: &DockIcon<'_>) {
    let center = icon.point(pos2(12., 12.));
    let radius = DOCK_RADIUS * icon.scale;
    let pixel = 1. / icon.painter.ctx().pixels_per_point();
    let outline = Stroke::new(icon.scale.max(pixel), icon.stroke.color);
    let ring = Stroke::new((0.84 * icon.scale).max(pixel), icon.stroke.color);
    let face = Rect::from_center_size(
        center,
        vec2(2. * radius, 2. * (DOCK_HALF_STRAIGHT * icon.scale + radius)),
    );
    icon.painter
        .rect(face, radius, INTERIOR, outline, egui::StrokeKind::Middle);
    let badge = center - vec2(0., DOCK_HALF_STRAIGHT * icon.scale);
    icon.painter.circle_stroke(badge, 3.25 * icon.scale, ring);

    let mut bolt = egui::Mesh::default();
    for point in [
        pos2(14.6, 6.1),
        pos2(8.4, 11.6),
        pos2(11.4, 11.6),
        pos2(9.4, 15.5),
        pos2(15.6, 10.0),
        pos2(12.6, 10.0),
    ] {
        bolt.colored_vertex(
            badge + (point - pos2(12., 10.8)) * (0.43 * icon.scale),
            icon.stroke.color,
        );
    }
    bolt.indices.extend([0, 1, 2, 0, 2, 5, 5, 2, 3, 5, 3, 4]);
    icon.painter.add(bolt);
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

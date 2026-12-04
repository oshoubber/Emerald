//! Soft, slowly drifting points beneath a device, inspired by Aceternity Sparkles.
use super::palette::*;
use egui::{Color32, Mesh, Painter, Pos2, Shape, vec2};
use std::sync::LazyLock;

struct Point {
    x: f32,
    y: f32,
    angle: f32,
    speed: f32,
    size: f32,
    ink: Color32,
}
const COUNT: usize = 192;
pub const WIDTH: f32 = 464.;
static POINTS: LazyLock<[Point; COUNT]> = LazyLock::new(|| {
    // Fixed seed preserves the pattern on device switches and when motion stops.
    let mut seed = 729139u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    std::array::from_fn(|i| Point {
        x: 2. * next() - 1.,
        y: 2. * next() - 1.,
        angle: next() * std::f32::consts::TAU,
        speed: 0.9 + 1.7 * next(),
        size: 1.05 + 1.52 * next(),
        ink: [MINT, ICE, ACC, WHITE, TEAL, MINT][i % 6],
    })
});

pub fn draw(p: &Painter, line: Pos2, scale: f32, time: f32) {
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(COUNT * 7);
    mesh.reserve_triangles(COUNT * 6);
    // Superimpose a fine teal rule and a shorter ice-blue glint over soft falloff.
    // Snap the center to a physical pixel to keep the hairline crisp at any DPI.
    let pixel = 1. / p.ctx().pixels_per_point();
    let line = egui::pos2(line.x, (line.y / pixel).floor() * pixel + pixel * 0.5);
    for (width, top, bottom, ink, power) in [
        (WIDTH * 0.5, 10., 20., TEAL, 0.14),
        (103., 9., 23., ICE, 0.24),
        (WIDTH * 0.5, 1., 1., TEAL, 0.90),
        (92., 0.94, 0.94, ICE, 0.98),
    ] {
        let start = mesh.vertices.len() as u32;
        for (column, light) in [(-1., 0.), (-0.5, 0.55), (0., 1.), (0.5, 0.55), (1., 0.)] {
            let pt = line + vec2(column * width * scale, 0.);
            mesh.colored_vertex(
                pt - vec2(0., (top * scale).max(pixel)),
                Color32::TRANSPARENT,
            );
            mesh.colored_vertex(pt, ink.gamma_multiply(power * light));
            mesh.colored_vertex(
                pt + vec2(0., (bottom * scale).max(pixel)),
                Color32::TRANSPARENT,
            );
        }
        for c in 0..4 {
            for y in 0..2 {
                let i = start + 3 * c + y;
                mesh.add_triangle(i, i + 1, i + 3);
                mesh.add_triangle(i + 3, i + 1, i + 4);
            }
        }
    }
    for point in POINTS.iter() {
        let phase = point.angle + time * point.speed;
        let (dx, dy) = (phase * 0.24).sin_cos();
        let x = point.x + dx * 0.038;
        let y = (point.y + 1.) * 0.5 + dy * 0.06;
        let fade = ((1. - x * x - y * y) * 2.).clamp(0., 1.) * (y * 40.).clamp(0., 1.);
        let pulse = 0.60 + 0.40 * phase.sin();
        if fade * pulse < 0.025 {
            continue;
        }
        let pt = line + vec2(x * 223., 3. + y * 100.) * scale;
        let r = (point.size * scale * (0.84 + 0.16 * pulse)).max(0.95);
        let mut light = |w: f32, h: f32, ink: Color32| {
            let i = mesh.vertices.len() as u32;
            mesh.colored_vertex(pt, ink);
            for delta in [vec2(-w, 0.), vec2(0., -h), vec2(w, 0.), vec2(0., h)] {
                mesh.colored_vertex(pt + delta, Color32::TRANSPARENT);
            }
            for n in 0..4 {
                mesh.add_triangle(i, i + 1 + n, i + 1 + (n + 1) % 4);
            }
        };
        if point.size > 2.40 {
            // A few points catch the light as their opacity peaks.
            let flash = fade * pulse.powi(4);
            let tint = point.ink.gamma_multiply(flash * 0.7);
            light(r * 3., r * 3., point.ink.gamma_multiply(flash * 0.17));
            light(r * 2.3, r * 0.38, tint);
            light(r * 0.38, r * 2.3, tint);
        }
        light(r, r, point.ink.gamma_multiply(fade * pulse));
    }
    p.add(Shape::mesh(mesh));
}

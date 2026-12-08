use std::cell::{Cell, RefCell};

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

const KEYBOARD_SIZE: Vec2 = vec2(620.0, 218.0);
const KEY_LABEL: Color32 = rgb(211, 231, 219);
const SHIFT_LABEL: Color32 = rgb(156, 186, 168);

/// Draws the ANSI BlackWidow Elite with row-major hardware colors and reports the LED under the pointer.
fn draw_keys(
    painter: &Painter,
    rect: Rect,
    colors: &[[u8; 3]],
    pointer: Option<Pos2>,
) -> Option<(usize, String)> {
    draw_keyboard(painter, rect, pointer, |index, _| {
        colors
            .get(index)
            .map_or(Color32::BLACK, |&[r, g, b]| rgb(r, g, b))
    })
}

/// Applies a pointer trajectory to every LED hit box it crosses, then paints the updated keyboard.
pub fn paint_keys(
    painter: &Painter,
    rect: Rect,
    colors: &mut [[u8; 3]],
    pointer: Option<Pos2>,
    stroke: &[Pos2],
    color: [u8; 3],
) -> (Option<(usize, String)>, bool) {
    if stroke.is_empty() {
        return (draw_keys(painter, rect, colors, pointer), false);
    }

    let colors = RefCell::new(colors);
    let touched = Cell::new(false);
    let hovered = draw_keyboard(painter, rect, pointer, |index, bounds| {
        let mut colors = colors.borrow_mut();
        let Some(key) = colors.get_mut(index) else {
            return Color32::BLACK;
        };
        if bounds.is_positive() && stroke_hits(bounds, stroke) {
            *key = color;
            touched.set(true);
        }
        rgb(key[0], key[1], key[2])
    });
    (hovered, touched.get())
}

fn draw_keyboard(
    painter: &Painter,
    rect: Rect,
    pointer: Option<Pos2>,
    key_color: impl Fn(usize, Rect) -> Color32,
) -> Option<(usize, String)> {
    let painter = painter.with_clip_rect(rect);
    let art = KeyPainter::fit(&painter, rect, pointer, &key_color)?;
    let base = box_at(13.0, 15.0, 592.0, 185.0);
    art.fill(base, 10.0, rgb(7, 17, 14));
    art.frame(base, 10.0, 1.05, rgb(66, 100, 84));
    for tile in tiles() {
        paint_tile(&art, tile);
    }
    art.hovered.into_inner()
}

fn stroke_hits(bounds: Rect, stroke: &[Pos2]) -> bool {
    stroke.first().is_some_and(|point| bounds.contains(*point))
        || stroke
            .windows(2)
            .any(|points| segment_hits(bounds, points[0], points[1]))
}

fn segment_hits(bounds: Rect, from: Pos2, to: Pos2) -> bool {
    if !from.is_finite() || !to.is_finite() {
        return false;
    }
    // Intersect the segment's parameter interval with the two axis-aligned slabs.
    let mut enter = 0.0_f32;
    let mut exit = 1.0_f32;
    for (start, end, min, max) in [
        (from.x, to.x, bounds.min.x, bounds.max.x),
        (from.y, to.y, bounds.min.y, bounds.max.y),
    ] {
        let delta = end - start;
        if delta == 0.0 {
            if start < min || start > max {
                return false;
            }
        } else {
            let first = (min - start) / delta;
            let last = (max - start) / delta;
            enter = enter.max(first.min(last));
            exit = exit.min(first.max(last));
        }
    }
    enter <= exit
}

struct KeyPainter<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    key_color: &'a dyn Fn(usize, Rect) -> Color32,
    pointer: Option<Pos2>,
    hovered: RefCell<Option<(usize, String)>>,
}

impl<'a> KeyPainter<'a> {
    fn fit(
        painter: &'a Painter,
        rect: Rect,
        pointer: Option<Pos2>,
        key_color: &'a dyn Fn(usize, Rect) -> Color32,
    ) -> Option<Self> {
        let scale = (rect.width() / KEYBOARD_SIZE.x).min(rect.height() / KEYBOARD_SIZE.y);
        (scale > 0.0 && scale.is_finite()).then(|| Self {
            painter,
            origin: rect.center() - KEYBOARD_SIZE * scale * 0.5,
            scale,
            key_color,
            pointer: pointer.filter(|point| painter.clip_rect().contains(*point)),
            hovered: RefCell::new(None),
        })
    }

    fn key_tile(&self, bounds: Rect, radius: f32, index: usize) {
        let light = (self.key_color)(
            index,
            self.bounds(bounds).intersect(self.painter.clip_rect()),
        );
        let intensity = f32::from(light.r().max(light.g()).max(light.b())) / 255.0;
        let fill = blend(rgb(16, 28, 22), light, intensity * 0.29);
        let stroke = blend(rgb(52, 73, 63), light, intensity * 0.92);
        self.painter.rect(
            self.bounds(bounds),
            (radius * self.scale).round() as u8,
            fill,
            Stroke::new(0.9 * self.scale, stroke),
            StrokeKind::Inside,
        );
    }

    fn key_hover(&self, bounds: Rect, radius: f32, index: usize, label: &str) {
        let hovered = self
            .pointer
            .is_some_and(|point| self.bounds(bounds).contains(point));
        let context = self.painter.ctx();
        let id = self
            .painter
            .layer_id()
            .id
            .with(("blackwidow-elite-hover", index));
        let opacity = context.animate_bool_with_easing(id, hovered, |t| t * t * (3.0 - 2.0 * t));
        if opacity > 0.0 {
            let alpha = (opacity * 255.0) as u8;
            self.frame(bounds, radius, 1.5, rgba(202, 255, 228, alpha));
        }
        if hovered {
            *self.hovered.borrow_mut() = Some((index, key_name(index, label)));
        }
    }

    fn point(&self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    fn bounds(&self, rect: Rect) -> Rect {
        Rect::from_min_max(self.point(rect.min), self.point(rect.max))
    }

    fn fill(&self, rect: Rect, radius: f32, color: Color32) {
        self.painter.rect_filled(
            self.bounds(rect),
            (radius * self.scale).round() as u8,
            color,
        );
    }

    fn frame(&self, rect: Rect, radius: f32, width: f32, color: Color32) {
        self.painter.rect_stroke(
            self.bounds(rect),
            (radius * self.scale).round() as u8,
            Stroke::new(width * self.scale, color),
            StrokeKind::Inside,
        );
    }

    fn legend(&self, center: Pos2, label: &str, size: f32, color: Color32) {
        self.painter.text(
            self.point(center),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace((size * self.scale).max(2.5)),
            color,
        );
    }

    fn paired_legend(&self, center: Pos2, primary: &str, shifted: &str) {
        let center = self.point(center);
        let pixels = self.painter.ctx().pixels_per_point();
        let gap = (1.2 * self.scale * pixels).ceil() / pixels;
        let layout = |text: &str, size: f32, color| {
            self.painter.layout_no_wrap(
                text.to_owned(),
                FontId::monospace((size * self.scale).max(2.5)),
                color,
            )
        };
        let upper = layout(shifted, 6.3, SHIFT_LABEL);
        let lower = layout(primary, 8.3, KEY_LABEL);
        // Center the actual ink so descenders and unusually tall symbols clear each other.
        let mut top =
            center.y - (upper.mesh_bounds.height() + lower.mesh_bounds.height() + gap) * 0.5;
        for (galley, color) in [(upper, SHIFT_LABEL), (lower, KEY_LABEL)] {
            let ink = galley.mesh_bounds;
            let x = ((center.x - ink.center().x) * pixels).round() / pixels;
            let y = ((top - ink.top()) * pixels).round() / pixels;
            self.painter.galley(pos2(x, y), galley, color);
            top = y + ink.bottom() + gap;
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let component = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    rgb(
        component(a.r(), b.r()),
        component(a.g(), b.g()),
        component(a.b(), b.b()),
    )
}

fn box_at(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(width, height))
}

const KEY_STEP: f32 = 25.2;

pub struct Tile {
    pub index: usize,
    pub housing: Rect,
    pub label: &'static str,
    shifted: &'static str,
    radius: f32,
}

/// Shared physical layout for painting, remapping, and Studio selection.
pub fn tiles() -> &'static [Tile] {
    static LAYOUT: std::sync::OnceLock<Vec<Tile>> = std::sync::OnceLock::new();
    LAYOUT.get_or_init(|| {
        let mut out = Vec::new();
        keyboard(&mut out);
        out
    })
}

fn key(
    art: &mut Vec<Tile>,
    x: f32,
    y: f32,
    height: f32,
    col: usize,
    spec: (&'static str, &'static str, f32),
) {
    let (label, shifted, width) = spec;
    let index = y.round().max(0.0) as usize * 22 + col;
    let x = 24.0 + x * KEY_STEP;
    let y = 29.0 + y * KEY_STEP;
    let width = width * KEY_STEP - 2.5;
    let height = height * KEY_STEP - 2.9;
    let housing = box_at(x, y, width, height);
    art.push(Tile {
        index,
        housing,
        label,
        shifted,
        radius: 3.2,
    });
}

fn paint_tile(art: &KeyPainter<'_>, tile: &Tile) {
    let Tile {
        index,
        housing,
        label,
        shifted,
        radius,
    } = *tile;
    art.key_tile(housing, radius, index);
    let label_position = housing.center();
    let size = if label.chars().count() > 3 {
        7.0
    } else if label.chars().count() > 1 {
        7.6
    } else {
        9.3
    };
    if (18..=21).contains(&index) {
        art.legend(
            label_position,
            label,
            if index == 21 { 7.0 } else { 7.1 },
            KEY_LABEL,
        );
    } else if shifted.is_empty() {
        art.legend(label_position, label, size, KEY_LABEL);
    } else {
        art.paired_legend(label_position, label, shifted);
    }
    art.key_hover(housing, radius, index, label);
}

fn keys(
    art: &mut Vec<Tile>,
    mut x: f32,
    y: f32,
    height: f32,
    column: usize,
    row: &[(&'static str, &'static str, f32)],
) {
    for (offset, &spec) in row.iter().enumerate() {
        key(art, x, y, height, column + offset, spec);
        x += spec.2;
    }
}

pub fn key_name(index: usize, label: &str) -> String {
    const NAMES: &[(usize, &str)] = &[
        (1, "Escape"),
        (15, "Print Screen"),
        (16, "Scroll Lock"),
        (17, "Pause / Break"),
        (18, "Previous Track"),
        (19, "Play / Pause"),
        (20, "Next Track"),
        (21, "Mute / Volume Dial"),
        (37, "Insert"),
        (39, "Page Up"),
        (40, "Num Lock"),
        (59, "Delete"),
        (61, "Page Down"),
        (67, "Caps Lock"),
        (89, "Left Shift"),
        (102, "Right Shift"),
        (104, "Up Arrow"),
        (109, "Numpad Enter"),
        (111, "Left Ctrl"),
        (112, "Left Windows"),
        (113, "Left Alt"),
        (116, "Space"),
        (120, "Right Alt"),
        (121, "Badge Light"),
        (122, "Fn"),
        (123, "Menu"),
        (124, "Right Ctrl"),
        (125, "Left Arrow"),
        (126, "Down Arrow"),
        (127, "Right Arrow"),
    ];
    if let Some((_, name)) = NAMES.iter().find(|(mapped, _)| *mapped == index) {
        return (*name).to_owned();
    }
    if index / 22 > 0 && index % 22 >= 18 {
        return format!("Numpad {label}");
    }
    label.to_owned()
}

fn keyboard(art: &mut Vec<Tile>) {
    // The hardware has gaps within multiple rows. See OpenRGB's 0228 overlay
    // in RazerDevices.cpp applied to the full ANSI KeyboardLayoutManager map.
    for (index, label) in [
        "Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    ]
    .iter()
    .enumerate()
    {
        let position = match index {
            0 => 0.0,
            1..=4 => index as f32 + 0.86,
            5..=8 => index as f32 + 1.32,
            _ => index as f32 + 1.75,
        };
        let col = if index == 0 { 1 } else { index + 2 };
        key(art, position, -0.03, 0.81, col, (label, "", 1.0));
    }
    keys(
        art,
        15.42,
        -0.03,
        0.81,
        15,
        &[("Prt", "", 1.0), ("Scr", "", 1.0), ("Pse", "", 1.0)],
    );

    keys(
        art,
        0.0,
        1.12,
        1.0,
        1,
        &[
            ("`", "~", 1.0),
            ("1", "!", 1.0),
            ("2", "@", 1.0),
            ("3", "#", 1.0),
            ("4", "$", 1.0),
            ("5", "%", 1.0),
            ("6", "^", 1.0),
            ("7", "&", 1.0),
            ("8", "*", 1.0),
            ("9", "(", 1.0),
            ("0", ")", 1.0),
            ("-", "_", 1.0),
            ("=", "+", 1.0),
            ("Backspace", "", 2.0),
        ],
    );
    keys(
        art,
        0.0,
        2.12,
        1.0,
        1,
        &[
            ("Tab", "", 1.5),
            ("Q", "", 1.0),
            ("W", "", 1.0),
            ("E", "", 1.0),
            ("R", "", 1.0),
            ("T", "", 1.0),
            ("Y", "", 1.0),
            ("U", "", 1.0),
            ("I", "", 1.0),
            ("O", "", 1.0),
            ("P", "", 1.0),
            ("[", "{", 1.0),
            ("]", "}", 1.0),
            ("\\", "|", 1.5),
        ],
    );
    keys(
        art,
        0.0,
        3.12,
        1.0,
        1,
        &[
            ("Caps", "", 1.75),
            ("A", "", 1.0),
            ("S", "", 1.0),
            ("D", "", 1.0),
            ("F", "", 1.0),
            ("G", "", 1.0),
            ("H", "", 1.0),
            ("J", "", 1.0),
            ("K", "", 1.0),
            ("L", "", 1.0),
            (";", ":", 1.0),
            ("'", "\"", 1.0),
        ],
    );
    key(art, 12.75, 3.12, 1.0, 14, ("Enter", "", 2.25));
    key(art, 0.0, 4.12, 1.0, 1, ("Shift", "", 2.25));
    keys(
        art,
        2.25,
        4.12,
        1.0,
        3,
        &[
            ("Z", "", 1.0),
            ("X", "", 1.0),
            ("C", "", 1.0),
            ("V", "", 1.0),
            ("B", "", 1.0),
            ("N", "", 1.0),
            ("M", "", 1.0),
            (",", "<", 1.0),
            (".", ">", 1.0),
            ("/", "?", 1.0),
        ],
    );
    key(art, 12.25, 4.12, 1.0, 14, ("Shift", "", 2.75));
    keys(
        art,
        0.0,
        5.12,
        1.0,
        1,
        &[("Ctrl", "", 1.25), ("Win", "", 1.25), ("Alt", "", 1.25)],
    );
    key(art, 3.75, 5.12, 1.0, 6, ("", "", 6.25));
    key(art, 10.0, 5.12, 1.0, 10, ("Alt", "", 1.25));
    keys(
        art,
        11.25,
        5.12,
        1.0,
        12,
        &[("Fn", "", 1.25), ("Menu", "", 1.25), ("Ctrl", "", 1.25)],
    );

    keys(
        art,
        15.42,
        1.12,
        1.0,
        15,
        &[("Ins", "", 1.0), ("Home", "", 1.0), ("PgUp", "", 1.0)],
    );
    keys(
        art,
        15.42,
        2.12,
        1.0,
        15,
        &[("Del", "", 1.0), ("End", "", 1.0), ("PgDn", "", 1.0)],
    );
    key(art, 16.42, 4.12, 1.0, 16, ("↑", "", 1.0));
    keys(
        art,
        15.42,
        5.12,
        1.0,
        15,
        &[("←", "", 1.0), ("↓", "", 1.0), ("→", "", 1.0)],
    );

    keys(
        art,
        18.86,
        1.12,
        1.0,
        18,
        &[
            ("Num", "", 1.0),
            ("/", "", 1.0),
            ("*", "", 1.0),
            ("-", "", 1.0),
        ],
    );
    keys(
        art,
        18.86,
        2.12,
        1.0,
        18,
        &[("7", "", 1.0), ("8", "", 1.0), ("9", "", 1.0)],
    );
    keys(
        art,
        18.86,
        3.12,
        1.0,
        18,
        &[("4", "", 1.0), ("5", "", 1.0), ("6", "", 1.0)],
    );
    keys(
        art,
        18.86,
        4.12,
        1.0,
        18,
        &[("1", "", 1.0), ("2", "", 1.0), ("3", "", 1.0)],
    );
    keys(art, 18.86, 5.12, 1.0, 19, &[("0", "", 2.0), (".", "", 1.0)]);
    key(art, 21.86, 2.12, 2.0, 21, ("+", "", 1.0));
    key(art, 21.86, 4.12, 2.0, 21, ("Ent", "", 1.0));

    for (index, symbol) in ["◀", "Ⅱ", "▶"].iter().enumerate() {
        let center = pos2(520.0 + 19.0 * index as f32, 36.5);
        let bounds = Rect::from_center_size(center, Vec2::splat(15.0));
        art.push(Tile {
            index: 18 + index,
            housing: bounds,
            label: symbol,
            shifted: "",
            radius: 4.0,
        });
    }
    let dial = pos2(583.5, 36.5);
    let dial_bounds = Rect::from_center_size(dial, Vec2::splat(24.5));
    art.push(Tile {
        index: 21,
        housing: dial_bounds,
        label: "Mute",
        shifted: "",
        radius: 5.0,
    });
    let badge_bounds = box_at(307.8, 187.5, 13.3, 4.0).expand(1.6);
    art.push(Tile {
        index: 121,
        housing: badge_bounds,
        label: "",
        shifted: "",
        radius: 3.5,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_legends_have_clear_pixel_spacing_at_every_window_and_display_scale() {
        for scale in [0.55, 0.7, 1.0, 1.4, 2.0] {
            for pixels in [1.0, 1.25, 1.5, 2.0, 2.5] {
                let context = egui::Context::default();
                let rect = Rect::from_min_size(pos2(0.37, 0.62), KEYBOARD_SIZE * scale);
                let mut input = egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(pixels);
                let frame = context.run(input, |context| {
                    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("keys"));
                    let painter = context.layer_painter(layer);
                    draw_keys(&painter, rect, &[], None);
                });
                let mut tile = Rect::NOTHING;
                let mut shifted = None;
                let mut checked = 0;
                let mut checked_nine = false;
                for shape in frame.shapes {
                    match shape.shape {
                        egui::Shape::Rect(shape) => tile = shape.rect,
                        egui::Shape::Text(shape) if shape.fallback_color == SHIFT_LABEL => {
                            shifted = Some(shape);
                        }
                        egui::Shape::Text(shape) => {
                            if let Some(symbol) = shifted.take() {
                                let upper = symbol.visual_bounding_rect();
                                let lower = shape.visual_bounding_rect();
                                assert!(upper.bottom() + pixels.recip() - 0.001 <= lower.top());
                                assert!(
                                    tile.contains_rect(upper) && tile.contains_rect(lower),
                                    "{} and {} overflow at {scale} scale and {pixels} DPI in {tile:?}: {upper:?} {lower:?}",
                                    symbol.galley.text(),
                                    shape.galley.text()
                                );
                                checked += 1;
                                checked_nine |=
                                    symbol.galley.text() == "(" && shape.galley.text() == "9";
                            }
                        }
                        _ => {}
                    }
                }
                assert_eq!(checked, 21);
                assert!(checked_nine);
            }
        }
    }

    #[test]
    fn paints_every_key_crossed_between_pointer_samples() {
        let context = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, KEYBOARD_SIZE);
        let input = egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        let _ = context.run(input, |context| {
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("keyboard"));
            let painter = context.layer_painter(layer);
            let mut colors = [[0; 3]; 132];
            let brush = [15, 220, 145];
            let a = pos2(80.0, 117.0);
            let d = pos2(130.0, 117.0);
            let w = pos2(99.0, 92.0);

            let (hovered, touched) =
                paint_keys(&painter, rect, &mut colors, Some(d), &[a, d], brush);
            assert_eq!(hovered, Some((70, "D".to_owned())));
            assert!(touched);
            let painted: Vec<_> = colors
                .iter()
                .enumerate()
                .filter_map(|(index, color)| (*color == brush).then_some(index))
                .collect();
            assert_eq!(painted, [68, 69, 70]); // A, S, D

            let (hovered, touched) = paint_keys(&painter, rect, &mut colors, Some(w), &[w], brush);
            assert_eq!(hovered, Some((47, "W".to_owned())));
            assert!(touched);
            assert_eq!(colors[47], brush);

            let start = pos2(80.0, 106.0);
            let end = pos2(130.0, 106.0);
            let (hovered, touched) = paint_keys(
                &painter,
                rect,
                &mut colors,
                Some(end),
                &[start, end],
                [0; 3],
            );
            assert_eq!(hovered, None);
            assert!(!touched);
            assert_eq!(&colors[68..=70], &[brush; 3]);
        });
    }
}

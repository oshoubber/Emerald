use super::*;

struct Target {
    device: usize,
    zone: Option<usize>,
    rect: Rect,
}
struct Drawing<'a> {
    p: &'a Painter,
    response: Response,
    targets: Vec<Target>,
    hover: Option<Pos2>,
}
const BASE: C = c(0x0d1b24);
const EDGE: C = c(0x567684);

impl<'a> Drawing<'a> {
    fn new(u: &'a Ui, r: Rect) -> Self {
        let response = u.interact(r, u.id().with("diagram"), Sense::click_and_drag());
        let hover = response.hover_pos();
        Self {
            p: u.painter(),
            response,
            hover,
            targets: vec![],
        }
    }
    fn target(&mut self, device: usize, zone: Option<usize>, rect: Rect) -> bool {
        self.targets.push(Target { device, zone, rect });
        self.hover.is_some_and(|pt| rect.contains(pt))
    }
    fn select(self, u: &Ui, ed: &mut Editor, devs: &[Device]) {
        let a = self.response;
        let add = u.input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if let Some(pt) = self.hover.or_else(|| a.interact_pointer_pos())
            && let Some(hit) = self.targets.iter().rev().find(|z| z.rect.contains(pt))
        {
            let d = &devs[hit.device];
            let text = if let Some(i) = hit.zone {
                format!(
                    "{}   ·   {}",
                    zone_name(d, &[i]),
                    effect_name(ed.work.set.devices[&d.key].top(i).effect)
                )
            } else {
                format!("Select all of {}. Double-click to focus.", name(d))
            };
            a.clone()
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(text);
            if a.clicked() {
                let list = if let Some(i) = hit.zone {
                    vec![i]
                } else {
                    indices(d).collect()
                };
                if add {
                    ed.stack = Default::default();
                    ed.active_layer.clear();
                    let target = ed.selection.entry(d.key.clone()).or_default();
                    for i in list {
                        if let Some(pos) = target.iter().position(|n| *n == i) {
                            target.remove(pos);
                        } else {
                            target.push(i)
                        }
                    }
                    ed.selection.retain(|_, list| !list.is_empty());
                } else {
                    ed.select(d, list)
                }
            }
            if a.double_clicked() {
                ed.focus_device(d)
            }
        }
        if a.drag_started() {
            ed.drag = Some(if add {
                ed.selection.clone()
            } else {
                Selection::new()
            });
        }
        if a.dragged()
            && let Some((from, pt)) = u
                .input(|i| i.pointer.press_origin())
                .zip(a.interact_pointer_pos())
        {
            let marquee = Rect::from_two_pos(from, pt).intersect(a.rect);
            let mut list = ed.drag.clone().unwrap_or_default();
            for z in &self.targets {
                if let Some(i) = z.zone
                    && marquee.intersects(z.rect)
                {
                    let ids = list.entry(devs[z.device].key.clone()).or_default();
                    if !ids.contains(&i) {
                        ids.push(i)
                    }
                }
            }
            if !list.is_empty() {
                ed.stack = Default::default();
                ed.active_layer.clear();
                ed.selection = list
            }
            self.p.rect_filled(marquee, 2., ACC.gamma_multiply(0.14));
            border(self.p, marquee, 2., ACC);
        }
        if !u.input(|i| i.pointer.primary_down()) {
            ed.drag = None
        }
    }

    fn zone_hover(&self, device: usize, zone: usize, over: bool) -> f32 {
        let ctx = self.p.ctx();
        let id = self.response.id.with((device, zone));
        let t = ctx.animate_bool_with_time(id, over, ctx.style().animation_time);
        t * t * (3. - 2. * t)
    }

    fn device(&mut self, ed: &Editor, d: &Device, id: usize, r: Rect, t: f64) {
        let p = self.p;
        let scene = &ed.work.set.devices[&d.key];
        let pixels = scene.preview(d, t);
        let active = ed.selection.get(&d.key);
        let chosen = |i: usize| active.is_some_and(|a| a.contains(&i));
        // A full-device selection is already identified in the inspector.
        // Keep the effect colors visible, but never hide a targeted selection.
        let partial = active.is_some_and(|a| a.len() < indices(d).count());
        let pick = |i: usize| partial && chosen(i);
        let k = slot(d);
        let sizes = [
            (592., 185.),
            (100., 155.),
            (96., 104.),
            (210., 190.),
            (580., 215.),
            (96., 88.),
            (61., 88.),
        ];
        let board = crate::hardware::keymap::board(d.pid);
        let (w, h) = if let Some(b) = board {
            if b.named_keys() {
                let w = if b.rows == 5 {
                    if b.cols == 16 { 425. } else { 400. }
                } else if b.cell(40).is_none() {
                    485.
                } else if b.macro_column() {
                    619.
                } else {
                    592.
                };
                (w, if b.rows == 5 { 158. } else { 185. })
            } else {
                let (rows, cols) = b.display_size();
                (
                    (cols as f32 * 32. + 22.).max(180.),
                    (rows as f32 * 30. + 22.).max(84.),
                )
            }
        } else {
            sizes[k]
        };
        let s = (r.width() / w).min(r.height() / h);
        let pt = |x: f32, y: f32| r.center() + vec2(x, y) * s;
        let card = |x, y, w, h| Rect::from_center_size(pt(x, y), vec2(w, h) * s);
        let body = if matches!(k, 3 | 4) && ed.focus.is_none() {
            r
        } else {
            card(0., 0., w, h)
        };
        let shell = |bounds: Rect, radius: f32| {
            p.rect_filled(bounds, radius, BASE);
            border(p, bounds, radius, EDGE);
        };
        let line = |a: Pos2, b: Pos2, w: f32, col: C| {
            p.line_segment([a, b], Stroke::new(w * s, col));
        };
        self.target(id, None, body);
        match k {
            0 => {
                shell(body, 11. * s);
                if active.is_some() && !partial {
                    // Outline the whole board without tinting the preview of each key.
                    border(p, body, 11. * s, ACC);
                }
                if let Some(b) = board
                    && !b.named_keys()
                {
                    let (rows, cols) = b.display_size();
                    let inner = body.shrink(10. * s);
                    let step = inner.size() / vec2(cols as f32, rows as f32);
                    for i in indices(d) {
                        let (row, col) = b.display_cell(i);
                        let rect = Rect::from_min_size(
                            inner.min + step * vec2(col as f32, row as f32),
                            step,
                        )
                        .shrink(1.6 * s);
                        let over = self.target(id, Some(i), rect);
                        let ink = rgb(pixels[i]);
                        p.rect_filled(
                            rect,
                            4. * s,
                            mix(BASE, ink, if pick(i) { 0.56 } else { 0.22 }),
                        );
                        border(
                            p,
                            rect,
                            4. * s,
                            if over {
                                WHITE
                            } else if pick(i) {
                                ACC
                            } else {
                                mix(EDGE, ink, 0.8)
                            },
                        );
                        let label = if b.keypad() {
                            match i {
                                19 => {
                                    let wheel =
                                        Rect::from_center_size(rect.center(), vec2(7., 14.) * s);
                                    border(p, wheel, 3.5 * s, ICE);
                                    p.hline(wheel.x_range(), wheel.center().y, Stroke::new(s, ICE));
                                    continue;
                                }
                                20 => "20".into(),
                                _ => format!("{:02}", i + 1),
                            }
                        } else if b.rows == 1 {
                            if b.cols == 1 {
                                "All".into()
                            } else {
                                (i + 1).to_string()
                            }
                        } else {
                            format!("{}{}", (b'A' + row as u8) as char, col + 1)
                        };
                        center_text(p, rect.center(), &label, 10. * s, mix(ink, WHITE, 0.78));
                    }
                    return;
                }
                let macro_keys = board.is_some_and(|b| b.macro_column());
                let mini = board.is_some_and(|b| b.rows == 5);
                if macro_keys {
                    for row in 0..=5 {
                        let i = row * 22;
                        let rect = Rect::from_min_size(
                            body.min + vec2(10., 14. + (row as f32 + 0.12) * 25.2) * s,
                            vec2(23., 22.3) * s,
                        );
                        let over = self.target(id, Some(i), rect);
                        let ink = rgb(pixels[i]);
                        p.rect_filled(rect, 3.3 * s, mix(BASE, ink, 0.24));
                        border(
                            p,
                            rect,
                            3.3 * s,
                            if over {
                                WHITE
                            } else if pick(i) {
                                ACC
                            } else {
                                mix(EDGE, ink, 0.6)
                            },
                        );
                        center_text(
                            p,
                            rect.center(),
                            &zone_name(d, &[i]),
                            8. * s,
                            mix(ink, WHITE, 0.7),
                        );
                    }
                }
                for tile in art::tiles() {
                    let i = tile.index;
                    if !crate::hardware::has_matrix_slot(d.pid, i)
                        || (board.is_none() && matches!(i, 18..=21 | 121))
                    {
                        continue;
                    }
                    let mut key = tile.housing;
                    if mini && i == 1 {
                        key = Rect::from_min_size(pos2(24., 29. + 1.12 * 25.2), vec2(22.7, 22.3));
                    }
                    // A single right-hand navigation column and an inset arrow cluster on 65%.
                    if mini && board.is_some_and(|b| b.cols == 16) {
                        let unit = |x: f32, y: f32, w: f32| {
                            Rect::from_min_size(
                                pos2(24. + 25.2 * x, 29. + 25.2 * (y + 1.12)),
                                vec2(w * 25.2 - 2.5, 22.3),
                            )
                        };
                        key = match i {
                            59 => unit(15., 0., 1.),
                            39 => unit(15., 1., 1.),
                            61 => unit(15., 2., 1.),
                            37 => unit(15., 3., 1.),
                            102 => unit(12.25, 3., 1.75),
                            104 => unit(14., 3., 1.),
                            120 => unit(10., 4., 1.),
                            122 => unit(11., 4., 1.),
                            124 => unit(12., 4., 1.),
                            125..=127 => unit(13. + (i - 125) as f32, 4., 1.),
                            _ => key,
                        };
                    }
                    let origin = pos2(
                        if macro_keys { -14. } else { 13. },
                        if mini { 42. } else { 15. },
                    );
                    let q = body.min + (key.min - origin) * s;
                    let tile_rect = Rect::from_min_size(q, key.size() * s);
                    let whole = board.is_none();
                    let over = !whole && self.target(id, Some(i), tile_rect);
                    let ink = rgb(pixels[if whole { 0 } else { i }]);
                    let sel = pick(i);
                    let single = sel && active.is_some_and(|a| a.len() <= 8);
                    let radius = if (18..=21).contains(&i) {
                        tile_rect.height() * 0.5
                    } else {
                        3.3 * s
                    };
                    let fill = if single {
                        mix(ink, ACC, 0.40)
                    } else {
                        mix(BASE, ink, if sel { 0.29 } else { 0.14 })
                    };
                    p.rect_filled(tile_rect, radius, fill);
                    border(
                        p,
                        tile_rect,
                        radius,
                        if over || single {
                            WHITE
                        } else if sel {
                            ACC
                        } else {
                            mix(EDGE, ink, 0.53)
                        },
                    );
                    let font = if i == 21 {
                        6.5
                    } else if tile.label.len() > 3 {
                        7.3
                    } else {
                        9.1
                    };
                    let col = if single { BASE } else { mix(ink, WHITE, 0.62) };
                    center_text(p, tile_rect.center(), tile.label, font * s, col);
                }
                return;
            }
            1 => {
                shell(card(0., 0., 96., 151.), 47. * s);
                line(pt(0., -73.), pt(0., -9.), 1.4, EDGE);
                line(pt(-44., -9.), pt(44., -9.), 1.4, EDGE);
                for (i, &color) in pixels.iter().take(2).enumerate() {
                    let z = if i == 0 {
                        card(0., -36., 13., 27.)
                    } else {
                        card(0., 26., 11., 11.)
                    };
                    let over = self.target(id, Some(i), z.expand(6. * s));
                    if i == 0 && scene.top(i).effect == Effect::Ripple {
                        for rad in [21., 32.] {
                            p.circle_stroke(
                                z.center(),
                                rad * s,
                                Stroke::new(s, ACC.gamma_multiply(0.36)),
                            );
                        }
                    }
                    zones::light_cell(p, z, rgb(color), pick(i), self.zone_hover(id, i, over));
                }
            }
            2 => {
                crate::graphics::dock_icons::dock(p, pt(0., 0.), 94. * s, EDGE, false);
            }
            3 | 4 => {
                shell(body, 15. * s);
                if k == 4 {
                    let rim = body.shrink(6. * s);
                    let col = if pick(0) {
                        ACC
                    } else {
                        mix(EDGE, rgb(pixels[0]), 0.65)
                    };
                    p.rect_stroke(rim, 11. * s, Stroke::new(2.8 * s, col), StrokeKind::Inside);
                    let a = 10. * s;
                    for zone in [
                        at(body.left(), body.top(), body.width(), a),
                        at(body.left(), body.bottom() - a, body.width(), a),
                        at(body.left(), body.top(), a, body.height()),
                        at(body.right() - a, body.top(), a, body.height()),
                    ] {
                        self.target(id, Some(0), zone);
                    }
                    return;
                }
            }
            5 => {
                shell(card(0., 25., 90., 33.), 9. * s);
                let pen = Stroke::new(4. * s, MUTED);
                p.line_segment([pt(0., 9.), pt(0., -32.)], pen);
                let arc = [pt(-27., -25.), pt(-27., -35.), pt(27., -35.), pt(27., -25.)];
                p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    arc,
                    false,
                    C::TRANSPARENT,
                    pen,
                ));
                for tip in [arc[0], arc[3]] {
                    p.circle_filled(tip, 2. * s, MUTED);
                }
                for x in [-18., 0., 18.] {
                    p.rect_filled(card(x, 22., 10., 3.), 1.5 * s, EDGE);
                }
            }
            _ => {
                shell(card(0., -10., 46., 62.), 20. * s);
                let pen = Stroke::new(2.7 * s, MUTED);
                p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [pt(-28., -3.), pt(-28., 37.), pt(28., 37.), pt(28., -3.)],
                    false,
                    C::TRANSPARENT,
                    pen,
                ));
                for x in [-28., 28.] {
                    p.circle_filled(pt(x, -3.), pen.width * 0.5, MUTED);
                }
                line(pt(0., 27.), pt(0., 40.), 2.7, MUTED);
                p.rect_filled(card(0., 40., 32., 3.), 1.5 * s, MUTED);
                p.circle_filled(pt(0., 10.), 3.3 * s, EDGE);
                let cells = zones::microphone(pt(0., -12.), s, p.ctx().pixels_per_point());
                for (i, (cell, hit)) in cells.into_iter().enumerate() {
                    let over = self.target(id, Some(i), hit);
                    zones::light_cell(
                        p,
                        cell,
                        rgb(pixels[i]),
                        pick(i),
                        self.zone_hover(id, i, over),
                    );
                }
                return;
            }
        }
        let start = if k == 1 { 2 } else { 0 };
        let count = pixels.len() - start;
        // Distances follow wire order. LEDs on opposite sides of a device
        // mirror each other even when the desk is scaled to a fractional DPI.
        let (rail, width, pitch, first, direction) = match k {
            1 => {
                let rail = zones::Rail::new(card(0., 0., 84., 139.), 41. * s);
                (rail, 3.8, rail.open_pitch(count, 57. * s), -5., 1.)
            }
            2 => {
                let rail = zones::Rail::new(card(0., 0., 53., 94.), 26.5 * s);
                (rail, 4.3, rail.loop_pitch(count), 5., -1.)
            }
            3 => {
                let rail = zones::Rail::new(body.shrink(7. * s), 10. * s);
                (rail, 3.8, rail.loop_pitch(count), -(count as f32) * 0.5, 1.)
            }
            5 => {
                let rail = zones::Rail::new(card(0., 25., 79., 22.), 6. * s);
                (rail, 3.3, rail.open_pitch(count, 8. * s), -7., 1.)
            }
            _ => unreachable!(),
        };
        let pixel = 1. / p.ctx().pixels_per_point();
        let width = (width * s).max(1.7 * pixel).min(pitch * 0.55);
        let length = (pitch - width - (1.7 * s).max(pixel)).max(pitch * 0.20);
        for (j, &color) in pixels[start..].iter().enumerate() {
            let i = j + start;
            let mid = (first + j as f32 * direction) * pitch;
            let path = rail.segment(mid, length);
            let pad = (width * 1.25).min(0.48 * pitch);
            let mut over = false;
            for pair in path.windows(2) {
                let bounds = Rect::from_two_pos(pair[0], pair[1]);
                let tangent = (pair[1] - pair[0]).normalized().abs();
                let normal = vec2(tangent.y, tangent.x);
                let inset = ((pitch - length) * 0.5 - pixel * 0.1).max(0.);
                over |= self.target(id, Some(i), bounds.expand2(normal * pad + tangent * inset));
            }
            zones::strip(
                p,
                path,
                width,
                rgb(color),
                pick(i),
                self.zone_hover(id, i, over),
            );
        }
    }
}

fn heading(p: &Painter, r: Rect, tag: &str, hint: &str, s: f32) {
    title(p, r.left(), r.center().y, tag, (14. * s).max(12.), WHITE);
    let x = r.left() + 126. * s;
    label(p, x, r.center().y, hint, (15. * s).max(11.), MUTED);
}

impl App {
    pub(super) fn studio_desk(&mut self, u: &mut Ui, r: Rect, devs: &[Device], s: f32, t: f64) {
        let p = u.painter();
        let inspector = at(r.right() - 368. * s, r.top(), 368. * s, r.height());
        let desk = at(
            r.left(),
            r.top(),
            inspector.left() - r.left() - 21. * s,
            r.height(),
        );
        self.pane(p, inspector, 26. * s);
        self.pane(p, desk, 26. * s);
        let ed = &mut self.studio;
        let inside = desk.shrink2(vec2(28. * s, 0.));
        if ed.assignments_open {
            ed.assignments(u, inside, devs, s);
            ed.inspector(u, inspector, devs, s, false);
            return;
        }
        let top = at(
            inside.left(),
            inside.top() + 6. * s,
            inside.width(),
            58. * s,
        );
        let hint = if s < 0.76 {
            "Click or drag to select zones"
        } else {
            "Click or drag to select zones   ·   Ctrl to add"
        };
        heading(p, top, "DESK VIEW", hint, s);
        let focus = at(
            inside.right() - 125. * s,
            top.center().y - 18. * s,
            120. * s,
            36. * s,
        );
        ed.playback.button(
            u,
            at(
                focus.left() - 178. * s,
                focus.top(),
                164. * s,
                focus.height(),
            ),
            self.reduced,
        );
        if action(u, focus, "Focus", false, true) {
            let d = devs
                .iter()
                .find(|d| ed.selection.contains_key(&d.key))
                .unwrap_or(&devs[0]);
            ed.focus_device(d);
        }
        let row = at(
            inside.left(),
            inside.bottom() - 90. * s,
            inside.width(),
            90. * s,
        );
        for y in [top.bottom(), row.top()] {
            p.hline(
                inside.x_range(),
                y,
                Stroke::new(1.0_f32, WHITE.gamma_multiply(0.15)),
            );
        }
        let field = at(
            inside.left(),
            top.bottom(),
            inside.width(),
            row.top() - top.bottom(),
        );
        let mut canvas = Drawing::new(u, field);
        let f = (field.width() / 930.).min(field.height() / 545.);
        let origin = field.center() - vec2(465., 272.5) * f;
        let rect = |x, y, w, h| Rect::from_min_size(origin + vec2(x, y) * f, vec2(w, h) * f);
        for y in 0..24 {
            for x in 0..42 {
                let q = origin + vec2(13. + x as f32 * 22., 18. + y as f32 * 22.) * f;
                p.circle_filled(q, 0.85 * f, ICE.gamma_multiply(0.16));
            }
        }
        let mut lead = None;
        for (k, bounds, y) in [
            (5, rect(152., 25., 106., 100.), 150.),
            (6, rect(420., 25., 90., 100.), 150.),
            (2, rect(672., 25., 106., 100.), 150.),
            (4, rect(16., 215., 632., 259.), 503.),
            (3, rect(670., 215., 245., 259.), 503.),
            (0, rect(37., 245., 590., 199.), 192.),
            (1, rect(732., 256., 121., 177.), 192.),
        ] {
            // A keyboard and keypad can share the desk without hiding each other.
            if k == 0 {
                let boards = devs.iter().enumerate().filter(|(_, d)| slot(d) == 0);
                let count = boards.clone().count();
                if count > 1 {
                    let step = bounds.width() / count as f32;
                    for (i, (id, d)) in boards.enumerate() {
                        let x = bounds.left() + (i as f32 + 0.5) * step;
                        let area = Rect::from_center_size(
                            pos2(x, bounds.center().y),
                            vec2(step - 8. * f, bounds.height()),
                        );
                        canvas.device(ed, d, id, area, t);
                        let tag = pos2(x, origin.y + y * f);
                        let over = canvas.target(
                            id,
                            None,
                            Rect::from_center_size(tag, vec2(step - 4. * f, 28. * f)),
                        );
                        let size = (16. * f).max(11.);
                        let ink = if ed.selection.contains_key(&d.key) || over {
                            ACC
                        } else {
                            WHITE
                        };
                        center_text(
                            p,
                            tag,
                            &shortened(p, slot_label(d), step - 10. * f, bold(size)),
                            size,
                            ink,
                        );
                    }
                    continue;
                }
            }
            let Some((id, d)) = devs
                .iter()
                .enumerate()
                .filter(|(_, d)| slot(d) == k)
                .max_by_key(|(_, d)| ed.selection.contains_key(&d.key))
            else {
                continue;
            };
            canvas.device(ed, d, id, bounds, t);
            let caption = if k == 4 {
                "Goliathus Extended  ·  Basic effects"
            } else {
                slot_label(d)
            };
            let q = pos2(bounds.center().x, origin.y + y * f);
            let size = (16. * f).max(11.);
            let w = p.layout_no_wrap(caption.into(), bold(size), WHITE).size().x;
            let over = canvas.target(id, None, Rect::from_center_size(q, vec2(w + 12., 28. * f)));
            let ink = if ed.selection.contains_key(&d.key) || over {
                ACC
            } else if k == 4 || k == 3 {
                MUTED
            } else {
                WHITE
            };
            center_text(p, q, caption, size, ink);
            if k == 1 && ed.selection.get(&d.key).is_some_and(|v| v == &[0]) {
                lead = Some(bounds.center() + vec2(12., -41.) * f)
            }
        }
        if let Some(q) = lead {
            let b = q + vec2(60., -54.) * f;
            let c = pos2(inside.right(), b.y);
            p.add(Shape::line(vec![q, b, c], Stroke::new(1.2_f32, ACC)));
            p.circle_filled(c, 2.8, ACC);
        }
        canvas.select(u, ed, devs);
        ed.legend(u, row, devs, s);
        ed.inspector(u, inspector, devs, s, false);
    }

    pub(super) fn studio_focus(&mut self, u: &mut Ui, r: Rect, devs: &[Device], s: f32, t: f64) {
        let p = u.painter().clone();
        let rail = at(r.left(), r.top(), r.width(), 112. * s);
        let footer = at(r.left(), r.bottom() - 135. * s, r.width(), 135. * s);
        self.pane(&p, rail, 26. * s);
        self.pane(&p, footer, 26. * s);
        let ed = &mut self.studio;
        ed.focus_rail(u, rail.shrink(11. * s), devs, s);
        let id = devs
            .iter()
            .position(|d| Some(&d.key) == ed.focus.as_ref())
            .unwrap_or(0);
        let d = &devs[id];
        let header = at(
            r.left() + 44. * s,
            rail.bottom() + 22. * s,
            r.width() - 88. * s,
            44. * s,
        );
        if action(
            u,
            at(header.left(), header.top(), 138. * s, header.height()),
            "Desk view",
            false,
            true,
        ) {
            ed.focus = None
        }
        let playback = at(
            header.left() + 150. * s,
            header.top(),
            164. * s,
            header.height(),
        );
        ed.playback.button(u, playback, self.reduced);
        if !basic_board(d) {
            ed.layer_controls(
                u,
                d,
                at(
                    playback.right() + 24. * s,
                    header.top(),
                    432. * s,
                    header.height(),
                ),
                s,
            );
            ed.zone_menu(u, d, header, s);
        }
        let area = at(
            header.left(),
            header.bottom() + 22. * s,
            header.width(),
            footer.top() - header.bottom() - 47. * s,
        );
        let mut canvas = Drawing::new(u, area);
        canvas.device(ed, d, id, area, t);
        canvas.select(u, ed, devs);
        ed.inspector(u, footer, devs, s, true);
    }
}

impl Editor {
    fn zone_menu(&mut self, u: &Ui, d: &Device, header: Rect, s: f32) {
        let mut groups = choice(
            u,
            at(
                header.right() - 166. * s,
                header.top(),
                166. * s,
                header.height(),
            ),
            "groups",
            if d.matrix_keyboard() {
                "Key groups"
            } else {
                "Zones"
            },
            (16. * s).max(12.),
            WHITE,
        );
        groups.rect.min.x = groups.rect.min.x.min(groups.rect.right() - 168.);
        groups.rect = groups.rect.translate(vec2(0., 5.));
        #[cfg(feature = "visual-fixtures")]
        if self.demo && std::env::args().any(|a| a == "--studio-zones") {
            u.memory_mut(|m| m.open_popup(groups.id.with("menu")));
        }
        menu(u, &groups, |u| {
            ScrollArea::vertical().max_height(300.).show(u, |u| {
                u.set_min_width(152.);
                let mut option = |name: &str, mut leds: Vec<usize>| {
                    leds.retain(|&i| crate::hardware::has_matrix_slot(d.pid, i));
                    if leds.is_empty() {
                        return;
                    }
                    if u.selectable_label(false, name).clicked() {
                        self.select(d, leds);
                        u.memory_mut(|m| m.close_popup());
                    }
                };
                if d.matrix_keyboard() {
                    option("Function keys", (3..=14).collect());
                    if crate::hardware::keymap::board(d.pid).is_some_and(|b| b.macro_column()) {
                        option("Macro keys", (1..=5).map(|r| 22 * r).collect());
                    }
                    option(
                        "Number pad",
                        indices(d).filter(|i| *i > 21 && i % 22 >= 18).collect(),
                    );
                    option("Arrow keys", vec![104, 125, 126, 127]);
                    option("Media controls", (18..=21).collect());
                } else if d.basilisk() {
                    option("Underglow", indices(d).skip(2).collect());
                }
                for i in indices(d) {
                    option(&zone_name(d, &[i]), vec![i]);
                }
            });
        });
    }
    fn focus_rail(&mut self, u: &Ui, mut inner: Rect, devs: &[Device], s: f32) {
        // Fixed cells never change their layout when the pointer enters the strip.
        const PAGE: usize = 7;
        let mut start = 0;
        if devs.len() > PAGE {
            let index = devs
                .iter()
                .position(|d| Some(&d.key) == self.focus.as_ref())
                .unwrap_or(0);
            start = index / PAGE * PAGE;
            let arrow = vec2(40. * s, 44. * s);
            let y = inner.center().y;
            let left = Rect::from_center_size(pos2(inner.left() + arrow.x * 0.5, y), arrow);
            let right = Rect::from_center_size(pos2(inner.right() - arrow.x * 0.5, y), arrow);
            inner = inner.shrink2(vec2(arrow.x + 4. * s, 0.));
            let last = (devs.len() - 1) / PAGE * PAGE;
            if icon(u, left, "Previous devices", 0xe76b) {
                start = start.checked_sub(PAGE).unwrap_or(last);
                self.focus_device(&devs[start]);
            } else if icon(u, right, "Next devices", 0xe76c) {
                start = if start == last { 0 } else { start + PAGE };
                self.focus_device(&devs[start]);
            }
        }
        let w = inner.width() / devs.len().clamp(1, PAGE) as f32;
        for (i, d) in devs.iter().skip(start).take(PAGE).enumerate() {
            let card = at(inner.left() + i as f32 * w, inner.top(), w, inner.height())
                .shrink2(vec2(3. * s, 0.));
            let on = Some(&d.key) == self.focus.as_ref();
            let (a, h, z) = hit(u, card, ("studio device", &d.key), name(d));
            let p = u.painter();
            if on {
                glass(p, card, 16. * s, 0.66, h, PINE)
            } else {
                p.rect_filled(card.shrink(z), 16. * s, WHITE.gamma_multiply(h * 0.08));
            }
            let ink = if on { ACC } else { mix(MUTED, WHITE, h) };
            device_glyph(
                p,
                card.center() - vec2(0., 15. * s),
                device_icon(d),
                27. * s,
                ink,
            );
            let size = (16. * s).max(11.);
            let tag = shortened(p, slot_label(d), card.width() - 6., bold(size));
            center_text(p, card.center() + vec2(0., 19. * s), &tag, size, ink);
            if a.clicked() && !on {
                self.focus_device(d);
            } else if tag != name(d) {
                a.on_hover_text(name(d));
            }
        }
    }
    fn legend(&mut self, u: &Ui, r: Rect, devs: &[Device], s: f32) {
        let p = u.painter();
        let mut assignments: Vec<_> = devs
            .iter()
            .flat_map(|d| {
                groups(d, &self.work.set.devices[&d.key])
                    .into_iter()
                    .map(move |(b, leds)| (d, b, leds))
            })
            .collect();
        assignments.sort_by_key(|(d, _, leds)| {
            (
                leds.len() != 1 || crate::hardware::wave::single_zone(d),
                slot(d) != 2,
                slot(d),
            )
        });
        let view_width = (102. * s).max(84.);
        let w = (r.width() - view_width - 8. * s) / 3.;
        for (i, (d, b, leds)) in assignments.iter().take(3).enumerate() {
            let a = at(r.left() + i as f32 * w, r.top(), w, r.height()).shrink(5. * s);
            let (res, h, _) = hit(u, a, ("legend", i), effect_name(b.effect));
            p.rect_filled(a, 12., WHITE.gamma_multiply(h * 0.06));
            let color = rgb(SEA[i]);
            let x = a.left() + 23. * s;
            let y = a.center().y - 11. * s;
            p.circle_filled(pos2(x - 12. * s, y), 3.8 * s, color);
            let size = (15. * s).max(11.5);
            title(
                p,
                x,
                y,
                &shortened(p, effect_name(b.effect), a.right() - x, bold(size)),
                size,
                color,
            );
            let caption = format!(
                "{}  ·  {}",
                [
                    slot_label(d),
                    "Basilisk",
                    "Dock",
                    "Firefly",
                    "Goliathus",
                    "Stand",
                    "Seiren"
                ][slot(d)],
                zone_name(d, leds)
            );
            let font = (14. * s).max(11.);
            label(
                p,
                x,
                a.center().y + 12. * s,
                &shortened(p, &caption, a.right() - x, bold(font)),
                font,
                WHITE,
            );
            if res.clicked() {
                self.select(d, leds.clone())
            }
        }
        let view = at(
            r.right() - view_width,
            r.center().y - 18. * s,
            view_width,
            36. * s,
        );
        if action(u, view, "View all", false, true) {
            self.assignments_open = true;
        }
    }

    fn assignments(&mut self, u: &mut Ui, r: Rect, devs: &[Device], s: f32) {
        let p = u.painter();
        let back_width = (145. * s).max(116.);
        let back = at(
            r.right() - back_width,
            r.top() + 18. * s,
            back_width,
            38. * s,
        );
        title(p, r.left(), back.center().y, "Assignments", 22. * s, WHITE);
        if action(u, back, "Back to desk", false, true)
            || (u.is_enabled()
                && !u.memory(|m| m.any_popup_open())
                && u.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.assignments_open = false;
        }
        let rows: Vec<_> = devs
            .iter()
            .flat_map(|d| {
                groups(d, &self.work.set.devices[&d.key])
                    .into_iter()
                    .map(move |(b, leds)| (d, b.effect, leds))
            })
            .collect();
        let w = r.width() - 16.;
        let cols = [r.left() + 16. * s, r.left() + w * 0.39, r.left() + w * 0.65];
        for (x, name) in cols.into_iter().zip(["Device", "Zone", "Effect"]) {
            title(p, x, r.top() + 89. * s, name, (14. * s).max(11.), MUTED);
        }
        let list = at(
            r.left(),
            r.top() + 112. * s,
            r.width(),
            r.height() - 131. * s,
        );
        p.hline(r.x_range(), list.top() - 4. * s, Stroke::new(1_f32, LINE));
        let mut child = u.new_child(UiBuilder::new().id_salt("scene assignments").max_rect(list));
        child.spacing_mut().item_spacing.y = 4. * s;
        let height = 51. * s;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(&mut child, height, rows.len(), |u, range| {
                for i in range {
                    let (d, effect, leds) = &rows[i];
                    let (_, row) = u.allocate_space(vec2(w, height));
                    let selected =
                        self.selection.len() == 1 && self.selection.get(&d.key) == Some(leds);
                    let zone = zone_name(d, leds);
                    let text = format!("{} · {} · {}", name(d), zone, effect_name(*effect));
                    let (res, hover, press) = hit(u, row, ("assignment", &d.key, leds[0]), &text);
                    let p = u.painter();
                    let ink = if selected { ACC } else { WHITE };
                    let face = row.shrink(press);
                    p.rect_filled(face, 10., C::from_black_alpha(58));
                    p.rect_filled(
                        face,
                        10.,
                        ink.gamma_multiply(if selected { 0.13 } else { 0.025 } + hover * 0.09),
                    );
                    if selected {
                        border(p, face, 10., ACC.gamma_multiply(0.56));
                    }
                    let y = row.center().y;
                    let font = (15. * s).max(12.);
                    device_glyph(p, pos2(cols[0] + 10. * s, y), device_icon(d), 19. * s, ink);
                    effect_glyph(p, pos2(cols[2] + 10. * s, y), *effect, 17. * s, ICE);
                    for (l, end, text, color) in [
                        (cols[0] + 32. * s, cols[1], name(d), ink),
                        (cols[1], cols[2], zone.as_str(), WHITE),
                        (
                            cols[2] + 31. * s,
                            row.right() - 28. * s,
                            effect_name(*effect),
                            ICE,
                        ),
                    ] {
                        title(
                            p,
                            l,
                            y,
                            &shortened(p, text, end - l - 8. * s, bold(font)),
                            font,
                            color,
                        );
                    }
                    glyph(
                        p,
                        pos2(row.right() - 16. * s, y),
                        0xe76c,
                        11. * s,
                        mix(MUTED, WHITE, hover),
                    );
                    if res.on_hover_text(text).clicked() {
                        self.select(d, leds.clone());
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lighting_keyboard_is_editable_and_each_zone_has_one_visible_target() {
        let ctx = Context::default();
        setup(&ctx);
        let mut coverage = [0; 3];
        for pid in 0..=u16::MAX {
            let Some(mut d) = crate::hardware::preview_device(pid) else {
                continue;
            };
            if d.kind != Kind::Keyboard {
                continue;
            }
            crate::hardware::wave::add_effects(&mut d);
            assert_eq!(supported(&d), !d.effects.is_empty(), "{pid:04x}");
            if !supported(&d) {
                continue;
            }
            let basic = basic_board(&d);
            coverage[if basic {
                2
            } else if d.matrix_keyboard() {
                0
            } else {
                1
            }] += 1;
            let mut ed = Editor::default();
            let scene = Arc::new(seed(&d, None, false));
            assert!(command(&d, &scene).is_some(), "{pid:04x}");
            ed.work.set.devices.insert(d.key.clone(), scene);
            ed.focus_device(&d);
            let leds: Vec<_> = indices(&d).collect();
            assert!(!leds.is_empty());
            if basic {
                for &effect in &d.effects {
                    let mut scene = seed(&d, None, false);
                    scene.leds[0].effect = effect;
                    let op = command(&d, &Arc::new(scene)).unwrap();
                    assert!(!op.streamed(&d));
                }
            } else {
                ed.select(&d, leds.clone());
                ed.add_layer(Effect::Wave);
                assert!(matches!(
                    command(&d, &ed.work.set.devices[&d.key]),
                    Some(Change::Studio(_))
                ));
            }
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(at(0., 0., 1125., 800.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        let mut draw = Drawing::new(u, at(90., 220., 934., 302.));
                        draw.device(&ed, &d, 0, at(90., 220., 934., 302.), 1.);
                        let mut visible = BTreeSet::new();
                        let mut rects: Vec<Rect> = vec![];
                        let bounds = draw.targets[0].rect.expand(0.01);
                        for t in &draw.targets {
                            if let Some(i) = t.zone {
                                assert!(visible.insert(i));
                                assert!(
                                    bounds.contains_rect(t.rect),
                                    "{pid:04x} {i} {:?} {bounds:?}",
                                    t.rect
                                );
                                assert!(
                                    rects.iter().all(|r| !r.intersects(t.rect)),
                                    "{pid:04x} key {i} overlaps"
                                );
                                rects.push(t.rect);
                            }
                        }
                        if !basic {
                            assert_eq!(visible.into_iter().collect::<Vec<_>>(), leds, "{pid:04x}");
                        }
                    });
                },
            );
            d.waiting = true;
            assert!(!supported(&d));
            d.waiting = false;
            d.effects.clear();
            assert!(!supported(&d));
        }
        assert_eq!(coverage, [38, 13, 2]);
    }
    #[test]
    fn hover_keeps_the_device_strip_fixed_and_overflow_devices_are_reachable() {
        let mut devices = demo_devices();
        let mut ed = Editor::default();
        ed.focus_device(&devices[0]);
        ed.select(&devices[0], vec![68]);
        let ctx = Context::default();
        setup(&ctx);
        let rail = at(24., 40., 1001., 90.);
        let mut draw = |devs: &[Device], pos: Pos2, click: bool| {
            let mut events = vec![Event::PointerMoved(pos)];
            if click {
                for pressed in [true, false] {
                    events.push(Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            let mut id = Id::NULL;
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(at(0., 0., 1100., 250.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        id = u.id().with(("studio device", &devs[0].key));
                        ed.focus_rail(u, rail, devs, 1.);
                    });
                },
            );
            (
                ctx.read_response(id).map(|r| r.rect),
                ed.focus.clone(),
                ed.selection.clone(),
            )
        };
        let original = draw(&devices, pos2(80., 10.), false);
        assert!(original.0.is_some());
        for y in [41., 85., 129., 131., 86., 40., 20.] {
            assert_eq!(draw(&devices, pos2(80., y), false), original);
        }
        assert_eq!(draw(&devices, pos2(80., 68.), true), original);
        let mut extra = devices[0].clone();
        extra.key = "second keyboard".into();
        devices.push(extra);
        draw(&devices, pos2(80., 10.), false);
        let next = draw(&devices, rail.right_center() - vec2(20., 0.), true);
        assert_eq!(next.1.as_ref(), Some(&devices[7].key));
        let prev = draw(&devices, rail.left_center() + vec2(20., 0.), true);
        assert_eq!(prev.1.as_ref(), Some(&devices[0].key));
    }

    #[test]
    fn view_all_selects_a_zone_without_a_popup_or_editing_the_scene() {
        let devices = demo_devices();
        let ctx = Context::default();
        setup(&ctx);
        let r = at(16., 16., 650., 510.);
        let mut ed = Editor {
            work: example(&devices),
            ..Default::default()
        };
        ed.select(&devices[1], vec![0]);
        let draw = |ed: &mut Editor, click: Option<Pos2>| {
            let mut events = Vec::new();
            if let Some(pos) = click {
                events.push(Event::PointerMoved(pos));
                for pressed in [true, false] {
                    events.push(Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(r.expand(16.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        if ed.assignments_open {
                            ed.assignments(u, r, &devices, 0.75);
                        } else {
                            ed.legend(
                                u,
                                at(r.left(), r.bottom() - 68., r.width(), 68.),
                                &devices,
                                0.75,
                            );
                        }
                    });
                },
            );
        };
        draw(&mut ed, None);
        draw(&mut ed, Some(r.max - vec2(42., 34.)));
        assert!(ed.assignments_open);
        assert!(!ctx.memory(|m| m.any_popup_open()));
        draw(&mut ed, None);
        draw(&mut ed, Some(r.min + vec2(126., 104.)));
        assert_eq!(
            ed.selection,
            Selection::from([(devices[0].key.clone(), vec![68])])
        );
        assert!(!ed.assignments_open);
        assert!(!ed.work.dirty);
    }

    #[test]
    fn mouse_zones_menu_selects_the_strip_and_drag_selects_wheel_and_logo() {
        let devs = demo_devices();
        let mouse = &devs[1];
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        ed.focus_device(mouse);
        let ctx = Context::default();
        setup(&ctx);
        let header = at(16., 16., 480., 44.);
        let area = at(16., 80., 480., 310.);
        let frame = |ed: &mut Editor, events| {
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(at(0., 0., 512., 460.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        ed.zone_menu(u, mouse, header, 1.);
                        let mut canvas = Drawing::new(u, area);
                        canvas.device(ed, mouse, 1, area, 0.);
                        canvas.select(u, ed, &devs);
                    });
                },
            );
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        let click = |ed: &mut Editor, pos| {
            frame(ed, vec![Event::PointerMoved(pos), press(pos, true)]);
            frame(ed, vec![press(pos, false)]);
            frame(ed, vec![]);
        };
        frame(&mut ed, vec![]);
        click(&mut ed, pos2(410., 38.));
        assert!(ctx.memory(|m| m.any_popup_open()));
        click(&mut ed, pos2(385., 82.));
        assert!(!ctx.memory(|m| m.any_popup_open()));
        assert_eq!(ed.selection[&mouse.key], (2..13).collect::<Vec<_>>());

        let wheel = area.center() - vec2(0., 72.);
        let logo = area.center() + vec2(0., 52.);
        frame(
            &mut ed,
            vec![Event::PointerMoved(wheel), press(wheel, true)],
        );
        frame(&mut ed, vec![Event::PointerMoved(logo)]);
        frame(&mut ed, vec![press(logo, false)]);
        assert_eq!(ed.selection[&mouse.key], [0, 1]);
        assert!(!ed.work.dirty);
    }

    #[test]
    fn ctrl_a_selects_the_visible_canvas_and_leaves_popups_alone() {
        let devs = demo_devices();
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        let ctx = Context::default();
        let press = |ed: &mut Editor, popup: bool| {
            let modifiers = Modifiers::CTRL | Modifiers::COMMAND;
            let input = RawInput {
                modifiers,
                events: vec![Event::Key {
                    key: Key::A,
                    physical_key: Some(Key::A),
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |u| {
                    if popup {
                        u.memory_mut(|m| m.open_popup(Id::new("color picker")));
                    }
                    ed.select_all_shortcut(u, &devs);
                    assert_eq!(u.input(|i| i.key_pressed(Key::A)), popup);
                    if popup {
                        u.memory_mut(|m| m.close_popup());
                    }
                });
            });
        };
        for d in &devs {
            ed.focus_device(d);
            let first = indices(d).next().unwrap();
            ed.select(d, vec![first]);
            press(&mut ed, true);
            assert_eq!(ed.selection[&d.key], [first]);
            press(&mut ed, false);
            assert_eq!(ed.selection.len(), 1);
            assert_eq!(ed.selection[&d.key], indices(d).collect::<Vec<_>>());
        }
        ed.focus = None;
        press(&mut ed, false);
        for d in &devs {
            assert_eq!(ed.selection[&d.key], indices(d).collect::<Vec<_>>());
        }
        assert!(ed.undo.is_empty());
        assert!(!ed.work.dirty);
    }

    #[test]
    fn all_reported_zones_are_reachable_and_drag_selects_adjacent_keys() {
        let devs = demo_devices();
        let mut ed = Editor {
            work: example(&devs),
            ..Default::default()
        };
        let ctx = Context::default();
        setup(&ctx);
        let r = at(16., 16., 592., 185.);
        let run = |ed: &mut Editor, events: Vec<Event>, modifiers| {
            let _ = ctx.run(
                RawInput {
                    events,
                    modifiers,
                    screen_rect: Some(r.expand(16.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        let mut canvas = Drawing::new(u, r);
                        for (id, d) in devs.iter().enumerate().rev() {
                            canvas.targets.clear();
                            canvas.device(ed, d, id, r, 0.);
                            let actual: BTreeSet<_> =
                                canvas.targets.iter().filter_map(|z| z.zone).collect();
                            assert_eq!(actual, indices(d).collect());
                        }
                        canvas.select(u, ed, &devs);
                    });
                },
            );
        };
        let point = |i| {
            art::tiles()
                .iter()
                .find(|t| t.index == i)
                .unwrap()
                .housing
                .center()
                + vec2(3., 1.)
        };
        let button = |i, pressed, modifiers| Event::PointerButton {
            pos: point(i),
            pressed,
            button: PointerButton::Primary,
            modifiers,
        };
        let none = Modifiers::NONE;
        ed.focus_device(&devs[0]);
        run(&mut ed, vec![], none);
        run(
            &mut ed,
            vec![Event::PointerMoved(point(68)), button(68, true, none)],
            none,
        );
        run(&mut ed, vec![Event::PointerMoved(point(70))], none);
        run(&mut ed, vec![button(70, false, none)], none);
        assert_eq!(ed.selection[&devs[0].key], vec![68, 69, 70]);
        // Drag A through D, then Ctrl-click W to build the four-key selection.
        let w = art::tiles()
            .iter()
            .find(|key| key.label == "W")
            .unwrap()
            .index;
        let ctrl = Modifiers::CTRL;
        run(
            &mut ed,
            vec![
                Event::PointerMoved(point(w)),
                button(w, true, ctrl),
                button(w, false, ctrl),
            ],
            ctrl,
        );
        assert_eq!(ed.selection[&devs[0].key], [68, 69, 70, w]);
    }
}

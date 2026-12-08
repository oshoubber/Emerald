use super::controls::{choice, menu};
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
                    effect_name(ed.work.set.devices[&d.key].leds[i].effect)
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
                ed.focus = Some(d.key.clone())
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
                ed.selection = list
            }
            self.p.rect_filled(marquee, 2., ACC.gamma_multiply(0.14));
            border(self.p, marquee, 2., ACC);
        }
        if !u.input(|i| i.pointer.primary_down()) {
            ed.drag = None
        }
    }

    fn device(&mut self, ed: &Editor, d: &Device, id: usize, r: Rect, t: f64) {
        let p = self.p;
        let scene = &ed.work.set.devices[&d.key];
        let pixels = scene.preview(d, t);
        let active = ed.selection.get(&d.key);
        let chosen = |i: usize| active.is_some_and(|a| a.contains(&i));
        let pick = |i: usize| chosen(i) && ed.playback.is_none();
        let k = slot(d);
        let sizes = [
            (592., 185.),
            (100., 155.),
            (96., 88.),
            (210., 190.),
            (580., 215.),
            (96., 88.),
            (61., 88.),
        ];
        let (w, h) = sizes[k];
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
                for tile in art::tiles() {
                    let i = tile.index;
                    let q = body.min + (tile.housing.min - pos2(13., 15.)) * s;
                    let tile_rect = Rect::from_min_size(q, tile.housing.size() * s);
                    let over = self.target(id, Some(i), tile_rect);
                    let ink = rgb(pixels[i]);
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
                for i in 0..2 {
                    let z = if i == 0 {
                        card(0., -36., 13., 27.)
                    } else {
                        card(0., 26., 11., 11.)
                    };
                    let over = self.target(id, Some(i), z.expand(6. * s));
                    if i == 0 && scene.leds[i].effect == Effect::Ripple {
                        for rad in [21., 32.] {
                            p.circle_stroke(
                                z.center(),
                                rad * s,
                                Stroke::new(s, ACC.gamma_multiply(0.36)),
                            );
                        }
                    }
                    let col = if pick(i) { ACC } else { rgb(pixels[i]) };
                    glow(p, z.center(), 18. * s, 21. * s, col.gamma_multiply(0.39));
                    p.rect_filled(z, 6. * s, col);
                    border(p, z, 6. * s, if over || pick(i) { WHITE } else { EDGE });
                }
            }
            2 => {
                crate::graphics::dock_icons::dock(p, pt(0., 0.), 110. * s, EDGE, false);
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
                shell(card(0., 25., 90., 33.), 8. * s);
                line(pt(0., 15.), pt(0., -32.), 5., MUTED);
                p.add(Shape::line(
                    vec![
                        pt(-28., -25.),
                        pt(-13., -30.),
                        pt(0., -32.),
                        pt(13., -30.),
                        pt(28., -25.),
                    ],
                    Stroke::new(5. * s, MUTED),
                ));
            }
            _ => {
                shell(card(0., -10., 41., 60.), 17. * s);
                p.add(Shape::line(
                    vec![
                        pt(-26., 0.),
                        pt(-24., 13.),
                        pt(-15., 24.),
                        pt(0., 28.),
                        pt(15., 24.),
                        pt(24., 13.),
                        pt(26., 0.),
                    ],
                    Stroke::new(2.6 * s, MUTED),
                ));
                line(pt(0., 28.), pt(0., 41.), 2.6, MUTED);
                line(pt(-15., 41.), pt(15., 41.), 2.6, MUTED);
                p.circle_filled(pt(0., 10.), 3.3 * s, EDGE);
                for (i, rgb_value) in pixels.iter().enumerate() {
                    let [x, y] = d.led_point(i);
                    let z = card((x + 0.46) * 3.15, y * 3.65 - 12., 3.2, 12.);
                    let over = self.target(id, Some(i), z.expand(s));
                    p.rect_filled(z, s, rgb(*rgb_value));
                    if pick(i) || over {
                        border(p, z.expand(s), s, if over { WHITE } else { ACC })
                    }
                }
                return;
            }
        }
        let start = if k == 1 { 2 } else { 0 };
        let n = pixels.len();
        let points: Vec<_> = (start..n)
            .map(|i| {
                let [x, y] = d.led_point(i);
                match k {
                    1 => pt(
                        x * if y > 4. {
                            8.3
                        } else if y < -4. {
                            9.5
                        } else {
                            10.8
                        },
                        y * 10. + 4.,
                    ),
                    2 => {
                        let rim = crate::graphics::dock_icons::dock_face(y.atan2(x));
                        pt((rim.x - 12.) * 110. / 24., (rim.y - 12.) * 110. / 24.)
                    }
                    3 => {
                        body.center()
                            + vec2(
                                x * (body.width() * 0.5 - 7. * s) / 8.,
                                y * (body.height() * 0.5 - 7. * s) / 6.,
                            )
                    }
                    _ => pt(8. * x, 25. + 3. * y),
                }
            })
            .collect();
        let closed = k == 2 || k == 3;
        for (j, &xy) in points.iter().enumerate() {
            let i = j + start;
            let a = if j == 0 && !closed {
                xy
            } else {
                xy.lerp(points[(j + points.len() - 1) % points.len()], 0.48)
            };
            let b = if j + 1 == points.len() && !closed {
                xy
            } else {
                xy.lerp(points[(j + 1) % points.len()], 0.48)
            };
            let mut over = false;
            for edge in [a, b] {
                let bounds = Rect::from_two_pos(xy, edge);
                let pad = (if k == 5 { 2.3 } else { 4.8 }) * s;
                over |= self.target(
                    id,
                    Some(i),
                    bounds.expand2(vec2(
                        (pad - bounds.width() / 2.).max(0.),
                        (pad - bounds.height() / 2.).max(0.),
                    )),
                );
            }
            let color = rgb(pixels[i]);
            let width = if k == 5 { 2.8 } else { 3.6 };
            let stroke = |w, col| {
                p.add(Shape::line(vec![a, xy, b], Stroke::new(w * s, col)));
            };
            stroke(
                width + if pick(i) || over { 2.6 } else { 0.6 },
                if over {
                    WHITE
                } else if pick(i) {
                    ACC
                } else {
                    EDGE
                },
            );
            stroke(width, color);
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
        let top = at(
            inside.left(),
            inside.top() + 6. * s,
            inside.width(),
            58. * s,
        );
        let hint = if ed.playback.is_some() {
            "Simulated preview"
        } else if s < 0.76 {
            "Click or drag to select zones"
        } else {
            "Click or drag to select zones   ·   Ctrl to add"
        };
        heading(p, top, "DESK VIEW", hint, s);
        let all = at(
            inside.right() - 259. * s,
            top.center().y - 18. * s,
            120. * s,
            36. * s,
        );
        if action(u, all, "Select all", false, true) {
            ed.selection = devs
                .iter()
                .map(|d| (d.key.clone(), indices(d).collect()))
                .collect();
        }
        if action(u, all.translate(vec2(134. * s, 0.)), "Focus", false, true) {
            let d = devs
                .iter()
                .find(|d| ed.selection.contains_key(&d.key))
                .unwrap_or(&devs[0]);
            ed.focus = Some(d.key.clone());
            ed.selection.retain(|key, _| key == &d.key);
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
            (5, rect(131., 30., 106., 100.), 150.),
            (6, rect(374., 30., 90., 100.), 150.),
            (2, rect(605., 30., 106., 100.), 150.),
            (4, rect(16., 215., 632., 259.), 503.),
            (3, rect(670., 215., 245., 259.), 503.),
            (0, rect(37., 245., 590., 199.), 192.),
            (1, rect(732., 256., 121., 177.), 192.),
        ] {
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
                SLOTS[k].2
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
        let inner = rail.shrink(11. * s);
        let w = inner.width() / devs.len().clamp(1, 7) as f32;
        let mut child = u.new_child(UiBuilder::new().id_salt("studio rail").max_rect(inner));
        ScrollArea::horizontal()
            .auto_shrink([false, false])
            .show(&mut child, |u| {
                let (_, bounds) = u.allocate_space(vec2(w * devs.len() as f32, inner.height()));
                for (i, d) in devs.iter().enumerate() {
                    let card = at(
                        bounds.left() + i as f32 * w,
                        bounds.top(),
                        w,
                        bounds.height(),
                    )
                    .shrink2(vec2(3. * s, 0.));
                    let on = Some(&d.key) == ed.focus.as_ref();
                    let (a, h, z) = hit(u, card, &d.key, name(d));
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
                    let tag = shortened(p, SLOTS[slot(d)].2, card.width() - 6., bold(size));
                    center_text(p, card.center() + vec2(0., 19. * s), &tag, size, ink);
                    if a.on_hover_text(name(d)).clicked() {
                        ed.select(d, indices(d).collect())
                    }
                }
            });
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
        let hint = if ed.playback.is_some() {
            "Simulated preview"
        } else if d.blackwidow() {
            "Click or drag to select keys   ·   Ctrl to add"
        } else {
            "Click or drag to select zones   ·   Ctrl to add"
        };
        label(
            &p,
            header.left() + 164. * s,
            header.center().y,
            hint,
            (17. * s).max(11.5),
            WHITE,
        );
        let mut x = header.right();
        let mut col = |w: f32| {
            x -= w * s;
            let r = at(x, header.top(), w * s, header.height());
            x -= 12. * s;
            r
        };
        let groups = choice(
            u,
            col(166.),
            "groups",
            if d.blackwidow() {
                "Key groups"
            } else {
                "Zones"
            },
            (16. * s).max(12.),
            WHITE,
        );
        menu(u, &groups, |u| {
            ScrollArea::vertical().max_height(300.).show(u, |u| {
                u.set_min_width(152.);
                let mut option = |name: &str, leds: Vec<usize>| {
                    if u.selectable_label(false, name).clicked() {
                        ed.select(d, leds);
                        u.memory_mut(|m| m.close_popup());
                    }
                };
                if d.blackwidow() {
                    option("Function keys", (3..=14).collect());
                    option(
                        "Number pad",
                        indices(d).filter(|i| *i > 21 && i % 22 >= 18).collect(),
                    );
                    option("Arrow keys", vec![104, 125, 126, 127]);
                    option("Media controls", (18..=21).collect());
                }
                for i in indices(d) {
                    option(&zone_name(d, &[i]), vec![i]);
                }
            });
        });
        if d.blackwidow() && action(u, col(128.), "WASD", false, true) {
            ed.select(d, vec![47, 68, 69, 70])
        }
        if d.basilisk() && action(u, col(166.), "Underglow", false, true) {
            ed.select(d, (2..13).collect())
        }
        if action(
            u,
            col(140.),
            if d.blackwidow() {
                "All keys"
            } else {
                "All zones"
            },
            false,
            true,
        ) {
            ed.select(d, indices(d).collect())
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
        assignments
            .sort_by_key(|(d, _, leds)| (leds.len() != 1 || d.pid == BASIC, slot(d) != 2, slot(d)));
        let w = (r.width() - 50. * s) / 3.;
        for (i, (d, b, leds)) in assignments.iter().take(3).enumerate() {
            let a = at(r.left() + i as f32 * w, r.top(), w, r.height()).shrink(5. * s);
            let (res, h, _) = hit(u, a, ("legend", i), effect_name(b.effect));
            p.rect_filled(a, 12., WHITE.gamma_multiply(h * 0.06));
            let color = rgb(SEA[i]);
            let x = a.left() + 23. * s;
            let y = a.center().y - 11. * s;
            p.circle_filled(pos2(x - 12. * s, y), 3.8 * s, color);
            title(p, x, y, effect_name(b.effect), (15. * s).max(11.5), color);
            let caption = format!(
                "{}  ·  {}",
                [
                    "BlackWidow",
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
        let a = Rect::from_center_size(
            pos2(r.right() - 21. * s, r.center().y),
            Vec2::splat(38. * s),
        );
        let (response, h, _) = hit(u, a, "scene assignments", "All assignments");
        glyph(p, a.center(), 0xe70e, 14., mix(MUTED, WHITE, h));
        menu(u, &response.on_hover_text("All assignments"), |u| {
            ScrollArea::vertical().max_height(375.).show(u, |u| {
                for (d, b, leds) in assignments {
                    let text = format!(
                        "{}   ·   {}   ·   {}",
                        effect_name(b.effect),
                        SLOTS[slot(d)].2,
                        zone_name(d, &leds)
                    );
                    if u.selectable_label(false, text).clicked() {
                        self.select(d, leds);
                        u.memory_mut(|m| m.close_popup());
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut run = |events: Vec<Event>| {
            let _ = ctx.run(
                RawInput {
                    events,
                    screen_rect: Some(r.expand(16.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        let mut canvas = Drawing::new(u, r);
                        for (id, d) in devs.iter().enumerate().rev() {
                            canvas.targets.clear();
                            canvas.device(&ed, d, id, r, 0.);
                            let actual: BTreeSet<_> =
                                canvas.targets.iter().filter_map(|z| z.zone).collect();
                            assert_eq!(actual, indices(d).collect());
                        }
                        canvas.select(u, &mut ed, &devs);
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
        let button = |i, pressed| Event::PointerButton {
            pos: point(i),
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        run(vec![]);
        run(vec![Event::PointerMoved(point(68)), button(68, true)]);
        run(vec![Event::PointerMoved(point(70))]);
        run(vec![button(70, false)]);
        assert_eq!(ed.selection[&devs[0].key], vec![68, 69, 70]);
    }
}

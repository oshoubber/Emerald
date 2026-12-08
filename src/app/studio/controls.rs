use super::*;

pub(super) fn menu<T>(u: &Ui, res: &Response, contents: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    let id = res.id.with("menu");
    if res.clicked() {
        u.memory_mut(|m| m.toggle_popup(id));
    }
    let side = if res.rect.center().y > u.ctx().screen_rect().center().y {
        AboveOrBelow::Above
    } else {
        AboveOrBelow::Below
    };
    popup::popup_above_or_below_widget(
        u,
        id,
        res,
        side,
        popup::PopupCloseBehavior::CloseOnClickOutside,
        contents,
    )
}
pub(super) fn choice(u: &Ui, r: Rect, key: &str, text: &str, size: f32, col: C) -> Response {
    let (a, h, d) = hit(u, r, key, text);
    let p = u.painter();
    glass(p, r.shrink(d), 10., 0., h, c(0x152930));
    title(
        p,
        r.left() + 10.,
        r.center().y,
        &shortened(p, text, r.width() - 32., bold(size)),
        size,
        col,
    );
    glyph(p, pos2(r.right() - 15., r.center().y), 0xe70d, 11., MUTED);
    a
}
fn colors(u: &Ui, r: Rect, b: &mut Brush, show_gradient: bool) {
    let p = u.painter();
    let custom = show_gradient && b.gradient.is_some();
    let automatic = show_gradient && !custom && !b.effect.colored();
    let y = r.center().y;
    let l = r.left() + 11.;
    let end = r.right() - if show_gradient { 37. } else { 11. };
    if show_gradient
        && icon(
            u,
            at(r.right() - 24., y - 12., 24., 24.),
            if custom {
                "Reset colors"
            } else {
                "Use three colors"
            },
            if custom { 0xe72c } else { 0xe710 },
        )
    {
        b.gradient = if custom { None } else { Some(SEA) };
        return;
    }
    if automatic {
        let a = at(r.left(), y - 12., end - r.left() + 10., 24.);
        let text = match b.effect {
            Effect::Fire => "Flame",
            Effect::AudioMeter => "Meter",
            _ => "Rainbow",
        };
        let (res, h, _) = hit(u, a, "gradient", text);
        p.rect_filled(a, 9., WHITE.gamma_multiply(0.06 + h * 0.06));
        center_text(p, a.center(), text, 12., ICE);
        if res.on_hover_text("Choose a custom gradient").clicked() {
            b.gradient = Some(SEA)
        }
        return;
    }
    let shades = if custom {
        b.gradient.unwrap()
    } else {
        [b.color; 3]
    };
    let mut mesh = Mesh::default();
    let xs = [l, (l + end) * 0.5, end];
    for (&x, color) in xs.iter().zip(shades) {
        for z in [-3.5, 3.5] {
            mesh.colored_vertex(pos2(x, y + z), rgb(color));
        }
    }
    for n in [0, 2] {
        mesh.add_triangle(n, n + 1, n + 2);
        mesh.add_triangle(n + 1, n + 2, n + 3);
    }
    if custom {
        p.add(Shape::mesh(mesh));
    }
    for (i, &x) in xs.iter().enumerate() {
        if !custom && i != 1 {
            continue;
        }
        let q = pos2(x, y);
        let rect = if custom {
            Rect::from_center_size(q, Vec2::splat(23.))
        } else {
            at(l - 9., y - 12., end - l + 18., 24.)
        };
        let (res, h, d) = hit(u, rect, ("color", i), "Choose color");
        let col = if custom {
            &mut b.gradient.as_mut().unwrap()[i]
        } else {
            &mut b.color
        };
        if custom {
            p.circle(q, 8. + 1.4 * h - d, rgb(*col), Stroke::new(1.6_f32, WHITE));
        } else {
            glass(p, rect.shrink(d), 9., 0., h, c(0x152930));
            p.rect_filled(at(rect.left() + 6., y - 8., 22., 16.), 5., rgb(*col));
            title(p, rect.left() + 36., y, &hex(*col), 12., WHITE);
            glyph(p, pos2(rect.right() - 13., y), 0xe70d, 10., MUTED);
        }
        if !custom
            && u.ctx()
                .data_mut(|d| d.remove_temp::<bool>(Id::new("preview picker")))
                .unwrap_or(false)
        {
            u.memory_mut(|m| m.open_popup(res.id.with("menu")));
        }
        menu(u, &res, |u| picker(u, res.id, col));
    }
}

type Hsv = egui::ecolor::Hsva;
fn bytes(h: Hsv) -> [u8; 3] {
    h.to_rgb().map(|x| (x * 255.).round() as u8)
}

// Interpolate in display RGB. Retain hue when dragging through gray or black.
fn picker(u: &mut Ui, id: Id, col: &mut [u8; 3]) {
    let cache = id.with("hsv");
    let mut hsv = u
        .data(|d| d.get_temp::<Hsv>(cache))
        .filter(|v| bytes(*v) == *col)
        .unwrap_or_else(|| Hsv::from_rgb(col.map(|v| f32::from(v) / 255.)));
    let w = u.available_width().clamp(196., 360.);
    u.set_width(w);
    u.add_space(4.);
    for hue in [false, true] {
        let (rect, res) = u.allocate_exact_size(
            vec2(w, if hue { 16. } else { 134. }),
            Sense::click_and_drag(),
        );
        if let Some(pt) = res.interact_pointer_pos() {
            let x = ((pt.x - rect.left()) / w).clamp(0., 1.);
            if hue {
                hsv.h = x;
            } else {
                hsv.s = x;
                hsv.v = ((rect.bottom() - pt.y) / rect.height()).clamp(0., 1.);
            }
            *col = bytes(hsv);
        }
        res.on_hover_cursor(CursorIcon::Crosshair);
        let mut mesh = Mesh::default();
        for i in 0..=240u32 {
            let x = i as f32 / 240.;
            let edge = (8. - w * x.min(1. - x)).max(0.);
            let inset = 8. - (64. - edge * edge).sqrt();
            for y in [inset, rect.height() - inset] {
                let shade = if hue {
                    Hsv::new(x, 1., 1., 1.)
                } else {
                    Hsv::new(hsv.h, x, 1. - y / rect.height(), 1.)
                };
                mesh.colored_vertex(rect.min + vec2(x * w, y), rgb(bytes(shade)));
            }
            if i > 0 {
                let k = 2 * i;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k + 1, k);
            }
        }
        let p = u.painter();
        p.add(Shape::mesh(mesh));
        let center = rect.shrink(4.).clamp(
            rect.min
                + if hue {
                    vec2(w * hsv.h, 8.)
                } else {
                    vec2(w * hsv.s, rect.height() * (1. - hsv.v))
                },
        );
        p.circle_stroke(center, 6., Stroke::new(3_f32, C::from_black_alpha(140)));
        p.circle_stroke(center, 6., Stroke::new(1.6_f32, C::WHITE));
        u.add_space(8.);
    }
    u.data_mut(|d| d.insert_temp(cache, hsv));
    let edit = id.with("hex");
    let mut code = if u.memory(|m| m.has_focus(edit)) {
        u.data(|d| d.get_temp::<String>(edit))
            .unwrap_or_else(|| hex(*col))
    } else {
        hex(*col)
    };
    u.horizontal(|u| {
        let (r, _) = u.allocate_exact_size(vec2(29., 24.), Sense::hover());
        u.painter().rect_filled(r, 7., rgb(*col));
        u.label("Hex");
        if u.add(
            TextEdit::singleline(&mut code)
                .id(edit)
                .desired_width(u.available_width() - 10.)
                .char_limit(7),
        )
        .changed()
            && let Some(v) = from_hex(&code)
        {
            *col = v;
        }
    });
    u.data_mut(|d| d.insert_temp(edit, code));
    u.add_space(3.);
}
#[derive(Clone, Copy)]
enum Control {
    Effect,
    Source(&'static str, &'static str),
    Colors,
    Speed,
    Width,
    Angle,
    Level,
}
fn controls(
    b: Brush,
    d: &Device,
    count: usize,
    mixed: bool,
    whole: bool,
    focus: bool,
) -> Vec<Control> {
    use crate::model::Effect::*;
    let mut list = vec![Control::Effect];
    if mixed || b.effect == Off {
        return list;
    }
    match b.effect {
        AudioMeter => list.push(Control::Source("Audio source", "System audio")),
        Ambient => list.push(Control::Source("Source", "Primary display")),
        Reactive | Ripple => list.push(Control::Source(
            "Trigger",
            if d.blackwidow() {
                "Key press"
            } else {
                "Mouse click"
            },
        )),
        _ => {}
    }
    if b.effect != Ambient && (!whole || b.effect.colored()) {
        list.push(Control::Colors)
    }
    if !matches!(b.effect, Static | Ambient) && (!whole || matches!(b.effect, Spectrum | Breathing))
    {
        list.push(Control::Speed);
    }
    if !whole {
        if matches!(b.effect, Wave | Tidal | Ripple | Radiate) {
            list.push(Control::Width)
        }
        if matches!(b.effect, Wave | Tidal | Fire | Wheel | Ambient)
            || (b.effect == AudioMeter && count > 1)
        {
            list.push(Control::Angle)
        }
        if !focus || list.len() < 4 {
            list.push(Control::Level)
        }
    }
    list
}

impl Editor {
    pub(super) fn inspector(&mut self, u: &Ui, r: Rect, devs: &[Device], s: f32, focus: bool) {
        let p = u.painter();
        let first = devs.iter().find(|d| self.selection.contains_key(&d.key));
        let Some((d, (mut b, mixed))) = first.zip(self.brush()) else {
            center_text(
                p,
                r.center(),
                "Select a lighting zone",
                (17. * s).max(13.),
                MUTED,
            );
            return;
        };
        let before = b;
        let mut change = false;
        let basic = devs
            .iter()
            .find(|d| d.pid == BASIC && self.selection.contains_key(&d.key));
        let whole = basic.is_some();
        let count = self.selection.values().map(Vec::len).sum::<usize>();
        let multiple = self.selection.len() > 1;
        let title_text = if multiple {
            format!("{} devices", self.selection.len())
        } else {
            name(d).into()
        };
        let zone = if multiple {
            format!("{count} zones")
        } else {
            zone_name(d, &self.selection[&d.key])
        };
        let units = if !multiple && d.blackwidow() {
            "key"
        } else {
            "zone"
        };
        let summary = format!(
            "{count} {units}{} selected",
            if count == 1 { "" } else { "s" }
        );
        let font = (16. * s).max(12.);
        let mut area = r.shrink2(vec2(27. * s, 12. * s));
        if focus {
            let a = Rect::from_center_size(
                pos2(area.left() + 24. * s, r.center().y),
                Vec2::splat(50. * s),
            );
            p.rect_filled(a, 10., ACC.gamma_multiply(0.15));
            border(p, a, 10., ACC);
            if d.blackwidow() && zone.chars().count() <= 3 {
                center_text(p, a.center(), &zone, 20. * s, ACC)
            } else {
                device_glyph(p, a.center(), device_icon(d), 24. * s, ACC)
            }
            let x = a.right() + 15. * s;
            let tag = if count == 1 && zone.len() > 3 {
                &zone
            } else {
                &summary
            };
            title(
                p,
                x,
                r.center().y - 13. * s,
                &shortened(p, tag, 177. * s, bold(18. * s)),
                18. * s,
                WHITE,
            );
            label(
                p,
                x,
                r.center().y + 16. * s,
                &shortened(p, &title_text, 177. * s, bold(font)),
                font,
                MUTED,
            );
            area.min.x += 252. * s;
            p.vline(
                area.left(),
                area.shrink(8. * s).y_range(),
                Stroke::new(1.0_f32, LINE),
            );
            area.min.x += 22. * s;
        } else {
            let y = r.top();
            let x = area.left();
            title(
                p,
                x,
                y + 32. * s,
                &shortened(
                    p,
                    &title_text.to_uppercase(),
                    area.width(),
                    bold(13. * s.max(0.85)),
                ),
                13. * s.max(0.85),
                ACC,
            );
            title(
                p,
                x,
                y + 72. * s,
                &shortened(p, &zone, area.width(), bold(27. * s)),
                27. * s,
                WHITE,
            );
            label(p, x, y + 107. * s, &summary, font, MUTED);
            area.min.y = y + 132. * s;
            p.hline(area.x_range(), area.top(), Stroke::new(1.0_f32, LINE));
            area.max.y -= 60. * s;
            p.hline(area.x_range(), area.bottom(), Stroke::new(1.0_f32, LINE));
            let y = area.bottom() + 33. * s;
            let caption = if self.clipboard == Some(b) && !mixed {
                "Copied"
            } else {
                "Copy"
            };
            if action(
                u,
                at(x, y - 19. * s, area.width() * 0.46, 38. * s),
                caption,
                false,
                !mixed,
            ) {
                self.clipboard = Some(b)
            }
            let paste = self
                .clipboard
                .filter(|b| basic.is_none_or(|d| d.effects.contains(&b.effect)));
            if action(
                u,
                at(
                    x + area.width() * 0.53,
                    y - 19. * s,
                    area.width() * 0.47,
                    38. * s,
                ),
                "Paste",
                false,
                paste.is_some(),
            ) {
                b = paste.unwrap();
                change = true;
            }
        }
        let mut controls = controls(b, d, count, mixed, whole, focus);
        if mixed
            && self.selection.iter().all(|(key, indices)| {
                self.work.set.devices.get(key).is_some_and(|scene| {
                    indices.iter().all(|&i| {
                        scene.leds.get(i).is_some_and(|brush| {
                            !matches!(
                                brush.effect,
                                Effect::Off | Effect::Static | Effect::AudioMeter | Effect::Ambient
                            )
                        })
                    })
                })
            })
        {
            controls.push(Control::Speed);
        }
        let mut edited_speed = false;
        let n = controls.len();
        let ratios = controls
            .iter()
            .map(|v| match v {
                Control::Effect => 1.25,
                Control::Colors => 1.14,
                _ => 1.0,
            })
            .sum::<f32>();
        let gap = 20. * s;
        let mut x = area.left();
        let step = (area.height() / n as f32).min(108. * s);
        for (i, control) in controls.into_iter().enumerate() {
            let cell = if focus {
                let f = match control {
                    Control::Effect => 1.25,
                    Control::Colors => 1.14,
                    _ => 1.,
                };
                let w = ((area.width() - gap * (n - 1) as f32) * f / ratios).min(305. * s);
                let a = at(x, area.top(), w, area.height());
                x += w + gap;
                a
            } else {
                at(
                    area.left(),
                    area.top() + i as f32 * step,
                    area.width(),
                    step,
                )
            };
            let dy = (cell.height() * 0.25).min(23. * s);
            let y = cell.center().y - dy;
            let cy = cell.center().y + dy * 0.68;
            let h = (cell.height() * 0.53).min(43. * s);
            let rect = at(cell.left(), cy - h * 0.5, cell.width(), h);
            let heading = |tag: &str| label(p, cell.left(), y, tag, font, MUTED);
            match control {
                Control::Effect => {
                    heading(if whole { "Basic effect" } else { "Effect" });
                    let res = choice(
                        u,
                        rect,
                        "effect",
                        if mixed {
                            "Mixed effects"
                        } else {
                            effect_name(b.effect)
                        },
                        font,
                        ACC,
                    );
                    menu(u, &res, |u| {
                        u.set_min_width(204.);
                        let mut list = vec![
                            Effect::Static,
                            Effect::Wave,
                            Effect::Spectrum,
                            Effect::Breathing,
                        ];
                        list.extend(Effect::EXTRA);
                        list.push(Effect::Off);
                        ScrollArea::vertical()
                            .max_height((u.ctx().screen_rect().height() * 0.48).min(400.))
                            .show(u, |u| {
                                for e in list {
                                    if basic.is_some_and(|d| !d.effects.contains(&e)) {
                                        continue;
                                    }
                                    let (_, r) = u.allocate_space(vec2(u.available_width(), 29.));
                                    let (a, h, _) = hit(u, r, effect_name(e), effect_name(e));
                                    let active = !mixed && b.effect == e;
                                    u.painter().rect_filled(
                                        r,
                                        7.,
                                        WHITE.gamma_multiply(if active { 0.11 } else { 0.08 * h }),
                                    );
                                    effect_glyph(
                                        u.painter(),
                                        r.left_center() + vec2(15., 0.),
                                        e,
                                        17.,
                                        ACC,
                                    );
                                    title(
                                        u.painter(),
                                        r.left() + 34.,
                                        r.center().y,
                                        effect_name(e),
                                        14.,
                                        if active { ACC } else { WHITE },
                                    );
                                    if a.clicked() {
                                        b.effect = e;
                                        change = true;
                                        u.memory_mut(|m| m.close_popup())
                                    }
                                }
                            });
                    });
                }
                Control::Source(tag, v) => {
                    heading(tag);
                    title(
                        p,
                        cell.left(),
                        cy,
                        &shortened(
                            p,
                            if multiple && tag == "Trigger" {
                                "Device input"
                            } else {
                                v
                            },
                            cell.width(),
                            bold(font),
                        ),
                        font,
                        WHITE,
                    );
                }
                Control::Colors => {
                    heading(if b.effect == Effect::AudioMeter {
                        "Quiet → Loud"
                    } else if b.effect == Effect::Static || whole {
                        "Color"
                    } else {
                        "Colors"
                    });
                    let custom = !whole && b.effect != Effect::Static;
                    colors(u, rect, &mut b, custom);
                }
                _ => {
                    let (tag, mut v, min, max) = match control {
                        Control::Speed => (
                            if b.effect == Effect::AudioMeter {
                                "Sensitivity"
                            } else {
                                "Speed"
                            },
                            b.speed as u16,
                            20,
                            100,
                        ),
                        Control::Width => ("Width", b.width as u16, 10, 100),
                        Control::Level => ("Intensity", b.intensity as u16, 0, 100),
                        _ => ("Angle", b.angle, 0, 360),
                    };
                    heading(tag);
                    right(
                        p,
                        cell.right(),
                        y,
                        &format!("{v}{}", if max == 360 { "°" } else { "%" }),
                        font,
                        ACC,
                    );
                    let mut track = rect.expand2(vec2(4., 0.));
                    let midpoint = (tag == "Speed").then_some(u16::from(WAVE_DEFAULT));
                    if midpoint.is_some() {
                        track = track.translate(vec2(0., cell.center().y - track.center().y));
                        center_text(
                            p,
                            pos2(track.center().x, cell.bottom() - 8. * s),
                            "Default",
                            (12. * s).max(10.),
                            MUTED,
                        );
                    }
                    if scaled_slider(u, track, tag, &mut v, min..=max, 1, midpoint) {
                        match control {
                            Control::Speed => {
                                b.speed = v as u8;
                                edited_speed = true;
                            }
                            Control::Width => b.width = v as u8,
                            Control::Level => b.intensity = v as u8,
                            _ => b.angle = v,
                        }
                    }
                }
            }
        }
        if mixed && !focus && n == 1 {
            paragraph(
                p,
                area.left(),
                area.top() + step + 6.,
                area.width(),
                "Choose an effect to replace the selected assignments.",
                MUTED,
            );
        }
        if edited_speed {
            self.edit_brushes(u.input(|i| i.pointer.primary_down()), |brush| {
                brush.speed = b.speed
            });
        } else if before != b || change {
            if whole {
                b = Brush {
                    effect: b.effect,
                    color: b.color,
                    speed: b.speed,
                    ..Default::default()
                }
            }
            self.paint(b, u.input(|i| i.pointer.primary_down()));
        }
    }
}

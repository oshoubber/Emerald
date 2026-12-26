//! The desk inspector keeps layer navigation independent of the effect controls.
use super::*;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(in crate::app::studio) struct Stack {
    expanded: bool,
    pub(super) blending: bool,
    pub(in crate::app::studio) reveal: bool,
    dragging: Option<(Id, usize)>,
    #[cfg(feature = "visual-fixtures")]
    end: bool,
}

pub(super) fn button(
    u: &Ui,
    rect: Rect,
    text: &str,
    color: C,
    size: f32,
    outline: bool,
) -> Response {
    let (res, h, press) = hit(u, rect, text, text);
    let face = rect.shrink(press);
    let tint = if outline { 0.07 } else { 0. };
    u.painter()
        .rect_filled(face, 10., color.gamma_multiply(tint + h * 0.1));
    if outline {
        border(u.painter(), face, 10., color.gamma_multiply(0.29 + h * 0.4));
    }
    center_text(
        u.painter(),
        face.center(),
        text,
        size,
        mix(color, WHITE, h * 0.6),
    );
    res
}

fn escape(u: &Ui) -> bool {
    u.is_enabled()
        && !u.memory(|m| m.any_popup_open())
        && u.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

fn effect_ink(e: Effect) -> C {
    match e {
        Effect::Static | Effect::Ripple | Effect::Wave | Effect::Radiate => ACC,
        Effect::Starlight | Effect::Spectrum => c(0xc3abff),
        Effect::Fire | Effect::Reactive => c(0xffb58d),
        Effect::Tidal | Effect::Wheel => SKY,
        Effect::Off => MUTED,
        _ => ICE,
    }
}

impl Editor {
    #[cfg(feature = "visual-fixtures")]
    pub(in crate::app::studio) fn seven_snapshot(&mut self, d: &Device) {
        for effect in [
            Effect::Wave,
            Effect::Tidal,
            Effect::Breathing,
            Effect::Reactive,
            Effect::AudioMeter,
            Effect::Starlight,
            Effect::Ripple,
        ] {
            let wheel = matches!(
                effect,
                Effect::Ripple | Effect::Breathing | Effect::AudioMeter
            );
            self.select(d, if wheel { vec![0] } else { indices(d).collect() });
            self.add_layer(effect);
        }
        self.edit_brushes(false, |b| {
            b.gradient = Some(SEA);
            b.width = 35;
            b.speed = 50;
        });
        self.layer_edit(d, Edit::Opacity(6, 75), false);
        if std::env::args().any(|a| a == "--layer-wave") {
            self.activate(d, Some(0));
            self.stack.reveal = true;
        }
        self.stack.expanded = std::env::args().any(|a| a == "--layer-expand");
        self.stack.blending = std::env::args().any(|a| a == "--layer-blend");
        self.stack.end = std::env::args().any(|a| a == "--layer-end");
    }

    // Return the top edge of the fixed property area. Expanded mode owns the panel.
    pub(in crate::app::studio) fn desk_stack(
        &mut self,
        u: &mut Ui,
        d: &Device,
        r: Rect,
        device: &str,
        zone: &str,
        basic_only: bool,
    ) -> Option<f32> {
        let p = &u.painter().clone();
        let k = r.width() / 400.;
        let x = r.left();
        let y = r.top();
        let rect = |a, b, w, h| at(x + a * k, y + b * k, w * k, h * k);
        let multiple = self.selection.len() > 1;
        let n = if multiple {
            0
        } else {
            self.work.set.devices[&d.key].layers.len()
        };
        let active = self.active_index(&d.key);
        let small = (15. * k).max(11.);
        let h = (17. * k).max(12.);
        let show_base = n > 0 || active.is_some();
        let w = if show_base { 232. } else { 348. };
        title(
            p,
            x + 26. * k,
            y + 31. * k,
            &shortened(p, device, w * k, bold(small)),
            small,
            MUTED,
        );
        title(
            p,
            x + 25. * k,
            y + 64. * k,
            &shortened(p, zone, 348. * k, bold(28. * k)),
            28. * k,
            WHITE,
        );
        if show_base {
            if active.is_some() {
                if button(
                    u,
                    rect(264., 14., 110., 34.),
                    "Edit base",
                    ICE,
                    small,
                    false,
                )
                .clicked()
                {
                    self.layer_edit(d, Edit::Select(None), false);
                    u.ctx().request_discard("Show the selected base settings");
                    return None;
                }
            } else {
                right(p, r.right() - 26. * k, y + 31. * k, "Base", small, ACC);
            }
        }
        p.hline(
            x + 26. * k..=r.right() - 26. * k,
            y + 94. * k,
            Stroke::new(1_f32, WHITE.gamma_multiply(0.15)),
        );
        if basic_only {
            return Some(y + 95. * k);
        }
        let section = if multiple {
            if active.is_some() {
                "New layers"
            } else {
                "Base effects"
            }
        } else {
            "Layers"
        };
        title(p, x + 26. * k, y + 126. * k, section, h, WHITE);
        if !multiple {
            let count = n.to_string();
            let w = (p.layout_no_wrap(count.clone(), bold(small), WHITE).size().x + 12. * k)
                .max(26. * k);
            let badge = at(x + 92. * k, y + 115. * k, w, 22. * k);
            p.rect_filled(badge, 10., WHITE.gamma_multiply(0.085));
            center_text(p, badge.center(), &count, small, MINT);
        }
        if n == 0 {
            self.stack.expanded = false;
        }
        if n > 0
            && (button(
                u,
                rect(150., 107., 94., 38.),
                if self.stack.expanded {
                    "Collapse"
                } else {
                    "Expand"
                },
                if self.stack.expanded { ACC } else { ICE },
                small,
                false,
            )
            .clicked()
                || (self.stack.expanded && escape(u)))
        {
            self.stack.expanded = !self.stack.expanded;
            self.stack.reveal = true;
            self.stack.dragging = None;
            u.ctx().request_discard("Update layer list size");
        }
        let mut add = button(
            u,
            rect(254., 108., 120., 36.),
            "+ Add layer",
            ACC,
            small,
            true,
        );
        add.rect = at(
            add.rect.right() - 224.,
            add.rect.top() + 4.,
            224.,
            add.rect.height(),
        );
        #[cfg(feature = "visual-fixtures")]
        if self.demo && std::env::args().any(|a| a == "--layer-new") {
            u.memory_mut(|m| m.open_popup(add.id.with("menu")));
        }
        if let Some(e) = effect_menu(u, &add, None, |_| true) {
            self.layer_edit(d, Edit::Add(e), false);
            self.stack.reveal = true;
            u.ctx().request_discard("Show the newly added layer");
            return None;
        }

        let expanded = self.stack.expanded;
        let list_top = y + 155. * k;
        let list_height = if expanded {
            r.bottom() - list_top - 92. * k
        } else {
            (n as f32 * 59.).min(209.) * k
        };
        if n > 0 {
            let list = at(x + 20. * k, list_top, r.width() - 40. * k, list_height);
            if let Some(edit) =
                self.stack
                    .list(u, list, d, &self.work.set.devices[&d.key].layers, active, k)
            {
                let select = matches!(edit, Edit::Select(_));
                self.layer_edit(d, edit, false);
                if select {
                    self.stack.reveal = true;
                }
                u.ctx().request_discard("Update layer controls");
                return None;
            }
        }
        if expanded {
            let mid = r.bottom() - 41. * k;
            let rule = r.bottom() - 78. * k;
            p.hline(
                x + 26. * k..=r.right() - 26. * k,
                rule,
                Stroke::new(1_f32, LINE),
            );
            grip(p, pos2(x + 36. * k, mid), k, MUTED);
            label(p, x + 56. * k, mid, "Drag to reorder", small, MUTED);
            let name = active.map_or("base", |i| {
                effect_name(self.work.set.devices[&d.key].layers[i].brush.effect)
            });
            let text = shortened(p, &format!("Edit {name}"), 134. * k, bold(small));
            if button(
                u,
                at(r.right() - 180. * k, mid - 18. * k, 154. * k, 36. * k),
                &text,
                ACC,
                small,
                true,
            )
            .clicked()
            {
                self.stack.expanded = false;
                self.stack.reveal = true;
                u.ctx().request_discard("Return to layer settings");
            }
            return None;
        }
        Some(list_top + list_height + 10. * k)
    }

    // Properties belong to the active overlay. The base keeps its own intensity control.
    pub(in crate::app::studio) fn layer_properties(
        &mut self,
        u: &Ui,
        d: &Device,
        area: &mut Rect,
        k: f32,
    ) -> bool {
        let Some(index) = self
            .active_index(&d.key)
            .filter(|_| self.selection.len() == 1)
        else {
            return false;
        };
        let layer = &self.work.set.devices[&d.key].layers[index];
        let p = u.painter();
        let font = (16. * k).max(11.);
        let tag = MODES.iter().find(|(m, _)| *m == layer.blend).unwrap().1;
        let left = area.left();
        if !self.stack.blending {
            let row = at(left, area.bottom() - 59. * k, area.width(), 55. * k);
            let (res, h, press) = hit(u, row, "layer blending", "Blend & intensity");
            p.rect_filled(row.shrink(press), 10., WHITE.gamma_multiply(0.08 * h));
            title(
                p,
                left,
                row.center().y,
                "Blend & intensity",
                font,
                mix(WHITE, ACC, h),
            );
            right(
                p,
                row.right() - 28. * k,
                row.center().y,
                &format!("{tag}  ·  {}%", layer.opacity),
                font,
                MUTED,
            );
            glyph(
                p,
                row.right_center() - vec2(10. * k, 0.),
                0xe76c,
                12. * k,
                MUTED,
            );
            if res.clicked() {
                self.stack.blending = true;
                u.ctx().request_discard("Show blend controls");
            }
            area.max.y = row.top();
            return false;
        }
        let height = (area.height() / 4.1).min(88. * k);
        let line = |j: f32| at(left, area.top() + j * height, area.width(), height);
        let back = line(0.);
        let (res, h, press) = hit(u, back, "effect settings", "Back to effect settings");
        let ink = mix(ACC, WHITE, h);
        glyph(
            p,
            back.left_center() + vec2(9. * k - press, 0.),
            0xe72b,
            16. * k,
            ink,
        );
        title(
            p,
            left + 29. * k,
            back.center().y,
            &format!("{} settings", effect_name(layer.brush.effect)),
            font,
            ink,
        );
        if res.clicked() || escape(u) {
            self.stack.blending = false;
            u.ctx().request_discard("Show effect settings");
            return true;
        }
        let mut edit = None;
        let mode = line(1.);
        title(p, left, mode.top() + 9. * k, "Blend mode", font, WHITE);
        let modes = at(left, mode.top() + 29. * k, area.width(), 40. * k);
        p.rect_filled(modes, 20., C::from_black_alpha(84));
        border(p, modes, 20., WHITE.gamma_multiply(0.13));
        for (j, (m, t)) in MODES.into_iter().enumerate() {
            let w = modes.width() / 4.;
            let rect = at(left + j as f32 * w, modes.top(), w, modes.height()).shrink(2.);
            let (res, h, press) = hit(u, rect, ("blend", j), t);
            let on = anim(u, res.id.with("selected"), layer.blend == m);
            p.rect_filled(
                rect.shrink(press),
                18.,
                MINT.gamma_multiply(on * 0.14 + h * 0.07),
            );
            border(p, rect, 18., MINT.gamma_multiply(on * 0.56));
            center_text(
                p,
                rect.center(),
                t,
                (14. * k).max(10.),
                mix(MUTED, MINT, on.max(h)),
            );
            if res.clicked() && layer.blend != m {
                edit = Some(Edit::Blend(index, m));
            }
        }
        let mut intensity = None;
        for (j, (t, v)) in [
            ("Layer opacity", layer.opacity),
            ("Effect intensity", layer.brush.intensity),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = line(j as f32 + 2.15);
            let y = cell.top() + 13. * k;
            title(p, left, y, t, font, WHITE);
            right(p, cell.right(), y, &format!("{v}%"), font, ACC);
            let mut value = u16::from(v);
            if scaled_slider(
                u,
                at(left - 4., y + 8. * k, area.width() + 8., 38. * k),
                t,
                &mut value,
                0..=100,
                1,
                None,
            ) {
                if j == 0 {
                    edit = Some(Edit::Opacity(index, value as u8));
                } else {
                    intensity = Some(value as u8);
                }
            }
        }
        let held = u.input(|i| i.pointer.primary_down());
        if let Some(edit) = edit {
            self.layer_edit(d, edit, held);
        }
        if let Some(v) = intensity {
            self.edit_brushes(held, |b| b.intensity = v);
        }
        true
    }
}

fn grip(p: &Painter, pt: Pos2, k: f32, ink: C) {
    for y in [-5., 0., 5.] {
        for x in [-2.25, 2.25] {
            p.circle_filled(pt + vec2(x, y) * k, 1.3 * k, ink);
        }
    }
}

fn row_menu(u: &Ui, mut res: Response, index: usize, count: usize) -> Option<Edit> {
    let mut edit = None;
    res.rect = at(
        res.rect.right() - 165.,
        res.rect.top(),
        165.,
        res.rect.height(),
    );
    menu(u, &res, |u| {
        u.set_width(145.);
        for (name, action) in [
            (
                "Move up",
                (index + 1 < count).then_some(Edit::Move(index, index + 1)),
            ),
            (
                "Move down",
                index.checked_sub(1).map(|i| Edit::Move(index, i)),
            ),
            ("Remove layer", Some(Edit::Remove(index))),
        ] {
            let Some(action) = action else {
                continue;
            };
            let (_, r) = u.allocate_space(vec2(145., 31.));
            let (a, h, press) = hit(u, r, name, name);
            u.painter()
                .rect_filled(r.shrink(press), 7., WHITE.gamma_multiply(0.09 * h));
            title(
                u.painter(),
                r.left() + 9.,
                r.center().y,
                name,
                13.,
                if matches!(action, Edit::Remove(_)) {
                    ERROR_RED
                } else {
                    WHITE
                },
            );
            if a.clicked() {
                edit = Some(action);
                u.memory_mut(|m| m.close_popup());
            }
        }
    });
    edit
}

fn drop_index(rows: usize, pitch: f32, y: f32) -> usize {
    rows - 1 - ((y / pitch).floor() as usize).min(rows - 1)
}

impl Stack {
    fn list(
        &mut self,
        u: &mut Ui,
        r: Rect,
        d: &Device,
        layers: &[EffectLayer],
        active: Option<usize>,
        k: f32,
    ) -> Option<Edit> {
        let count = layers.len();
        let open = anim(u, u.id().with("expanded stack"), self.expanded);
        let pitch = if self.expanded {
            (r.height() / 7.).min(72. * k)
        } else {
            59. * k
        };
        let max = (count as f32 * pitch - r.height()).max(0.);
        let mut child = u.new_child(UiBuilder::new().max_rect(r).id_salt((
            "layer list",
            &d.key,
            self.expanded,
        )));
        child.set_clip_rect(child.clip_rect().intersect(r));
        child.multiply_opacity(1. - 0.52 * (f32::from(self.expanded) - open).abs());
        let style = &mut child.spacing_mut().scroll;
        style.floating = true;
        style.floating_width = 3.;
        style.bar_width = 6.;
        style.dormant_handle_opacity = 0.8;
        style.dormant_background_opacity = 0.14;
        style.floating_allocated_width = 0.;
        let mut scroll = ScrollArea::vertical()
            .id_salt("layer scroll")
            .auto_shrink([false, false])
            .drag_to_scroll(false);
        if self.reveal {
            let center = active.map_or(0., |i| (count - i) as f32 * pitch - pitch * 0.5);
            scroll = scroll.vertical_scroll_offset((center - r.height() * 0.5).clamp(0., max));
            self.reveal = false;
        }
        #[cfg(feature = "visual-fixtures")]
        if self.end {
            scroll = scroll.vertical_scroll_offset(max);
            self.end = false;
        }
        let mut change = None;
        let mut automatic = 0.;
        let mut result = scroll.show_viewport(&mut child, |ui, view| {
            ui.set_height(count as f32 * pitch);
            let origin = ui.max_rect().top();
            let start = (view.min.y / pitch).floor() as usize;
            let end = ((view.max.y / pitch).ceil() as usize).min(count);
            let width = r.width() - if max > 0.5 { 12. * k } else { 0. };
            for n in start..end {
                let index = count - 1 - n;
                let layer = &layers[index];
                let row = at(r.left(), origin + n as f32 * pitch, width, pitch)
                    .shrink2(vec2(k, if self.expanded { 3.4 * k } else { k }));
                let mut item =
                    ui.new_child(UiBuilder::new().id_salt(("layer", index)).max_rect(row));
                let visibility = (row.intersect(r).height() / row.height()).clamp(0., 1.);
                // Fade partial rows into the glass without an opaque strip masking the background.
                item.multiply_opacity(visibility * visibility);
                let u = &item;
                let p = u.painter();
                let y = row.center().y;
                let icon_w = 39. * k;
                let handle = at(row.left(), row.top(), icon_w, row.height());
                let drag = u
                    .interact(handle, u.id().with("reorder"), Sense::drag())
                    .on_hover_cursor(CursorIcon::Grab);
                if drag.drag_started() {
                    self.dragging = Some((drag.id, index));
                }
                let dragging = drag.dragged();
                let area = at(
                    handle.right(),
                    row.top(),
                    row.width() - icon_w * 3.,
                    row.height(),
                );
                let effect = layer.brush.effect;
                let name = effect_name(effect);
                let zones: Vec<_> = indices(d)
                    .filter(|&i| layer.zones.get(i) == Some(&true))
                    .collect();
                let scope = if d.basilisk() && zones.len() == d.led_count() {
                    "Whole mouse".into()
                } else {
                    zone_name(d, &zones)
                };
                let (select, h, press) = hit(u, area, "edit", &format!("{name} · {scope}"));
                let on = active == Some(index);
                let chosen = anim(u, select.id.with("on"), on);
                let face = row.shrink(press);
                let radius = 13. * k;
                if self.expanded || on {
                    p.rect_filled(face, radius, C::from_black_alpha(if on { 114 } else { 54 }));
                    border(p, face, radius, WHITE.gamma_multiply(0.14));
                }
                p.rect_filled(face, radius, WHITE.gamma_multiply(h * 0.08));
                p.rect_filled(face, radius, ACC.gamma_multiply(chosen * 0.115));
                border(
                    p,
                    face,
                    radius,
                    ACC.gamma_multiply(if dragging { 1. } else { chosen * 0.58 }),
                );
                grip(
                    p,
                    handle.center(),
                    k,
                    if drag.hovered() || dragging {
                        ACC
                    } else {
                        MUTED.gamma_multiply(0.74)
                    },
                );
                let ink = if layer.hidden {
                    MUTED
                } else {
                    effect_ink(effect)
                };
                let q = area.left_center() + vec2(17. * k, 0.);
                let badge = Rect::from_center_size(q, Vec2::splat(34. * k));
                p.rect_filled(badge, 10. * k, ink.gamma_multiply(0.11));
                border(p, badge, 10. * k, ink.gamma_multiply(0.2));
                effect_glyph(p, q, effect, 18. * k, ink);
                let x = area.left() + 47. * k;
                let w = area.right() - x - 3. * k;
                let font = (17. * k).max(11.);
                let sub = (14.5 * k).max(10.);
                let text = if layer.hidden {
                    MUTED
                } else {
                    mix(WHITE, ACC, chosen)
                };
                title(
                    p,
                    x,
                    y - 10.5 * k,
                    &shortened(p, name, w, bold(font)),
                    font,
                    text,
                );
                label(
                    p,
                    x,
                    y + 10.5 * k,
                    &shortened(p, &scope, w, FontId::proportional(sub)),
                    sub,
                    MUTED,
                );
                if select.clicked() {
                    change = Some(Edit::Select(Some(index)));
                }
                let eye = at(area.right(), row.top(), icon_w, row.height());
                let (visible, h, press) = hit(
                    u,
                    eye,
                    "visible",
                    if layer.hidden {
                        "Show layer"
                    } else {
                        "Hide layer"
                    },
                );
                glyph(
                    p,
                    eye.center(),
                    if layer.hidden { 0xed1a } else { 0xe7b3 },
                    18. * k - press,
                    mix(MUTED, ACC, h),
                );
                if visible.clicked() {
                    change = Some(Edit::Toggle(index));
                }
                let more = eye.translate(vec2(icon_w, 0.));
                let (options, h, press) = hit(u, more, "options", "Layer options");
                for a in [-6., 0., 6.] {
                    p.circle_filled(
                        more.center() + vec2(a * k, 0.),
                        (1.65 + h * 0.4 - press * 0.3) * k,
                        mix(MUTED, ACC, h),
                    );
                }
                if let Some(edit) = row_menu(u, options, index, count) {
                    change = Some(edit);
                }
            }
            if let Some((id, from)) = self.dragging {
                let dropped = ui.ctx().drag_stopped_id() == Some(id);
                if from >= count || (!dropped && ui.ctx().dragged_id() != Some(id)) || escape(ui) {
                    self.dragging = None;
                    return;
                }
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                if let Some(pt) = ui
                    .input(|i| i.pointer.interact_pos())
                    .filter(|p| r.expand(12.).contains(*p))
                {
                    let to = drop_index(count, pitch, pt.y - origin);
                    if to != from {
                        let line =
                            origin + (count - 1 - to + usize::from(to < from)) as f32 * pitch;
                        let y = line.clamp(r.top() + 1., r.bottom() - 1.);
                        ui.painter()
                            .hline(r.left()..=r.left() + width, y, Stroke::new(2_f32, ACC));
                        if dropped {
                            change = Some(Edit::Move(from, to));
                        }
                    }
                    if !dropped {
                        let y = (pt.y - r.top()) / r.height();
                        let speed = if y < 0.13 {
                            -1.
                        } else if y > 0.87 {
                            1.
                        } else {
                            0.
                        };
                        automatic = speed * ui.input(|i| i.stable_dt.min(0.04)) * pitch * 6.;
                    }
                }
                if dropped {
                    self.dragging = None;
                }
            }
        });
        if automatic != 0. {
            let y = (result.state.offset.y + automatic).clamp(0., max);
            if y != result.state.offset.y {
                result.state.offset.y = y;
                result.state.store(u.ctx(), result.id);
                u.ctx().request_repaint();
            }
        }
        change
    }
}

use super::*;
use input::{EXTENDED, MAIN, vk};

fn face(u: &Ui, r: Rect, id: impl std::hash::Hash, name: &str, on: bool, k: f32) -> Response {
    let (resp, hover, press) = hit(u, r, id, name);
    let p = u.painter();
    let t = anim(u, resp.id.with("lit"), on);
    let r = r.shrink(press);
    p.rect_filled(
        r,
        k,
        mix(WHITE, ACC, t).gamma_multiply(0.042 + hover * 0.07 + t * 0.125),
    );
    border(
        p,
        r,
        k,
        if resp.has_focus() {
            ICE
        } else {
            mix(WHITE, ACC, t).gamma_multiply(0.14 + hover * 0.18 + t * 0.53)
        },
    );
    resp
}
fn center(p: &Painter, q: Pos2, text: &str, size: f32, col: C) {
    p.text(q, Align2::CENTER_CENTER, text, bold(size), col);
}
impl Editor {
    pub(super) fn header(&self, u: &Ui, r: Rect, s: f32, device: &str) -> bool {
        let p = u.painter();
        let (what, shift, profile) = match self.target {
            Target::Mouse(edit) => (
                mouse::name(edit.slot).to_lowercase(),
                edit.shift,
                format!("    ·    Profile {}", edit.profile),
            ),
            Target::Key {
                source, shifted, ..
            } => (key_name(source), shifted, String::new()),
        };
        let badge = at(r.left() + 28. * s, r.top() + 23. * s, 52. * s, 56. * s);
        p.rect_filled(badge, 15. * s, ACC.gamma_multiply(0.07));
        border(p, badge, 15. * s, ACC.gamma_multiply(0.24));
        glyph(
            p,
            badge.center(),
            if self.mouse() {
                Mouse.icon()
            } else {
                Keyboard.icon()
            },
            27. * s,
            MINT,
        );
        let x = badge.right() + 14. * s;
        title(
            p,
            x,
            r.top() + 39. * s,
            &format!("Assign {what}"),
            24. * s,
            WHITE,
        );
        let layer = if shift { "Hypershift" } else { "Standard" };
        let details = format!("{device}    ·    {layer}{profile}");
        label(p, x, r.top() + 69. * s, &details, 14. * s, MUTED);
        for y in [103., 560.] {
            p.hline(
                r.left()..=r.right(),
                r.top() + y * s,
                Stroke::new(1_f32, WHITE.gamma_multiply(0.13)),
            );
        }
        icon(
            u,
            at(r.right() - 68. * s, r.top() + 31. * s, 40. * s, 40. * s),
            "Close assignment",
            0xe8bb,
        )
    }
    pub(super) fn navigation(&mut self, u: &Ui, r: Rect, s: f32) {
        let p = u.painter();
        let nav = at(r.left(), r.top() + 103. * s, 212. * s, 457. * s);
        p.rect_filled(nav, 0, C::from_black_alpha(26));
        p.vline(
            nav.right(),
            nav.y_range(),
            Stroke::new(1_f32, WHITE.gamma_multiply(0.12)),
        );
        let tabs: &[Category] = if self.mouse() {
            &[Keyboard, Mouse, Macro, Media, Sensitivity, Device]
        } else {
            &[Keyboard, Mouse, Macro, Media, Profile, Lighting, Device]
        };
        for (i, &kind) in tabs.iter().enumerate() {
            let row = at(
                nav.left() + 15. * s,
                nav.top() + (24. + 52. * i as f32) * s,
                182. * s,
                46. * s,
            );
            let (resp, hover, press) = hit(u, row, ("category", kind), kind.name());
            let active = self.category == kind;
            let t = anim(u, resp.id.with("highlight"), active);
            let field = row.shrink(press);
            p.rect_filled(
                field,
                11. * s,
                mix(WHITE, ACC, t).gamma_multiply(hover * 0.065 + t * 0.13),
            );
            border(
                p,
                field,
                11. * s,
                if resp.has_focus() {
                    ICE
                } else {
                    ACC.gamma_multiply(t * 0.4 + hover * 0.13)
                },
            );
            glyph(
                p,
                row.left_center() + vec2(26. * s, 0.),
                kind.icon(),
                18. * s,
                mix(MUTED, MINT, t),
            );
            title(
                p,
                row.left() + 48. * s,
                row.center().y,
                kind.name(),
                15. * s,
                mix(MUTED, WHITE, t.max(hover)),
            );
            if t > 0.001 {
                let dot = row.right_center() - vec2(18. * s, 0.);
                glow(p, dot, 12. * s, 12. * s, ACC.gamma_multiply(0.27 * t));
                p.circle_filled(dot, 3. * s, ACC.gamma_multiply(t));
            }
            if resp.clicked() {
                self.select(kind);
            }
        }
    }
    pub(super) fn footer(&self, u: &Ui, r: Rect, s: f32, enabled: bool) -> (bool, bool) {
        let p = u.painter();
        let y = r.bottom() - 42. * s;
        let mut x = r.left() + 28. * s;
        label(p, x, y, "Current", 14. * s, MUTED);
        x += 62. * s;
        let current = self.current();
        let value = shortened(p, &current, 245. * s, bold(15. * s));
        let rect = p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            &value,
            bold(15. * s),
            WHITE,
        );
        if value != current {
            u.interact(rect, u.id().with("old label"), Sense::hover())
                .on_hover_text(current);
        }
        if let Some(choice) = &self.choice
            && !matches!((&self.target, choice),
                (Target::Key { current: Some(original), .. }, Value::Key(Some(binding)))
                if self.proposed(binding) == *original)
        {
            x = rect.right() + 22. * s;
            glyph(p, pos2(x, y), 0xe72a, 15. * s, MUTED);
            let next = match choice {
                Value::Mouse(Action::Default) if let Target::Mouse(edit) = self.target => {
                    mouse::default_action(edit.slot)
                        .unwrap_or(Action::Default)
                        .label()
                }
                Value::Key(None)
                    if let Target::Key {
                        source, shifted, ..
                    } = self.target =>
                {
                    if shifted {
                        "Use Standard".into()
                    } else {
                        key_name(source)
                    }
                }
                Value::Key(Some(v)) => Self::modal_label(&self.proposed(v)),
                _ => choice.label(),
            };
            x += 21. * s;
            let display = shortened(p, &next, r.right() - 300. * s - x, bold(15. * s));
            let rect = p.text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                &display,
                bold(15. * s),
                MINT,
            );
            if display != next {
                u.interact(rect, u.id().with("new label"), Sense::hover())
                    .on_hover_text(next);
            }
        }
        let button = |right: f32, w: f32| at(r.right() - right * s, y - 22. * s, w * s, 44. * s);
        (
            action(u, button(265., 93.), "Cancel", false, true),
            action(u, button(160., 132.), "Assign", true, enabled),
        )
    }
    fn record_field(&mut self, u: &Ui, r: Rect, s: f32) {
        let p = u.painter();
        let (resp, hover, _) = hit(u, r, "record key", "Press a key");
        if resp.clicked() {
            self.select(Keyboard);
            resp.request_focus();
        }
        if self.listening
            && u.input(|i| {
                i.pointer.any_pressed()
                    && !i.pointer.interact_pos().is_some_and(|pos| r.contains(pos))
            })
        {
            self.listening = false;
        }
        let t = anim(u, resp.id.with("listening"), self.listening);
        p.rect_filled(r, 17. * s, C::from_black_alpha(70));
        let clipped = p.with_clip_rect(r.shrink(2.));
        glow(
            &clipped,
            r.center_bottom(),
            r.width() * 0.49,
            r.height() * 1.03,
            ACC.gamma_multiply(0.06 + 0.055 * t),
        );
        glow(
            &clipped,
            r.center_top(),
            r.width() * 0.38,
            14. * s,
            ACC.gamma_multiply(0.06 + 0.1 * t),
        );
        border(
            p,
            r,
            17. * s,
            if resp.has_focus() {
                MINT
            } else {
                ACC.gamma_multiply(0.25 + 0.34 * t + 0.18 * hover)
            },
        );
        glow(
            p,
            r.center_top() + vec2(0., 0.6),
            r.width() * 0.36,
            1.3,
            MINT.gamma_multiply(t),
        );
        let y = r.center().y;
        let x = r.center().x;
        if let Some(v) = &self.choice {
            let caps = match v {
                Value::Mouse(Action::Keyboard(m, k)) => {
                    let mut parts: Vec<_> = (0..8)
                        .filter(|i| m & (1 << i) != 0)
                        .map(|i| mouse::chord(1 << i, 0))
                        .collect();
                    if *k != 0 {
                        parts.push(mouse::key_name(*k))
                    }
                    parts
                }
                _ => vec![v.label()],
            };
            let font = bold(21. * s);
            let widths: Vec<_> = caps
                .iter()
                .map(|k| {
                    (p.layout_no_wrap(k.clone(), font.clone(), WHITE).size().x + 34. * s)
                        .max(55. * s)
                })
                .collect();
            let width = widths.iter().sum::<f32>() + 34. * s * (caps.len() - 1) as f32;
            let fit = ((r.width() - 22. * s) / width).min(1.);
            let mut start = x - width * fit * 0.5;
            for (i, (key, w)) in caps.iter().zip(widths).enumerate() {
                if i != 0 {
                    center(
                        p,
                        pos2(start + 17. * s * fit, y - 16. * s),
                        "+",
                        18. * s * fit,
                        MUTED,
                    );
                    start += 34. * s * fit;
                }
                let cap = at(start, y - 40. * s, w * fit, 48. * s);
                p.rect_filled(cap.translate(vec2(0., 3. * s)), 11. * s, c(0x32524f));
                p.rect_filled(cap, 11. * s, c(0x25413e));
                border(p, cap, 11. * s, MINT.gamma_multiply(0.59));
                glow(
                    p,
                    cap.center_top() + vec2(0., 0.75),
                    cap.width() * 0.43,
                    1.5,
                    WHITE.gamma_multiply(0.8),
                );
                center(p, cap.center(), key, 21. * s * fit, WHITE);
                start += w * fit;
            }
        } else {
            let text = if !self.listening {
                "Click to record"
            } else if self.mouse() {
                "Press a key or shortcut"
            } else {
                "Press a key"
            };
            center(p, pos2(x, y - 14. * s), text, 22. * s, WHITE);
        }
        let hint = if !self.listening {
            if self.choice.is_some() {
                "Click to record again"
            } else {
                "Click to record or choose keys below"
            }
        } else if self.choice.is_some() {
            "Press another key to replace"
        } else {
            "Listening for a keypress    ·    Esc to cancel"
        };
        p.text(
            pos2(x, y + 29. * s),
            Align2::CENTER_CENTER,
            self.error.unwrap_or(hint),
            FontId::proportional(14. * s),
            if self.error.is_some() { ORANGE } else { MUTED },
        );
    }
    pub(super) fn board(&mut self, u: &Ui, r: Rect, s: f32) {
        let p = u.painter();
        self.record_field(u, at(r.left(), r.top(), r.width(), 124. * s), s);
        let mid = r.top() + 161. * s;
        let eligible =
            matches!(&self.choice, Some(Value::Key(Some(v))) if Pulse::from_binding(v).is_some());
        if !eligible {
            self.show_turbo = false;
            self.repeat = Repeat::Standard;
        }
        if eligible {
            let offset = if self.show_turbo { 116. } else { 282. };
            let rect = at(r.right() - offset * s, mid - 18. * s, 116. * s, 36. * s);
            let name = if self.show_turbo {
                "Back to keys"
            } else if self.repeat == Repeat::Standard {
                "Turbo"
            } else {
                "Turbo on"
            };
            if face(
                u,
                rect,
                "turbo settings",
                name,
                self.show_turbo || self.repeat != Repeat::Standard,
                18. * s,
            )
            .clicked()
            {
                self.show_turbo = !self.show_turbo;
                self.listening = false;
            }
            center(p, rect.center(), name, 14. * s, MINT);
        }
        if self.show_turbo {
            title(p, r.left(), mid, "Key repeat", 17. * s, WHITE);
            self.turbo_controls(u, r.translate(vec2(0., -28. * s)), s);
            return;
        }
        title(p, r.left(), mid, "Choose keys", 17. * s, WHITE);
        let switch = at(r.right() - 154. * s, mid - 18. * s, 154. * s, 36. * s);
        p.rect_filled(switch, 18. * s, C::from_black_alpha(72));
        border(p, switch, 18. * s, WHITE.gamma_multiply(0.18));
        for (index, text) in ["Main", "Extended"].into_iter().enumerate() {
            let active = self.extended == (index == 1);
            let rect = at(
                switch.left() + [4., 68.][index] * s,
                mid - 14. * s,
                [62., 82.][index] * s,
                28. * s,
            );
            let (resp, h, d) = hit(u, rect, ("board", index), text);
            let t = anim(u, resp.id.with("selected"), active);
            p.rect_filled(
                rect.shrink(d),
                14. * s,
                WHITE.gamma_multiply(t * 0.13 + h * 0.05),
            );
            border(
                p,
                rect,
                14. * s,
                if resp.has_focus() {
                    ICE
                } else {
                    MINT.gamma_multiply(t * 0.5)
                },
            );
            center(
                p,
                rect.center(),
                text,
                13. * s,
                if active { WHITE } else { MUTED },
            );
            if resp.clicked() {
                self.extended = index == 1;
            }
        }
        let rows: &[&[u8]] = if self.extended { &EXTENDED } else { &MAIN };
        for (i, row) in rows.iter().enumerate() {
            let (left, width, n) = if self.extended && i > 0 {
                if i % 2 == 1 {
                    (r.left(), 330. * s, i.div_ceil(2))
                } else {
                    (r.left() + 350. * s, 371. * s, i / 2)
                }
            } else {
                (r.left(), r.width(), i)
            };
            let top = r.top() + if n == 0 { 198. } else { 194. + 36. * n as f32 } * s;
            let height = if n == 0 { 27. } else { 31. } * s;
            let unit = (width - 5. * s * (row.len() - 1) as f32)
                / row.iter().map(|&id| weight(id, self.extended)).sum::<f32>();
            let mut x = left;
            for &id in *row {
                let w = unit * weight(id, self.extended);
                let rect = at(x, top, w, height);
                x += w + 5. * s;
                let text = key_label(id, self.extended);
                let selected = self.selected(id);
                let ok = self.mouse() || crate::keyboard::supported_key(vk(id));
                if ok {
                    let resp = face(u, rect, ("key", id), &key_label(id, true), selected, 7. * s);
                    if resp.clicked() {
                        self.pick(id);
                    }
                } else {
                    border(p, rect, 7. * s, WHITE.gamma_multiply(0.07));
                }
                let font = if n == 0 || self.extended { 12. } else { 13. } * s;
                let color = if !ok {
                    MUTED.gamma_multiply(0.35)
                } else if selected {
                    MINT
                } else {
                    WHITE
                };
                if (79..=82).contains(&id) {
                    glyph(
                        p,
                        rect.center(),
                        [0xe72a, 0xe72b, 0xe74b, 0xe74a][(id - 79) as usize],
                        12. * s,
                        color,
                    );
                } else {
                    center(p, rect.center(), &text, font, color);
                }
            }
        }
    }
    fn turbo_controls(&mut self, u: &Ui, r: Rect, s: f32) {
        let p = u.painter();
        let top = r.bottom() - 160. * s;
        p.hline(
            r.x_range(),
            top,
            Stroke::new(1_f32, WHITE.gamma_multiply(0.12)),
        );
        title(p, r.left(), top + 42. * s, "Turbo", 18. * s, WHITE);
        let switch = at(r.right() - 412. * s, top + 20. * s, 412. * s, 44. * s);
        p.rect_filled(switch, 22. * s, C::from_black_alpha(72));
        border(p, switch, 22. * s, WHITE.gamma_multiply(0.15));
        let modes = [
            (Repeat::Standard, "Standard"),
            (Repeat::Held, "While held"),
            (Repeat::Fixed, "Fixed count"),
        ];
        for (i, (mode, text)) in modes.into_iter().enumerate() {
            let rect = at(
                switch.left() + (4. + i as f32 * 135.) * s,
                switch.top() + 4. * s,
                134. * s,
                36. * s,
            );
            let (resp, hover, press) = hit(u, rect, ("turbo mode", i), text);
            if resp.clicked() {
                self.repeat = mode;
            }
            let t = anim(u, resp.id.with("active"), self.repeat == mode);
            p.rect_filled(
                rect.shrink(press),
                18. * s,
                MINT.gamma_multiply(0.16 * t + 0.07 * hover),
            );
            border(
                p,
                rect,
                18. * s,
                if resp.has_focus() {
                    ICE
                } else {
                    MINT.gamma_multiply(0.53 * t)
                },
            );
            center(p, rect.center(), text, 15. * s, mix(MUTED, WHITE, t));
        }

        if self.repeat == Repeat::Standard {
            let hint = "Choose While held to repeat until release, or Fixed count for a set number per press.";
            label(p, r.left(), top + 101. * s, hint, 15. * s, MUTED);
            return;
        }
        let y = top + 96. * s;
        let width = (r.width() - 48. * s) * 0.5;
        let x = r.right() - width;
        let bar = |left| at(left, y + 13. * s, width, 36. * s);
        title(p, r.left(), y, "Interval", 15. * s, WHITE);
        scaled_slider(
            u,
            bar(r.left()),
            "turbo interval",
            &mut self.interval,
            Turbo::INTERVAL,
            5,
            Some(150),
        );
        let rate = 1000. / self.interval as f32;
        let unit = match self.choice {
            Some(Value::Key(Some(Assignment::Mouse(
                crate::keyboard::MouseAction::Left
                | crate::keyboard::MouseAction::Right
                | crate::keyboard::MouseAction::Middle,
            )))) => "clicks",
            Some(Value::Key(Some(Assignment::Key(_)))) => "taps",
            _ => "actions",
        };
        let rate = format!("{rate:.1}");
        let speed = format!(
            "{} ms  ·  {} {unit}/s",
            self.interval,
            rate.trim_end_matches(".0")
        );
        right(p, r.left() + width, y, &speed, 15. * s, ICE);
        if self.repeat == Repeat::Fixed {
            title(p, x, y, "Count per press", 15. * s, WHITE);
            scaled_slider(
                u,
                bar(x),
                "turbo count",
                &mut self.count,
                Turbo::COUNT,
                1,
                Some(15),
            );
            right(p, r.right(), y, &format!("{}×", self.count), 15. * s, ICE);
        } else {
            title(p, x, y, "Repeat while held", 15. * s, WHITE);
            label(
                p,
                x,
                y + 31. * s,
                "Release the key to stop.",
                15. * s,
                MUTED,
            );
        }
    }
    pub(super) fn options_view(&mut self, u: &mut Ui, r: Rect, s: f32, app: &App, draft: &Draft) {
        let cat = self.category;
        let title_text = match cat {
            Mouse => "Mouse actions",
            Macro => "Saved macros",
            Media => "Media controls",
            Sensitivity => "Sensitivity",
            Device => "Device actions",
            Profile => "Saved profiles",
            Lighting => "Lighting effects",
            Keyboard => return,
        };
        title(
            u.painter(),
            r.left(),
            r.top() + 15. * s,
            title_text,
            20. * s,
            WHITE,
        );
        let list = self.options(app, draft);
        let help = match cat {
            Macro if self.mouse() => {
                "Choose a macro with a keyboard shortcut. Enable Shortcuts in Macros for playback."
            }
            Macro if list.is_empty() => "Save a macro on the Macros page first.",
            Profile if list.is_empty() => "Save a profile on the Profiles page first.",
            Lighting if list.is_empty() => "No effects available on this device.",
            _ => "",
        };
        let turbo = cat == Mouse && !self.mouse();
        let reserve = if turbo {
            176. * s
        } else if help.is_empty() && !matches!(cat, Sensitivity | Lighting) {
            0.
        } else {
            58. * s
        };
        let body = Rect::from_min_max(r.min + vec2(0., 48. * s), r.max - vec2(0., reserve));
        let mut child = u.new_child(
            UiBuilder::new()
                .id_salt(("action list", cat))
                .max_rect(body),
        );
        child.set_clip_rect(body);
        let mut counts = BTreeMap::new();
        for (name, _) in &list {
            *counts.entry(name).or_insert(0) += 1;
        }
        ScrollArea::vertical().id_salt(cat).show(&mut child, |u| {
            let columns = if turbo { 3 } else { 2 };
            let width = (u.available_width() - (columns as f32 * 10.) * s) / columns as f32;
            let (rect, _) = u.allocate_exact_size(
                vec2(
                    columns as f32 * (width + 10. * s) - 10. * s,
                    60. * s * list.len().div_ceil(columns) as f32,
                ),
                Sense::hover(),
            );
            for (i, (name, v)) in list.iter().enumerate() {
                let row = at(
                    rect.left() + (i % columns) as f32 * (width + 10. * s),
                    rect.top() + (i / columns) as f32 * 60. * s,
                    width,
                    50. * s,
                );
                if !u.is_rect_visible(row) {
                    continue;
                }
                let selected = self
                    .choice
                    .as_ref()
                    .is_some_and(|choice| choice.same_option(v));
                let enabled = counts[name] == 1 && !name.trim().is_empty();
                let resp = if enabled {
                    face(u, row, ("option", cat, i), name, selected, 11. * s)
                } else {
                    u.interact(row, u.id().with(i), Sense::hover())
                };
                let p = u.painter();
                let display = shortened(p, name, width - 54. * s, bold(15. * s));
                title(
                    p,
                    row.left() + 14. * s,
                    row.center().y,
                    &display,
                    15. * s,
                    if enabled { WHITE } else { MUTED },
                );
                if selected {
                    glyph(
                        p,
                        row.right_center() - vec2(20. * s, 0.),
                        0xe73e,
                        15. * s,
                        MINT,
                    );
                }
                if !enabled {
                    resp.on_hover_text("Choose a unique name first.");
                    continue;
                }
                if resp.clicked() {
                    self.choice = Some(v.clone());
                }
                if display != *name {
                    resp.on_hover_text(name);
                }
            }
        });
        if turbo {
            self.turbo_controls(u, r, s);
        }
        let y = r.bottom() - 22. * s;
        if !help.is_empty() {
            label(u.painter(), r.left(), y, help, 14. * s, MUTED);
        }
        if let Some(Value::Mouse(Action::Clutch(dpi))) = &mut self.choice {
            title(u.painter(), r.left(), y, "While held", 15. * s, WHITE);
            u.put(
                at(r.left() + 108. * s, y - 17. * s, 128. * s, 34. * s),
                DragValue::new(dpi)
                    .range(100..=30000)
                    .speed(50.)
                    .suffix(" DPI"),
            );
        }
        if let Some(Value::Key(Some(Assignment::Effect(effect, color)))) = &mut self.choice
            && effect.colored()
        {
            title(u.painter(), r.left(), y, "Effect color", 15. * s, WHITE);
            let mut child = u.new_child(UiBuilder::new().max_rect(at(
                r.left() + 112. * s,
                y - 14. * s,
                90. * s,
                30. * s,
            )));
            child.spacing_mut().interact_size = vec2(62. * s, 28. * s);
            child.color_edit_button_srgb(color);
        }
    }
}

fn weight(id: u8, ext: bool) -> f32 {
    if ext {
        return 1.;
    }
    match id {
        42 => 2.,
        43 => 1.6,
        57 => 1.85,
        40 => 2.25,
        225 => 2.3,
        229 => 1.85,
        44 => 6.5,
        224 | 228 => 1.4,
        226 | 230 | 227 => 1.3,
        _ => 1.,
    }
}
fn key_label(id: u8, ext: bool) -> String {
    match id {
        224..=231 => {
            let label = mouse::chord(1 << (id - 224), 0);
            if ext {
                label
            } else {
                label.trim_start_matches("R ").into()
            }
        }
        76 if !ext => "Del".into(),
        57 => "Caps".into(),
        70 => "Prt Sc".into(),
        100 => "ISO".into(),
        50 => "#".into(),
        _ => mouse::key_name(id),
    }
}

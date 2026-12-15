use super::*;
use gamepad::{Editor, Link, Menu, Request, SOURCES};

fn band(layout: &Layout, top: f32, height: f32) -> Rect {
    let r = layout.row(top);
    at(r.left(), r.top(), r.width(), height * layout.height)
}
fn assignment_row(l: &Layout, i: usize) -> Rect {
    let top = if i < 2 {
        188. + 49. * i as f32
    } else {
        331. + 49. * (i - 2) as f32
    };
    band(l, top, 42.)
}
fn missing(p: &Painter, r: Rect, name: &str, s: f32) {
    divider(p, r);
    title(p, r.left() + 6. * s, r.center().y, name, 15. * s, MUTED);
    right(
        p,
        r.right() - 6. * s,
        r.center().y,
        "Unavailable",
        14. * s,
        MUTED,
    );
}
fn percent(u: &Ui, r: Rect, label_text: &str, v: &mut u8, scale: f32) {
    let p = u.painter();
    let y = r.top() + r.height() * 0.26;
    title(p, r.left(), y, label_text, (15. * scale).max(11.), WHITE);
    right(
        p,
        r.right(),
        y,
        &format!("{}%", *v),
        (15. * scale).max(11.),
        ICE,
    );
    let mut amount = *v as u16;
    if slider(
        u,
        at(
            r.left(),
            r.top() + r.height() * 0.46,
            r.width(),
            r.height() * 0.49,
        ),
        label_text,
        &mut amount,
        0..=100,
        1,
    ) {
        *v = amount as u8;
    }
}

impl App {
    pub(super) fn controller_panel(&mut self, u: &mut Ui, l: &Layout, d: &Device, e: &mut Editor) {
        let s = l.scale;
        let h = l.height;
        let p = u.painter().clone();
        let r = l.inspector;
        let base = l.row(0.);
        let left = base.left();
        let end = base.right();
        let top = r.top();
        let y = |i: f32| top + h * i;
        let status = if e.simulated() {
            "Simulation  ·  Changes stay here"
        } else {
            "Onboard profiles  ·  USB"
        };
        let hint = if e.dirty() { "Unsaved changes" } else { status };
        glyph(&p, pos2(left + 8. * s, top - 24. * s), 0xe7fc, 16. * s, ACC);
        title(
            &p,
            left + 26. * s,
            top - 24. * s,
            hint,
            13. * s,
            if e.dirty() { ORANGE } else { MUTED },
        );
        let footer = at(r.left(), r.bottom() + 10. * h, r.width(), 39. * h);
        let busy = e.busy();
        let error = e.error.clone();
        if let Some(err) = error {
            let width = if e.reload_needed {
                footer.width() - 124. * s
            } else {
                142. * s
            };
            let box_ = at(footer.left(), footer.top(), width, footer.height());
            let (a, h, ..) = hit(u, box_, "controller error", "Controller details");
            glyph(
                &p,
                box_.left_center() + vec2(12. * s, 0.),
                0xe7ba,
                15. * s,
                ORANGE,
            );
            title(
                &p,
                box_.left() + 30. * s,
                box_.center().y,
                if e.reload_needed {
                    "Check controller"
                } else {
                    "Check settings"
                },
                14. * s,
                mix(ORANGE, WHITE, h),
            );
            if a.clicked() {
                if !e.reload_needed {
                    e.error = None;
                }
                self.open(
                    Overlay::Receipt(receipt::Details {
                        device: name(d).into(),
                        message: err,
                        warn: true,
                        anchor: footer,
                    }),
                    u.ctx(),
                );
            }
            if !e.reload_needed
                && icon(
                    u,
                    at(
                        footer.left() + 145. * s,
                        footer.center().y - 14. * s,
                        28. * s,
                        28. * s,
                    ),
                    "Dismiss",
                    0xe711,
                )
            {
                e.error = None;
            }
            if e.reload_needed
                && action(
                    u,
                    at(
                        footer.right() - 114. * s,
                        footer.top(),
                        114. * s,
                        footer.height(),
                    ),
                    "Reload",
                    false,
                    !busy,
                )
            {
                e.start(d, u.ctx(), Request::Load);
            }
        } else if busy {
            receipt::progress(
                u,
                at(
                    footer.right() - 36. * s,
                    footer.top(),
                    32. * s,
                    footer.height(),
                ),
                s,
                self.reduced,
            );
        } else if let Some(current) = e.profile.as_ref() {
            let switch = current.slot != e.desired;
            if (e.dirty() || switch) && matches!(e.link, Link::Closed) {
                let a = at(
                    footer.right() - 174. * s,
                    footer.top(),
                    174. * s,
                    footer.height(),
                );
                let b = at(a.left() - 118. * s, footer.top(), 106. * s, footer.height());
                if action(u, b, "Cancel", false, true) {
                    e.edit = current.values;
                    e.desired = current.slot;
                    e.confirmed = None;
                } else if action(
                    u,
                    a,
                    if switch {
                        "Use profile"
                    } else {
                        "Apply changes"
                    },
                    true,
                    !self.writing && !self.read_only,
                ) {
                    let req = if switch {
                        Request::Switch(current.slot, e.desired)
                    } else {
                        Request::Apply {
                            slot: current.slot,
                            before: current.values,
                            after: e.edit,
                        }
                    };
                    e.start(d, u.ctx(), req);
                    u.disable();
                }
            } else if let Some(start) = e.confirmed
                && start.elapsed() < Duration::from_secs(4)
            {
                glyph(
                    &p,
                    footer.right_center() - vec2(18. * s, 0.),
                    0xe73e,
                    16. * s,
                    JADE,
                );
                u.ctx()
                    .request_repaint_after(Duration::from_secs(4).saturating_sub(start.elapsed()));
            }
        }
        if busy || e.reload_needed {
            u.disable();
        }
        let Some(profile) = e.profile.as_ref() else {
            let mid = r.center();
            if busy {
                centered(&p, mid, "Loading profiles…", 16. * s, MUTED);
            } else {
                centered(
                    &p,
                    mid - vec2(0., 19. * s),
                    "Controller unavailable",
                    19. * s,
                    WHITE,
                );
                centered(
                    &p,
                    mid + vec2(0., 13. * s),
                    "Use a USB cable and select PC mode.",
                    14. * s,
                    MUTED,
                );
            }
            return;
        };
        let slot = profile.slot;
        if !matches!(e.link, Link::Closed) {
            self.link_vibration(u, l, e, d, slot);
            return;
        }
        let profile_row = band(l, 87., 60.);
        // There can be a fractional row behind either edge of the floating
        // list. Fade the entire covered control, including its glass outline.
        let covered = match &self.overlay {
            Some(Overlay::Choices(
                ChoiceMenu::Gamepad(menu @ Menu::Assignment(i, _)),
                target,
                _,
            )) if target.key == d.key => panels::choice_layout(
                assignment_row(l, *i),
                u.ctx()
                    .screen_rect()
                    .shrink(12.)
                    .intersect(self.choice_bounds),
                menu.count(),
                true,
            )
            .map_or(Rect::NOTHING, |(rect, _)| rect),
            _ => Rect::NOTHING,
        };
        let selected = &profile.names[e.desired as usize - 1];
        let profile_covered = covered.intersects(profile_row.shrink2(vec2(0., 14. * h)));
        if e.dirty() || profile_covered {
            let mut p = p.clone();
            if profile_covered {
                p.multiply_opacity((1. - self.openness).powi(2));
            }
            divider(&p, profile_row);
            glyph(
                &p,
                profile_row.left_center() + vec2(14. * s, 0.),
                0xe71d,
                16. * s,
                MUTED,
            );
            title(
                &p,
                left + 33. * s,
                profile_row.center().y,
                "Active profile",
                15. * s,
                WHITE,
            );
            right(
                &p,
                end - 8. * s,
                profile_row.center().y,
                &shortened(&p, selected, profile_row.width() * 0.48, bold(15. * s)),
                15. * s,
                MINT,
            );
        } else {
            let a = settings_row(
                u,
                profile_row,
                "onboard profiles",
                if e.desired == slot {
                    "Active profile"
                } else {
                    "Switch to"
                },
                &shortened(&p, selected, profile_row.width() * 0.46, bold(15. * s)),
                0xe71d,
                s,
            );
            if a.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Gamepad(Menu::Profiles), d.clone(), a.id),
                    u.ctx(),
                )
            }
        }
        if e.desired != slot {
            divider(&p, band(l, 147., 1.));
            let mid = pos2(base.center().x, y(323.));
            glyph(&p, mid - vec2(0., 46. * s), 0xe8ab, 31. * s, ACC);
            centered(&p, mid, "Switch onboard profile?", 20. * s, WHITE);
            centered(
                &p,
                mid + vec2(0., 31. * s),
                "This changes the active controller settings.",
                14. * s,
                MUTED,
            );
            return;
        }
        if let Some(tab) = e.target.take()
            && self.tab != tab
        {
            self.tab = tab;
            u.ctx().request_repaint();
            return;
        }
        if self.tab != Tab::Mouse {
            e.triggers = false;
        }
        match self.tab {
            Tab::Customize => self.controller_assignments(u, l, d, e, covered),
            Tab::Light => self.controller_lighting(u, l, d, e),
            _ => self.controller_performance(u, l, d, e),
        }
    }

    fn controller_performance(&mut self, u: &mut Ui, l: &Layout, d: &Device, e: &mut Editor) {
        let p = u.painter();
        let s = l.scale;
        if e.triggers {
            self.trigger_ranges(u, l, e);
            return;
        }
        let r = band(l, 147., 60.);
        if let Some(delay) = e.edit.interval {
            let a = settings_row(
                u,
                r,
                "controller rate",
                "Wired polling rate",
                if delay == 1 { "1,000 Hz" } else { "250 Hz" },
                0xe9d9,
                s,
            );
            if a.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Gamepad(Menu::Polling), d.clone(), a.id),
                    u.ctx(),
                )
            }
        } else {
            missing(p, r, "Wired polling rate", s)
        }
        let r = band(l, 207., 66.);
        if let Some(four) = &mut e.edit.four_way {
            divider(p, r);
            glyph(
                p,
                r.left_center() + vec2(14. * s, 0.),
                0xe710,
                16. * s,
                WHITE,
            );
            title(p, r.left() + 33. * s, r.center().y, "D-pad", 15. * s, WHITE);
            let toggle =
                Rect::from_center_size(r.right_center() - vec2(99. * s, 0.), vec2(198., 37.) * s);
            if let Some(new) = mouse_customize::layer_buttons(
                self,
                u,
                toggle,
                "Pad directions",
                ["8-way", "4-way"],
                *four,
                s,
            ) {
                *four = new;
            }
        } else {
            missing(p, r, "D-pad", s)
        }
        let row = band(l, 273., 142.);
        divider(p, row);
        let y = row.top() + 26. * l.height;
        title(p, r.left() + 5. * s, y, "Stick dead zones", 16. * s, WHITE);
        right(
            p,
            r.right() - 4. * s,
            y,
            "Lower is more sensitive",
            12. * s,
            MUTED,
        );
        let gap = 25. * s;
        let width = (r.width() - gap - 10. * s) * 0.5;
        for (i, label_text) in ["Left stick", "Right stick"].into_iter().enumerate() {
            let area = at(
                r.left() + 5. * s + i as f32 * (width + gap),
                row.top() + 48. * l.height,
                width,
                75. * l.height,
            );
            if let Some(v) = &mut e.edit.sticks[i] {
                percent(u, area, label_text, v, s);
            } else {
                missing(p, area, label_text, s)
            }
        }
        let r = band(l, 415., 120.);
        divider(p, r);
        let linked = e.edit.vibration.is_some();
        let level = e.edit.vibration.as_mut().unwrap_or(&mut e.strength);
        let area = band(l, 430., 80.);
        percent(
            u,
            at(
                area.left() + 5. * s,
                area.top(),
                area.width() - 108. * s,
                area.height(),
            ),
            if linked {
                "Vibration"
            } else {
                "Test intensity"
            },
            level,
            s,
        );
        let test = at(
            r.right() - 83. * s,
            area.center().y - 17. * s,
            83. * s,
            34. * s,
        );
        if action(u, test, "Test", false, *level != 0) {
            let intensity = *level;
            e.start(d, u.ctx(), Request::Pulse(intensity));
        }
        if let Some(start) = e.pulse_start {
            let t = start.elapsed().as_secs_f32();
            if t < 0.4 && !self.reduced {
                glow(
                    p,
                    test.center(),
                    test.width() * (0.7 + t),
                    test.height() * 0.85,
                    ACC.gamma_multiply(0.35 * (1. - t / 0.4)),
                );
                u.ctx().request_repaint();
            }
        }
        let lower = band(l, 507., 31.);
        if e.edit.ranges.iter().any(Option::is_some) {
            let button = at(
                lower.right() - 133. * s,
                lower.top(),
                133. * s,
                lower.height(),
            );
            let (a, h, _) = hit(u, button, "trigger settings", "Trigger range");
            let ink = mix(ICE, MINT, h);
            right(
                p,
                button.right() - 21. * s,
                button.center().y,
                "Trigger range",
                13. * s,
                ink,
            );
            glyph(
                p,
                button.right_center() - vec2(8. * s, 0.),
                0xe76c,
                11. * s,
                ink,
            );
            if a.clicked() {
                e.triggers = true;
                e.show_back = true;
            }
        }
        if !linked {
            let (a, h, _) = hit(
                u,
                at(lower.left(), lower.top(), 190. * s, lower.height()),
                "link vibration",
                "Link vibration to profile",
            );
            title(
                p,
                lower.left() + 5. * s,
                lower.center().y,
                "Link vibration to profile",
                13. * s,
                mix(ICE, MINT, h),
            );
            glyph(
                p,
                lower.left_center() + vec2(174. * s, 0.),
                0xe76c,
                11. * s,
                ICE,
            );
            if a.clicked() {
                if e.dirty() {
                    e.error = Some("Apply or cancel your edits before linking vibration.".into())
                } else {
                    e.error = None;
                    e.link = Link::Low;
                }
            }
        } else if e.simulated() {
            label(
                p,
                lower.left() + 5. * s,
                lower.center().y,
                "Simulated · Motors off",
                12. * s,
                MUTED,
            );
        }
    }

    fn trigger_ranges(&self, u: &mut Ui, l: &Layout, e: &mut Editor) {
        let s = l.scale;
        let p = &u.painter().clone();
        let nav = band(l, 147., 62.);
        divider(p, nav);
        let (back, h, _) = hit(u, nav, "back to performance", "Back to performance");
        let ink = mix(ICE, MINT, h);
        glyph(
            p,
            nav.left_center() + vec2(12. * s, 0.),
            0xe76b,
            12. * s,
            ink,
        );
        title(
            p,
            nav.left() + 30. * s,
            nav.center().y,
            "Trigger range",
            16. * s,
            ink,
        );
        if back.clicked() {
            e.triggers = false;
        }
        for (i, key) in [
            crate::graphics::controller::Control::Lt,
            crate::graphics::controller::Control::Rt,
        ]
        .into_iter()
        .enumerate()
        {
            let row = band(l, 209. + 133. * i as f32, 133.);
            let label = if i == 0 {
                "Left trigger"
            } else {
                "Right trigger"
            };
            let Some(bounds) = &mut e.edit.ranges[i] else {
                missing(p, row, label, s);
                continue;
            };
            divider(p, row);
            let hover = u.rect_contains_pointer(row);
            if hover {
                e.row_hover = Some(key);
            }
            let lit = anim(u, u.id().with(("travel", i)), hover || e.hover == Some(key));
            title(
                p,
                row.left() + 5. * s,
                row.top() + 24. * l.height,
                label,
                15. * s,
                mix(WHITE, MINT, lit),
            );
            let gap = 25. * s;
            let w = (row.width() - gap - 10. * s) * 0.5;
            let cell = |side: f32| {
                at(
                    row.left() + 5. * s + side * (w + gap),
                    row.top() + 39. * l.height,
                    w,
                    76. * l.height,
                )
            };
            u.scope_builder(UiBuilder::new().id_salt(("travel", i)).max_rect(row), |u| {
                percent(u, cell(0.), "Start", &mut bounds[0], s);
                bounds[0] = bounds[0].min(bounds[1] - 1);
                percent(u, cell(1.), "End", &mut bounds[1], s);
                bounds[1] = bounds[1].max(bounds[0] + 1);
            });
        }
        let hint = band(l, 475., 60.);
        divider(p, hint);
        label(
            p,
            hint.left() + 5. * s,
            hint.center().y,
            "Start registers a press. End gives full input.",
            13. * s,
            MUTED,
        );
    }

    fn link_vibration(&mut self, u: &Ui, l: &Layout, e: &mut Editor, d: &Device, slot: u8) {
        let s = l.scale;
        let p = u.painter();
        let low = matches!(e.link, Link::Low);
        let r = band(l, 95., 411.);
        divider(p, r);
        let y = |v: f32| r.top() + v * l.height;
        title(p, r.left(), y(40.), "Link vibration", 19. * s, WHITE);
        right(
            p,
            r.right(),
            y(40.),
            if low { "1 of 2" } else { "2 of 2" },
            14. * s,
            ICE,
        );
        let step = if low { "0%" } else { "100%" };
        let lines = [
            "In Razer Controller Setup or Synapse, open".to_string(),
            format!("the same profile (slot {slot}). Set all vibration"),
            format!("levels to {step}, save, then close the Razer app."),
            "Keep the other settings unchanged.".to_string(),
        ];
        for (i, line) in lines.iter().enumerate() {
            label(p, r.left(), y(96. + 25. * i as f32), line, 14. * s, WHITE);
        }
        label(
            p,
            r.left(),
            y(238.),
            "Emerald only reads during this check.",
            14. * s,
            MUTED,
        );
        label(
            p,
            r.left(),
            y(263.),
            "After linking, set your preferred level and apply.",
            14. * s,
            MUTED,
        );
        if action(
            u,
            at(r.right() - 172. * s, y(341.), 172. * s, 39. * s),
            if low { "Check 0%" } else { "Check 100%" },
            true,
            !e.busy(),
        ) {
            e.start(d, u.ctx(), Request::Measure(slot));
        }
        if action(
            u,
            at(r.left(), y(341.), 100. * s, 39. * s),
            "Cancel",
            false,
            !e.busy(),
        ) {
            e.link = Link::Closed;
            e.start(d, u.ctx(), Request::Load);
        }
    }

    fn controller_assignments(
        &mut self,
        u: &Ui,
        l: &Layout,
        d: &Device,
        e: &mut Editor,
        covered: Rect,
    ) {
        let fade = (1. - self.openness).powi(2);
        let background = |r: Rect| {
            let mut p = u.painter().clone();
            if covered.intersects(r) {
                p.multiply_opacity(fade);
            }
            p
        };
        let s = l.scale;
        let r = band(l, 147., 1.);
        divider(&background(r), r);
        e.row_hover = None;
        for (g, heading) in ["Extra bumpers", "Rear paddles"].into_iter().enumerate() {
            let line = band(l, if g == 0 { 150. } else { 293. }, 38.);
            let group = if g == 0 { 0..2 } else { 2..6 };
            let mut heading_painter = background(line);
            if group
                .into_iter()
                .all(|index| covered.intersects(assignment_row(l, index)))
            {
                heading_painter.multiply_opacity(fade);
            }
            title(
                &heading_painter,
                line.left() + 6. * s,
                line.center().y,
                heading,
                15. * s,
                MINT,
            );
        }
        for (i, key) in SOURCES.into_iter().enumerate() {
            let r = assignment_row(l, i);
            let p = &background(r);
            let Some(binding) = e.edit.buttons[i] else {
                missing(p, r, key.label(), s);
                continue;
            };
            let (a, h, down) = hit(u, r, ("assign", i), key.label());
            let lit = anim(
                u,
                a.id.with("locate"),
                e.selected == Some(key) || e.hover == Some(key),
            )
            .max(h);
            let cell = r.shrink(down);
            p.rect_filled(cell, 10. * s, WHITE.gamma_multiply(0.04 + 0.075 * lit));
            border(
                p,
                cell,
                10. * s,
                mix(WHITE, ACC, lit).gamma_multiply(0.11 + 0.57 * lit),
            );
            title(
                p,
                r.left() + 15. * s,
                r.center().y,
                key.label(),
                15. * s,
                mix(WHITE, MINT, lit),
            );
            let value = gamepad::assignment_text(binding);
            let staged = e
                .profile
                .as_ref()
                .is_some_and(|a| a.values.buttons[i] != Some(binding));
            right(
                p,
                r.right() - 35. * s,
                r.center().y,
                &shortened(p, &value, r.width() - 100. * s, bold(15. * s)),
                15. * s,
                if staged { ACC } else { ICE },
            );
            glyph(
                p,
                r.right_center() - vec2(16. * s, 0.),
                0xe70d,
                11. * s,
                mix(MUTED, WHITE, lit),
            );
            if a.hovered() {
                e.row_hover = Some(key);
            }
            if (a.clicked() || e.open_row == Some(i)) && !e.busy() && !e.reload_needed {
                e.selected = Some(key);
                e.show_back = true;
                self.open(
                    Overlay::Choices(
                        ChoiceMenu::Gamepad(Menu::Assignment(
                            i,
                            matches!(binding, gamepad::Binding::Key(..)),
                        )),
                        d.clone(),
                        a.id,
                    ),
                    u.ctx(),
                );
            }
        }
        e.open_row = None;
    }

    fn controller_lighting(&mut self, u: &Ui, l: &Layout, d: &Device, e: &mut Editor) {
        let p = u.painter();
        let s = l.scale;
        let r = band(l, 147., 64.);
        if let Some(led) = e.edit.led {
            let a = settings_row(
                u,
                r,
                "controller effect",
                "Status light",
                led.name(),
                0xe790,
                s,
            );
            if a.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Gamepad(Menu::Effects), d.clone(), a.id),
                    u.ctx(),
                );
            }
        } else {
            missing(p, r, "Status light", s)
        }
        let r = band(l, 211., 105.);
        divider(p, r);
        if let Some(v) = &mut e.edit.brightness {
            let mut value = ((*v as u16 * 100 + 127) / 255) as u8;
            let prev = value;
            percent(
                u,
                band(l, 225., 75.).shrink2(vec2(5. * s, 0.)),
                "Brightness",
                &mut value,
                s,
            );
            if value != prev {
                *v = ((value as u16 * 255 + 50) / 100) as u8;
            }
        } else {
            missing(p, r, "Brightness", s)
        }
        let Some(led) = e.edit.led else { return };
        let r = band(l, 316., 213.);
        divider(p, r);
        let show = led.mode == 13;
        let k = anim(u, u.id().with("static palette"), show);
        if show {
            let mut q = p.clone();
            q.multiply_opacity(0.5 + 0.5 * k);
            let y = r.top() + 34. * l.height;
            title(&q, r.left() + 5. * s, y, "Color", 15. * s, WHITE);
            let custom = at(r.right() - 115. * s, y - 17. * s, 115. * s, 34. * s);
            let text = hex(led.color);
            if action(u, custom, &text, false, true) {
                self.custom = led.color;
                self.entry = text;
                self.open(Overlay::Color(d.clone()), u.ctx());
            }
            let y = r.top() + 85. * l.height;
            for (i, color) in INKS.into_iter().enumerate() {
                if swatch(
                    u,
                    pos2(r.left() + r.width() * (i as f32 + 0.5) / 7., y),
                    color,
                    led.color == color,
                ) {
                    e.color(color);
                }
            }
        }
        let y = r.center().y + 53. * l.height * k;
        let center = pos2(r.center().x, y);
        let z = if self.reduced { 0.25 } else { self.phase };
        let ink = rgb(e.indicator(z).unwrap_or_default());
        let strip = Rect::from_center_size(center, vec2(196., 8.) * s);
        glow(p, center, 140. * s, 36. * s, ink.gamma_multiply(0.45));
        p.rect_filled(strip.expand(3. * s), 6. * s, C::from_black_alpha(140));
        p.rect_filled(strip, 4. * s, ink);
        centered(
            p,
            center + vec2(0., 30. * s),
            "Status light preview",
            12. * s,
            MUTED,
        );
    }
}

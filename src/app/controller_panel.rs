use super::*;
use gamepad::{Editor, Menu, Request, SOURCES, pad};

fn band(layout: &Layout, top: f32, height: f32) -> Rect {
    let r = layout.row(top);
    at(r.left(), r.top(), r.width(), height * layout.height)
}
fn assignment_row(l: &Layout, i: usize) -> Rect {
    let top = if i < 2 {
        187. + 44. * i as f32
    } else {
        311. + 44. * (i - 2) as f32
    };
    band(l, top, 39.)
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
        let needs_mode = gamepad::mode_help(d.pid) && e.profile.is_none() && !e.busy();
        let status = if needs_mode {
            "Controller setup"
        } else if e.simulated() {
            "Simulation  ·  Changes stay here"
        } else if pad::wireless(d.pid) {
            "Onboard profiles  ·  Wireless"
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
        let error = if needs_mode { None } else { e.error.clone() };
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
            if e.dirty() || switch {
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
                            after: Box::new(e.edit),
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
            } else if pad::v4(d.pid) || needs_mode {
                let line = |offset: f32, text: &str, size: f32, color: C| {
                    centered(&p, mid + vec2(0., offset * h), text, size * s, color)
                };
                glyph(&p, mid - vec2(0., 97. * h), 0xe7fc, 32. * s, ACC);
                if pad::pc_mode(d.pid) {
                    line(-49., "Check the PC connection", 20., WHITE);
                    line(
                        -14.,
                        "Wake the controller and close other controller apps.",
                        13.,
                        MUTED,
                    );
                    line(18., "Select Reload to try again.", 14., MINT);
                } else {
                    line(-45., "Switch to PC mode", 21., WHITE);
                    line(-9., "Hold Function and Menu, then press A.", 15., WHITE);
                    line(
                        25.,
                        if pad::v4(d.pid) {
                            "Use Y instead for HID mode."
                        } else {
                            "Connect the controller by USB cable."
                        },
                        14.,
                        ICE,
                    );
                    line(70., "Emerald will reconnect automatically.", 13., MUTED);
                }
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
        if let Some(axis) = e.calibrating {
            if self.tab == Tab::Mouse || busy {
                self.calibration_panel(u, l, d, e, axis);
                return;
            }
            e.calibrating = None;
            e.measured = None;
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
            e.sticks = false;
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
        if e.triggers || e.sticks {
            self.controller_tuning(u, l, d, e);
            return;
        }
        let r = band(l, 147., 60.);
        if let Some(delay) = e.edit.interval {
            let a = settings_row(
                u,
                r,
                "controller rate",
                "Polling rate",
                pad::rate_label(d.pid, delay),
                0xe9d9,
                s,
            );
            if a.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Gamepad(Menu::Polling(d.pid)), d.clone(), a.id),
                    u.ctx(),
                )
            }
        } else {
            missing(p, r, "Polling rate", s)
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
        let mut top = 273.;
        if let Some(choice) = e.edit.socd {
            let a = settings_row(
                u,
                band(l, top, 62.),
                "socd",
                "Opposite directions",
                pad::SOCD[choice as usize],
                0xe8ab,
                s,
            );
            if a.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Gamepad(Menu::Opposites), d.clone(), a.id),
                    u.ctx(),
                );
            }
            top += 62.;
        }
        let controls = band(l, top, 74.);
        divider(p, controls);
        let has_triggers = e.edit.digital.iter().any(Option::is_some);
        let width = if has_triggers {
            (controls.width() - 12. * s) * 0.5
        } else {
            controls.width()
        };
        let item = |x| {
            at(
                x,
                controls.center().y - 19. * l.height,
                width,
                38. * l.height,
            )
        };
        if action(
            u,
            item(controls.left()),
            "Thumbsticks",
            false,
            e.edit.zones.iter().any(Option::is_some)
                || e.edit.sticks.iter().any(Option::is_some)
                || e.edit.circular.iter().any(Option::is_some),
        ) {
            e.sticks = true;
        }
        if has_triggers && action(u, item(controls.right() - width), "Triggers", false, true) {
            e.triggers = true;
            e.show_back = true;
        }
        if pad::motors(d.pid) {
            let region = band(l, top + 74., 110.);
            divider(p, region);
            if let Some(value) = e.edit.haptics.iter().flatten().next().copied() {
                const LEVELS: [u8; 7] = [0, 17, 33, 50, 67, 83, 100];
                let y = region.top() + 32. * l.height;
                let end = region.right() - 104. * s;
                title(p, region.left() + 6. * s, y, "Vibration", 15. * s, WHITE);
                let mixed = e.edit.haptics.iter().flatten().any(|v| *v != value);
                let text = if mixed {
                    "Mixed".into()
                } else {
                    format!("{value}%")
                };
                right(p, end, y, &text, 15. * s, ICE);
                let mut level = LEVELS.iter().position(|v| *v >= value).unwrap_or(6) as u16;
                if slider(
                    u,
                    at(
                        region.left() + 6. * s,
                        y + 13. * l.height,
                        end - region.left() - 6. * s,
                        35. * l.height,
                    ),
                    "Vibration",
                    &mut level,
                    0..=6,
                    1,
                ) {
                    for v in e.edit.haptics.iter_mut().flatten() {
                        *v = LEVELS[usize::from(level)];
                    }
                }
                let test = Rect::from_center_size(
                    region.right_center() - vec2(41. * s, 0.),
                    vec2(82. * s, 36. * l.height),
                );
                if action(u, test, "Test", false, value > 0 && !e.simulated()) {
                    e.start(d, u.ctx(), Request::Pulse(value));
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
            } else {
                missing(p, region, "Vibration", s);
            }
        }
    }

    fn controller_tuning(&mut self, u: &mut Ui, l: &Layout, d: &Device, e: &mut Editor) {
        let s = l.scale;
        let p = &u.painter().clone();
        let nav = band(l, 147., 55.);
        divider(p, nav);
        let mut back_area = nav;
        if e.sticks || pad::v4(d.pid) {
            let button = Rect::from_center_size(
                nav.right_center() - vec2(53. * s, 0.),
                vec2(106. * s, 34. * l.height),
            );
            back_area.max.x = button.left() - 4.;
            if action(u, button, "Calibrate", false, !e.dirty() && !e.simulated()) {
                e.calibrating = Some(if e.sticks {
                    pad::calibration::Axis::LeftStick
                } else {
                    pad::calibration::Axis::LeftTrigger
                });
                e.measured = None;
                e.error = None;
                e.confirmed = None;
            }
        }
        let (back, h, _) = hit(u, back_area, "back to performance", "Back to performance");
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
            if e.triggers {
                "Triggers"
            } else {
                "Thumbsticks"
            },
            16. * s,
            ink,
        );
        if back.clicked() {
            e.triggers = false;
            e.sticks = false;
            return;
        }
        let cell = |r: Rect, i: usize| {
            let gap = 24. * s;
            let w = (r.width() - gap - 10. * s) * 0.5;
            at(
                r.left() + 5. * s + i as f32 * (w + gap),
                r.top(),
                w,
                r.height(),
            )
        };
        if e.sticks {
            for (i, side) in ["Left", "Right"].iter().enumerate() {
                let area = cell(band(l, 209., 81.), i);
                let name = format!("{side} dead zone");
                if let Some(v) = &mut e.edit.zones[i] {
                    percent(u, area, &name, &mut v[1], s);
                } else {
                    missing(p, area, &name, s);
                }
                let area = cell(band(l, 299., 81.), i);
                let name = format!("{side} clutch");
                if let Some(v) = &mut e.edit.sticks[i] {
                    percent(u, area, &name, v, s);
                } else {
                    missing(p, area, &name, s);
                }
            }
            let r = band(l, 391., 63.);
            if let Some(value) = e.edit.zones.iter().flatten().next().map(|z| z[6] == 1) {
                divider(p, r);
                title(
                    p,
                    r.left() + 6. * s,
                    r.center().y,
                    "Prevent double dead zones",
                    15. * s,
                    WHITE,
                );
                if toggle(
                    u,
                    Rect::from_center_size(r.right_center() - vec2(29., 0.), vec2(53., 34.)),
                    "Prevent double dead zones",
                    value,
                ) {
                    for zone in e.edit.zones.iter_mut().flatten() {
                        zone[6] = u8::from(!value);
                    }
                }
            }
            let r = band(l, 454., 66.);
            if let Some(mode) = e.edit.circular.iter().flatten().next().copied() {
                divider(p, r);
                title(
                    p,
                    r.left() + 6. * s,
                    r.center().y,
                    "Stick shape",
                    15. * s,
                    WHITE,
                );
                let rect = Rect::from_center_size(
                    r.right_center() - vec2(109. * s, 0.),
                    vec2(218. * s, 37. * l.height),
                );
                if let Some(v) = mouse_customize::layer_buttons(
                    self,
                    u,
                    rect,
                    "Circularity",
                    ["Standard", "Circular"],
                    mode,
                    s,
                ) {
                    for c in e.edit.circular.iter_mut().flatten() {
                        *c = v;
                    }
                }
            }
            return;
        }
        for (i, key) in [
            crate::graphics::controller::Control::Lt,
            crate::graphics::controller::Control::Rt,
        ]
        .into_iter()
        .enumerate()
        {
            let top = 202. + i as f32 * 162.;
            let row = band(l, top, 157.);
            let label = if i == 0 {
                "Left trigger"
            } else {
                "Right trigger"
            };
            let Some(digital) = e.edit.digital[i] else {
                missing(p, row, label, s);
                continue;
            };
            divider(p, row);
            let hover = u.rect_contains_pointer(row);
            if hover {
                e.row_hover = Some(key);
            }
            let lit = anim(u, u.id().with(("travel", i)), hover || e.hover == Some(key));
            let head = band(l, top, 65.);
            title(
                p,
                row.left() + 5. * s,
                head.center().y,
                label,
                15. * s,
                mix(WHITE, MINT, lit),
            );
            let both = e.edit.ranges[i].is_some() && e.edit.points[i].is_some();
            if both {
                let rect = Rect::from_center_size(
                    head.right_center() - vec2(100. * s, 0.),
                    vec2(200. * s, 36. * l.height),
                );
                if let Some(mode) = mouse_customize::layer_buttons(
                    self,
                    u,
                    rect,
                    label,
                    ["Analog", "Digital"],
                    digital,
                    s,
                ) {
                    e.edit.digital[i] = Some(mode);
                    let old = e.profile.as_ref().unwrap().values;
                    if mode {
                        e.edit.ranges[i] = old.ranges[i];
                    } else {
                        e.edit.points[i] = old.points[i];
                    }
                }
            } else {
                right(
                    p,
                    head.right() - 6. * s,
                    head.center().y,
                    if digital { "Digital" } else { "Analog" },
                    14. * s,
                    ICE,
                );
            }
            let controls = band(l, top + 65., 75.);
            u.scope_builder(
                UiBuilder::new().id_salt(("travel", i)).max_rect(controls),
                |u| {
                    if digital && let Some(points) = &mut e.edit.points[i] {
                        percent(u, cell(controls, 0), "Actuation", &mut points[0], s);
                        let r = cell(controls, 1);
                        title(p, r.left(), r.center().y, "Rapid trigger", 14. * s, WHITE);
                        if toggle(
                            u,
                            Rect::from_center_size(
                                r.right_center() - vec2(24., 0.),
                                vec2(48., 32.),
                            ),
                            "Rapid trigger",
                            points[1] > 0,
                        ) {
                            points[1] ^= 1;
                        }
                    } else if !digital && let Some(bounds) = &mut e.edit.ranges[i] {
                        percent(u, cell(controls, 0), "Start", &mut bounds[0], s);
                        bounds[0] = bounds[0].min(bounds[1] - 1);
                        percent(u, cell(controls, 1), "End", &mut bounds[1], s);
                        bounds[1] = bounds[1].max(bounds[0] + 1);
                    } else {
                        missing(p, controls, "Actuation", s);
                    }
                },
            );
        }
    }

    fn calibration_panel(
        &mut self,
        u: &Ui,
        l: &Layout,
        d: &Device,
        e: &mut Editor,
        axis: pad::calibration::Axis,
    ) {
        use pad::calibration::Axis;
        let p = u.painter();
        let s = l.scale;

        let line = |y: f32, text: &str, size: f32, ink: C| {
            centered(p, band(l, y, 1.).center(), text, size * s, ink)
        };
        let triggers = axis.trigger();
        let sides = if triggers {
            [Axis::LeftTrigger, Axis::RightTrigger]
        } else {
            [Axis::LeftStick, Axis::RightStick]
        };
        let nav = band(l, 89., 46.);
        if action(
            u,
            at(nav.left(), nav.top(), 90. * s, 37. * l.height),
            "Back",
            false,
            !e.busy(),
        ) {
            e.calibrating = None;
            e.measured = None;
            e.error = None;
            return;
        }
        title(
            p,
            nav.left() + 106. * s,
            nav.center().y - 4. * l.height,
            "Calibration",
            17. * s,
            WHITE,
        );
        divider(p, band(l, 146., 1.));
        let switch = band(l, 164., 41.);
        if e.measured.is_none() && !e.busy() {
            if let Some(right) = mouse_customize::layer_buttons(
                self,
                u,
                switch,
                "Calibrate input",
                sides.map(Axis::name),
                sides[1] == axis,
                s,
            ) {
                e.calibrating = Some(sides[right as usize]);
            }
        } else {
            line(183., axis.name(), 16., MINT);
        }
        let button = band(l, 443., 45.);
        if let Some(start) = e.sampling {
            let elapsed = start.elapsed().as_secs_f32();
            line(
                268.,
                if elapsed < 1.5 {
                    "Leave it at rest"
                } else if triggers {
                    "Press and release fully"
                } else {
                    "Rotate slowly along the outer edge"
                },
                17.,
                WHITE,
            );
            line(
                308.,
                "Keep going until the measurement finishes.",
                13.,
                MUTED,
            );
            let progress = band(l, 368., 6.);
            p.rect_filled(progress, 4., c(0x36494c));
            p.rect_filled(
                at(
                    progress.left(),
                    progress.top(),
                    progress.width() * (elapsed / 7.2).min(0.98),
                    progress.height(),
                ),
                4.,
                MINT,
            );
            u.ctx().request_repaint_after(Duration::from_millis(40));
        } else if let Some(sample) = e.measured {
            line(
                251.,
                if sample.applied {
                    "Calibration saved"
                } else {
                    "Measurement ready"
                },
                18.,
                WHITE,
            );
            let values = sample.measured;
            let message = if triggers {
                format!("Range   {} – {}", values[0], values[1])
            } else {
                format!("Center   {}  ·  {}", values[0], values[3])
            };
            line(291., &message, 15., ICE);
            line(
                355.,
                if sample.applied {
                    "You can restore the original before leaving."
                } else {
                    "Saving changes this input across all profiles."
                },
                13.,
                MUTED,
            );
            if action(
                u,
                button,
                if sample.applied {
                    "Restore original"
                } else {
                    "Save calibration"
                },
                true,
                !e.busy() && !self.read_only && !self.writing && sample.measured != sample.original,
            ) {
                e.start(d, u.ctx(), Request::Calibrate(e.desired, sample));
            }
        } else {
            line(249., "Start with the controller at rest.", 16., WHITE);
            line(
                292.,
                if triggers {
                    "Unlock the trigger and wait for the prompt."
                } else {
                    "Wait for the prompt, then rotate the stick."
                },
                14.,
                MUTED,
            );
            line(
                320.,
                if triggers {
                    "Fully press and release several times."
                } else {
                    "Trace the whole edge several times."
                },
                14.,
                MUTED,
            );
            line(389., "Nothing changes until you save.", 13., ICE);
            if action(
                u,
                button,
                "Start measurement",
                true,
                !e.simulated() && !e.busy(),
            ) {
                e.start(d, u.ctx(), Request::Measure(e.desired, axis));
            }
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
        for (g, heading) in [
            "Extra bumpers",
            if e.edit.buttons[6].is_some() {
                "Paddles & Share"
            } else {
                "Rear paddles"
            },
        ]
        .into_iter()
        .enumerate()
        {
            let line = band(l, if g == 0 { 150. } else { 273. }, 38.);
            let group = if g == 0 { 0..2 } else { 2..7 };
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
                if i == 6 {
                    continue;
                }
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
                e.prepare_keyboard(binding);
                e.show_back = i != 6;
                self.open(
                    Overlay::Choices(
                        ChoiceMenu::Gamepad(Menu::Assignment(
                            i,
                            matches!(
                                binding,
                                gamepad::Binding::Key(..) | gamepad::Binding::Turbo(..)
                            ),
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

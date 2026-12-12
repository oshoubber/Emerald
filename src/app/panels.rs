use super::*;

impl App {
    pub(super) fn overlay_panel(&mut self, ctx: &Context) {
        let Some(m) = self.overlay.clone() else {
            return;
        };
        let delta = ctx.input(|i| i.stable_dt.clamp(0.002, 0.035));
        self.openness = (self.openness
            + if self.closing {
                -delta / 0.125
            } else {
                delta / 0.175
            })
        .clamp(0., 1.);
        if self.reduced {
            self.openness = if self.closing { 0. } else { 1. };
        }
        if self.openness <= 0. {
            self.overlay = None;
            self.closing = false;
            if let Some(id) = self.focus_back.take() {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            ctx.request_repaint();
            return;
        }
        if self.openness < 1. {
            ctx.request_repaint();
        }
        let t = 1. - (1. - self.openness).powi(2);
        if let Overlay::Choices(menu, device, anchor) = &m {
            if self.page == Page::Devices
                && self.device == device.key
                && let Some(field) = ctx.read_response(*anchor)
            {
                self.choice_popup(ctx, &field, device, *menu, t);
            } else {
                self.overlay = None;
                self.focus_back = None;
            }
            return;
        }
        let profile_body = self.profile_body_height(&m);
        let footer = if profile_body.is_some() || matches!(m, Overlay::LightingPower(_)) {
            28.
        } else {
            68.
        };
        let editor = matches!(m, Overlay::Macro(_));
        let height: f32 = if editor {
            676.
        } else if let Some(height) = profile_body {
            76. + height + footer
        } else if let Overlay::Info(d) = &m {
            if d.dpi_max.is_some() || d.seiren() {
                554.
            } else {
                396.
            }
        } else if matches!(m, Overlay::Scenes) {
            554.
        } else if matches!(m, Overlay::Options) {
            584.
        } else if matches!(m, Overlay::LightingPower(_)) {
            304.
        } else if matches!(m, Overlay::Pairing) {
            378.
        } else if matches!(m, Overlay::LightingBatch | Overlay::Apply(_)) {
            560.
        } else {
            442.
        };
        let mut size = vec2(
            if editor {
                846_f32.min(ctx.screen_rect().width() - 24.)
            } else {
                520.
            },
            height.min(ctx.screen_rect().height() - 24.),
        );
        let id = Id::new(std::mem::discriminant(&m));
        let frame = ctx.screen_rect();
        let mut pos = frame.center() - size * 0.5;
        let compact = matches!(m, Overlay::Receipt(_));
        if let Overlay::Receipt(details) = &m {
            let bounds = details.bounds(ctx);
            pos = bounds.min;
            size = bounds.size();
        }
        let area = Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(pos)
            .default_size(size)
            .movable(false)
            .fade_in(false);
        let popup =
            Modal::new(id)
                .area(area)
                .frame(Frame::NONE)
                .backdrop_color(C::from_black_alpha(
                    (if compact { 38. } else { 148. } * t) as u8,
                ));
        let response = popup.show(ctx, |u| {
            let (_, r) = u.allocate_space(size);
            let mut inner = u.new_child(UiBuilder::new().max_rect(r));
            let u = &mut inner;
            if self.closing {
                u.disable();
            }
            u.set_opacity(t);
            let p = u.painter().clone();
            let rad = if compact { 16. } else { 23. };
            for i in 1..10 {
                p.rect_filled(
                    r.expand(i as f32 * 2.).translate(vec2(0., 7.)),
                    rad + i as f32,
                    C::from_black_alpha(12),
                );
            }
            self.pane(&p, r, rad);
            p.rect_filled(r.shrink(1.), rad - 1., C::from_black_alpha(135));
            if let Overlay::Receipt(details) = &m {
                self.closing |= details.show(u, r);
                return;
            }
            if editor && self.editor.show_capture(u, r) {
                return;
            }
            let heading = match &m {
                Overlay::Scenes => "Lighting scenes",
                Overlay::Profile(tasks) if tasks.len() > 1 => "Save session",
                Overlay::Profile(_) => "New device profile",
                Overlay::Setup(None) => "New setup",
                Overlay::Setup(Some(_)) => "Edit setup",
                Overlay::Apply(a) => &a.name,
                Overlay::DeleteProfile(i)
                    if self
                        .prefs
                        .profiles
                        .get(*i)
                        .is_some_and(|p| p.device().is_none()) =>
                {
                    "Delete setup?"
                }
                Overlay::DeleteProfile(_) => "Delete profile?",
                Overlay::DeleteMacro(_) => "Delete macro?",
                Overlay::Macro(None) => "New macro",
                Overlay::Macro(Some(_)) => "Edit macro",
                Overlay::Options => "Preferences",
                Overlay::Pairing => "HyperSpeed pairing",
                Overlay::LightingBatch => self.lighting_batch_heading(),
                Overlay::LightingPower(_) => "Switch off lighting",
                Overlay::Info(d) => name(d),
                Overlay::Color(_) => "Custom color",
                Overlay::Dpi(_) => "Sensitivity",
                Overlay::Messages(s, _) => s,
                Overlay::Notices => "Credits & licenses",
                _ => "",
            };
            title(
                &p,
                r.left() + 28.,
                r.top() + 37.,
                &shortened(&p, heading, 422., bold(22.)),
                22.,
                WHITE,
            );
            if icon(
                u,
                at(r.right() - 57., r.top() + 17., 40., 40.),
                "Dismiss",
                0xe8bb,
            ) {
                self.closing = true;
            }
            let body = at(
                r.left() + 28.,
                r.top() + 76.,
                r.width() - 56.,
                r.height() - 76. - footer,
            );
            match &m {
                Overlay::Scenes => self.scene_library(u, body),
                Overlay::Options => self.options(u, body),
                Overlay::Pairing => self.pairing(u, body),
                Overlay::LightingBatch => self.lighting_batch(
                    u,
                    at(body.left(), body.top(), body.width(), r.height() - 100.),
                ),
                Overlay::LightingPower(d) => self.lighting_power(u, body, d),
                Overlay::Info(d) => self.info(
                    u,
                    at(body.left(), r.top() + 68., body.width(), r.height() - 94.),
                    d,
                ),
                Overlay::Color(d) => self.color(u, body, d),
                Overlay::Dpi(d) => self.dpi(u, body, d),
                Overlay::Messages(_, msg) => scroll_text(u, body, msg),
                Overlay::Notices => {
                    let mut child = u.new_child(UiBuilder::new().max_rect(body));
                    let lines: Vec<_> = include_str!("../../assets/notices.txt").lines().collect();
                    ScrollArea::both().auto_shrink([false, false]).show_rows(
                        &mut child,
                        17.,
                        lines.len(),
                        |u, range| {
                            for i in range {
                                u.add(
                                    Label::new(RichText::new(lines[i]).monospace().size(12.))
                                        .extend(),
                                );
                            }
                        },
                    );
                }
                _ => self.library_modal(u, body, &m),
            }
            if profile_body.is_none() && !self.modal_error.is_empty() {
                let err = p.with_clip_rect(at(body.left(), body.bottom() + 8., body.width(), 53.));
                paragraph(
                    &err,
                    body.left(),
                    body.bottom() + 8.,
                    body.width(),
                    &self.modal_error,
                    ORANGE,
                );
                u.interact(err.clip_rect(), u.id().with("err"), Sense::hover())
                    .on_hover_text(&self.modal_error);
            }
        });
        if response.should_close() {
            self.closing = true;
        }
        if self.closing {
            ctx.request_repaint();
        }
    }

    fn lighting_power(&mut self, u: &mut Ui, r: Rect, d: &Device) {
        let p = &u.painter().clone();
        label(p, r.left(), r.top() + 2., name(d), 14., MUTED);
        let mut settings = self.power_edit;
        let rows = [
            ("When the display turns off", &mut settings.display),
            ("After inactivity", &mut settings.idle),
        ];
        for (index, (label_text, on)) in rows.into_iter().enumerate() {
            let y = r.top() + 34. + index as f32 * 43.;
            title(p, r.left(), y, label_text, 16., WHITE);
            if toggle(u, at(r.right() - 56., y - 17., 56., 34.), label_text, *on) {
                *on = !*on;
            }
        }

        let mut minutes = settings.minutes();
        let text = if minutes == 1 {
            "1 minute".into()
        } else {
            format!("{minutes} minutes")
        };
        let y = r.top() + 112.;
        let tint = if settings.idle { ICE } else { MUTED };
        label(p, r.left(), y, "Idle timeout", 14., tint);
        right(p, r.right(), y, &text, 14., tint);
        let mut track = u.new_child(UiBuilder::new().max_rect(r));
        if !settings.idle {
            track.disable();
            track.set_opacity(0.42);
        }
        if slider(
            &track,
            at(r.left() - 11., y + 9., r.width() + 22., 27.),
            "Idle timeout",
            &mut minutes,
            1..=60,
            1,
        ) {
            settings.minutes = minutes;
        }
        self.power_edit = settings;

        let error = self
            .drafts
            .get(&d.key)
            .and_then(|draft| match &draft.power_status {
                service::PowerStatus::Error(message) => Some(message.as_str()),
                _ => None,
            });
        let (note, tone) = error.map_or(
            ("Works while Emerald runs in the tray.", MUTED),
            |message| (message, ORANGE),
        );
        let note_width = r.width() - 118.;
        label(
            p,
            r.left(),
            r.top() + 180.,
            &shortened(p, note, note_width, FontId::proportional(13.)),
            13.,
            tone,
        );
        u.interact(
            at(r.left(), r.top() + 162., note_width, 36.),
            u.id().with("power status"),
            Sense::hover(),
        )
        .on_hover_text(note);
        if action(
            u,
            at(r.right() - 102., r.top() + 162., 102., 37.),
            "Save",
            true,
            true,
        ) {
            let mut prefs = self.prefs.clone();
            prefs.lighting_power.insert(d.key.clone(), settings);
            if self.save(prefs) {
                let _ = self
                    .tx
                    .send(Job::PowerSettings(self.prefs.lighting_power.clone()));
                self.closing = true;
            }
        }
    }
    fn pairing(&mut self, u: &Ui, r: Rect) {
        let p = u.painter();
        for (i, (title_text, detail)) in [
            ("Multi-device receiver", "In Synapse, select the mouse or keyboard using the receiver. Choose Open Pairing Utility."),
            ("Mouse Dock Pro", "Select Mouse Dock Pro in Synapse. Choose Open Pairing Utility to pair a mouse with the dock."),
        ].iter().enumerate() {
            let y = r.top() + i as f32 * 77.;
            title(p, r.left(), y + 8., title_text, 16., ICE);
            paragraph(p, r.left(), y + 24., r.width(), detail, WHITE);
        }
        label(
            p,
            r.left(),
            r.top() + 169.,
            "Starting Synapse can stop Emerald’s lighting streams.",
            14.,
            MUTED,
        );
        if action(
            u,
            at(r.right() - 180., r.bottom() - 36., 180., 38.),
            "Open Razer Synapse",
            true,
            !self.busy,
        ) {
            match crate::windows::synapse::open() {
                Ok(()) => self.closing = true,
                Err(e) => self.modal_error = e,
            }
        }
    }
    fn choice_popup(
        &mut self,
        ctx: &Context,
        field: &Response,
        d: &Device,
        menu: ChoiceMenu,
        t: f32,
    ) {
        let anchor = field.rect;
        let count = menu.count(d);
        let row_height = choice_height(count);
        let full_height = 16. + count as f32 * row_height;
        let screen = ctx.screen_rect().shrink(6.);
        let below = screen.bottom() - anchor.bottom();
        let above = anchor.top() - screen.top();
        let (down, height) = choice_viewport(count, row_height, below, above);
        let width = anchor.width();
        let y = if down {
            anchor.bottom()
        } else {
            anchor.top() - height
        };
        let rect = at(anchor.left(), y, width, height);
        let field_corners = if down {
            CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            }
        } else {
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 10,
                se: 10,
            }
        };
        ctx.layer_painter(field.layer_id).rect(
            anchor,
            field_corners,
            WHITE.gamma_multiply(0.045 * t),
            Stroke::new(1.0_f32, LINE.gamma_multiply(t)),
            StrokeKind::Inside,
        );
        Area::new(field.id.with("choices"))
            .order(Order::Foreground)
            .kind(UiKind::Popup)
            .fixed_pos(rect.min)
            .default_size(rect.size())
            .movable(false)
            .fade_in(false)
            .show(ctx, |u| {
                u.set_opacity(t);
                u.set_width(width);
                if self.closing {
                    u.disable();
                }
                let bounds = Rect::from_min_size(u.cursor().min, rect.size());
                // Clip the joined edge flat while retaining the glass rim on the exposed end.
                let radius = 16.;
                let mut surface = bounds;
                if down {
                    surface.min.y -= radius;
                } else {
                    surface.max.y += radius;
                }
                let p = u.painter().with_clip_rect(bounds);
                self.pane(&p, surface, radius);
                p.rect_filled(surface.shrink(1.), radius - 1., C::from_black_alpha(135));
                let list = ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(u, |u| {
                        let (_, r) = u.allocate_space(vec2(u.available_width(), full_height));
                        self.choices(u, r, d, menu);
                    });
                let view = list.inner_rect;
                let remaining = list.content_size.y - view.height() - list.state.offset.y;
                let depth = (row_height * 0.85).min(view.height() * 0.4);
                if remaining > 0.5 && depth > 0. {
                    let strength = (remaining / depth).min(1.);
                    let mut fade = Mesh::default();
                    for (i, (fraction, alpha)) in [(0., 0.), (0.35, 36.), (0.7, 162.), (1., 248.)]
                        .into_iter()
                        .enumerate()
                    {
                        let y = view.bottom() - depth * (1. - fraction);
                        // Follow the rounded lower corners when opening downward.
                        let dy = if down {
                            (radius - (view.bottom() - y)).max(0.)
                        } else {
                            0.
                        };
                        let inset = 1. + radius - (radius * radius - dy * dy).max(0.).sqrt();
                        let shade = C::from_rgba_unmultiplied(18, 22, 24, (alpha * strength) as u8);
                        fade.colored_vertex(pos2(view.left() + inset, y), shade);
                        fade.colored_vertex(pos2(view.right() - inset, y), shade);
                        if i > 0 {
                            let n = (2 * i) as u32;
                            fade.add_triangle(n - 2, n - 1, n);
                            fade.add_triangle(n, n - 1, n + 1);
                        }
                    }
                    p.add(Shape::mesh(fade));
                }
            });
        if ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
        }) {
            self.focus_back = None;
            self.closing = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.closing = true;
        }
        if self.closing {
            ctx.request_repaint();
        }
    }
    fn choices(&mut self, u: &Ui, r: Rect, d: &Device, menu: ChoiceMenu) {
        let Some(s) = self.drafts.get_mut(&d.key) else {
            self.closing = true;
            return;
        };
        Self::choice_rows(u, r, d, menu, s, &mut self.closing);
    }
    fn choice_rows(
        u: &Ui,
        r: Rect,
        d: &Device,
        menu: ChoiceMenu,
        s: &mut Draft,
        closing: &mut bool,
    ) {
        let ops: Vec<_> = match menu {
            ChoiceMenu::Sleep => (1..=15).map(|m| Change::Idle(m * 60)).collect(),
            ChoiceMenu::Tracking => [
                TrackingDistance::Low,
                TrackingDistance::Medium,
                TrackingDistance::High,
            ]
            .into_iter()
            .map(Change::TrackingDistance)
            .collect(),
            ChoiceMenu::Rate => d.rates.iter().copied().map(Change::Rate).collect(),
            ChoiceMenu::Effects => {
                let color = s.light(d).1;
                d.effects
                    .iter()
                    .map(|e| Change::Light(*e, if e.colored() { color } else { [0; 3] }))
                    .collect()
            }
        };
        let text = u.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Text(t) = e {
                    Some(t.to_lowercase())
                } else {
                    None
                }
            })
        });
        let p = u.painter();
        let val = s.value();
        let height = choice_height(ops.len());
        for (i, op) in ops.into_iter().enumerate() {
            let box_ = at(
                r.left() + 7.,
                r.top() + 8. + height * i as f32,
                r.width() - 14.,
                height - 2.,
            );
            let selected = match op {
                Change::Light(e, _) => val.light.is_some_and(|(cur, _)| cur == e),
                _ => matches!(service::matches_value(&val, &op), Some(true)),
            };
            let text_ = match op {
                Change::Light(e, _) => effect_name(e).to_owned(),
                Change::Rate(n) => devices::polling_label(n),
                Change::Idle(seconds) => devices::sleep_label(seconds),
                Change::TrackingDistance(level) => level.label().into(),
                _ => unreachable!(),
            };
            let (a, h, press) = hit(u, box_, i, &text_);
            if text
                .as_ref()
                .is_some_and(|x| text_.to_lowercase().starts_with(x))
            {
                a.request_focus();
            }
            if h > 0.001 || selected {
                let mut q = p.clone();
                q.multiply_opacity(if selected { 1. } else { h });
                glass(
                    &q,
                    box_.shrink(press),
                    10.,
                    if selected { 0.75 } else { 0.15 },
                    h,
                    c(0x24323b),
                );
            }
            if let Change::Light(e, _) = op {
                let hint = match e {
                    Effect::AudioMeter => "Playback",
                    Effect::Reactive | Effect::Ripple if d.blackwidow() => "Key presses",
                    Effect::Reactive | Effect::Ripple => "Mouse clicks",
                    Effect::Ambient => "Screen",
                    _ => "",
                };
                if !hint.is_empty() {
                    right(p, box_.right() - 34., box_.center().y, hint, 12., MUTED);
                }
                if op.streamed(d) || (e == Effect::Wave && crate::hardware::wave::supported(d)) {
                    let help = match e {
                        Effect::Ambient => {
                            "Samples colors from your primary display while active. Nothing is saved."
                        }
                        Effect::Ripple if d.blackwidow() => {
                            "Watches Windows key presses while active. Rings start at each pressed key."
                        }
                        Effect::Ripple => "Mouse clicks send rings across the lights.",
                        Effect::Radiate => "Rings spread from the center automatically.",
                        Effect::Wheel => "Rainbow colors rotate around the center.",
                        _ => "Runs while Emerald is open or in the tray.",
                    };
                    a.clone().on_hover_text(help);
                }
            }
            title(p, box_.left() + 12., box_.center().y, &text_, 14., WHITE);
            if selected {
                glyph(p, box_.right_center() - vec2(18., 0.), 0xe73e, 13., ACC);
            }
            if a.clicked() && !*closing {
                if selected
                    && matches!(op, Change::Light(..))
                    && let Some(current) = lighting::source_change(d, s)
                {
                    // Re-selecting the active effect makes it shareable without
                    // resetting the chosen speed or color to a default.
                    s.edit(current);
                } else if matches!(op, Change::Light(Effect::Wave, _)) {
                    if crate::hardware::wave::supported(d) {
                        s.edit(Change::TimedWave(WAVE_DEFAULT));
                    } else if !d.wave_speed() {
                        s.edit(Change::Light(Effect::Wave, [0; 3]));
                    } else if !selected || val.wave_delay.is_none() {
                        let speed = s.saved_pace().unwrap_or(WAVE_DEFAULT);
                        s.edit(Change::RainbowWave(speed));
                    }
                } else {
                    s.edit(op);
                }
                *closing = true;
            }
        }
    }
    fn options(&mut self, u: &Ui, r: Rect) {
        use crate::windows::{startup, synapse};

        let p = u.painter();
        let x = r.left();
        let y = r.top();
        let rule = Stroke::new(1_f32, WHITE.gamma_multiply(0.16));
        title(p, x, y + 19., "Start with Windows", 17., WHITE);
        if let Ok(enabled) = self.startup_enabled.as_ref().copied() {
            label(
                p,
                x,
                y + 45.,
                "Starts in the system tray at sign-in.",
                14.,
                MUTED,
            );
            if toggle(
                u,
                at(r.right() - 58., y + 12., 52., 40.),
                "Start with Windows",
                enabled,
            ) && !self.snapshot_mode
            {
                match startup::set_enabled(!enabled) {
                    Ok(()) => {
                        self.startup_enabled = Ok(!enabled);
                        self.modal_error.clear();
                        u.ctx().request_repaint();
                    }
                    Err(error) => {
                        self.modal_error = format!("Could not change Windows startup. {error}");
                    }
                }
            }
        } else {
            label(
                p,
                x,
                y + 45.,
                "Windows startup settings are unavailable.",
                14.,
                ORANGE,
            );
        }
        p.hline(r.x_range(), y + 71., rule);
        let y = y + 71.;
        title(p, x, y + 19., "Aurora background", 17., WHITE);
        label(
            p,
            x,
            y + 45.,
            "Off keeps the sparkles on a black background.",
            14.,
            MUTED,
        );
        if toggle(
            u,
            at(r.right() - 58., y + 12., 52., 40.),
            "Aurora background",
            self.prefs.continuous,
        ) {
            let mut pref = self.prefs.clone();
            pref.continuous = !pref.continuous;
            if self.save(pref) {
                self.modal_error.clear();
                u.ctx().request_repaint();
            }
        }
        p.hline(r.x_range(), y + 71., rule);
        let mut matte = self.glass_preview.unwrap_or(self.prefs.matte).min(100);
        title(p, x, y + 98., "Glass finish", 17., WHITE);
        if slider(
            u,
            at(x, y + 109., r.width(), 32.),
            "Glass finish",
            &mut matte,
            0..=100,
            1,
        ) {
            self.glass_preview = Some(matte);
            u.ctx().request_repaint();
        }
        right(p, r.right(), y + 98., &format!("{matte}% matte"), 14., ICE);
        label(p, x, y + 154., "Clear", 14., MUTED);
        right(p, r.right(), y + 154., "Matte", 14., MUTED);
        p.hline(r.x_range(), y + 179., rule);
        let ctx = u.ctx();
        let now = ctx.input(|i| i.time);
        let id = Id::new("razer_status");
        let cached = ctx.data(|m| m.get_temp::<(f64, synapse::Status)>(id));
        let (checked, status) = cached.filter(|(at, _)| now - *at < 2.).unwrap_or_else(|| {
            let current = (now, synapse::status());
            ctx.data_mut(|m| m.insert_temp(id, current));
            current
        });
        ctx.request_repaint_after(Duration::from_secs_f64(
            (2. - (now - checked)).clamp(0.05, 2.),
        ));
        use synapse::Status;
        let control = &mut self.razer_services;
        control.refresh(ctx);
        let services = control.summary;
        let managed = services.is_some_and(|s| s.managed);
        let blocked = !matches!(status, Status::Clear | Status::BackgroundComponents);
        let (summary, tint) = if blocked {
            (status.heading().to_string(), ERROR_RED)
        } else if let Some(s) = services {
            if managed && s.paused {
                ("Paused".into(), ACC)
            } else if managed {
                ("Partly paused".into(), ORANGE)
            } else if s.sign_in && s.running == 0 {
                ("Starts at sign-in".into(), ORANGE)
            } else if s.installed == 0 {
                (status.heading().to_string(), MUTED)
            } else if s.running == 0 {
                ("Services stopped".into(), MUTED)
            } else {
                (
                    format!(
                        "{} {} running",
                        s.running,
                        if s.running == 1 {
                            "service"
                        } else {
                            "services"
                        }
                    ),
                    ICE,
                )
            }
        } else {
            ("Checking services…".into(), MUTED)
        };
        title(p, x, y + 201., "Razer Synapse", 17., WHITE);
        right(p, r.right(), y + 201., &summary, 14., tint);
        let available =
            services.is_some_and(|s| s.managed || s.sign_in || (s.installed > 0 && !s.paused));
        let show_switch = available && (!blocked || managed);
        if show_switch {
            let name = "Pause Razer services";
            title(p, x, y + 237., name, 16., WHITE);
            let track = at(r.right() - 58., y + 217., 52., 40.);
            if control.changing.is_some() {
                egui::Spinner::new()
                    .color(ACC)
                    .paint_at(u, Rect::from_center_size(track.center(), vec2(19., 19.)));
            } else if toggle(u, track, name, managed) && !self.snapshot_mode {
                control.start(ctx, Some(!managed));
            }
        }
        let (hint, ink) = match (control.changing, control.error, services) {
            (Some(true), _, _) => ("Waiting for Windows to pause Razer services…", ICE),
            (Some(false), _, _) => ("Restoring the previous startup settings…", ICE),
            (_, Some(msg), _) => (msg, ORANGE),
            (_, _, Some(s)) if managed && !s.paused => (
                "Switch off, then on again to include Game Manager and your Razer sign-in entry.",
                ORANGE,
            ),
            _ if blocked => (status.hint(), ERROR_RED),
            _ if managed => (
                "Synapse and Chroma won’t start at sign-in. Razer services are paused for all users. Switch off to restore both.",
                MUTED,
            ),
            _ if show_switch => (
                "Pauses Synapse and Chroma at sign-in for you, plus Razer services including Game Manager for all users.",
                MUTED,
            ),
            (_, _, Some(s)) if s.paused => (
                "These services are already disabled outside Emerald.",
                MUTED,
            ),
            (_, _, Some(_)) => (status.hint(), MUTED),
            _ => ("Checking Windows services…", MUTED),
        };
        paragraph(
            p,
            x,
            y + if show_switch { 258. } else { 226. },
            r.width(),
            hint,
            ink,
        );
        p.hline(r.x_range(), y + 313., rule);
        label(
            p,
            x + 176.,
            y + 345.,
            concat!(
                "Emerald ",
                env!("CARGO_PKG_VERSION"),
                " · Unaffiliated with Razer"
            ),
            13.,
            MUTED,
        );
        if action(
            u,
            at(x, y + 326., 152., 38.),
            "Credits & licenses",
            false,
            true,
        ) {
            self.open(Overlay::Notices, u.ctx());
        }
    }
    fn color(&mut self, u: &mut Ui, r: Rect, d: &Device) {
        let p = u.painter().clone();
        let x = r.left();
        let y = r.top();
        let well = at(x, y, 130., 180.);
        let col = rgb(self.custom);
        glass(&p, well, 18., 0., 0., c(0x10161e));
        glow(&p, well.center(), 95., 103., col.gamma_multiply(0.39));
        p.circle_filled(well.center(), 46., col);
        glow(
            &p,
            well.center() - vec2(15., 23.),
            25.,
            20.,
            C::from_white_alpha(95),
        );
        for (i, channel) in ["Red", "Green", "Blue"].into_iter().enumerate() {
            let h = y + 12. + 62. * i as f32;
            title(&p, x + 155., h, channel, 14., MUTED);
            let mut value = self.custom[i] as u16;
            right(&p, r.right(), h, &value.to_string(), 14., WHITE);
            if slider(
                u,
                at(x + 155., h + 9., 306., 31.),
                channel,
                &mut value,
                0..=255,
                1,
            ) {
                self.custom[i] = value as u8;
                self.entry = hex(self.custom);
            }
        }
        title(&p, x, y + 216., "Hex value", 15., WHITE);
        if field(
            u,
            at(x + 155., y + 195., 309., 42.),
            "hex",
            &mut self.entry,
            "#76FFC2",
            7,
        )
        .changed()
            && let Some(rgb) = from_hex(&self.entry)
        {
            self.custom = rgb;
        }
        if action(
            u,
            at(r.right() - 128., r.bottom() - 40., 128., 40.),
            "Use color",
            true,
            true,
        ) {
            if let Some(color) = from_hex(&self.entry) {
                let s = self.drafts.entry(d.key.clone()).or_default();
                devices::choose_ink(s, self.tab == Tab::Keys, s.light(d).0, color);
                self.closing = true;
            } else {
                self.modal_error = "Enter six hexadecimal digits, such as #76FFC2.".into();
            }
        }
    }
    fn dpi(&mut self, u: &mut Ui, r: Rect, d: &Device) {
        let p = u.painter().clone();
        let x = r.left();
        let y = r.top();
        let max = d.dpi_max.unwrap_or(30000);
        paragraph(
            &p,
            x,
            y,
            r.width(),
            &format!(
                "Set each axis from 100 to {max} DPI. Save to profile stores these values in Emerald. Apply changes writes them to the active mouse profile."
            ),
            MUTED,
        );
        for (i, (desc, s)) in [
            ("Horizontal (X)", &mut self.entry),
            ("Vertical (Y)", &mut self.other),
        ]
        .into_iter()
        .enumerate()
        {
            let left = x + 240. * i as f32;
            title(&p, left, y + 84., desc, 15., WHITE);
            field(u, at(left, y + 104., 224., 42.), desc, s, "DPI", 5);
        }
        for (i, v) in [400, 800, 1600, 3200, 6400].into_iter().enumerate() {
            if action(
                u,
                at(x + 94. * i as f32, y + 172., 87., 37.),
                &v.to_string(),
                false,
                true,
            ) {
                self.entry = v.to_string();
                self.other = self.entry.clone();
            }
        }
        let candidate = self
            .entry
            .parse()
            .ok()
            .zip(self.other.parse().ok())
            .map(|(x, y)| Change::Dpi(x, y));
        let save = candidate.as_ref().is_some_and(|op| {
            service::valid(d, op)
                && self
                    .drafts
                    .get(&d.key)
                    .is_some_and(|draft| draft.profile_changed(d, &self.prefs, Some(op)))
        }) && action(
            u,
            at(r.right() - 294., r.bottom() - 40., 146., 40.),
            "Save to profile",
            false,
            !self.read_only && !self.writing,
        );
        if action(
            u,
            at(r.right() - 136., r.bottom() - 40., 136., 40.),
            "Use sensitivity",
            true,
            true,
        ) || save
        {
            if let (Ok(a), Ok(b)) = (self.entry.parse(), self.other.parse())
                && service::valid(d, &Change::Dpi(a, b))
            {
                let mut draft = self.drafts.remove(&d.key).unwrap_or_default();
                draft.edit(Change::Dpi(a, b));
                if save {
                    self.closing = true;
                    self.save_default(d, &draft, u.ctx());
                } else {
                    self.closing = true;
                }
                self.drafts.insert(d.key.clone(), draft);
            } else {
                self.modal_error = format!("Enter two whole numbers between 100 and {max}.");
            }
        }
    }
}
fn choice_height(n: usize) -> f32 {
    if n > 10 {
        31.
    } else if n > 7 {
        34.
    } else {
        39.
    }
}

fn choice_viewport(count: usize, row: f32, below: f32, above: f32) -> (bool, f32) {
    // A partial fifth row hints that the list continues, even before scrolling.
    let desired = 16. + (count as f32).min(4.5) * row;
    let down = below >= desired.min(16. + 2. * row) || below >= above;
    (down, desired.min(if down { below } else { above }).max(1.))
}

#[test]
fn long_choices_scroll_below_the_field_when_there_is_room_for_two_rows() {
    assert_eq!(choice_viewport(15, 31., 250., 500.), (true, 155.5));
    assert_eq!(choice_viewport(15, 31., 90., 500.), (true, 90.));
    assert_eq!(choice_viewport(15, 31., 20., 500.), (false, 155.5));
    assert_eq!(choice_viewport(3, 39., 250., 500.), (true, 133.));
}

#[test]
fn full_lighting_menu_fits_at_minimum_width() {
    let ctx = Context::default();
    setup(&ctx);
    for (kind, pid) in [(Kind::Keyboard, 0x0228), (Kind::Mouse, 0x00ab)] {
        let mut d = Device {
            kind,
            pid,
            effects: vec![
                Effect::Static,
                Effect::Spectrum,
                Effect::Breathing,
                Effect::Wave,
                Effect::Off,
            ],
            ..Default::default()
        };
        crate::hardware::wave::add_effects(&mut d);
        let mut draft = Draft::default();
        draft.edit(Change::Light(Effect::Reactive, [20, 255, 150]));
        let n = d.effects.len();
        assert_eq!(n, 14);
        let r = at(15., 15., 270., 16. + n as f32 * choice_height(n));
        assert!(r.height() < 480.);
        let output = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |u| {
                App::choice_rows(u, r, &d, ChoiceMenu::Effects, &mut draft, &mut false)
            });
        });
        let mut texts = vec![];
        for s in output.shapes {
            if let Shape::Text(t) = s.shape {
                let rect = Rect::from_min_size(t.pos, t.galley.size());
                assert!(r.contains_rect(rect));
                assert!(
                    texts
                        .iter()
                        .all(|(_, b): &(String, Rect)| !rect.intersects(*b))
                );
                texts.push((t.galley.text().to_owned(), rect));
            }
        }
        for e in d.effects {
            assert!(texts.iter().any(|(t, _)| t == effect_name(e)));
        }
    }
}

#[test]
fn mouse_dropdowns_stage_the_clicked_row_and_close() {
    let device = Device {
        rates: vec![125, 500, 1000],
        ..Device::default()
    };
    for (menu, expected) in [
        (ChoiceMenu::Rate, Change::Rate(1000)),
        (ChoiceMenu::Sleep, Change::Idle(900)),
        (
            ChoiceMenu::Tracking,
            Change::TrackingDistance(TrackingDistance::High),
        ),
    ] {
        let mut draft = Draft::default();
        click_last_choice(&device, menu, &mut draft);
        assert_eq!(draft.staged, vec![expected]);
    }
}

#[test]
fn reselecting_a_running_effect_stages_its_actual_speed_and_color_for_sharing() {
    let mut mat = studio::demo_devices().remove(4);
    mat.effects = vec![Effect::Static, Effect::Breathing];
    let effect = Change::PacedEffect(Effect::Breathing, [25, 105, 94], 65);
    let mut draft = Draft::default();
    draft.edit(effect.clone());
    draft.live = draft.value();
    draft.applied(&effect);
    draft.result = Some(("Lighting · Streaming from Emerald".into(), false));
    click_last_choice(&mat, ChoiceMenu::Effects, &mut draft);
    assert!(draft.result.is_none());
    assert_eq!(draft.staged, vec![effect]);
}

#[cfg(test)]
fn click_last_choice(device: &Device, menu: ChoiceMenu, draft: &mut Draft) {
    let ctx = Context::default();
    setup(&ctx);
    let count = menu.count(device);
    let height = choice_height(count);
    let rect = at(10., 10., 270., 16. + count as f32 * height);
    let pos = pos2(rect.center().x, rect.bottom() - 8. - height * 0.5);
    let mut closing = false;
    for pressed in [None, Some(true), Some(false)] {
        let mut input = RawInput::default();
        input.events.push(Event::PointerMoved(pos));
        if let Some(pressed) = pressed {
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |u| {
                App::choice_rows(u, rect, device, menu, draft, &mut closing)
            });
        });
    }
    assert!(closing);
}

fn scroll_text(u: &mut Ui, r: Rect, msg: &str) {
    let mut child = u.new_child(UiBuilder::new().max_rect(r));
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut child, |u| {
            u.add(
                Label::new(RichText::new(msg).size(15.).color(WHITE))
                    .wrap()
                    .selectable(true),
            );
        });
}

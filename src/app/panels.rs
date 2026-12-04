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
        let drop = match &m {
            Overlay::Effects(d, a) => Some((*a, d.effects.len())),
            Overlay::Rate(d, a) => Some((*a, d.rates.len())),
            _ => None,
        };
        let height: f32 = if let Overlay::Info(d) = &m {
            if d.dpi_max.is_some() || d.seiren() {
                554.
            } else {
                396.
            }
        } else if matches!(m, Overlay::Options) {
            508.
        } else if matches!(m, Overlay::Pairing) {
            378.
        } else if matches!(m, Overlay::LightingBatch | Overlay::Profile(_)) {
            560.
        } else {
            442.
        };
        let mut size = drop.map_or(
            vec2(520., height.min(ctx.screen_rect().height() - 24.)),
            |(a, n)| vec2(a.width().max(270.), 16. + n as f32 * choice_height(n)),
        );
        let id = Id::new(std::mem::discriminant(&m));
        let frame = ctx.screen_rect();
        let mut pos = frame.center() - size * 0.5;
        let compact = matches!(m, Overlay::Receipt(_)) || drop.is_some();
        if let Overlay::Receipt(details) = &m {
            let bounds = details.bounds(ctx);
            pos = bounds.min;
            size = bounds.size();
        }
        if let Some((a, _)) = drop {
            let top = a.bottom() + 6.;
            pos = pos2(
                a.left().clamp(6., (frame.width() - size.x - 6.).max(7.)),
                if top + size.y < frame.bottom() - 8. {
                    top
                } else {
                    (a.top() - size.y - 6.).max(8.)
                },
            );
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
            if let Overlay::Effects(d, _) | Overlay::Rate(d, _) = &m {
                self.choices(u, r, d, matches!(m, Overlay::Rate(..)));
                return;
            }
            let heading = match &m {
                Overlay::Profile(_) => "Save profile",
                Overlay::Apply(a) => &a.name,
                Overlay::DeleteProfile(_) => "Delete profile?",
                Overlay::DeleteMacro(_) => "Delete macro?",
                Overlay::Macro(None) => "New macro",
                Overlay::Macro(Some(_)) => "Edit macro",
                Overlay::Options => "Preferences",
                Overlay::Pairing => "HyperSpeed pairing",
                Overlay::LightingBatch => self.lighting_batch_heading(),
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
            let body = at(r.left() + 28., r.top() + 76., 464., r.height() - 144.);
            match &m {
                Overlay::Options => self.options(u, body),
                Overlay::Pairing => self.pairing(u, body),
                Overlay::LightingBatch => self.lighting_batch(
                    u,
                    at(body.left(), body.top(), body.width(), r.height() - 100.),
                ),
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
            if !self.modal_error.is_empty() {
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
    fn choices(&mut self, u: &Ui, r: Rect, d: &Device, hz: bool) {
        let Some(s) = self.drafts.get_mut(&d.key) else {
            self.closing = true;
            return;
        };
        Self::choice_rows(u, r, d, hz, s, &mut self.closing);
    }
    fn choice_rows(u: &Ui, r: Rect, d: &Device, hz: bool, s: &mut Draft, closing: &mut bool) {
        let ops: Vec<_> = if hz {
            d.rates.iter().copied().map(Change::Rate).collect()
        } else {
            let color = s.light(d).1;
            d.effects
                .iter()
                .map(|e| Change::Light(*e, if e.colored() { color } else { [0; 3] }))
                .collect()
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
                Change::Rate(n) => format!("{n} Hz"),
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
            let center = box_.left_center() + vec2(17., 0.);
            let ink = mix(MUTED, ACC, h.max(f32::from(selected)));
            if let Change::Light(e, _) = op {
                effect_glyph(p, center, e, 14., ink);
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
            } else {
                glyph(p, center, 0xe9d9, 14., ink);
            }
            title(p, box_.left() + 35., box_.center().y, &text_, 14., WHITE);
            if selected {
                glyph(p, box_.right_center() - vec2(18., 0.), 0xe73e, 13., ACC);
            }
            if a.clicked() && !*closing {
                if matches!(op, Change::Light(Effect::Wave, _)) {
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
        let p = u.painter();
        let x = r.left();
        let y = r.top();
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
        let rule = Stroke::new(1_f32, WHITE.gamma_multiply(0.16));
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
        let cached = ctx.data(|m| m.get_temp::<(f64, (&'static str, &'static str))>(id));
        let (checked, (heading, hint)) =
            cached.filter(|(at, _)| now - *at < 2.).unwrap_or_else(|| {
                let current = (now, crate::windows::synapse::status());
                ctx.data_mut(|m| m.insert_temp(id, current));
                current
            });
        ctx.request_repaint_after(Duration::from_secs_f64(
            (2. - (now - checked)).clamp(0.05, 2.),
        ));
        title(p, x, y + 207., "Razer Synapse", 17., WHITE);
        right(p, r.right(), y + 207., heading, 14., ACC);
        paragraph(p, x, y + 230., r.width(), hint, MUTED);
        label(
            p,
            x + 176.,
            y + 345.,
            "Independent software · Unaffiliated with Razer",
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
                "Set each axis from 100 to {max} DPI. Changes affect the active mouse profile. The main slider adjusts both axes together."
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
        if action(
            u,
            at(r.right() - 136., r.bottom() - 40., 136., 40.),
            "Use sensitivity",
            true,
            true,
        ) {
            if let (Ok(a), Ok(b)) = (self.entry.parse(), self.other.parse())
                && service::valid(d, &Change::Dpi(a, b))
            {
                self.drafts
                    .entry(d.key.clone())
                    .or_default()
                    .edit(Change::Dpi(a, b));
                self.closing = true;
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
                App::choice_rows(u, r, &d, false, &mut draft, &mut false)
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

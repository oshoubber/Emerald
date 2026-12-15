use super::*;
use crate::graphics::hologram::{Orbit, Scene as Preview, View as Camera};
use crate::graphics::products::Product;
#[path = "controller_map.rs"]
mod controller_map;
#[path = "controller_panel.rs"]
mod controller_panel;
#[path = "keyboard.rs"]
mod keyboard_ui;
#[path = "microphone.rs"]
mod microphone;
#[path = "mouse_customize.rs"]
mod mouse_customize;
pub(super) use mouse_customize::layer_buttons;

struct Layout {
    rail: Rect,
    inspector: Rect,
    center: f32,
    top: f32,
    scale: f32,
    height: f32,
}

impl Layout {
    fn new(r: Rect, count: usize) -> Self {
        let w = r.width() / 1220.;
        let h = r.height() / 694.;
        let s = w.min(h).clamp(0.68, 1.30);
        let rail = at(
            r.left() + 3. * w,
            r.top() + 65. * h,
            74. * s,
            (14. + 68. * count.clamp(1, 7) as f32) * s,
        );
        let inspector = at(r.right() - 454. * w, r.top() + 67. * h, 442. * w, 505. * h);
        Self {
            rail,
            inspector,
            center: (rail.right() + inspector.left()) * 0.5 - 14.5 * w,
            top: r.top(),
            scale: s,
            height: h,
        }
    }

    fn center_at(&self, y: f32) -> Pos2 {
        pos2(self.center, self.top + y * self.height)
    }

    fn symbol_bounds(&self) -> Rect {
        // Snap large font sizes to eight-point increments when dragging the window edge.
        let size = (216. * self.scale / 8.).round() * 8.;
        Rect::from_center_size(self.center_at(318.), vec2(size * 1.15, size))
    }
    fn preview_selector(&self) -> Rect {
        Rect::from_center_size(self.center_at(633.), vec2(124., 36.) * self.scale.max(0.85))
    }
    fn sparkle_line(&self, kind: Kind) -> Pos2 {
        let bounds = self.symbol_bounds();
        let depth = match kind {
            Kind::Keyboard => 0.30,
            Kind::Mat => 0.375,
            Kind::Dock => 0.40,
            _ => 0.5,
        };
        bounds.center() + vec2(0., bounds.height() * depth + 42. * self.scale)
    }
    fn lamp(&self) -> Rect {
        // Include the two soft margins outside the illuminated strip.
        let width = crate::graphics::sparkles::WIDTH * self.scale / 0.8;
        at(
            self.center - width * 0.5,
            self.center_at(94.).y + (24. * self.scale).max(20.),
            width,
            160. * self.scale,
        )
    }

    fn row(&self, y: f32) -> Rect {
        let r = self.inspector;
        let margin = r.width() * (29. / 442.);
        at(
            r.left() + margin,
            r.top() + y * self.height,
            r.width() - 2. * margin,
            64. * self.height,
        )
    }

    // A row owns the entire interval between dividers, including its hit area.
    // Reserve a little more room for the speed legend or color swatches.
    fn light_rows(
        &self,
        effect: bool,
        brightness: bool,
        extra: bool,
        power: bool,
        color_and_speed: bool,
    ) -> [Rect; 4] {
        let weights = [
            if effect { 1. } else { 0. },
            if brightness { 1. } else { 0. },
            if color_and_speed {
                2.25
            } else if extra {
                1.22
            } else {
                0.
            },
            if power { 0.75 } else { 0. },
        ];
        let base = self.row(94.);
        let mut top = base.top();
        let bottom = self.inspector.bottom() - 14. * self.height;
        let unit = (bottom - top) / weights.iter().sum::<f32>().max(1.);
        weights.map(|w| {
            let row = at(base.left(), top, base.width(), unit * w);
            top = row.bottom();
            row
        })
    }
}

impl App {
    pub(super) fn devices_panel(&mut self, u: &mut Ui, r: Rect, time: f64) {
        let mut layout = Layout::new(r, self.devices.len());
        self.device_rail(u, &layout, time);
        let Some(index) = self.devices.iter().position(|d| d.key == self.device) else {
            self.empty_devices(u, &layout);
            return;
        };
        let d = self.devices[index].clone();
        let mut draft = self.drafts.remove(&d.key).unwrap_or_default();
        if d.waiting {
            // Keep the tab and unapplied edits for wake-up, without displaying
            // cached values as current readings or exposing any Apply controls.
            let mut detail = u.new_child(UiBuilder::new().id_salt(&d.key).max_rect(r));
            self.device_stage(&mut detail, &layout, &d, &mut draft);
            self.device_badges(&detail, &layout, &d, &draft);
            let s = layout.scale;
            let center = layout.inspector.center();
            let panel = Rect::from_center_size(center, vec2(layout.inspector.width(), 166. * s));
            let p = detail.painter();
            self.pane(p, panel, 28. * s);
            glyph(p, center - vec2(0., 46. * s), 0xe708, 22. * s, MINT);
            centered(
                p,
                center - vec2(0., 12. * s),
                "Waiting for mouse",
                (22. * s).max(16.),
                WHITE,
            );
            centered(
                p,
                center + vec2(0., 20. * s),
                if draft.lighting_paused {
                    "Move the mouse to resume lighting."
                } else {
                    "Move the mouse to wake it."
                },
                (15. * s).max(12.),
                MUTED,
            );
            self.drafts.insert(d.key.clone(), draft);
            return;
        }
        if self.capture.is_some() && std::env::args().any(|a| a == "--confirmed-preview") {
            draft.result = Some(("DPI · confirmed by device".into(), false));
        }
        if self.capture.is_some() && std::env::args().any(|a| a == "--warning-preview") {
            draft.result = Some(("DPI · sent, unverified".into(), true));
        }
        #[cfg(feature = "visual-fixtures")]
        if self.capture.is_some()
            && std::env::args().any(|a| a == "--product-fixture")
            && let Some(state) =
                std::env::args().find_map(|a| a.strip_prefix("--apply-preview=").map(str::to_owned))
        {
            let op = Change::PacedEffect(Effect::Spectrum, [0; 3], 65);
            draft.edit(op.clone());
            if state != "pending" {
                draft.live = draft.value();
                draft.applied(&op);
                draft.result = Some(("Lighting · Streaming from Emerald".into(), false));
                let age = if state == "expired" { 6 } else { 1 };
                draft.result_since = Some(std::time::Instant::now() - Duration::from_secs(age));
            }
        }
        let tabs = available_tabs(&d);
        if !tabs.iter().any(|&(tab, _)| tab == self.tab) {
            self.tab = tabs.first().map_or(Tab::Light, |&(tab, _)| tab);
        }
        if d.pid == gamepad::PID {
            let profile = draft.controller.get_or_insert_with(|| {
                Box::new(gamepad::Editor::new(
                    self.isolated_capture,
                    self.prefs
                        .controller_motors
                        .get(&d.key)
                        .copied()
                        .unwrap_or_default(),
                ))
            });
            profile.poll(self, &d, u.ctx());
            layout.inspector.max.y += 48. * layout.height;
        } else if d.basilisk() && matches!(self.tab, Tab::Mouse | Tab::Customize) {
            layout.inspector.max.y += 54. * layout.height;
        }
        if d.pid != gamepad::PID && !tabs.is_empty() && self.tab == Tab::Light {
            let state = draft.value();
            let extra = state.studio.is_some()
                || matches!(
                    state.light,
                    Some((e, _)) if e.colored() || e == Effect::Wave || crate::hardware::wave::adjustable(&d, e)
                );
            let target = (if extra { 442. } else { 305. })
                + if studio::supported(&d) { 50. } else { 0. }
                + if crate::hardware::power_supported(&d) {
                    48.
                } else {
                    0.
                };
            let h = u.ctx().animate_value_with_time(
                u.id().with((&d.key, "controls height")),
                target,
                u.style().animation_time,
            );
            if tabs.len() == 1 {
                layout.inspector = Rect::from_center_size(
                    layout.inspector.center(),
                    vec2(layout.inspector.width(), h * layout.height),
                );
            } else {
                // Anchor the segmented navigation when changing tabs.
                layout.inspector.max.y = layout.inspector.top() + h * layout.height;
            }
        }
        let mut detail = u.new_child(UiBuilder::new().id_salt(&d.key).max_rect(r));
        self.fade(&mut detail, time);
        let popup_open = detail.memory(|m| m.any_popup_open());
        self.device_stage(&mut detail, &layout, &d, &mut draft);
        self.device_badges(&detail, &layout, &d, &draft);
        if d.pid == gamepad::PID {
            self.device_inspector(&mut detail, &layout, &d, &mut draft, &tabs);
            self.drafts.insert(d.key.clone(), draft);
            return;
        }
        if self.hologram.is_none() || !matches!(Product::identify(&d), Product::Controller(_)) {
            self.device_inspector(&mut detail, &layout, &d, &mut draft, &tabs);
        }
        if !tabs.is_empty() {
            let height = (36. * layout.scale).max(30.);
            let save = at(
                layout.inspector.right() - 80.,
                layout.inspector.top() - height - 10.,
                80.,
                height,
            );
            let changed = draft.profile_changed(&d, &self.prefs, None);
            let new = at(
                if changed {
                    save.left() - 122.
                } else {
                    save.right() - 114.
                },
                save.top(),
                114.,
                height,
            );
            self.profile_saved_notice(&detail, &d.key, new, layout.inspector.left());
            if action(
                &detail,
                new,
                "Save as new",
                false,
                !self.read_only && !self.writing,
            ) {
                self.open_device_profile(&d, &draft, detail.ctx());
            }
            if changed
                && action(
                    &detail,
                    save,
                    "Save",
                    false,
                    !self.read_only && !self.writing,
                )
            {
                self.save_default(&d, &draft, detail.ctx());
            }
        }
        self.device_footer(&detail, &layout, &d, &mut draft, popup_open);
        self.drafts.insert(d.key.clone(), draft);
    }

    fn device_rail(&mut self, u: &mut Ui, layout: &Layout, time: f64) {
        if self.devices.is_empty() {
            return;
        }
        let r = layout.rail;
        let s = layout.scale;
        self.pane(u.painter(), r, 28. * s);
        let list = r.shrink2(vec2(5. * s, 5. * s));
        let mut child = u.new_child(UiBuilder::new().max_rect(list).id_salt("device rail"));
        child.set_clip_rect(child.clip_rect().intersect(list));
        child.spacing_mut().item_spacing.y = 0.;
        let mut selected = None;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .max_height(list.height())
            .show(&mut child, |u| {
                let revealed_id = u.id().with("revealed device");
                for d in &self.devices {
                    let (_, row) = u.allocate_space(vec2(list.width(), 68. * s));
                    let tile = Rect::from_center_size(row.center(), vec2(54. * s, 57. * s));
                    let active = d.key == self.device;
                    let (response, hover, down) = hit(u, tile, &d.key, &d.name);
                    let selected_t = anim(u, response.id.with("selected"), active);
                    rail_icon(
                        u.painter(),
                        tile.center(),
                        38. * s,
                        device_icon(d),
                        selected_t,
                        hover,
                        down,
                    );
                    if self
                        .drafts
                        .get(&d.key)
                        .is_some_and(|draft| !draft.staged.is_empty())
                    {
                        u.painter().circle_filled(
                            tile.right_top() + vec2(-5. * s, 7. * s),
                            2.7 * s,
                            ORANGE,
                        );
                    }
                    if active && self.devices.len() > 7 {
                        let revealed = u.ctx().data_mut(|data| {
                            let previous = data.get_temp::<Id>(revealed_id);
                            data.insert_temp(revealed_id, response.id);
                            previous
                        });
                        if revealed != Some(response.id) {
                            u.scroll_to_rect(row, Some(Align::Center));
                        }
                    }
                    if response
                        .on_hover_text(format!(
                            "{}\n{}",
                            d.name,
                            if d.waiting {
                                "Waiting for mouse"
                            } else {
                                &d.connection
                            }
                        ))
                        .clicked()
                        && (!active || d.waiting)
                    {
                        selected = Some(d.clone());
                    }
                }
            });
        if let Some(d) = selected {
            self.select(&d, time);
        }
    }

    fn empty_devices(&mut self, u: &Ui, layout: &Layout) {
        let center = pos2(
            (layout.center + layout.inspector.center().x) * 0.5,
            layout.center_at(346.).y,
        );
        let p = u.painter();
        let error = !self.scan_err.is_empty();
        let finding = self.busy && self.last_scan.is_none();
        let heading = if finding {
            "Finding your devices"
        } else if error {
            "Could not scan devices"
        } else {
            "No Razer devices found"
        };
        centered(
            p,
            center - vec2(0., 26.),
            heading,
            30. * layout.scale,
            WHITE,
        );
        if finding {
            let position = if self.reduced {
                0.
            } else {
                38. * (self.phase * 2.).sin()
            };
            let point = center + vec2(0., 15.);
            p.line_segment(
                [point - vec2(46., 0.), point + vec2(46., 0.)],
                Stroke::new(1.0_f32, LINE),
            );
            glow(
                p,
                point + vec2(position, 0.),
                29.,
                12.,
                ACC.gamma_multiply(0.55),
            );
            return;
        }
        centered(
            p,
            center + vec2(0., 7.),
            "Connect a device or wake its wireless receiver.",
            14.,
            MUTED,
        );
        if error
            && action(
                u,
                Rect::from_center_size(center + vec2(0., 56.), vec2(118., 38.)),
                "Scan details",
                false,
                true,
            )
        {
            self.open(
                Overlay::Messages("Discovery".into(), self.scan_err.clone()),
                u.ctx(),
            );
        }
    }

    fn device_badges(&mut self, u: &Ui, layout: &Layout, d: &Device, draft: &Draft) {
        let s = layout.scale;
        let p = u.painter();
        let connection = d.connection.to_lowercase();
        let wireless = ["wireless", "hyper", "receiver", "bluetooth", "dock pro"]
            .iter()
            .any(|word| connection.contains(word));
        let interface = if wireless {
            "Wireless"
        } else if connection.contains("usb") {
            "USB"
        } else if d.connection.is_empty() {
            "Connected"
        } else {
            d.connection.as_str()
        };
        let font = bold((14. * s).max(12.));
        let interface = shortened(p, interface, 134. * s, font.clone());
        let battery_level = draft
            .controller
            .as_ref()
            .and_then(|e| e.profile.as_ref()?.battery)
            .or(draft.live.battery);
        let battery = battery_level.map(|value| {
            if draft.live.charging == Some(true) {
                format!("{value}% charging")
            } else {
                format!("{value}%")
            }
        });
        let z = s.max(0.89);
        let width_of = |text: &str| {
            p.layout_no_wrap(text.to_owned(), font.clone(), WHITE)
                .size()
                .x
        };
        let connection_w = width_of(&interface) + 39. * z;
        let battery_w = battery
            .as_deref()
            .map_or(0., |text| width_of(text) + 46. * z);
        let button_w = 32. * z;
        let buttons = if self.scan_err.is_empty() { 1. } else { 2. };
        let center = layout.center_at(94.);
        let mut x = center.x - (connection_w + battery_w + button_w * buttons) * 0.5;
        glyph(
            p,
            pos2(x + 8. * z, center.y),
            if wireless { 0xe701 } else { 0xe88e },
            15. * z,
            MUTED,
        );
        title(p, x + 22. * z, center.y, &interface, font.size, MUTED);
        x += connection_w;
        if let (Some(text), Some(level)) = (battery, battery_level) {
            let ink = if level <= 20 && draft.live.charging != Some(true) {
                ORANGE
            } else {
                JADE
            };
            battery_symbol(p, pos2(x, center.y), z, level, ink);
            title(p, x + 32. * z, center.y, &text, font.size, ink);
            x += battery_w;
        }
        let info = at(x, center.y - button_w * 0.5, button_w, button_w);
        if icon(u, info, "Device information", 0xe946) {
            self.open(Overlay::Info(d.clone()), u.ctx());
        }
        if !self.scan_err.is_empty()
            && icon(
                u,
                info.translate(vec2(button_w, 0.)),
                "Show discovery error",
                0xe7ba,
            )
        {
            self.open(
                Overlay::Messages("Discovery".into(), self.scan_err.clone()),
                u.ctx(),
            );
        }
    }

    fn device_stage(&mut self, u: &mut Ui, layout: &Layout, d: &Device, draft: &mut Draft) {
        let p = u.painter();
        let s = layout.scale;
        let center = layout.center_at(346.);
        let width = layout.inspector.left() - layout.rail.right();
        if let Some(stage) = &self.stage {
            let t = if self.reduced {
                1.
            } else {
                ((u.input(|i| i.time) - self.intro) / 0.8).clamp(0., 1.) as f32
            };
            stage.lamp(p, layout.lamp(), 1. - (1. - t).powi(3));
        }
        centered(
            p,
            layout.center_at(46.),
            &shortened(p, name(d), width - 22. * s, bold(42. * s)),
            42. * s,
            WHITE,
        );
        if self.tab == Tab::Customize && d.blackwidow() {
            self.keyboard_stage(u, layout, draft);
        } else if self.tab == Tab::Customize && d.basilisk() && !d.waiting {
            self.mouse_stage(u, layout, draft);
        } else if self.tab == Tab::Keys {
            let size = vec2((width - 28. * s).min(610. * s), 244. * s);
            self.paint_stage(u, Rect::from_center_size(center, size), draft);
        } else {
            let bounds = layout.symbol_bounds();
            let point = bounds.center();
            glow(p, point, 278. * s, 229. * s, C::from_black_alpha(187));
            let model = Product::identify(d);
            if self.preview_available
                && let Some(spatial) = mouse_customize::layer_buttons(
                    self,
                    u,
                    layout
                        .preview_selector()
                        .translate(if draft.controller.is_some() {
                            vec2(93. * s.max(0.85), 0.)
                        } else {
                            Vec2::ZERO
                        }),
                    "Device preview",
                    ["2D", "3D"],
                    !self.prefs.flat_preview,
                    s,
                )
            {
                self.prefs.flat_preview = !spatial;
                if !self.read_only
                    && !self.snapshot_mode
                    && let Err(err) = storage::save(&self.prefs)
                {
                    self.alert = Some(("View preference wasn't saved".into(), err));
                }
                u.ctx().request_repaint();
            }
            if let Some(renderer) = &self.hologram {
                let wide = model.wide();
                let floor = point + vec2(0., if wide { 155. } else { 172. } * s);
                if self.prefs.flat_preview {
                    let (mut view, size) = Camera::still(model);
                    glow(p, point, 231. * s, 205. * s, ICE.gamma_multiply(0.14));
                    glow(p, floor, 171. * s, 21. * s, ACC.gamma_multiply(0.15));
                    crate::graphics::sparkles::draw(p, floor, s, self.phase);
                    let area = Rect::from_center_size(point, size * s);
                    let highlight = if let Product::Controller(style) = model {
                        let response =
                            u.interact(area, u.id().with("flat-controller"), Sense::click());
                        self.controller_map(
                            u,
                            layout,
                            style,
                            &mut view,
                            &response,
                            draft.controller.as_deref_mut(),
                        )
                        .map(|(key, amount)| (key.anchor(style), key.radius(), amount))
                    } else {
                        None
                    };
                    renderer.draw(
                        p,
                        area,
                        Preview {
                            model,
                            still: true,
                            view,
                            phase: 0.,
                            indicator: draft.controller.as_deref().and_then(|e| e.indicator(0.25)),
                            emphasis: (0, 0.),
                        },
                    );
                    // Paint above the cached still without rebuilding the mesh on hover.
                    if let Some((anchor, radius, amount)) = highlight {
                        p.circle_stroke(
                            point + view.project(anchor) * s,
                            view.zoom * (radius + 1.6) * s,
                            Stroke::new(1.7 * s, MINT.gamma_multiply(amount)),
                        );
                    }
                    return;
                }
                let mut camera = Camera::hero(model);
                let time = if self.reduced { 0. } else { self.phase };
                #[cfg(feature = "visual-fixtures")]
                let time = if self.snapshot_mode {
                    std::env::args()
                        .find_map(|arg| arg.strip_prefix("--preview-phase=")?.parse::<f32>().ok())
                        .unwrap_or(time)
                } else {
                    time
                };
                let area =
                    Rect::from_center_size(point, vec2(if wide { 610. } else { 404. }, 388.) * s);
                let response = u
                    .interact(
                        area.shrink2(vec2(44., 38.) * s),
                        u.id().with(("orbit", d.pid)),
                        if matches!(model, Product::Controller(_)) {
                            Sense::click_and_drag()
                        } else {
                            Sense::drag()
                        },
                    )
                    .on_hover_cursor(CursorIcon::Grab);
                if response.dragged() {
                    u.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
                let delta = response.drag_delta();
                let elapsed = u.input(|i| i.stable_dt.min(0.1));
                camera.orbit = u.data_mut(|data| {
                    let orbit = data.get_temp_mut_or_default::<Orbit>(response.id);
                    if response.dragged() {
                        orbit.drag(delta / (130. * s));
                    } else if self.reduced {
                        *orbit = Orbit::default();
                    } else {
                        orbit.relax(elapsed);
                    }
                    *orbit
                });
                if !response.dragged() && camera.orbit != Orbit::default() {
                    u.ctx().request_repaint();
                }
                let orbit = (0.47 * time).sin() * if wide { 0.055 } else { 0.15 };
                if model.upright() {
                    camera.yaw += orbit;
                } else {
                    camera.rotation[2] += orbit;
                }
                camera.rotation[1] += (0.6 * time).sin() * 0.06;
                #[cfg(feature = "visual-fixtures")]
                if self.snapshot_mode && std::env::args().any(|a| a == "--controller-edge") {
                    camera.rotation = [0., -1.19, 0.];
                }
                #[cfg(feature = "visual-fixtures")]
                if self.snapshot_mode && std::env::args().any(|a| a == "--controller-side") {
                    camera.rotation = [0., 0., 1.38];
                }
                #[cfg(feature = "visual-fixtures")]
                if self.snapshot_mode && std::env::args().any(|a| a == "--controller-buttons") {
                    camera.rotation = [0.12, 0.48, -1.2];
                }
                camera.lift = (time * 1.38).sin() * 5. * s;
                let emphasis = if let Product::Controller(style) = model {
                    self.controller_map(
                        u,
                        layout,
                        style,
                        &mut camera,
                        &response,
                        draft.controller.as_deref_mut(),
                    )
                    .map_or((0, 0.), |(key, amount)| (key as u8, amount * 1.65))
                } else {
                    camera.fit_wide(model);
                    camera.zoom *= s;
                    (0, 0.)
                };
                let pos = point + vec2(0., camera.lift);
                glow(p, pos, 231. * s, 205. * s, ICE.gamma_multiply(0.14));
                glow(p, floor, 171. * s, 21. * s, ACC.gamma_multiply(0.15));
                crate::graphics::sparkles::draw(p, floor, s, self.phase);
                renderer.draw(
                    p,
                    area,
                    Preview {
                        model,
                        still: false,
                        view: camera,
                        phase: time,
                        indicator: draft
                            .controller
                            .as_deref()
                            .and_then(|e| e.indicator(if self.reduced { 0.25 } else { time })),
                        emphasis,
                    },
                );
                return;
            }
            crate::graphics::sparkles::draw(p, layout.sparkle_line(d.kind), s, self.phase);
            let code = device_icon(d);
            if code != DOCK {
                device_glyph(
                    p,
                    point + vec2(0., 2. * s),
                    code,
                    bounds.height(),
                    C::from_black_alpha(100),
                );
            }
            device_glyph(p, point, code, bounds.height(), ACC);
        }
    }

    fn paint_stage(&self, u: &Ui, rect: Rect, draft: &mut Draft) {
        let ctx = u.ctx();
        let enabled = self.overlay.is_none();
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = u.interact(rect, u.id().with("paint"), sense);
        let pointer = if enabled && (response.hovered() || response.dragged()) {
            ctx.pointer_hover_pos()
        } else {
            None
        };
        let id = response.id.with("last stroke");
        let previous = ctx.data_mut(|data| data.remove_temp::<Pos2>(id));
        let mut path = Vec::new();
        if enabled
            && (response.is_pointer_button_down_on()
                || response.drag_stopped()
                || response.clicked())
        {
            if let Some(point) = previous {
                path.push(point);
            }
            ctx.input(|input| {
                for event in &input.events {
                    match event {
                        egui::Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            ..
                        } => {
                            if *pressed {
                                path.clear();
                            }
                            path.push(*pos);
                            if !pressed {
                                break;
                            }
                        }
                        egui::Event::PointerMoved(point) if !path.is_empty() => path.push(*point),
                        _ => {}
                    }
                }
                if path.is_empty()
                    && let Some(point) = input.pointer.interact_pos()
                {
                    path.push(point);
                }
            });
            if response.is_pointer_button_down_on()
                && let Some(point) = path.last()
            {
                ctx.data_mut(|data| data.insert_temp(id, *point));
            }
        }
        let (target, touched) = art::paint_keys(
            u.painter(),
            rect,
            &mut draft.keys,
            pointer,
            &path,
            draft.ink,
        );
        if touched {
            draft.edit(Change::Keys(draft.keys.clone()));
        }
        if let Some((key, name)) = target {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
            if !touched {
                response.on_hover_text(format!("{name}   {}", hex(draft.keys[key])));
            }
        }
    }

    fn device_inspector(
        &mut self,
        u: &mut Ui,
        layout: &Layout,
        d: &Device,
        draft: &mut Draft,
        tabs: &[(Tab, &str)],
    ) {
        let r = layout.inspector;
        let s = layout.scale;
        let h = layout.height;
        let p = u.painter().clone();
        self.pane(&p, r, 32. * s);
        // The popup lives on a foreground layer. Keep it inside this frame's
        // animated inspector, with the controller tab strip still visible.
        self.choice_bounds = r.shrink2(vec2(0., 10. * h));
        if d.pid == gamepad::PID {
            self.choice_bounds.min.y = r.top() + 78. * h;
        }
        if tabs.len() == 1 {
            let x = layout.row(0.).left();
            let y = r.top() + 50. * h;
            glyph(
                &p,
                pos2(x + 11. * s, y),
                if tabs[0].0 == Tab::Light {
                    0xe706
                } else {
                    0xe9d9
                },
                20. * s,
                ACC,
            );
            title(&p, x + 34. * s, y, tabs[0].1, (23. * s).max(16.), WHITE);
        } else if tabs.len() > 1 {
            let nav = at(
                r.left() + r.width() * 0.05,
                r.top() + 21. * h,
                r.width() * 0.90,
                49. * h,
            );
            let radius = nav.height() * 0.5;
            p.rect_filled(nav, radius, C::from_black_alpha(48));
            border(&p, nav, radius, WHITE.gamma_multiply(0.12));
            let inner = nav.shrink(4. * s);
            let width = inner.width() / tabs.len() as f32;
            let target = tabs
                .iter()
                .position(|(tab, _)| *tab == self.tab)
                .unwrap_or(0);
            let offset = u.ctx().animate_value_with_time(
                u.id().with("tab_lens"),
                target as f32,
                u.style().animation_time,
            );
            self.lens(
                &p,
                at(
                    inner.left() + width * offset,
                    inner.top(),
                    width,
                    inner.height(),
                ),
            );
            for (index, &(tab, name)) in tabs.iter().enumerate() {
                let rect = at(
                    inner.left() + index as f32 * width,
                    inner.top(),
                    width,
                    inner.height(),
                );
                let (response, hover, down) = hit(u, rect, ("inspector tab", tab), name);
                let selected = anim(u, response.id.with("selected"), self.tab == tab);
                if selected.max(hover) > 0.001 {
                    p.rect_filled(
                        rect.shrink(down),
                        radius,
                        WHITE.gamma_multiply(0.07 * hover),
                    );
                }
                centered(
                    &p,
                    rect.center(),
                    name,
                    (15. * s).max(12.),
                    mix(MUTED, WHITE, selected.max(hover)),
                );
                if tab != self.tab && draft.staged.iter().any(|op| tab.contains(op)) {
                    p.circle_filled(rect.center_bottom() - vec2(0., 4. * s), 2. * s, ORANGE);
                }
                if response.clicked() {
                    self.tab = tab;
                    u.ctx().request_repaint();
                    return;
                }
            }
        }

        let mut contents = u.new_child(UiBuilder::new().id_salt(self.tab).max_rect(r));
        if let Some(editor) = draft.controller.as_mut() {
            self.controller_panel(&mut contents, layout, d, editor);
            return;
        }
        match self.tab {
            Tab::Customize if d.basilisk() => self.mouse_controls(&mut contents, layout, d, draft),
            Tab::Customize if d.blackwidow() => {
                self.keyboard_controls(&mut contents, layout, draft)
            }
            Tab::Mouse if !tabs.is_empty() => self.performance(&contents, layout, d, draft),
            Tab::Audio | Tab::Controls if d.seiren() => self.microphone(&contents, layout, draft),
            Tab::Light | Tab::Keys if !tabs.is_empty() => {
                self.lighting(&contents, layout, d, draft)
            }
            _ => {
                let y = r.top() + 132. * h;
                centered(&p, pos2(r.center().x, y), "Detected only", 22. * s, WHITE);
                paragraph(
                    &p,
                    r.left() + 28. * s,
                    y + 28. * s,
                    r.width() - 56. * s,
                    "No editable settings are available on this connection.",
                    MUTED,
                );
            }
        }
    }

    fn performance(&mut self, u: &Ui, layout: &Layout, d: &Device, draft: &mut Draft) {
        let value = draft.value();
        if let Some(maximum) = d.dpi_max {
            self.sensitivity(u, layout, d, draft, &value, maximum);
        }
        let s = layout.scale;
        let top = if d.basilisk() { 270. } else { 347. };
        if !d.rates.is_empty() {
            let row = layout.row(top);
            let text = value
                .rate
                .map(polling_label)
                .unwrap_or_else(|| "Choose rate".into());
            let response = settings_row(u, row, "Polling rate", "Polling rate", &text, 0xe9d9, s);
            if response.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Rate, d.clone(), response.id),
                    u.ctx(),
                );
            }
        }
        if d.idle {
            let text = value
                .idle
                .map(sleep_label)
                .unwrap_or_else(|| "Set timer".into());
            let row = layout.row(top + 64.);
            let response = settings_row(u, row, "Sleep timer", "Sleep after", &text, 0xe708, s);
            if response.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Sleep, d.clone(), response.id),
                    u.ctx(),
                );
            }
        }
        if d.basilisk() {
            let tracking_row = layout.row(top + 128.);
            let active = value.tracking_distance;
            let response = settings_row(
                u,
                tracking_row,
                "Surface calibration",
                "Tracking distance",
                active.map_or("Unavailable", TrackingDistance::label),
                0xe773,
                s,
            )
            .on_hover_text("How far you can lift the mouse before it stops tracking.");
            if response.clicked() && active.is_some() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Tracking, d.clone(), response.id),
                    u.ctx(),
                );
            }
            let mut row = layout.row(top + 192.);
            row.max.y = layout.inspector.bottom() - 12. * layout.height;
            let gap = (27. * s).max(22.);
            let y = row.center().y - gap * 0.5;
            let p = u.painter();
            divider(p, row);
            let font = (15. * s).max(12.);
            glyph(p, pos2(row.left() + 14. * s, y), 0xe945, 16. * s, MINT);
            title(p, row.left() + 33. * s, y, "Low power mode", font, WHITE);
            let suspended = d.pid == 0x00aa || value.rate.is_some_and(|hz| hz > 1000);
            let saved = draft.applied.iter().rev().find_map(|op| match op {
                Change::LowPowerThreshold(n) => Some(*n),
                _ => None,
            });
            let n = value.low_power_threshold.or(saved).unwrap_or(30);
            let mut text = if suspended {
                format!("{n}% · Inactive")
            } else {
                format!("Below {n}%")
            };
            if value.low_power_threshold.is_none() {
                text.push_str(if saved.is_some() {
                    " · Last set"
                } else {
                    " · Default"
                });
            }
            right(
                p,
                row.right(),
                y,
                &text,
                font,
                if suspended { MUTED } else { ICE },
            );
            let tip = "Battery level at which the mouse saves power. Applies while wireless at 1,000 Hz or below.";
            u.interact(row, u.id().with("low power info"), Sense::hover())
                .on_hover_text(tip);
            let key = "Low power battery threshold";
            let mut level = u16::from(n);
            let changed = slider(
                u,
                lighting_track(row, y + gap, s),
                key,
                &mut level,
                5..=100,
                5,
            );
            if let Some(response) = u.ctx().read_response(u.id().with(key)) {
                response.on_hover_text(tip);
            }
            if changed || (value.low_power_threshold.is_none() && clicked_slider(u, key)) {
                draft.edit(Change::LowPowerThreshold(level as u8));
            }
        }
    }

    fn sensitivity(
        &mut self,
        u: &Ui,
        layout: &Layout,
        d: &Device,
        draft: &mut Draft,
        value: &Reading,
        max: u16,
    ) {
        let r = layout.inspector;
        let s = layout.scale;
        let h = layout.height;
        let p = u.painter();
        let center = r.center().x;
        centered(
            p,
            pos2(center, r.top() + if d.basilisk() { 103. } else { 118. } * h),
            "Sensitivity",
            (18. * s).max(14.),
            WHITE,
        );
        let fallback = 800_u16.min(max);
        let (mut dpi, y_dpi) = value.dpi.unwrap_or((fallback, fallback));
        let display = match value.dpi {
            Some((x, y)) if x != y => format!("{x} × {y}"),
            Some((x, _)) => x.to_string(),
            None => "Set DPI".to_owned(),
        };
        let size = if value.dpi.is_some() && display.len() <= 5 {
            75.
        } else {
            46.
        };
        let ratio = if d.basilisk() { 0.76 } else { 1. };
        let readout = at(
            r.left() + r.width() * 0.10,
            r.top() + if d.basilisk() { 118. } else { 139. } * h,
            r.width() * 0.80,
            90. * h * ratio,
        );
        let (response, hover, down) = hit(u, readout, "edit dpi", "Edit sensitivity for both axes");
        if hover > 0.001 {
            p.rect_filled(
                readout.shrink(down),
                15. * s,
                WHITE.gamma_multiply(0.07 * hover),
            );
        }
        centered(
            p,
            readout.center(),
            &display,
            size * s * ratio - down,
            mix(WHITE, MINT, 0.55 * hover),
        );
        let unit = pos2(center, r.top() + if d.basilisk() { 199. } else { 244. } * h);
        let unit_size = (15. * s).max(12.);
        glow(p, unit, 42. * s, 20. * s, C::from_black_alpha(95));
        centered(
            p,
            unit + vec2(0., 1.),
            "DPI",
            unit_size,
            C::from_black_alpha(110),
        );
        centered(p, unit, "DPI", unit_size, WHITE);
        if response
            .on_hover_text("Set X and Y sensitivity precisely")
            .clicked()
        {
            self.entry = dpi.to_string();
            self.other = y_dpi.to_string();
            self.open(Overlay::Dpi(d.clone()), u.ctx());
        }

        let center_y = r.top() + if d.basilisk() { 237. } else { 299. } * h;
        let minus =
            Rect::from_center_size(pos2(r.left() + 39. * s, center_y), Vec2::splat(35. * s));
        let plus =
            Rect::from_center_size(pos2(r.right() - 39. * s, center_y), Vec2::splat(35. * s));
        let hi = if dpi <= 6400 { 6400.min(max) } else { max };
        let track = at(
            minus.right() + 5. * s,
            center_y - 18. * s,
            plus.left() - minus.right() - 10. * s,
            36. * s,
        );
        let name = "DPI, both axes";
        let changed = slider(u, track, name, &mut dpi, 100..=hi, 50);
        if changed || (value.dpi.is_none() && clicked_slider(u, name)) {
            draft.edit(Change::Dpi(dpi, dpi));
        }
        if dpi > 100 {
            if icon(u, minus, "Decrease sensitivity by 50 DPI", 0xe738) {
                let n = dpi.saturating_sub(50).max(100);
                draft.edit(Change::Dpi(n, n));
            }
        } else {
            glyph(
                p,
                minus.center(),
                0xe738,
                14. * s,
                MUTED.gamma_multiply(0.42),
            );
        }
        if dpi < max {
            if icon(u, plus, "Increase sensitivity by 50 DPI", 0xe710) {
                let n = dpi.saturating_add(50).min(max);
                draft.edit(Change::Dpi(n, n));
            }
        } else {
            glyph(
                p,
                plus.center(),
                0xe710,
                14. * s,
                MUTED.gamma_multiply(0.42),
            );
        }
    }

    fn lighting(&mut self, u: &Ui, layout: &Layout, d: &Device, draft: &mut Draft) {
        let r = layout.inspector;
        let s = layout.scale;
        let h = layout.height;
        let p = u.painter();
        let paint = self.tab == Tab::Keys;
        let (effect, color) = draft.light(d);
        let ink = if paint { draft.ink } else { color };
        let state = draft.value();
        let active = state.light.map(|(mode, _)| mode);
        let extra = paint
            || matches!(
                active,
                Some(e) if e.colored() || e == Effect::Wave || crate::hardware::wave::adjustable(d, e)
            );
        let power = !paint && crate::hardware::power_supported(d);
        let studio_height = if !paint && studio::supported(d) {
            if state.studio.is_some() { 187. } else { 50. }
        } else {
            0.
        };
        let mut controls = Layout {
            inspector: r,
            ..*layout
        };
        if studio_height > 0. {
            let top = layout.row(94.);
            let row = at(top.left(), top.top(), top.width(), studio_height * h);
            controls.inspector.min.y = (r.top() + row.height()).min(r.bottom() - 180. * h);
            if let Some(scene) = &state.studio {
                let body = row.shrink2(vec2(6. * s, 0.));
                title(
                    p,
                    body.left(),
                    row.top() + 17. * h,
                    "ACTIVE STUDIO SCENE",
                    (12. * s).max(10.),
                    MINT,
                );
                let size = (23. * s).max(17.);
                let scene_name = shortened(p, &scene.name, body.width(), bold(size));
                title(
                    p,
                    body.left(),
                    row.top() + 46. * h,
                    &scene_name,
                    size,
                    WHITE,
                );
                studio::device_summary(
                    p,
                    at(body.left(), row.top() + 63. * h, body.width(), 66. * h),
                    d,
                    scene,
                    s,
                );
                if action(
                    u,
                    at(body.left(), row.top() + 136. * h, body.width(), 39. * h),
                    "Edit in Studio",
                    true,
                    true,
                ) {
                    self.edit_in_studio(d, draft, u.ctx());
                }
            } else if settings_row(
                u,
                row,
                "Lighting Studio",
                "Lighting Studio",
                "Edit zones",
                0xe790,
                s,
            )
            .clicked()
            {
                self.edit_in_studio(d, draft, u.ctx());
            }
        }
        let [first, brightness, mut last, power_row] = controls.light_rows(
            paint || !d.effects.is_empty(),
            d.brightness,
            extra,
            power,
            !paint
                && active.is_some_and(|e| e.colored() && crate::hardware::wave::adjustable(d, e)),
        );
        let gap = (27. * s).max(22.);

        if power {
            let settings = self
                .prefs
                .lighting_power
                .get(&d.key)
                .copied()
                .unwrap_or_default();
            let value = match &draft.power_status {
                service::PowerStatus::Blank => "Lighting off".into(),
                service::PowerStatus::Error(_) => "Check settings".into(),
                service::PowerStatus::On => match (settings.display, settings.idle) {
                    (true, true) => format!("Display or {} min", settings.minutes()),
                    (true, false) => "With display".into(),
                    (false, true) => format!("{} min idle", settings.minutes()),
                    (false, false) => "Never".into(),
                },
            };
            if settings_row(
                u,
                power_row,
                "Switch off lighting",
                "Switch off lighting",
                &value,
                0xe7e8,
                s,
            )
            .clicked()
            {
                self.open_lighting_power(d, u.ctx());
            }
        }

        if paint {
            centered(
                p,
                pos2(r.center().x, first.center().y - 26. * h),
                "Drag across keys to paint",
                (16. * s).max(12.),
                WHITE,
            );
            let gap = 10. * s;
            let width = (first.width() - gap) * 0.5;
            let fill = at(first.left(), first.center().y - 3. * h, width, 40. * h);
            if action(u, fill, "Fill all", false, true) {
                draft.keys.fill(draft.ink);
                draft.edit(Change::Keys(draft.keys.clone()));
            }
            if action(
                u,
                fill.translate(vec2(width + gap, 0.)),
                "Clear all",
                false,
                true,
            ) {
                draft.keys.fill([0; 3]);
                draft.edit(Change::Keys(draft.keys.clone()));
            }
        } else if !d.effects.is_empty() {
            let display = if matches!(draft.latest("Lighting"), Some(Change::Keys(_))) {
                "Painted keys"
            } else if let Some((effect, _)) = draft.value().light {
                effect_name(effect)
            } else {
                "Choose effect"
            };
            let caption = if studio_height > 0. {
                "Quick effect"
            } else {
                "Effect"
            };
            let response = settings_row(u, first, "Lighting effect", caption, display, 0xe790, s)
                .on_hover_text("Changing this device keeps saved scenes intact.");
            if response.clicked() {
                self.open(
                    Overlay::Choices(ChoiceMenu::Effects, d.clone(), response.id),
                    u.ctx(),
                );
            }
            let hint = match active {
                Some(Effect::Ambient) => "Samples primary display colors",
                Some(Effect::Ripple) if d.blackwidow() => "Follows Windows key presses",
                Some(Effect::Ripple) => "Follows mouse clicks",
                _ => "",
            };
            if !hint.is_empty() && first.height() >= 60. {
                right(
                    p,
                    first.right() - 34. * s,
                    first.center().y + (20. * s).max(17.),
                    hint,
                    12.,
                    MUTED,
                );
            }
        }

        if d.brightness {
            divider(p, brightness);
            let current = state.brightness;
            let saved = draft
                .applied
                .iter()
                .rev()
                .find_map(|op| match op {
                    Change::Brightness(n) => Some(*n),
                    _ => None,
                })
                .or_else(|| self.prefs.lighting_levels.get(&d.key).copied());
            let mut level = percent(current.or(saved).unwrap_or(255));
            let value = match (current, saved) {
                (Some(_), _) => format!("{level}%"),
                (None, Some(_)) => format!("{level}% · Last set"),
                (None, None) => format!("{level}% · Default"),
            };
            let y = brightness.center().y - gap * 0.5;
            glyph(
                p,
                pos2(brightness.left() + 14. * s, y),
                0xe706,
                16. * s,
                MINT,
            );
            title(
                p,
                brightness.left() + 33. * s,
                y,
                "Brightness",
                (15. * s).max(12.),
                WHITE,
            );
            right(
                p,
                brightness.right(),
                y,
                &value,
                (15. * s).max(12.),
                if current.is_some() { ICE } else { MUTED },
            );
            let bar = lighting_track(brightness, y + gap, s);
            let name = "Brightness";
            let changed = slider(u, bar, name, &mut level, 0..=100, 1);
            if changed || (current.is_none() && clicked_slider(u, name)) {
                draft.edit(Change::Brightness(((level * 255 + 50) / 100) as u8));
            }
        }

        let timed = crate::hardware::wave::supported(d);
        if !paint && active == Some(Effect::Wave) && d.seiren() && !timed {
            let row = last;
            divider(p, row);
            let y = row.center().y;
            let font = (15. * s).max(12.);
            glyph(p, pos2(row.left() + 14. * s, y), 0xe9d9, 16. * s, ICE);
            title(p, row.left() + 33. * s, y, "Wave speed", font, WHITE);
            right(p, row.right(), y, "Device-controlled", font, ICE);
            u.interact(row, u.id().with("Seiren pace"), Sense::hover())
                .on_hover_text(
                    "The Seiren runs its own Wave animation and does not report a speed.",
                );
        }
        if !paint && active == Some(Effect::Wave) && (d.wave_speed() || timed) {
            let row = last;
            divider(p, row);
            let delay = if timed {
                Some(wave_delay(state.timed_wave.unwrap_or(WAVE_DEFAULT)))
            } else {
                state.wave_delay
            };
            let percent = if timed {
                u16::from(state.timed_wave.unwrap_or(WAVE_DEFAULT))
            } else {
                delay.map(wave_percent).unwrap_or(u16::from(WAVE_DEFAULT))
            };
            let mut rate = percent.clamp(u16::from(WAVE_MIN), 100);
            let legend = (31. * s).max(27.);
            let y = row.center().y - (gap + legend) * 0.5;
            let font = (15. * s).max(12.);
            glyph(p, pos2(row.left() + 14. * s, y), 0xe9d9, 16. * s, ICE);
            title(p, row.left() + 33. * s, y, "Wave speed", font, WHITE);
            let text = if percent != rate {
                "Custom".into()
            } else {
                format!("{percent}%")
            };
            right(p, row.right(), y, &text, font, ICE);
            let bar = lighting_track(row, y + gap, s);
            if wave_slider(u, bar, &mut rate, delay, s, legend) {
                draft.edit(if timed {
                    Change::TimedWave(rate as u8)
                } else {
                    Change::RainbowWave(rate as u8)
                });
            }
        }

        if !paint && let Some(e) = active.filter(|e| crate::hardware::wave::adjustable(d, *e)) {
            // Colored effects share the extra space with their palette.
            let mut speed_row = last;
            if e.colored() {
                let middle = last.top() + last.height() * 0.44;
                speed_row.max.y = middle;
                last.min.y = middle;
            }
            divider(p, speed_row);
            let y = speed_row.center().y - 18. * s;
            let mut rate = u16::from(state.effect_speed.unwrap_or(e.default_speed()));
            title(
                p,
                speed_row.left(),
                y,
                "Effect speed",
                (15. * s).max(12.),
                WHITE,
            );
            right(
                p,
                speed_row.right(),
                y,
                &format!("{rate}%"),
                (15. * s).max(12.),
                ICE,
            );
            let bar = lighting_track(speed_row, y + 18. * s, s);
            centered(
                p,
                pos2(bar.center().x, bar.center().y + 22. * s),
                "Default",
                (12. * s).max(10.),
                MUTED,
            );
            if scaled_slider(
                u,
                bar,
                "Effect speed",
                &mut rate,
                20..=100,
                5,
                Some(e.default_speed().into()),
            ) {
                let rgb = state.light.unwrap().1;
                draft.edit(if rate == u16::from(e.default_speed()) {
                    Change::Light(e, rgb)
                } else {
                    Change::PacedEffect(e, rgb, rate as u8)
                });
            }
        }
        if paint || active.is_some_and(Effect::colored) {
            let palette = last;
            divider(p, palette);
            let label = if paint {
                "Brush color"
            } else if effect == Effect::Breathing {
                "Breathing color"
            } else if effect == Effect::Reactive {
                "Flash color"
            } else if effect == Effect::Starlight {
                "Star color"
            } else if matches!(effect, Effect::Ripple | Effect::Radiate) {
                "Ring color"
            } else {
                "Solid color"
            };
            title(
                p,
                palette.left(),
                palette.center().y - 20. * h,
                label,
                (15. * s).max(12.),
                WHITE,
            );
            let custom = at(
                palette.right() - 90. * s,
                palette.center().y - 34.5 * h,
                90. * s,
                29. * h,
            );
            if action(u, custom, "Custom", false, true) {
                self.custom = ink;
                self.entry = hex(ink);
                self.open(Overlay::Color(d.clone()), u.ctx());
            }
            let spacing = ((palette.width() - 30. * s) / 7.).min(44. * s);
            let start = palette.center().x - 3. * spacing;
            for (index, color) in INKS.into_iter().enumerate() {
                let position = pos2(start + index as f32 * spacing, palette.center().y + 20. * h);
                if swatch(
                    u,
                    position,
                    color,
                    ink == color && (paint || effect.colored()),
                ) {
                    choose_ink(draft, paint, effect, color);
                }
            }
        }
    }

    fn device_footer(
        &mut self,
        u: &Ui,
        layout: &Layout,
        d: &Device,
        draft: &mut Draft,
        popup_open: bool,
    ) {
        let r = layout.inspector;
        let y = r.bottom() + 8. * layout.height;
        let s = layout.scale;
        if !draft.staged.is_empty()
            && !self.writing
            && self.overlay.is_none()
            && !popup_open
            && !u.memory(|m| m.any_popup_open())
            && u.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            draft.staged.clear();
            draft.result = None;
            draft.keys = if let Some(Change::Keys(keys)) = draft.latest("Lighting") {
                keys.clone()
            } else {
                vec![draft.ink; 132]
            };
        }
        let pending = draft.staged.iter().any(|op| self.tab.contains(op));
        let pair_width = (r.width() - 12. * s) * 0.5;
        let shared =
            self.tab == Tab::Light && !d.effects.is_empty() && draft.value().studio.is_none();
        if let Some((_, false)) = draft.result.as_ref()
            && let Some(start) = draft.result_since
        {
            let duration = std::time::Duration::from_secs(5);
            if start.elapsed() >= duration {
                draft.result = None;
            } else {
                u.ctx()
                    .request_repaint_after(duration.saturating_sub(start.elapsed()));
            }
        }
        let apply_width = if shared {
            pair_width
        } else {
            (136. * s).max(109.)
        };
        let apply = at(r.right() - apply_width, y, apply_width, (39. * s).max(31.));
        let applying = self.applying.contains(&d.key);
        let paused = draft.lighting_paused && self.tab == Tab::Light;
        if applying || draft.result.is_some() || (paused && !pending) {
            let band = at(r.left(), y, r.width(), (39. * s).max(31.));

            let mut status = if paused && !applying && draft.result.is_none() {
                band
            } else {
                apply
            };
            if !applying && draft.result.as_ref().is_some_and(|(_, warn)| *warn) {
                let close = at(band.right() - 33., y, 30., band.height());
                let width = u
                    .painter()
                    .layout_no_wrap(
                        "Change unconfirmed".into(),
                        FontId::proportional(13.),
                        WHITE,
                    )
                    .size()
                    .x
                    + (24. * s).max(22.)
                    + 5.;
                status.max.x = close.left();
                status.min.x = (close.left() - width).max(band.left());
                if icon(u, close, "Dismiss notification", 0xe711) {
                    draft.result = None;
                }
            }
            if self.applying.contains(&d.key) {
                receipt::progress(u, status, s, self.reduced);
            } else if paused && draft.result.is_none() {
                receipt::paused(u, status, s);
            } else if let Some((message, warn)) = &draft.result
                && receipt::result(u, status, s, message, *warn)
            {
                self.open(
                    Overlay::Receipt(receipt::Details {
                        device: name(d).into(),
                        message: message.clone(),
                        warn: *warn,
                        anchor: status,
                    }),
                    u.ctx(),
                );
            }
            return;
        }
        // Being able to share the current effect is not a pending edit. Once
        // the checkmark expires, only offer a retry for write-only lighting.
        let repeat = if !pending && shared {
            lighting::unverified_effect(d, draft)
        } else {
            None
        };
        if !pending && repeat.is_none() {
            return;
        }
        if shared {
            let change = lighting::source_change(d, draft);
            let button = at(r.left(), y, pair_width, (39. * s).max(31.));
            if change.is_none() && !self.busy {
                u.interact(button, u.id().with("unavailable batch"), Sense::hover())
                    .on_hover_text("Choose an effect and, for Rainbow Wave, a speed to share.");
            }
            if action(
                u,
                button,
                "Apply to all",
                false,
                !self.busy && change.is_some(),
            ) && let Some(op) = change
            {
                self.open_lighting_batch(d, op, u.ctx());
            }
        }
        if action(u, apply, "Apply changes", true, !self.busy) {
            if let Some(op) = repeat {
                draft.edit(op);
            }
            let edits = draft
                .staged
                .iter()
                .filter(|op| self.tab.contains(op))
                .cloned()
                .collect();
            self.send(Job::Write(vec![(d.clone(), edits)]));
        }
    }
}

pub(super) fn choose_ink(draft: &mut Draft, keys: bool, effect: Effect, color: [u8; 3]) {
    draft.ink = color;
    if !keys {
        let effect = if effect.colored() {
            effect
        } else {
            Effect::Static
        };
        let speed = draft.value().effect_speed;
        draft.edit(speed.map_or(Change::Light(effect, color), |n| {
            Change::PacedEffect(effect, color, n)
        }));
    }
}

impl Tab {
    pub(super) fn contains(self, change: &Change) -> bool {
        match change {
            Change::Dpi(..)
            | Change::Idle(_)
            | Change::Rate(_)
            | Change::TrackingDistance(_)
            | Change::LowPowerThreshold(_) => self == Self::Mouse,
            Change::Audio(_) | Change::Mic(_) => matches!(self, Self::Audio | Self::Controls),
            Change::Keys(_) => self == Self::Keys,
            Change::Brightness(_) => matches!(self, Self::Light | Self::Keys),
            Change::Studio(_)
            | Change::PacedEffect(..)
            | Change::TimedWave(_)
            | Change::Light(..)
            | Change::RainbowWave(_) => self == Self::Light,
            _ => self == Self::Customize,
        }
    }
}

fn available_tabs(d: &Device) -> Vec<(Tab, &'static str)> {
    if d.pid == gamepad::PID {
        return vec![
            (Tab::Mouse, "Performance"),
            (Tab::Customize, "Customize"),
            (Tab::Light, "Lighting"),
        ];
    }
    let mut tabs = Vec::with_capacity(3);
    if d.seiren() {
        tabs.push((Tab::Audio, "Audio"));
        tabs.push((Tab::Controls, "Controls"));
    }
    if d.dpi_max.is_some() || !d.rates.is_empty() || d.idle {
        tabs.push((Tab::Mouse, "Performance"));
    }
    if d.basilisk() || d.blackwidow() {
        tabs.push((Tab::Customize, "Customize"));
    }
    if !d.effects.is_empty() || d.brightness {
        tabs.push((Tab::Light, "Lighting"));
    }
    if d.pid == 0x0228 && !d.effects.is_empty() {
        tabs.push((Tab::Keys, "Key painter"));
    }
    tabs
}

fn centered(p: &Painter, point: Pos2, text: &str, size: f32, color: C) {
    p.text(point, Align2::CENTER_CENTER, text, bold(size), color);
}

fn battery_symbol(p: &Painter, left: Pos2, s: f32, level: u8, color: C) {
    let cell = at(left.x, left.y - 6. * s, 23. * s, 12. * s);
    p.rect_stroke(
        cell,
        3.5 * s,
        Stroke::new(1.6 * s, color),
        StrokeKind::Inside,
    );
    p.rect_filled(
        at(cell.right() + s, left.y - 2.5 * s, 2.2 * s, 5. * s),
        1.2 * s,
        color,
    );
    if level > 0 {
        let mut fill = cell.shrink(3. * s);
        fill.max.x = fill.min.x + (fill.width() * level.min(100) as f32 * 0.01).max(s);
        p.rect_filled(fill, 1.2 * s, color);
    }
}

fn divider(p: &Painter, r: Rect) {
    p.hline(
        r.x_range(),
        r.top(),
        Stroke::new(1.0_f32, c(0xccecdf).gamma_multiply(0.17)),
    );
}

fn settings_row(
    u: &Ui,
    r: Rect,
    key: &str,
    label_text: &str,
    value: &str,
    symbol: u32,
    scale: f32,
) -> Response {
    let (response, hover, down) = hit(u, r, key, label_text);
    let p = u.painter();
    divider(p, r);
    if hover > 0.001 {
        p.rect_filled(
            r.shrink(down + 3.),
            10. * scale,
            C::from_white_alpha((20. * hover) as u8),
        );
    }
    let size = (15. * scale).max(12.);
    let mid = r.center().y;
    glyph(
        p,
        pos2(r.left() + 14. * scale, mid),
        symbol,
        16. * scale,
        mix(WHITE, ACC, hover * 0.48),
    );
    title(p, r.left() + 33. * scale, mid, label_text, size, WHITE);
    let value = shortened(p, value, r.width() * 0.48, bold(size));
    right(p, r.right() - 34. * scale, mid, &value, size, ICE);
    glyph(
        p,
        pos2(r.right() - 15. * scale, mid),
        0xe70d,
        12. * scale,
        mix(MUTED, WHITE, hover),
    );
    response
}

fn clicked_slider(u: &Ui, name: &str) -> bool {
    u.ctx()
        .read_response(u.id().with(name))
        .is_some_and(|response| response.clicked())
}

pub(super) fn grouped_number(number: u16) -> String {
    if number >= 1000 {
        format!("{},{:03}", number / 1000, number % 1000)
    } else {
        number.to_string()
    }
}

pub(super) fn polling_label(hertz: u16) -> String {
    format!("{} Hz", grouped_number(hertz))
}

pub(super) fn sleep_label(seconds: u16) -> String {
    match seconds {
        60 => "1 minute".into(),
        n if n % 60 == 0 => format!("{} minutes", n / 60),
        n => format!("{n} seconds"),
    }
}

#[test]
fn symbol_clears_status_and_controls_across_aspect_ratios() {
    for width in [864., 1220., 1500.] {
        for height in [532., 694., 965.] {
            let layout = Layout::new(at(0., 0., width, height), 7);
            let visible = layout.symbol_bounds();
            assert!(visible.left() > layout.rail.right());
            assert!(visible.right() < layout.inspector.left());
            assert!(layout.lamp().top() >= layout.center_at(94.).y + 20.);
            let strip_y = layout.lamp().top() + layout.lamp().height() * (10. / 195.);
            let mouse_top = layout.center_at(157.5).y;
            let keyboard_top = layout.center_at(181.).y - (39. * layout.scale).max(30.) / 2.;
            assert!(mouse_top.min(keyboard_top) - strip_y >= 16.);
            assert!(visible.top() > layout.lamp().top() + 20. * layout.scale);
            assert!(layout.sparkle_line(Kind::Mouse).y > visible.bottom());
            let selector = layout.preview_selector();
            let sparkles_end = layout.center_at(318.).y + (172. + 103.) * layout.scale;
            assert!(selector.top() > sparkles_end);
            assert!(selector.bottom() < height);
            assert!(selector.left() > layout.rail.right());
            assert!(selector.right() < layout.inspector.left());
            assert!(
                (layout.lamp().width() * 0.8 - crate::graphics::sparkles::WIDTH * layout.scale)
                    .abs()
                    < 0.01
            );
            assert!(visible.bottom() < (layout.inspector.bottom() + 8. * layout.height));
        }
    }
}

fn lighting_track(row: Rect, y: f32, s: f32) -> Rect {
    // The thumb overhangs the track by 14 points on either end.
    Rect::from_center_size(
        pos2(row.center().x, y),
        vec2(row.width() + 28., (32. * s).max(24.)),
    )
}

#[test]
fn light_controls_use_full_rows_and_align_tracks_with_dividers() {
    for (w, h) in [(864., 532.), (1220., 694.), (1500., 965.)] {
        for more in [true, false] {
            let mut layout = Layout::new(at(0., 0., w, h), 7);
            layout.inspector.max.y =
                layout.inspector.top() + (if more { 442. } else { 305. }) * layout.height;
            let [effect, level, speed, power] = layout.light_rows(true, true, more, true, false);
            assert_eq!(effect.bottom(), level.top());
            assert_eq!(level.bottom(), speed.top());
            assert_eq!(speed.bottom(), power.top());
            let bar = lighting_track(level, level.center().y, layout.scale);
            assert!((bar.left() + 14. - effect.left()).abs() < 0.01);
            assert!((bar.right() - 14. - effect.right()).abs() < 0.01);
            assert!(layout.inspector.contains_rect(bar));
        }
    }
}

#[test]
fn lighting_does_not_apply_input_or_performance_edits() {
    let input = Change::Keyboard(Default::default());
    assert!(Tab::Customize.contains(&input));
    assert!(!Tab::Light.contains(&input));
    assert!(!Tab::Light.contains(&Change::LowPowerThreshold(25)));
    assert!(!Tab::Mouse.contains(&Change::SmartReel(true)));
}

fn wave_slider(u: &Ui, bar: Rect, rate: &mut u16, delay: Option<u8>, s: f32, legend: f32) -> bool {
    let p = u.painter();
    let row = bar.shrink2(vec2(14., 0.));
    let mut changed = false;
    let key = "Rainbow Wave speed";
    let min = if *rate < 25 { u16::from(WAVE_MIN) } else { 25 };
    if scaled_slider(
        u,
        bar,
        key,
        rate,
        // Keep a previously saved 20% accessible.
        min..=100,
        5,
        Some(WAVE_DEFAULT.into()),
    ) || (clicked_slider(u, key) && delay != Some(wave_delay(*rate as u8)))
    {
        changed = true;
    }
    let y = bar.center().y + legend;
    let font = (14. * s).max(12.);
    label(p, row.left(), y, "Slower", font, MUTED);
    right(p, row.right(), y, "Faster", font, MUTED);
    let pt = pos2(row.center().x, y);
    let ink = if *rate == u16::from(WAVE_DEFAULT) {
        ACC
    } else {
        MUTED
    };
    centered(p, pt, "Default", font, ink);
    changed
}

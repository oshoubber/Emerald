use super::*;

pub(super) enum Target {
    Profile(Option<String>, String),
    Scene,
}

// Writes are serialized. Keep the result with its initiating card even
// when the user changes pages or the device list reorders.
pub(super) struct Batch {
    pub target: Target,
    pub issues: Vec<String>,
    started: std::time::Instant,
    finished: Option<std::time::Instant>,
}

impl Batch {
    pub fn new(target: Target, issues: Vec<String>) -> Self {
        Self {
            target,
            issues,
            started: std::time::Instant::now(),
            finished: None,
        }
    }

    pub fn running(&self) -> bool {
        self.finished.is_none()
    }

    pub fn finish(&mut self, missing: usize) {
        if self.running() {
            if missing != 0 {
                self.issues
                    .push(format!("Missing device replies · {missing}"));
            }
            self.finished = Some(std::time::Instant::now());
        }
    }

    pub fn visible(&self, ctx: &Context) -> bool {
        let Some(end) = self.finished else {
            return true;
        };
        let seconds = if self.issues.is_empty() { 2 } else { 10 };
        if let Some(wait) = Duration::from_secs(seconds).checked_sub(end.elapsed()) {
            ctx.request_repaint_after(wait);
            true
        } else {
            false
        }
    }

    pub fn matches(&self, profile: &Preset) -> bool {
        matches!(&self.target, Target::Profile(key, name)
            if key.as_deref() == profile.device() && name == &profile.name)
    }

    pub fn show(&self, u: &Ui, r: Rect, reduced: bool) -> Option<Overlay> {
        // A local write can finish between UI paints. Keep the spinner
        // legible for a beat without delaying the write or an error.
        if self.running()
            || (!reduced
                && self.issues.is_empty()
                && self.started.elapsed() < Duration::from_millis(240))
        {
            progress(u, r, 1.28, reduced);
        } else if self.issues.is_empty() {
            u.interact(r, u.id().with("applied"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Applied"));
            glyph(u.painter(), r.center(), 0xe73e, 19., JADE);
        } else {
            let (res, hover, _) = hit(u, r, "apply issue", "Some changes could not be confirmed");
            let color = mix(c(0xe8c86b), WHITE, 0.24 * hover);
            glyph(u.painter(), r.center() - vec2(31., 0.), 0xe7ba, 15., color);
            title(
                u.painter(),
                r.center().x - 17.,
                r.center().y,
                "Details",
                13.,
                color,
            );
            if res.clicked() {
                let device = match &self.target {
                    Target::Profile(_, name) => name.clone(),
                    Target::Scene => "Lighting Studio".into(),
                };
                return Some(Overlay::Receipt(Details {
                    device,
                    message: self.issues.join("\n"),
                    warn: true,
                    anchor: r,
                }));
            }
        }
        None
    }
}

fn face(warn: bool) -> (C, u32) {
    if warn {
        (ERROR_RED, 0xea39)
    } else {
        (JADE, 0xe73e)
    }
}

// Progress and results share an icon slot and baseline even when the button disappears.
fn inline(u: &Ui, r: Rect, s: f32, text: &str, color: C) -> Pos2 {
    let slot = (24. * s).max(22.);
    let p = u.painter();
    let text = shortened(p, text, r.width() - slot - 3., FontId::proportional(13.));
    label(p, r.left() + slot, r.center().y, &text, 13., color);
    r.left_center() + vec2(slot * 0.42, 0.)
}

pub(super) fn paused(u: &Ui, r: Rect, s: f32) {
    let text = "Lighting paused · Waiting for mouse";
    u.interact(r, u.id().with("paused"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    let center = inline(u, r, s, text, MUTED);
    glyph(u.painter(), center, 0xe769, (14. * s).max(12.), MUTED);
}

pub(super) fn progress(u: &Ui, r: Rect, s: f32, reduced: bool) {
    let text = "Applying and checking…";
    u.interact(r, u.id().with("progress"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    let center = r.center();
    let radius = (6. * s).max(5.);
    let angle = if reduced {
        0.
    } else {
        u.ctx().request_repaint();
        u.input(|i| (i.time % 1.) as f32 * std::f32::consts::TAU)
    };
    let p = u.painter();
    p.circle_stroke(
        center,
        radius,
        Stroke::new(1.6f32, ACC.gamma_multiply(0.22)),
    );
    let arc = (0..=24)
        .map(|i| center + Vec2::angled(angle + i as f32 * 0.15) * radius)
        .collect();
    p.add(Shape::line(arc, Stroke::new(1.6f32, ACC)));
}

pub(super) fn result(u: &Ui, r: Rect, s: f32, message: &str, warn: bool) -> bool {
    let text = if warn {
        if message
            .lines()
            .any(|line| line.starts_with("Key still held ·"))
        {
            "Key still held"
        } else if message.contains(" · Stop scrolling and release ") {
            "Stop scrolling"
        } else if message.contains(" · Release the mouse button and release ") {
            "Release the button"
        } else if message.starts_with("Lighting stopped ·") {
            "Lighting stopped"
        } else {
            "Change unconfirmed"
        }
    } else if message.contains('\n') {
        "Changes confirmed"
    } else {
        message
    };
    let (response, hover, _) = hit(u, r, "receipt", &format!("{text}. Show details"));
    let stopped = message.starts_with("Lighting stopped ·");
    let (ink, symbol) = if warn && !stopped {
        (c(0xe8c86b), 0xe7ba)
    } else {
        face(warn)
    };
    let color = mix(ink, WHITE, hover * 0.18);
    let center = if warn {
        inline(u, r, s, text, color)
    } else {
        r.center()
    };
    glyph(u.painter(), center, symbol, (14. * s).max(12.), color);
    response.clicked()
}

#[derive(Clone)]
pub(super) struct Details {
    pub device: String,
    pub message: String,
    pub warn: bool,
    pub anchor: Rect,
}

struct Row {
    text: std::sync::Arc<Galley>,
    warn: bool,
}

const HEADER: f32 = 49.;
const BOTTOM: f32 = 16.;
const GAP: f32 = 14.;

impl Details {
    fn rows(&self, ctx: &Context, width: f32) -> Vec<Row> {
        self.message
            .lines()
            .map(|line| {
                let (field, detail) = line.split_once(" · ").unwrap_or(("", line));
                // A batch can contain successful fields alongside failed ones.
                let warn = self.warn
                    && !(line.ends_with(" · confirmed by device")
                        || line.ends_with(" · Streaming from Emerald")
                        || line.ends_with(" · Onboard Wave acknowledged")
                        || line == "Software keyboard settings saved");
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = width - 82.;
                if !field.is_empty() {
                    job.append(field, 0., TextFormat::simple(bold(14.), WHITE));
                    job.append("\n", 0., TextFormat::simple(bold(14.), WHITE));
                }
                let detail = match detail {
                    "confirmed by device" => "Confirmed by device",
                    "sent, unverified" => "Sent. The device couldn’t confirm the change.",
                    "readback differs" => "The device reported a different value.",
                    other => other,
                };
                job.append(
                    detail,
                    0.,
                    TextFormat::simple(FontId::proportional(14.), face(warn).0),
                );
                Row {
                    text: ctx.fonts(|f| f.layout_job(job)),
                    warn,
                }
            })
            .collect()
    }

    pub fn bounds(&self, ctx: &Context) -> Rect {
        let screen = ctx.screen_rect().shrink(12.);
        let width = self.anchor.width().clamp(304., 376.).min(screen.width());
        let rows = self.rows(ctx, width);
        let h = HEADER
            + BOTTOM
            + rows.iter().map(|row| row.text.size().y.ceil()).sum::<f32>()
            + GAP * rows.len().saturating_sub(1) as f32;
        let height = h.min(348.).min(screen.height());
        at(
            self.anchor
                .left()
                .clamp(screen.left(), (screen.right() - width).max(screen.left())),
            (self.anchor.top() - height - 8.)
                .clamp(screen.top(), (screen.bottom() - height).max(screen.top())),
            width,
            height,
        )
    }

    pub fn show(&self, u: &mut Ui, r: Rect) -> bool {
        let p = u.painter();
        title(
            p,
            r.left() + 18.,
            r.top() + 22.,
            &shortened(p, &self.device, r.width() - 70., bold(15.)),
            15.,
            WHITE,
        );
        p.hline(
            r.left() + 17. ..=r.right() - 17.,
            r.top() + 39.,
            Stroke::new(1.0f32, WHITE.gamma_multiply(0.12)),
        );
        let dismiss = icon(
            u,
            at(r.right() - 40., r.top() + 6., 32., 32.),
            "Dismiss",
            0xe8bb,
        );
        let body = at(
            r.left() + 18.,
            r.top() + HEADER,
            r.width() - 32.,
            r.height() - HEADER - BOTTOM,
        );
        let mut child = u.new_child(
            UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(Align::Min)),
        );
        let rows = self.rows(u.ctx(), r.width());
        ScrollArea::vertical()
            .id_salt((&self.device, &self.message))
            .max_height(body.height())
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .show(&mut child, |u| {
                u.spacing_mut().item_spacing.y = GAP;
                for row in rows {
                    let (ink, symbol) = face(row.warn);
                    let (rect, response) = u.allocate_exact_size(
                        vec2(u.available_width(), row.text.size().y.ceil()),
                        Sense::hover(),
                    );
                    response.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Label, true, row.text.text())
                    });
                    glyph(u.painter(), rect.min + vec2(8., 10.), symbol, 14., ink);
                    u.painter().galley(rect.min + vec2(26., 0.), row.text, ink);
                }
            });
        dismiss
    }
}

#[test]
fn inline_feedback_is_bound_to_its_card_and_finishes_only_once() {
    let mut profile = Preset {
        name: "Default".into(),
        ..Default::default()
    };
    profile.assignments.insert("mouse".into(), vec![]);
    let mut batch = Batch::new(
        Target::Profile(Some("mouse".into()), "Default".into()),
        vec![],
    );
    assert!(batch.matches(&profile) && batch.running());
    profile.assignments.clear();
    assert!(!batch.matches(&profile));
    profile.assignments.insert("keyboard".into(), vec![]);
    assert!(!batch.matches(&profile));
    batch.finish(0);
    batch.finish(1);
    assert!(batch.issues.is_empty() && !batch.running());
    let mut scene = Batch::new(Target::Scene, vec![]);
    scene.finish(1);
    assert!(!scene.issues.is_empty());
}

#[test]
fn footer_text_stays_put_and_spinner_rotates() {
    let ctx = Context::default();
    setup(&ctx);
    for (n, scale) in [0.68, 1., 1.3].into_iter().enumerate() {
        let mut origins = vec![];
        let mut arc_starts = vec![];
        for (step, label) in [
            "Applying and checking…",
            "Applying and checking…",
            "Confirmed",
            "Denied",
        ]
        .into_iter()
        .enumerate()
        {
            let out = ctx.run(
                RawInput {
                    time: Some(n as f64 + step as f64 * 0.2),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |u| {
                        let rect = at(15., 35., 300., 24.);
                        if step < 2 {
                            progress(u, rect, scale, false);
                        } else {
                            result(u, rect, scale, label, step == 3);
                        }
                    });
                },
            );
            for shape in out.shapes {
                match shape.shape {
                    Shape::Text(t) if t.galley.text() == "Change unconfirmed" => {
                        origins.push(t.pos)
                    }
                    Shape::Text(t) => assert_ne!(t.galley.text(), label),
                    Shape::Path(p) if p.points.len() == 25 => arc_starts.push(p.points[0]),
                    _ => {}
                }
            }
        }
        assert_eq!(origins.len(), 1);

        assert_eq!(arc_starts.len(), 2);
        assert_ne!(arc_starts[0], arc_starts[1]);
    }
}

#[test]
fn compact_confirmation_grows_for_mixed_results_then_scrolls() {
    let ctx = Context::default();
    setup(&ctx);
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(at(0., 0., 960., 640.)),
            ..Default::default()
        },
        |ctx| {
            let mut d = Details {
                device: "Basilisk V3 Pro".into(),
                message: "Low Power Mode · confirmed by device".into(),
                warn: false,
                anchor: at(615., 590., 340., 24.),
            };
            let short = d.bounds(ctx);
            CentralPanel::default().show(ctx, |u| d.show(u, short));
            assert!(short.height() < 120. && short.bottom() < d.anchor.top());
            d.warn = true;
            d.message
                .push_str("\nPolling rate · Device denied the change.");
            let rows = d.rows(ctx, short.width());
            assert!(!rows[0].warn && rows[1].warn);
            assert!(d.bounds(ctx).height() > short.height());
            d.message = d.message.repeat(24);
            let b = d.bounds(ctx);
            assert_eq!(b.height(), 348.);
            assert!(ctx.screen_rect().contains_rect(b));
        },
    );
}

use super::*;

#[derive(Default)]
pub(super) struct Lighting {
    batch: Option<Batch>,
}

struct Batch {
    review: Review,
    phase: Phase,
    scan_error: Option<String>,
}

enum Phase {
    Review,
    Checking,
    Writing(BTreeMap<String, Outcome>),
    Results {
        outcomes: BTreeMap<String, Outcome>,
        seen: bool,
    },
}

struct Outcome {
    detail: String,
    status: Status,
}

impl Lighting {
    pub(super) fn record(&mut self, key: &str, detail: &str, warn: bool, acknowledged: bool) {
        let Some(batch) = self.batch.as_mut() else {
            return;
        };
        let Phase::Writing(outcomes) = &mut batch.phase else {
            return;
        };
        let status = match (warn, acknowledged) {
            (false, _) => Status::Confirmed,
            (true, true) => Status::Unverified,
            (true, false) => Status::Unconfirmed,
        };
        outcomes.insert(
            key.to_owned(),
            Outcome {
                detail: detail.to_owned(),
                status,
            },
        );
    }

    pub(super) fn finish(&mut self) {
        let Some(batch) = self.batch.as_mut() else {
            return;
        };
        if let Phase::Writing(outcomes) = &mut batch.phase {
            batch.phase = Phase::Results {
                outcomes: std::mem::take(outcomes),
                seen: false,
            };
        }
    }

    pub(super) fn results_waiting(&self) -> bool {
        self.batch
            .as_ref()
            .is_some_and(|batch| matches!(batch.phase, Phase::Results { seen: false, .. }))
    }
}

fn effect_of(change: &Change) -> Option<Effect> {
    match change {
        Change::Light(effect, _) | Change::PacedEffect(effect, _, _) => Some(*effect),
        Change::RainbowWave(_) | Change::TimedWave(_) => Some(Effect::Wave),
        _ => None,
    }
}

pub(super) fn unverified_effect(device: &Device, draft: &Draft) -> Option<Change> {
    // Accepted includes effects the device could not read back (e.g. Firefly
    // onboard Wave). A confirmed reading or active stream needs no retry.
    let sent = draft
        .accepted
        .iter()
        .find(|op| service::field(op) == "Lighting")?;
    if service::matches_value(&draft.live, sent).is_some() {
        return None;
    }
    source_change(device, draft)
}

pub(super) fn source_change(device: &Device, draft: &Draft) -> Option<Change> {
    // A remembered firmware delay isn't a speed on Emerald's frame clock.
    // Apply the displayed default unless a timed speed was explicitly chosen.
    if crate::hardware::wave::supported(device)
        && !draft.staged.iter().any(|c| service::field(c) == "Lighting")
        && draft.value().light.is_some_and(|(e, _)| e == Effect::Wave)
    {
        return Some(Change::TimedWave(
            draft.live.timed_wave.unwrap_or(WAVE_DEFAULT),
        ));
    }
    let change = if let Some(edit) = draft.latest("Lighting") {
        edit.clone()
    } else if let (Some(speed), Some((e, c))) = (draft.live.effect_speed, draft.live.light) {
        Change::PacedEffect(e, c, speed)
    } else if let Some(speed) = draft.live.timed_wave {
        Change::TimedWave(speed)
    } else {
        let (effect, color) = draft.live.light?;
        if effect == Effect::Wave && device.wave_speed() {
            let delay = draft.live.wave_delay.filter(|&delay| delay != 0)?;
            let speed = u8::try_from(wave_percent(delay)).ok()?;
            if wave_delay(speed) != delay {
                return None;
            }
            Change::RainbowWave(speed)
        } else {
            Change::Light(effect, color)
        }
    };
    (effect_of(&change).is_some() && service::valid(device, &change)).then_some(change)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Skip {
    Waiting,
    PendingEffect,
    Unsupported,
    NoInterface,
    InvalidSettings,
}

#[derive(Debug, PartialEq)]
struct Target {
    device: Device,
    operation: Result<Change, Skip>,
}

#[derive(Debug, PartialEq)]
struct Review {
    match_speed: bool,
    source: Device,
    change: Change,
    targets: Vec<Target>,
}

impl Review {
    fn build(
        source: &Device,
        change: Change,
        devices: &[Device],
        drafts: &BTreeMap<String, Draft>,
        match_speed: bool,
    ) -> Self {
        let targets = devices
            .iter()
            .map(|device| {
                let draft = drafts.get(&device.key);
                let use_saved = !match_speed
                    && !matches!(change, Change::TimedWave(_))
                    && device.key != source.key
                    && device.wave_speed()
                    && effect_of(&change) == Some(Effect::Wave);
                let saved = use_saved.then(|| {
                    Change::RainbowWave(draft.and_then(Draft::saved_pace).unwrap_or(WAVE_DEFAULT))
                });
                Target {
                    operation: target_op(source, device, draft, saved.as_ref().unwrap_or(&change)),
                    device: device.clone(),
                }
            })
            .collect();
        Self {
            match_speed,
            source: source.clone(),
            change,
            targets,
        }
    }

    fn current(&self, devices: &[Device], drafts: &BTreeMap<String, Draft>) -> Option<Self> {
        let source = devices.iter().find(|d| {
            d.key == self.source.key && d.pid == self.source.pid && d.kind == self.source.kind
        })?;
        let change = source_change(source, drafts.get(&source.key)?)?;
        Some(Self::build(
            source,
            change,
            devices,
            drafts,
            self.match_speed,
        ))
    }

    fn ready(&self) -> usize {
        self.targets.iter().filter(|t| t.operation.is_ok()).count()
    }

    fn tasks(&self) -> Vec<service::Task> {
        self.targets
            .iter()
            .filter_map(|t| {
                let change = t.operation.as_ref().ok()?.clone();
                Some((t.device.clone(), vec![change]))
            })
            .collect()
    }
}

fn target_op(
    source: &Device,
    device: &Device,
    draft: Option<&Draft>,
    change: &Change,
) -> Result<Change, Skip> {
    let effect = effect_of(change).ok_or(Skip::InvalidSettings)?;
    if device.waiting {
        return Err(Skip::Waiting);
    }
    if device.effects.is_empty() {
        return Err(Skip::NoInterface);
    }
    if !device.effects.contains(&effect) {
        return Err(Skip::Unsupported);
    }
    let change = match change {
        Change::TimedWave(_) if !crate::hardware::wave::supported(device) => {
            return Err(Skip::Unsupported);
        }
        Change::RainbowWave(_) if !device.wave_speed() => Change::Light(Effect::Wave, [0; 3]),
        Change::Light(Effect::Wave, _) if device.wave_speed() && !source.wave_speed() => {
            Change::RainbowWave(WAVE_DEFAULT)
        }
        _ => change.clone(),
    };
    if !service::valid(device, &change) {
        return Err(Skip::InvalidSettings);
    }
    let pending = draft.and_then(|draft| {
        draft
            .staged
            .iter()
            .find(|op| service::field(op) == "Lighting")
    });
    if let Some(pending) = pending {
        if same_effect(&change, pending) && service::valid(device, pending) {
            // Keep the exact staged operation so an acknowledged write clears that draft.
            return Ok(pending.clone());
        }
        return Err(Skip::PendingEffect);
    }
    Ok(change)
}

fn same_effect(a: &Change, b: &Change) -> bool {
    match (a, b) {
        (Change::Light(Effect::Off, _), Change::Light(Effect::Off, _))
        | (Change::Light(Effect::Spectrum, _), Change::Light(Effect::Spectrum, _))
        | (Change::Light(Effect::Wave, _), Change::Light(Effect::Wave, _))
        | (Change::Light(Effect::Wave, _), Change::RainbowWave(100))
        | (Change::RainbowWave(100), Change::Light(Effect::Wave, _)) => true,
        _ => a == b,
    }
}

impl App {
    pub(super) fn open_lighting_batch(&mut self, source: &Device, change: Change, ctx: &Context) {
        if self.busy || effect_of(&change).is_none() || !service::valid(source, &change) {
            return;
        }
        self.lighting.batch = Some(Batch {
            review: Review::build(source, change, &self.devices, &self.drafts, false),
            phase: Phase::Review,
            scan_error: None,
        });
        self.open(Overlay::LightingBatch, ctx);
    }

    pub(super) fn lighting_batch_heading(&self) -> &'static str {
        match self.lighting.batch.as_ref().map(|b| &b.phase) {
            Some(Phase::Results { .. }) => "Lighting results",
            Some(Phase::Writing(_)) => "Applying lighting",
            _ => "Review lighting",
        }
    }

    pub(super) fn complete_lighting_preflight(&mut self, ctx: &Context) {
        if self.busy {
            return;
        }
        let Some(batch) = self.lighting.batch.as_mut() else {
            return;
        };
        if !matches!(batch.phase, Phase::Checking) {
            return;
        }
        batch.phase = Phase::Review;
        ctx.request_repaint();
        if self.closing || !matches!(self.overlay, Some(Overlay::LightingBatch)) {
            return;
        }
        if !self.scan_err.is_empty() {
            batch.scan_error = Some(self.scan_err.clone());
            return;
        }
        let current = batch.review.current(&self.devices, &self.drafts);
        let Some(current) = current.filter(|current| current == &batch.review) else {
            return;
        };
        self.send(Job::Write(current.tasks()));
        if self.writing
            && let Some(batch) = self.lighting.batch.as_mut()
        {
            batch.phase = Phase::Writing(BTreeMap::new());
        }
    }

    pub(super) fn lighting_batch(&mut self, u: &mut Ui, r: Rect) {
        let Some(batch) = self.lighting.batch.as_mut() else {
            return;
        };
        let reviewing = matches!(batch.phase, Phase::Review);
        let checking = matches!(batch.phase, Phase::Checking);
        let finished = matches!(batch.phase, Phase::Results { .. });
        let card = at(r.left(), r.top(), r.width(), 66.);
        // Resolve the request before rendering the list so a change of pace
        // cannot submit a differently timed batch than the visible rows.
        if reviewing
            && !matches!(batch.review.change, Change::TimedWave(_))
            && batch.review.source.wave_speed()
            && effect_of(&batch.review.change) == Some(Effect::Wave)
        {
            let area = at(card.right() - 144., card.top() + 10., 134., 46.);
            right(
                u.painter(),
                area.right() - 50.,
                area.center().y,
                "Copy speed",
                13.,
                WHITE,
            );
            if toggle(
                u,
                at(area.right() - 44., area.top(), 44., area.height()),
                "Copy speed",
                batch.review.match_speed,
            ) {
                batch.review.match_speed = !batch.review.match_speed;
                if let Some(plan) = batch.review.current(&self.devices, &self.drafts) {
                    batch.review = plan;
                }
            }
        }
        let updated = if reviewing {
            batch.review.current(&self.devices, &self.drafts)
        } else {
            None
        };
        let source_missing = reviewing && updated.is_none();
        let changed = updated
            .as_ref()
            .is_some_and(|updated| updated != &batch.review);
        let review = updated.as_ref().unwrap_or(&batch.review);
        let ready = review.ready();

        let card_width = if reviewing
            && !matches!(review.change, Change::TimedWave(_))
            && review.source.wave_speed()
            && effect_of(&review.change) == Some(Effect::Wave)
        {
            card.width() - 146.
        } else {
            card.width()
        };
        effect_card(
            u,
            at(card.left(), card.top(), card_width, card.height()),
            review,
        );
        let p = u.painter().clone();
        let header = r.top() + 90.;
        title(&p, r.left() + 3., header, "Devices", 15., WHITE);
        let skipped = review.targets.len() - ready;
        if skipped != 0 {
            right(
                &p,
                r.right() - 3.,
                header,
                &format!("{skipped} skipped"),
                13.,
                MUTED,
            );
        }

        let footer = r.bottom() - 42.;
        let notice = if source_missing {
            Some(("Source effect unavailable", None))
        } else if changed {
            Some(("Review the updated selection", None))
        } else {
            batch
                .scan_error
                .as_deref()
                .map(|err| ("Could not check connected devices", Some(err)))
        };
        let list_bottom = footer - if notice.is_some() { 39. } else { 15. };
        let list = Rect::from_min_max(pos2(r.left(), r.top() + 110.), pos2(r.right(), list_bottom));
        let mut child = u.new_child(UiBuilder::new().id_salt("lighting targets").max_rect(list));
        child.set_clip_rect(child.clip_rect().intersect(list));
        child.spacing_mut().item_spacing.y = 5.;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(list.height())
            .show(&mut child, |u| {
                for target in &review.targets {
                    target_row(u, target, &batch.phase);
                }
            });

        if let Some((message, detail)) = notice {
            let y = footer - 22.;
            glyph(&p, pos2(r.left() + 8., y), 0xe7ba, 14., ORANGE);
            label(&p, r.left() + 23., y, message, 13., ORANGE);
            if let Some(detail) = detail {
                u.interact(
                    at(r.left(), y - 10., r.width(), 20.),
                    u.id().with("lighting preflight error"),
                    Sense::hover(),
                )
                .on_hover_text(detail);
            }
        }
        if let Phase::Results { seen, .. } = &mut batch.phase
            && !self.closing
        {
            *seen = true;
        }

        if reviewing || checking {
            if action(u, at(r.left(), footer, 102., 42.), "Cancel", false, true) {
                self.closing = true;
            }
            let primary = if checking {
                "Checking devices…".into()
            } else if changed {
                "Update review".into()
            } else if ready == 1 {
                "Apply to 1 device".into()
            } else {
                format!("Apply to {ready} devices")
            };
            if action(
                u,
                at(r.right() - 200., footer, 200., 42.),
                &primary,
                true,
                !checking && !self.busy && !source_missing && (changed || ready != 0),
            ) && !self.closing
            {
                batch.scan_error = None;
                if let Some(updated) = updated.filter(|_| changed) {
                    batch.review = updated;
                } else {
                    batch.phase = Phase::Checking;
                    self.send(Job::Scan(false));
                    if !self.busy
                        && let Some(batch) = self.lighting.batch.as_mut()
                    {
                        batch.phase = Phase::Review;
                        batch.scan_error = Some("The device service is unavailable.".into());
                    }
                }
            }
        } else {
            if let Phase::Writing(outcomes) = &batch.phase {
                label(
                    &p,
                    r.left() + 3.,
                    footer + 21.,
                    &format!("{} of {ready} finished", outcomes.len()),
                    13.,
                    MUTED,
                );
            }
            let label = if finished { "Done" } else { "Close" };
            if action(
                u,
                at(r.right() - 112., footer, 112., 42.),
                label,
                finished,
                true,
            ) {
                self.closing = true;
            }
        }
    }
}

fn effect_card(u: &Ui, r: Rect, review: &Review) {
    let p = u.painter();
    glass(p, r, 15., 0., 0., c(0x16211d));
    let icon = Rect::from_center_size(r.left_center() + vec2(31., 0.), vec2(40., 40.));
    p.rect_filled(icon, 11, ACC.gamma_multiply(0.12));
    let effect = effect_of(&review.change).expect("A lighting review contains an effect");
    match review.change {
        Change::Light(e, color) if e.colored() => {
            p.rect_filled(icon.shrink(10.), 5, rgb(color));
            border(p, icon.shrink(10.), 5., WHITE.gamma_multiply(0.3));
        }
        _ => {
            effect_glyph(p, icon.center(), effect, 20., ACC);
        }
    }
    let setting = match review.change {
        Change::Light(e, color) if e.colored() => {
            format!("{} · {}", effect_name(effect), hex(color))
        }
        Change::PacedEffect(e, _, speed) => format!("{} · {speed}% speed", effect_name(e)),
        Change::TimedWave(speed) => {
            format!("Rainbow Wave · {speed}% speed")
        }
        Change::RainbowWave(speed) => format!("{} · {speed}% speed", effect_name(effect)),
        Change::Light(Effect::Wave, _) if !review.source.wave_speed() => {
            format!("{} · Device pace", effect_name(effect))
        }
        Change::Light(Effect::Wave, _) => format!("{} · 100% speed", effect_name(effect)),
        _ => effect_name(effect).into(),
    };
    title(p, r.left() + 61., r.top() + 22., &setting, 16., WHITE);
    let source = if effect == Effect::Ambient {
        "Samples your primary display. Nothing is saved.".into()
    } else if matches!(effect, Effect::Reactive | Effect::Ripple) {
        "Key presses on the keyboard. Mouse clicks on other devices.".into()
    } else if review.change.streamed(&review.source) {
        "Shared timing while Emerald runs, including in the tray.".into()
    } else {
        format!("From {}", name(&review.source))
    };
    let short_source = shortened(p, &source, r.width() - 73., FontId::proportional(13.));
    label(p, r.left() + 61., r.top() + 45., &short_source, 13., MUTED);
    u.interact(r, u.id().with("lighting source"), Sense::hover())
        .widget_info(|| {
            WidgetInfo::labeled(WidgetType::Label, true, format!("{setting}. {source}"))
        });
}

#[derive(Clone, Copy)]
enum Status {
    Ready,
    Skipped(Skip),
    Waiting,
    Confirmed,
    Unverified,
    Unconfirmed,
}

impl Status {
    fn face(self) -> (&'static str, u32, C) {
        match self {
            Self::Ready => ("Ready", 0xe73e, JADE),
            Self::Skipped(Skip::PendingEffect) => ("Pending effect", 0xe823, ORANGE),
            Self::Skipped(Skip::Waiting) => ("Waiting", 0xe708, MUTED),
            Self::Skipped(Skip::Unsupported) => ("Unsupported", 0xe738, MUTED),
            Self::Skipped(Skip::NoInterface) => ("No lighting", 0xe738, MUTED),
            Self::Skipped(Skip::InvalidSettings) => ("Incompatible", 0xe7ba, ORANGE),
            Self::Waiting => ("Waiting", 0xe823, MUTED),
            Self::Confirmed => ("Confirmed", 0xe73e, JADE),
            Self::Unverified => ("Sent · Unverified", 0xe946, ICE),
            Self::Unconfirmed => ("Unconfirmed", 0xe7ba, ERROR_RED),
        }
    }
}

fn target_row(u: &mut Ui, target: &Target, phase: &Phase) {
    let device = &target.device;
    let outcome = match phase {
        Phase::Writing(outcomes) | Phase::Results { outcomes, .. } => outcomes.get(&device.key),
        _ => None,
    };
    let status = match (&target.operation, phase, outcome) {
        (Err(skip), _, _) => Status::Skipped(*skip),
        (_, _, Some(outcome)) => outcome.status,
        (_, Phase::Writing(_), _) => Status::Waiting,
        (_, Phase::Results { .. }, _) => Status::Unconfirmed,
        _ => Status::Ready,
    };
    let (badge, symbol, ink) = status.face();
    let badge = if matches!(status, Status::Confirmed)
        && target
            .operation
            .as_ref()
            .is_ok_and(|op| op.streamed(device))
    {
        "Streaming"
    } else {
        badge
    };
    let pace = match target.operation.as_ref().ok() {
        Some(Change::Light(Effect::Wave, _)) if !device.wave_speed() => Some("Device pace".into()),
        Some(Change::RainbowWave(speed) | Change::TimedWave(speed)) => Some(format!("{speed}%")),
        Some(Change::Light(Effect::Wave, _)) => Some("100%".into()),
        _ => None,
    };
    let badge = if matches!(status, Status::Ready) {
        pace.as_deref().unwrap_or(badge)
    } else {
        badge
    };

    let (_, row) = u.allocate_space(vec2(u.available_width(), 36.));
    let p = u.painter();
    p.rect_filled(row, 10, WHITE.gamma_multiply(0.048));
    device_glyph(
        p,
        row.left_center() + vec2(22., 0.),
        device_icon(device),
        18.,
        ICE,
    );
    let y = row.center().y;
    let x = row.left() + 42.;
    let badge_x = row.right() - 12.;
    let badge_width = p
        .layout_no_wrap(badge.into(), FontId::proportional(12.), ink)
        .size()
        .x;
    glyph(p, pos2(badge_x - badge_width - 12., y), symbol, 13., ink);
    right(p, badge_x, y, badge, 12., ink);
    let display = shortened(p, name(device), badge_x - badge_width - x - 26., bold(14.));
    title(p, x, y, &display, 14., WHITE);
    let subtitle = &device.connection;
    let mut full = format!("{} · {badge}", device.name);
    if !subtitle.is_empty() {
        full.push_str(&format!(" · {subtitle}"));
    }
    if let Some(outcome) = outcome {
        full.push('\n');
        full.push_str(&outcome.detail);
    }
    let response = u.interact(row, u.id().with(&device.key), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &full));
    response.on_hover_text(full);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(key: &str, effects: &[Effect]) -> Device {
        Device {
            name: key.into(),
            key: key.into(),
            effects: effects.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn extra_effects_route_and_round_trip_without_brightness_changes() {
        let build = |kind, pid| {
            let mut d = Device {
                kind,
                pid,
                ..device(&format!("{pid:x}"), &[Effect::Wave, Effect::Off])
            };
            crate::hardware::wave::add_effects(&mut d);
            d
        };
        let keyboard = build(Kind::Keyboard, 0x0228);
        for effect in Effect::EXTRA {
            let op = Change::Light(effect, [35, 180, 95]);
            let json = serde_json::to_string(&op).unwrap();
            assert_eq!(serde_json::from_str::<Change>(&json).unwrap(), op);
            let mut draft = Draft::default();
            draft.edit(op.clone());
            assert_eq!(source_change(&keyboard, &draft), Some(op.clone()));
            assert_eq!(op.streamed(&keyboard), effect != Effect::Reactive);
            for d in [
                build(Kind::Mat, 0x0c04),
                build(Kind::Dock, 0x0f08),
                build(Kind::Audio, 0x056f),
                build(Kind::Mouse, 0x00ab),
                build(Kind::Dock, 0x00a4),
            ] {
                assert_eq!(
                    target_op(&keyboard, &d, None, &op),
                    Ok(op.clone()),
                    "{:04x}",
                    d.pid
                );
                assert!(op.streamed(&d));
            }
            assert_eq!(
                target_op(&keyboard, &build(Kind::Mat, 0x0c02), None, &op),
                Err(Skip::Unsupported)
            );
        }
    }

    #[test]
    fn shared_wave_sends_only_the_requested_effect_to_compatible_devices() {
        let op = Change::RainbowWave(55);
        let devices = [
            device("source", &[Effect::Wave]),
            device("other edits", &[Effect::Wave]),
            device("pending effect", &[Effect::Static, Effect::Wave]),
            device("unsupported", &[Effect::Static]),
            device("unavailable", &[]),
        ];
        let drafts = [
            (
                "source".into(),
                Draft {
                    staged: vec![op.clone(), Change::Dpi(800, 800)],
                    ..Default::default()
                },
            ),
            (
                "other edits".into(),
                Draft {
                    staged: vec![Change::Brightness(168)],
                    ..Default::default()
                },
            ),
            (
                "pending effect".into(),
                Draft {
                    staged: vec![Change::Light(Effect::Static, [255, 0, 0])],
                    ..Default::default()
                },
            ),
        ]
        .into();
        let review = Review::build(&devices[0], op.clone(), &devices, &drafts, true);
        assert_eq!(review.targets[0].operation, Ok(op.clone()));
        assert_eq!(review.targets[1].operation, Ok(op.clone()));
        assert_eq!(review.targets[2].operation, Err(Skip::PendingEffect));
        assert_eq!(review.targets[3].operation, Err(Skip::Unsupported));
        assert_eq!(review.targets[4].operation, Err(Skip::NoInterface));
        assert_eq!(
            review.tasks(),
            [
                (devices[0].clone(), vec![op.clone()]),
                (devices[1].clone(), vec![op]),
            ]
        );
        assert_eq!(drafts["other edits"].staged, [Change::Brightness(168)]);
        assert_eq!(
            drafts["pending effect"].staged,
            [Change::Light(Effect::Static, [255, 0, 0])]
        );
    }

    #[test]
    fn invalid_speed_and_unshareable_operations_form_no_jobs() {
        let device = device("compatible", &[Effect::Static, Effect::Wave]);
        assert_eq!(
            target_op(&device, &device, None, &Change::RainbowWave(19)),
            Err(Skip::InvalidSettings)
        );
        assert_eq!(
            target_op(&device, &device, None, &Change::Keys(vec![[0; 3]; 132])),
            Err(Skip::InvalidSettings)
        );
        assert_eq!(
            target_op(&device, &device, None, &Change::Brightness(128)),
            Err(Skip::InvalidSettings)
        );
    }

    #[test]
    fn shareable_effects_do_not_become_retries_after_confirmation() {
        for device in studio::demo_devices() {
            let mut draft = Draft::default();
            for op in [
                Change::PacedEffect(Effect::Spectrum, [0; 3], 65),
                Change::Light(Effect::Static, [12, 34, 56]),
                Change::TimedWave(75),
            ] {
                if !service::valid(&device, &op) {
                    continue;
                }
                draft.edit(op.clone());
                draft.live = draft.value();
                draft.applied(&op);
                assert!(draft.staged.is_empty());
                assert_eq!(source_change(&device, &draft), Some(op.clone()));
                assert_eq!(unverified_effect(&device, &draft), None);
                draft.edit(Change::Brightness(80));
                assert!(draft.staged.iter().any(|c| Tab::Light.contains(c)));
                draft.staged.clear();
            }
        }
    }

    #[test]
    fn reapply_firefly_uses_default_clock_then_respects_speed_edits() {
        let mat = Device {
            pid: 0x0c04,
            kind: Kind::Mat,
            ..device("mat", &[Effect::Wave])
        };
        let mut draft = Draft::default();
        draft.accepted.push(Change::RainbowWave(50));
        assert_eq!(source_change(&mat, &draft), Some(Change::TimedWave(75)));
        assert_eq!(unverified_effect(&mat, &draft), Some(Change::TimedWave(75)));
        draft.live.timed_wave = Some(75);
        assert_eq!(unverified_effect(&mat, &draft), None);
        draft.edit(Change::TimedWave(65));
        assert_eq!(source_change(&mat, &draft), Some(Change::TimedWave(65)));
    }

    #[test]
    fn copyable_source_uses_pending_lighting_or_known_settings() {
        let device = device("source", &[Effect::Wave, Effect::Static]);
        let mut draft = Draft {
            live: Reading {
                light: Some((Effect::Wave, [0; 3])),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(source_change(&device, &draft), None);
        draft.accepted.push(Change::RainbowWave(50));
        assert_eq!(
            source_change(&device, &draft),
            Some(Change::RainbowWave(50))
        );
        draft.staged = vec![
            Change::Light(Effect::Static, [0x12, 0x34, 0x56]),
            Change::Rate(500),
        ];
        assert_eq!(
            source_change(&device, &draft),
            Some(Change::Light(Effect::Static, [0x12, 0x34, 0x56]))
        );
        draft.staged = vec![Change::Keys(vec![[0; 3]; 132])];
        assert_eq!(source_change(&device, &draft), None);
        draft.accepted.clear();
        draft.staged = vec![Change::Brightness(128)];
        draft.live.wave_delay = Some(wave_delay(75));
        assert_eq!(
            source_change(&device, &draft),
            Some(Change::RainbowWave(75))
        );
        draft.live.wave_delay = Some(199);
        assert_eq!(source_change(&device, &draft), None);
    }

    #[test]
    fn legacy_wave_percent_preserves_the_matching_pending_operation() {
        let device = device("legacy", &[Effect::Wave]);
        let op = Change::Light(Effect::Wave, [0x12, 0x34, 0x56]);
        let draft = Draft {
            staged: vec![op.clone()],
            ..Default::default()
        };
        assert_eq!(
            target_op(&device, &device, Some(&draft), &Change::RainbowWave(100)),
            Ok(op)
        );
        assert_eq!(
            target_op(&device, &device, Some(&draft), &Change::RainbowWave(50)),
            Err(Skip::PendingEffect)
        );
    }

    #[test]
    fn fixed_wave_uses_device_pace_and_copies_default_speed_to_adjustable_devices() {
        let adjustable = device("adjustable", &[Effect::Wave]);
        let fixed = Device {
            pid: 0x056f,
            kind: Kind::Audio,
            ..device("fixed", &[Effect::Wave])
        };
        let fixed_wave = Change::Light(Effect::Wave, [0; 3]);
        let audio = Change::Audio(crate::hardware::audio::SeirenAudioSetting::MicrophoneMute(
            true,
        ));
        let draft = Draft {
            live: Reading {
                light: Some((Effect::Wave, [0; 3])),
                ..Default::default()
            },
            staged: vec![audio.clone(), Change::Brightness(168)],
            ..Default::default()
        };
        assert_eq!(
            source_change(&fixed, &draft),
            Some(Change::TimedWave(WAVE_DEFAULT))
        );
        assert_eq!(
            target_op(&adjustable, &fixed, Some(&draft), &Change::RainbowWave(70)),
            Ok(fixed_wave.clone())
        );
        assert_eq!(draft.staged, [audio, Change::Brightness(168)]);
        assert_eq!(
            target_op(&fixed, &adjustable, None, &fixed_wave),
            Ok(Change::RainbowWave(WAVE_DEFAULT))
        );
    }

    #[test]
    fn preserve_device_pace_until_copy_speed_is_requested() {
        let source = device("a", &[Effect::Wave]);
        let devices = [
            source.clone(),
            device("b", &[Effect::Wave]),
            device("c", &[Effect::Wave]),
        ];
        let drafts = BTreeMap::from([
            (
                "b".into(),
                Draft {
                    previous_wave: Some(50),
                    ..Default::default()
                },
            ),
            (
                "c".into(),
                Draft {
                    previous_wave: Some(50),
                    live: Reading {
                        wave_delay: Some(53),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ),
        ]);
        let plan =
            |shared| Review::build(&source, Change::RainbowWave(60), &devices, &drafts, shared);
        let keep = plan(false);
        for (t, pace) in keep.targets.iter().zip([60, 50, 75]) {
            assert_eq!(t.operation, Ok(Change::RainbowWave(pace)));
        }
        assert!(
            plan(true)
                .targets
                .iter()
                .all(|t| t.operation == Ok(Change::RainbowWave(60)))
        );
    }

    #[test]
    fn review_target_changes_require_confirmation_again() {
        let devices = [
            device("source", &[Effect::Wave]),
            device("recipient", &[Effect::Wave]),
        ];
        let op = Change::RainbowWave(60);
        let mut drafts = BTreeMap::from([(
            devices[0].key.clone(),
            Draft {
                staged: vec![op.clone()],
                ..Default::default()
            },
        )]);
        let review = Review::build(&devices[0], op, &devices, &drafts, true);
        assert_eq!(review.current(&devices, &drafts).as_ref(), Some(&review));

        drafts.insert(
            devices[1].key.clone(),
            Draft {
                staged: vec![Change::RainbowWave(55)],
                ..Default::default()
            },
        );
        let current = review.current(&devices, &drafts).unwrap();
        assert_ne!(review, current);
        assert_eq!(current.ready(), 1);
        assert!(review.current(&devices[1..], &drafts).is_none());
    }
}

use super::*;

#[derive(Debug, PartialEq)]
struct ProfileGroup<'a> {
    key: &'a str,
    alternates: Vec<&'a str>,
}

impl<'a> ProfileGroup<'a> {
    fn routes(&self) -> impl Iterator<Item = &'a str> + Clone {
        std::iter::once(self.key).chain(self.alternates.iter().copied())
    }

    fn describe(&self, route: &str, text: &str) -> String {
        if !self.alternates.is_empty()
            && let Some((_, connection)) = crate::hardware::profile_route(route)
        {
            format!("{}  ·  {text}", connection.label())
        } else {
            text.to_owned()
        }
    }
}

// Discovery creates an empty Default before the first successful read.
// An unused connection should not leave a blank card after disconnection.
fn saved_device_key(profile: &Preset) -> Option<&str> {
    let key = profile.device()?;
    (!profile.is_default() || !profile.assignments[key].is_empty()).then_some(key)
}

// Group complementary saved connections for display only. Leave all exact
// keys intact for Save, Apply, setup links and device-specific capabilities.
fn profile_groups<'a>(devices: &'a [Device], profiles: &'a [Preset]) -> Vec<ProfileGroup<'a>> {
    let mut groups = Vec::<ProfileGroup>::new();
    let mut families = BTreeMap::<_, Vec<_>>::new();
    for key in devices
        .iter()
        .map(|d| d.key.as_str())
        .chain(profiles.iter().filter_map(saved_device_key))
    {
        let device = devices.iter().find(|d| d.key == key);
        if device.is_some_and(|d| gamepad::supported(d.pid)) || groups.iter().any(|g| g.key == key)
        {
            continue;
        }
        if let Some((model, route)) = crate::hardware::profile_route(key) {
            let awake = device.is_some_and(|d| !d.waiting);
            families
                .entry(model)
                .or_default()
                .push((groups.len(), route, awake));
        }
        groups.push(ProfileGroup {
            key,
            alternates: Vec::new(),
        });
    }
    let mut grouped = std::collections::BTreeSet::new();
    for routes in families.values().filter(|routes| routes.len() > 1) {
        // Two live devices or two instances of the same connection are
        // ambiguous. Never infer identity from the product name alone.
        if routes.iter().filter(|r| r.2).count() > 1
            || routes
                .iter()
                .enumerate()
                .any(|(i, r)| routes[..i].iter().any(|prev| prev.1 == r.1))
        {
            continue;
        }
        // Inventory precedes saved profiles, so a sleeping device still
        // wins over an old route when none of the connections are live.
        let primary = routes.iter().find(|r| r.2).unwrap_or(&routes[0]).0;
        for &(index, _, _) in routes {
            if index != primary {
                let key = groups[index].key;
                groups[primary].alternates.push(key);
                grouped.insert(key);
            }
        }
    }
    groups.retain(|g| !grouped.contains(g.key));
    groups
}

// An option row is 18 points tall with 7 points of scroll-area spacing.
// Cap the visible list so larger profiles still fit at compact window sizes.
fn option_height(rows: usize) -> f32 {
    25. * rows.clamp(1, 10) as f32
}

fn setup_header(index: Option<usize>) -> f32 {
    if index.is_none() { 83. } else { 61. }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileState {
    Offline,
    Empty,
    Unavailable,
    Current,
    Apply,
}

impl ProfileState {
    fn for_device(profile: &Preset, device: Option<&Device>, draft: Option<&Draft>) -> Self {
        let Some(d) = device.filter(|d| !d.waiting) else {
            return Self::Offline;
        };
        let Some(settings) = profile.assignments.get(&d.key) else {
            return Self::Unavailable;
        };
        if settings.is_empty() {
            return Self::Empty;
        }
        let mut state = Self::Unavailable;
        for setting in settings {
            if let Some(op) = compatible_setting(d, setting) {
                if !draft.is_some_and(|draft| draft.matches_profile(&op)) {
                    return Self::Apply;
                }
                state = Self::Current;
            }
        }
        state
    }

    fn label(self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::Empty => "Empty",
            Self::Unavailable => "Unavailable",
            Self::Current => "Current",
            Self::Apply => "Apply",
        }
    }
}

// Several profiles can describe the same live values. Prefer a matching
// setup link, then the default, without claiming an unapplied link is live.
fn current_profile<'a>(
    profiles: impl Iterator<Item = &'a Preset>,
    device: Option<&Device>,
    draft: Option<&Draft>,
    linked: Option<&String>,
) -> Option<&'a str> {
    profiles
        .filter(|p| ProfileState::for_device(p, device, draft) == ProfileState::Current)
        .max_by_key(|p| (linked == Some(&p.name), p.is_default()))
        .map(|p| p.name.as_str())
}

struct DeviceHeading<'a> {
    title: &'a str,
    icon: u32,
    online: bool,
    summary: &'a str,
    color: C,
    expanded: bool,
    feedback: bool,
}

fn device_heading(u: &mut Ui, heading: DeviceHeading<'_>, height: f32) -> Response {
    let (_, row) = u.allocate_space(vec2(u.available_width(), height));
    let (response, hover, pressed) = hit(
        u,
        row,
        "profiles",
        &format!("{} · {}", heading.title, heading.summary),
    );
    let open = anim(u, response.id.with("open"), heading.expanded);
    let p = u.painter();
    let y = row.center().y;
    p.rect_filled(
        row.shrink(pressed),
        12,
        WHITE.gamma_multiply(0.065 * hover + 0.07 * open),
    );
    let ink = if heading.online {
        mix(ICE, MINT, hover.max(open))
    } else {
        MUTED
    };
    device_glyph(
        p,
        pos2(row.left() + 22., y),
        heading.icon,
        19. + hover - pressed,
        ink,
    );
    let left = row.left() + 46.;
    let end = row.right() - 39.;
    let summary = shortened(p, heading.summary, (end - left) * 0.41, bold(14.));
    let summary_width = if heading.feedback {
        96.
    } else {
        p.layout_no_wrap(summary.clone(), bold(14.), heading.color)
            .size()
            .x
    };
    let name = shortened(
        p,
        heading.title,
        end - left - summary_width - 16.,
        bold(15.),
    );
    title(
        p,
        left,
        y,
        &name,
        15.,
        if heading.online { WHITE } else { MUTED },
    );
    if !heading.feedback {
        p.text(
            pos2(end, y),
            Align2::RIGHT_CENTER,
            &summary,
            bold(14.),
            heading.color,
        );
    }
    let tip = pos2(row.right() - 19., y);
    let dy = 2.4 * (1. - 2. * open);
    p.add(Shape::line(
        vec![
            tip - vec2(4.8, dy),
            tip + vec2(0., dy),
            tip + vec2(4.8, -dy),
        ],
        Stroke::new(1.5_f32, mix(MUTED, WHITE, hover)),
    ));
    if name != heading.title || summary != heading.summary {
        response.on_hover_text(format!("{}\n{}", heading.title, heading.summary))
    } else {
        response
    }
}

impl Draft {
    pub(in crate::app) fn profile_changed(
        &self,
        d: &Device,
        prefs: &Prefs,
        dpi: Option<&Change>,
    ) -> bool {
        if d.waiting {
            return false;
        }
        let saved = prefs
            .default_index(&d.key)
            .map(|i| prefs.profiles[i].assignments[&d.key].as_slice())
            .unwrap_or_default();
        // Avoid building a complete profile on every animation frame. Only
        // user edits and applied settings can make Save appear.
        if let Some(op) = dpi
            && !saved.contains(op)
        {
            return true;
        }
        let edited = |op: &Change| {
            !dpi.is_some_and(|v| service::same_field(v, op))
                && self
                    .staged
                    .iter()
                    .chain(&self.applied)
                    .any(|v| service::same_field(v, op))
        };
        if self
            .staged
            .iter()
            .chain(&self.applied)
            .all(|op| saved.contains(op))
        {
            return false;
        }
        // Use the same final values as Save, including staged reversions and
        // device readback that supersedes a previous write.
        self.profile_options(d)
            .iter()
            .any(|op| edited(op) && !saved.contains(op))
    }
    fn matches_profile(&self, op: &Change) -> bool {
        service::matches_value(&self.live, op).unwrap_or_else(|| self.accepted.contains(op))
    }

    pub(in crate::app) fn initial_profile_options(&self, device: &Device) -> Vec<Change> {
        let options = self.profile_options(device);
        if options.is_empty() && device.pid == 0x0c04 && crate::hardware::wave::supported(device) {
            vec![Change::TimedWave(
                self.previous_wave
                    .unwrap_or(WAVE_DEFAULT)
                    .clamp(WAVE_MIN, 100),
            )]
        } else {
            options
        }
    }

    // Capture only readings the device actually returned. Pending edits win,
    // while session history fills in write-only settings such as key maps.
    pub(in crate::app) fn profile_options(&self, d: &Device) -> Vec<Change> {
        use crate::hardware::{audio::SeirenAudioSetting as Audio, seiren::MicSetting as Mic};
        let v = &self.live;
        let mut options = self.applied.clone();
        let light = if let Some(scene) = &v.studio {
            Some(Change::Studio(scene.clone()))
        } else if let (Some(speed), Some((e, c))) = (v.effect_speed, v.light) {
            Some(Change::PacedEffect(e, c, speed))
        } else if let Some(speed) = v.timed_wave {
            Some(Change::TimedWave(speed))
        } else {
            v.light.and_then(|(e, color)| {
                if e == Effect::Wave && d.wave_speed() {
                    let delay = v.wave_delay.filter(|n| *n != 0)?;
                    let speed = u8::try_from(wave_percent(delay)).ok()?;
                    (wave_delay(speed) == delay).then_some(Change::RainbowWave(speed))
                } else {
                    Some(Change::Light(e, color))
                }
            })
        };
        for op in [
            v.dpi.map(|(x, y)| Change::Dpi(x, y)),
            v.rate.map(Change::Rate),
            v.idle.map(Change::Idle),
            v.tracking_distance.map(Change::TrackingDistance),
            v.low_power_threshold.map(Change::LowPowerThreshold),
            v.scroll_mode.map(Change::ScrollMode),
            v.smart_reel.map(Change::SmartReel),
            v.scroll_acceleration.map(Change::ScrollAcceleration),
            light,
            v.brightness.map(Change::Brightness),
            d.software_keyboard()
                .then(|| Change::Keyboard(v.keyboard.clone())),
        ]
        .into_iter()
        .flatten()
        {
            service::set(&mut options, op);
        }
        if d.seiren() {
            if let Some(m) = &v.audio.microphone {
                service::set(&mut options, Change::Audio(Audio::MicrophoneLevel(m.level)));
                service::set(&mut options, Change::Audio(Audio::MicrophoneMute(m.muted)));
            }
            if let Some(h) = &v.audio.headphones {
                service::set(&mut options, Change::Audio(Audio::HeadphoneLevel(h.level)));
                service::set(&mut options, Change::Audio(Audio::HeadphoneMute(h.muted)));
            }
            for setting in [
                v.mic.high_pass.map(Mic::HighPass),
                v.mic.gain_mode.map(Mic::GainMode),
                v.mic.noise_gate.map(Mic::NoiseGate),
                v.mic.peak_led.map(Mic::PeakLed),
                v.mic.mic_led.map(Mic::MicLed),
                v.mic.headphone_led.map(Mic::HeadphoneLed),
                v.mic.mute_led.map(Mic::MuteLed),
                v.mic.multi_tap.map(Mic::MultiTap),
                v.mic.headphone_dial.map(Mic::HeadphoneDial),
                v.mic.radio_eq.map(Mic::RadioEq),
            ]
            .into_iter()
            .flatten()
            {
                service::set(&mut options, Change::Mic(setting));
            }
        }
        for op in self.accepted.iter().chain(&self.staged) {
            service::set(&mut options, op.clone());
        }
        options.retain(|op| service::valid(d, op));
        options
    }
}

impl App {
    pub(in crate::app) fn profile_capture_dialog(&mut self, setup: bool, ctx: &Context) {
        let mouse = Device {
            key: r"usb\vid_1532&pid_00a4\preview|00ab|".into(),
            name: "Razer Basilisk V3 Pro".into(),
            pid: 0x00ab,
            kind: Kind::Mouse,
            connection: "Mouse Dock Pro".into(),
            dpi_max: Some(30000),
            rates: vec![1000],
            idle: true,
            effects: vec![Effect::Static, Effect::Wave, Effect::Off],
            brightness: true,
            ..Default::default()
        };
        let board = Device {
            key: "preview-board".into(),
            name: "Razer BlackWidow Elite".into(),
            pid: 0x0228,
            kind: Kind::Keyboard,
            connection: "USB".into(),
            effects: vec![Effect::Static, Effect::Wave, Effect::Off],
            brightness: true,
            ..Default::default()
        };
        self.busy = false;
        self.devices = vec![mouse.clone(), board.clone()];
        self.select(&mouse, 0.);
        let mut draft = Draft::default();
        draft.live.dpi = Some((700, 700));
        draft.live.rate = Some(1000);
        draft.live.idle = Some(180);
        draft.live.low_power_threshold = Some(30);
        draft.live.scroll_mode = Some(ScrollMode::Tactile);
        for (name, d, op) in [
            ("Everyday", &mouse, Change::Dpi(700, 700)),
            ("Precision", &mouse, Change::Dpi(400, 400)),
            (
                "Sea glass",
                &board,
                Change::Light(Effect::Static, [36, 245, 175]),
            ),
            ("Night wave", &board, Change::TimedWave(40)),
        ] {
            self.prefs.profiles.push(Preset::selected(
                name,
                &[(d.clone(), vec![op])],
                &Default::default(),
            ));
        }
        if setup {
            self.page = Page::Profiles;
            let index = self.prefs.profiles.len();
            self.prefs.profiles.push(Preset {
                name: "Gaming".into(),
                links: [
                    (mouse.key.clone(), "Precision".into()),
                    (board.key, "Night wave".into()),
                ]
                .into(),
                ..Default::default()
            });
            self.open_setup(Some(index), ctx);
        } else {
            self.page = Page::Devices;
            draft.edit(Change::Dpi(1200, 1200));
            self.open_device_profile(&mouse, &draft, ctx);
            self.entry = "Fast tracking".into();
        }
        self.drafts.insert(mouse.key, draft);
    }

    #[cfg(feature = "visual-fixtures")]
    pub(in crate::app) fn profile_list_fixture(&mut self) {
        self.batch = None;
        if std::env::args().any(|a| a == "--cable-profile") {
            let mut wired = self.devices[0].clone();
            wired.key = r"usb\vid_1532&pid_00aa\preview|00aa|".into();
            wired.pid = 0xaa;
            self.prefs.profiles.push(Preset::selected(
                "Default",
                &[(wired, vec![Change::Dpi(700, 700)])],
                &Default::default(),
            ));
        }
        self.prefs.selected_setup = Some("Gaming".into());
        let mouse = &self.devices[0];
        if std::env::args().any(|a| a == "--expanded") {
            self.expanded_profile_device = Some(mouse.key.clone());
        }
        self.drafts.get_mut(&mouse.key).unwrap().live.dpi = Some((400, 400));
        self.drafts
            .entry(self.devices[1].key.clone())
            .or_default()
            .live
            .timed_wave = Some(40);
        for mut d in studio::demo_devices()
            .into_iter()
            .filter(|d| !matches!(d.kind, Kind::Mouse | Kind::Keyboard))
        {
            d.name = match d.pid {
                0x0c02 => "Goliathus Extended Chroma".into(),
                0x056f => "Seiren V3 Chroma".into(),
                0x0f08 => "Base Station Chroma".into(),
                _ => d.name,
            };
            let op = Change::Light(Effect::Static, [36, 245, 175]);
            let draft = self.drafts.entry(d.key.clone()).or_default();
            draft.accepted.push(op.clone());
            if d.pid == 0x0c02 {
                if std::env::args().any(|a| a == "--changed") {
                    self.expanded_profile_device = Some(d.key.clone());
                }
                draft.edit(Change::Light(Effect::Off, [0; 3]));
            }
            self.prefs.profiles.push(Preset::selected(
                "Default",
                &[(d.clone(), vec![op])],
                &Default::default(),
            ));
            self.devices.push(d);
        }
    }

    fn device_label(&self, key: &str) -> String {
        if let Some(d) = self.devices.iter().find(|d| d.key == key) {
            return name(d).into();
        }
        self.prefs
            .profiles
            .iter()
            .find_map(|p| p.device_names.get(key))
            .map(|n| n.strip_prefix("Razer ").unwrap_or(n).to_string())
            .unwrap_or_else(|| "Disconnected device".into())
    }

    fn setup_selector(&mut self, u: &mut Ui, row: Rect) {
        let current = self.prefs.current_setup().map(|p| p.name.as_str());
        title(
            u.painter(),
            row.left(),
            row.center().y,
            "Current setup",
            14.,
            WHITE,
        );
        let bounds = Rect::from_min_max(row.left_top() + vec2(113., 0.), row.right_bottom());
        let field = choice(
            u,
            bounds,
            "current setup",
            current.unwrap_or("None"),
            14.,
            ICE,
        );
        let mut selection = None;
        if !self.busy && !self.read_only {
            menu(u, &field, |u| {
                u.set_width((bounds.width() - 16.).max(100.));
                ScrollArea::vertical().max_height(190.).show(u, |u| {
                    let setups = self.prefs.profiles.iter().filter(|p| p.device().is_none());
                    for (i, name) in std::iter::once(None)
                        .chain(setups.map(|p| Some(p.name.as_str())))
                        .enumerate()
                    {
                        let (_, r) = u.allocate_space(vec2(u.available_width(), 32.));
                        let label = name.unwrap_or("None");
                        let (response, hover, _) = hit(u, r, ("setup", i), label);
                        let active = current == name;
                        u.painter().rect_filled(
                            r,
                            7.,
                            WHITE.gamma_multiply(if active { 0.12 } else { 0.08 * hover }),
                        );
                        title(
                            u.painter(),
                            r.left() + 9.,
                            r.center().y,
                            &shortened(u.painter(), label, r.width() - 36., bold(14.)),
                            14.,
                            if active { ICE } else { WHITE },
                        );
                        if active {
                            glyph(
                                u.painter(),
                                pos2(r.right() - 13., r.center().y),
                                0xe73e,
                                13.,
                                MINT,
                            );
                        }
                        if response.clicked() {
                            selection = Some(name.map(str::to_owned));
                            u.memory_mut(|m| m.close_popup());
                        }
                    }
                });
            });
        }
        if let Some(name) = selection
            && name.as_deref() != current
            && self.select_setup(name.as_deref())
        {
            self.resume_setup(true);
        }
    }

    pub(super) fn profile_page(&mut self, u: &mut Ui, body: Rect, primary: Rect) {
        let p = u.painter().clone();
        let width = (body.width() - 16.) * 0.53;
        let left = at(body.left(), body.top(), width, body.height());
        let right = Rect::from_min_max(pos2(left.right() + 16., body.top()), body.right_bottom());
        for (r, heading) in [(left, "Device profiles"), (right, "Setups")] {
            self.pane(&p, r, 24.);
            p.rect_filled(r.shrink(1.), 23, C::from_black_alpha(122));
            title(&p, r.left() + 18., r.top() + 27., heading, 18., WHITE);
        }
        let can_save = !self.read_only && !self.writing;
        let mut changed_devices = 0;

        let has_profiles = self
            .prefs
            .profiles
            .iter()
            .any(|p| saved_device_key(p).is_some());
        if action(
            u,
            at(right.right() - 129., right.top() + 10., 113., 34.),
            "New setup",
            true,
            has_profiles && can_save,
        ) {
            self.open_setup(None, u.ctx());
        }

        let groups = profile_groups(&self.devices, &self.prefs.profiles);
        let mut selected = None;
        let mut details = None;
        let mut save_key = None;
        let mut new_profile = false;
        if groups.is_empty() {
            empty_state(
                &p,
                left.center(),
                0xe772,
                SKY,
                "No devices",
                "Connect a device to save its settings.",
            );
        }
        let mut expanded = self.expanded_profile_device.take().and_then(|key| {
            groups
                .iter()
                .find(|g| g.routes().any(|k| k == key))
                .map(|g| g.key.to_owned())
        });
        let mut list = list_inset(left);
        if !groups.is_empty() {
            label(
                &p,
                left.left() + 18.,
                left.top() + 54.,
                "Select a device to switch or save profiles.",
                14.,
                MUTED,
            );
            list.min.y += 24.;
        }
        // Keep a seven-device desk visible at the compact window size.
        // Extra devices scroll rather than shrinking the hit areas further.
        let row_height = (list.height() / groups.len().max(1) as f32 - 7.)
            .floor()
            .clamp(44., 58.);
        scroll(u, list, "saved devices", |u| {
            for (position, group) in groups.iter().enumerate() {
                let key = group.key;
                u.push_id(key, |u| {
                    let device = self.devices.iter().find(|d| d.key == key);
                    let available = device.is_some_and(|d| !d.waiting);
                    let draft = self.drafts.get(key);
                    let changed = device
                        .zip(draft)
                        .is_some_and(|(d, draft)| draft.profile_changed(d, &self.prefs, None));
                    changed_devices += usize::from(changed);
                    let profiles = group.routes().flat_map(|route| {
                        self.prefs
                            .profiles
                            .iter()
                            .enumerate()
                            .filter(move |(_, p)| saved_device_key(p) == Some(route))
                    });
                    let linked = self.prefs.current_setup().and_then(|s| s.links.get(key));
                    let current =
                        current_profile(profiles.clone().map(|(_, p)| p), device, draft, linked);
                    let summary;
                    let (text, color) = if device.is_none() {
                        ("Disconnected", MUTED)
                    } else if !available {
                        ("Sleeping", MUTED)
                    } else if changed
                        && (current.is_none() || draft.is_some_and(|s| !s.staged.is_empty()))
                    {
                        ("Unsaved changes", ORANGE)
                    } else if let Some(name) = current {
                        (name, MINT)
                    } else {
                        summary = match profiles.clone().count() {
                            0 => "No profiles".into(),
                            1 => "1 saved profile".into(),
                            n => format!("{n} saved profiles"),
                        };
                        (summary.as_str(), MUTED)
                    };
                    let open = expanded.as_deref() == Some(key);
                    // A user may collapse this row while a write is in flight.
                    let feedback = self.batch.as_ref().filter(|batch| {
                        !open
                            && profiles.clone().any(|(_, p)| batch.matches(p))
                            && batch.visible(u.ctx())
                    });
                    let header = device_heading(
                        u,
                        DeviceHeading {
                            title: &self.device_label(key),
                            icon: device.map_or(0xe772, device_icon),
                            online: available,
                            summary: text,
                            color,
                            expanded: open,
                            feedback: feedback.is_some(),
                        },
                        row_height,
                    );
                    if let Some(panel) = feedback.and_then(|batch| {
                        let status = at(
                            header.rect.right() - 135.,
                            header.rect.center().y - 18.,
                            96.,
                            36.,
                        );
                        batch.show(u, status, self.reduced)
                    }) {
                        details = Some(panel);
                    } else if header.clicked() {
                        expanded = (!open).then(|| key.to_owned());
                    }
                    let mut body = egui::collapsing_header::CollapsingState::load_with_default_open(
                        u.ctx(),
                        u.id().with("profile choices"),
                        false,
                    );
                    body.set_open(expanded.as_deref() == Some(key));
                    let reveal = header.id.with("reveal");
                    if header.clicked() && !open {
                        u.data_mut(|data| data.insert_temp(reveal, true));
                    }
                    let contents = body.show_body_unindented(u, |u| {
                        for (i, profile) in profiles {
                            let route = profile.device().unwrap();
                            let detail = profile.assignments[route]
                                .iter()
                                .map(change_text)
                                .collect::<Vec<_>>()
                                .join("  ·  ");
                            self.profile_row(
                                u,
                                i,
                                &group.describe(route, &detail),
                                &mut selected,
                                &mut details,
                            );
                        }
                        if let Some(d) = device.filter(|_| available) {
                            let (_, footer) = u.allocate_space(vec2(u.available_width(), 44.));
                            let save = at(
                                footer.right() - 6. - 140.,
                                footer.center().y - 17.,
                                140.,
                                34.,
                            );
                            let new = at(
                                if changed {
                                    save.left() - 122.
                                } else {
                                    save.right() - 114.
                                },
                                save.top(),
                                114.,
                                34.,
                            );
                            let has_settings =
                                draft.is_some_and(|s| !s.profile_options(d).is_empty());
                            if !has_settings {
                                label(
                                    u.painter(),
                                    footer.left() + 12.,
                                    footer.center().y,
                                    "No settings to save yet",
                                    14.,
                                    MUTED,
                                );
                                return;
                            }
                            if new.left() - footer.left() > 113. {
                                self.profile_saved_notice(u, key, new, footer.left() + 6.);
                            }
                            if action(u, new, "Save as new", false, can_save) {
                                new_profile = true;
                                save_key = Some(key.to_owned());
                            }
                            if changed && action(u, save, "Save to Default", true, can_save) {
                                save_key = Some(key.to_owned());
                            }
                        }
                    });
                    if let Some(content) = contents
                        && body.openness(u.ctx()) >= 1.
                        && u.data_mut(|data| data.remove_temp::<bool>(reveal))
                            .is_some()
                    {
                        let mut bounds = header.rect.union(content.response.rect);
                        bounds.max.y = bounds.bottom().min(bounds.top() + list.height());
                        u.scroll_to_rect(bounds, None);
                    }
                    if position + 1 < groups.len() {
                        let y = u.next_widget_position().y - 3.5;
                        u.painter().hline(
                            header.rect.left() + 8. ..=header.rect.right() - 8.,
                            y,
                            Stroke::new(1.0_f32, WHITE.gamma_multiply(0.12)),
                        );
                    }
                });
            }
        });
        self.expanded_profile_device = expanded;

        if changed_devices > 1 && action(u, primary, "Save session", false, can_save) {
            self.entry.clear();
            self.open_library_input(Overlay::Profile(self.profile_tasks().into()), u.ctx());
        }
        let mut inset = list_inset(right);
        let has_setups = self.prefs.profiles.iter().any(|p| p.device().is_none());
        if has_setups {
            self.setup_selector(
                u,
                at(inset.left() + 6., inset.top(), inset.width() - 12., 36.),
            );
            inset.min.y += 42.;
        }
        let help = if self.read_only {
            "Saving is disabled because Emerald could not read your preferences."
        } else if has_setups {
            "Applies when selected and each time Emerald starts."
        } else if !has_profiles {
            "Save a device profile to start a linked setup."
        } else {
            "Link profiles to this setup. Changes to a profile carry over to every setup that uses it."
        };
        inset.min.y += 12.
            + paragraph(
                &p,
                inset.left() + 6.,
                inset.top() + 4.,
                inset.width() - 12.,
                help,
                MUTED,
            );
        if !has_setups {
            empty_state(
                &p,
                inset.center(),
                0xf0e2,
                PROFILE_COLOR,
                "No saved setups",
                "Apply several profiles together.",
            );
        } else {
            scroll(u, inset, "setups list", |u| {
                for (i, preset) in self
                    .prefs
                    .profiles
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.device().is_none())
                {
                    let detail = if preset.links.is_empty() {
                        format!("Saved settings  ·  {} devices", preset.assignments.len())
                    } else {
                        preset
                            .links
                            .values()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("  +  ")
                    };
                    self.profile_row(u, i, &detail, &mut selected, &mut details);
                }
            });
        }
        if let Some(d) =
            save_key.and_then(|key| self.devices.iter().find(|d| d.key == key).cloned())
        {
            let draft = self.drafts.remove(&d.key).unwrap_or_default();
            if new_profile {
                self.open_device_profile(&d, &draft, u.ctx());
            } else {
                self.save_default(&d, &draft, u.ctx());
            }
            self.drafts.insert(d.key.clone(), draft);
        }
        if let Some(panel) = details {
            if matches!(panel, Overlay::Receipt(_)) {
                self.batch = None;
            }
            self.open(panel, u.ctx());
        }
        match selected {
            Some(RowAction::Open(index)) => {
                let profile = &self.prefs.profiles[index];
                if let Some(key) = profile.device() {
                    let plan = self.plan_profile(profile);
                    if !self.busy && !plan.tasks.is_empty() {
                        let target =
                            receipt::Target::Profile(Some(key.into()), profile.name.clone());
                        let issues = plan.issues();
                        self.send(Job::Write(plan.tasks));
                        if self.writing {
                            self.batch = Some(receipt::Batch::new(target, issues));
                        }
                    }
                } else {
                    let profile = profile.clone();
                    let plan = self.plan_profile(&profile);
                    if !self.apply_setup_plan(&profile.name, plan, true) {
                        self.open(Overlay::Apply(profile), u.ctx());
                    }
                }
            }
            Some(RowAction::Delete(index)) => self.open(Overlay::DeleteProfile(index), u.ctx()),
            None => {}
        }
    }

    fn profile_row(
        &self,
        u: &mut Ui,
        index: usize,
        detail: &str,
        selected: &mut Option<RowAction>,
        details: &mut Option<Overlay>,
    ) {
        u.push_id(index, |u| {
            let profile = &self.prefs.profiles[index];
            let (_, row) = u.allocate_space(vec2(u.available_width(), 61.));
            let setup = profile.device().is_none();
            let state = profile.device().map_or(ProfileState::Apply, |key| {
                ProfileState::for_device(
                    profile,
                    self.devices.iter().find(|d| d.key == key),
                    self.drafts.get(key),
                )
            });
            let feedback = self
                .batch
                .as_ref()
                .filter(|b| b.matches(profile) && b.visible(u.ctx()));
            let mut show_details = false;
            if let Some(open) = library_row(
                u,
                row,
                LibraryRow {
                    accent: if setup { PROFILE_COLOR } else { SKY },
                    name: &profile.name,
                    details: detail,
                    trigger: None,
                    open_label: feedback.is_none().then_some(state.label()),
                    can_open: !self.busy && state == ProfileState::Apply,
                    can_delete: !self.read_only && !self.writing && !profile.is_default(),
                    delete_label: if setup {
                        "Delete setup"
                    } else {
                        "Delete profile"
                    },
                    setup_details: setup.then_some(&mut show_details),
                },
            ) {
                *selected = Some(if open {
                    RowAction::Open(index)
                } else {
                    RowAction::Delete(index)
                });
            }
            if show_details {
                *details = Some(Overlay::Apply(profile.clone()));
            }
            if let Some(panel) =
                feedback.and_then(|b| b.show(u, row_action_rect(row), self.reduced))
            {
                *details = Some(panel);
            }
        });
    }

    pub(in crate::app) fn open_device_profile(&mut self, d: &Device, draft: &Draft, ctx: &Context) {
        let options = draft.profile_options(d);
        if options.is_empty() {
            self.open(Overlay::Messages(
                "No settings to save yet".into(),
                format!("Choose a setting for {} on the Devices page, then select Save. You can save before applying it.", name(d))
            ), ctx);
            return;
        }
        self.entry.clear();
        self.open_library_input(Overlay::Profile(vec![(d.clone(), options)].into()), ctx);
    }

    pub(in crate::app) fn profile_body_height(&self, overlay: &Overlay) -> Option<f32> {
        match overlay {
            Overlay::Profile(_) => Some(if self.modal_error.is_empty() {
                126.
            } else {
                168.
            }),
            Overlay::Setup(index) => {
                let rows = self
                    .setup_choices()
                    .values()
                    .map(|choices| choices.len() + 1)
                    .sum();
                Some(setup_header(*index) + 122. + option_height(rows))
            }
            _ => None,
        }
    }

    fn profile_help(&self, u: &Ui, r: Rect, help: &str) {
        let bounds = at(r.left(), r.bottom() - 96., r.width(), 45.);
        let (text, color) = if self.modal_error.is_empty() {
            (help, MUTED)
        } else {
            u.interact(bounds, u.id().with("profile error"), Sense::hover())
                .on_hover_text(&self.modal_error);
            (self.modal_error.as_str(), ORANGE)
        };
        paragraph(
            &u.painter().with_clip_rect(bounds),
            bounds.left(),
            bounds.top(),
            bounds.width(),
            text,
            color,
        );
    }

    pub(super) fn save_profile_modal(&mut self, u: &mut Ui, r: Rect, tasks: &[service::Task]) {
        let p = u.painter().clone();
        let top = r.top();
        let x = r.left();
        let single = tasks.len() == 1;
        title(
            &p,
            x,
            top + 9.,
            if single {
                name(&tasks[0].0)
            } else {
                "Session name"
            },
            15.,
            WHITE,
        );
        let key = &tasks[0].0.key;
        let input = field(
            u,
            at(x, top + 24., r.width(), 40.),
            "profile name",
            &mut self.entry,
            if single {
                "Profile name"
            } else {
                "Session name"
            },
            80,
        );
        focus_new_field(&input);
        if input.changed() {
            self.modal_error.clear();
        }
        if !self.modal_error.is_empty() {
            self.profile_help(u, r, "");
        }
        let existing = single
            .then(|| {
                self.prefs.profiles.iter().position(|p| {
                    p.device() == Some(key.as_str())
                        && p.name.eq_ignore_ascii_case(self.entry.trim())
                })
            })
            .flatten();
        let label = if existing.is_some() {
            "Update profile"
        } else if single {
            "Save profile"
        } else {
            "Save session"
        };
        if self.save_actions(u, r, label, !self.entry.trim().is_empty()) {
            let mut prefs = self.prefs.clone();
            let changes = Preset::selected(self.entry.trim(), tasks, &Default::default());
            let saved_index = if let Some(i) = existing {
                merge_device(&mut prefs.profiles[i], changes);
                i
            } else {
                if !self.valid_name(&changes.name) {
                    return;
                }
                prefs.profiles.push(changes);
                prefs.profiles.len() - 1
            };
            if self.save(prefs) {
                if single && self.page == Page::Devices {
                    let saved = self.prefs.profiles[saved_index].name.clone();
                    let at = u.input(|i| i.time);
                    u.ctx().data_mut(|data| {
                        data.insert_temp(Id::new("saved profile notice"), (key.clone(), saved, at));
                    });
                }
                self.closing = true;
            }
        }
    }

    pub(in crate::app) fn save_default(&mut self, d: &Device, draft: &Draft, ctx: &Context) {
        let options = draft.profile_options(d);
        if options.is_empty() {
            self.open(
                Overlay::Messages(
                    "No settings to save yet".into(),
                    format!("No settings are available for {} yet.", name(d)),
                ),
                ctx,
            );
            return;
        }
        let mut prefs = self.prefs.clone();
        let index = prefs.ensure_default(d);
        let changes = Preset::selected("Default", &[(d.clone(), options)], &Default::default());
        merge_device(&mut prefs.profiles[index], changes);
        if self.save(prefs) {
            let time = ctx.input(|i| i.time);
            ctx.data_mut(|data| {
                data.insert_temp(
                    Id::new("saved profile notice"),
                    (d.key.clone(), String::from("Default"), time),
                )
            });
        } else {
            self.open(
                Overlay::Messages(
                    "Profile could not be saved".into(),
                    self.modal_error.clone(),
                ),
                ctx,
            );
        }
    }

    pub(in crate::app) fn profile_saved_notice(&self, u: &Ui, key: &str, save: Rect, left: f32) {
        type Notice = (String, String, f64);
        let id = Id::new("saved profile notice");
        let Some((device, name, at)) = u.ctx().data(|d| d.get_temp::<Notice>(id)) else {
            return;
        };
        let remaining = at + 4. - u.input(|i| i.time);
        if remaining <= 0. {
            u.ctx().data_mut(|d| d.remove::<Notice>(id));
        } else if key == device {
            let x = save.left() - 12.;
            let text = shortened(
                u.painter(),
                &format!("Saved · {name}"),
                x - left,
                FontId::proportional(14.),
            );
            let alpha = if self.reduced {
                1.
            } else {
                (remaining as f32 * 4.).min(1.)
            };
            right(
                u.painter(),
                x,
                save.center().y,
                &text,
                14.,
                MINT.gamma_multiply(alpha),
            );
            if remaining > 0.25 {
                u.ctx()
                    .request_repaint_after(Duration::from_secs_f64(remaining - 0.25));
            } else {
                u.ctx().request_repaint_after(Duration::from_millis(16));
            }
        }
    }

    fn save_actions(&mut self, u: &Ui, r: Rect, save: &str, ready: bool) -> bool {
        let y = r.bottom() - 43.;
        if action(u, at(r.right() - 240., y, 96., 42.), "Cancel", false, true) {
            self.closing = true;
        }
        action(
            u,
            at(r.right() - 132., y, 132., 42.),
            save,
            true,
            !self.read_only && ready,
        )
    }

    fn valid_name(&mut self, name: &str) -> bool {
        if name.is_empty() {
            self.modal_error = "Enter a name.".into();
        } else if self
            .prefs
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name))
        {
            self.modal_error = "A profile or setup already uses this name.".into();
        } else {
            return true;
        }
        false
    }

    pub(super) fn open_setup(&mut self, index: Option<usize>, ctx: &Context) {
        self.setup_edit = index
            .map(|i| self.prefs.profiles[i].clone())
            .unwrap_or_default();
        if index.is_some() {
            self.open(Overlay::Setup(index), ctx);
        } else {
            self.open_library_input(Overlay::Setup(None), ctx);
        }
    }

    fn setup_choices(&self) -> BTreeMap<String, Vec<String>> {
        let mut groups = BTreeMap::<String, Vec<String>>::new();
        for profile in &self.prefs.profiles {
            if let Some(key) = saved_device_key(profile) {
                groups
                    .entry(key.into())
                    .or_default()
                    .push(profile.name.clone());
            }
        }
        for (key, current) in &self.setup_edit.links {
            let choices = groups.entry(key.clone()).or_default();
            if !choices.contains(current) {
                choices.push(current.clone());
            }
        }
        groups
    }

    pub(super) fn setup_modal(&mut self, u: &mut Ui, r: Rect, index: Option<usize>) {
        let p = u.painter().clone();
        let top = r.top();
        let x = r.left();
        if index.is_none() {
            title(&p, x, top + 9., "Setup name", 14., WHITE);
            let input = field(
                u,
                at(x, top + 22., r.width(), 40.),
                "setup name",
                &mut self.setup_edit.name,
                "e.g. Gaming",
                80,
            );
            focus_new_field(&input);
            if input.changed() {
                self.modal_error.clear();
            }
        } else {
            title(
                &p,
                x,
                top + 24.,
                &shortened(&p, &self.setup_edit.name, r.width(), bold(18.)),
                18.,
                WHITE,
            );
        }
        let y = top + setup_header(index);
        title(&p, x, y, "One profile per connection", 14., WHITE);
        right(
            &p,
            r.right(),
            y,
            &format!("{} linked", self.setup_edit.links.len()),
            13.,
            MUTED,
        );
        let choices = self.setup_choices();
        scroll(
            u,
            at(x, y + 18., r.width(), r.bottom() - y - 122.),
            "linked profiles",
            |u| {
                let mut headings = profile_groups(&self.devices, &self.prefs.profiles);
                // Keep broken links visible so the user can remove them.
                for key in choices.keys() {
                    if !headings.iter().any(|g| g.routes().any(|k| k == key)) {
                        headings.push(ProfileGroup {
                            key,
                            alternates: Vec::new(),
                        });
                    }
                }
                for group in headings {
                    if !group.routes().any(|k| choices.contains_key(k)) {
                        continue;
                    }
                    let heading = self.device_label(group.key);
                    u.push_id(group.key, |u| {
                        u.label(RichText::new(heading).font(bold(14.)).color(SKY));
                        for key in group.routes() {
                            for profile in choices.get(key).into_iter().flatten() {
                                let mut selected = self.setup_edit.links.get(key) == Some(profile);
                                if u.checkbox(&mut selected, group.describe(key, profile))
                                    .changed()
                                {
                                    if selected {
                                        self.setup_edit
                                            .links
                                            .insert(key.to_owned(), profile.clone());
                                    } else {
                                        self.setup_edit.links.remove(key);
                                    }
                                }
                            }
                        }
                    });
                }
            },
        );
        let valid = self
            .setup_edit
            .targets(&self.prefs.profiles)
            .values()
            .all(Option::is_some);
        self.profile_help(
            u, r,
            if valid {
                "A setup always uses the latest settings in each linked profile. Devices you leave out stay unchanged."
            } else {
                "Deselect or replace the unavailable device profile."
            },
        );
        if self.save_actions(
            u,
            r,
            "Save setup",
            valid && !self.setup_edit.links.is_empty(),
        ) {
            let mut setup = self.setup_edit.clone();
            let mut prefs = self.prefs.clone();
            if let Some(i) = index {
                prefs.profiles[i] = setup;
            } else {
                setup.name = setup.name.trim().to_owned();
                if !self.valid_name(&setup.name) {
                    return;
                }
                prefs.profiles.push(setup);
            }
            if self.save(prefs) {
                self.closing = true;
            }
        }
    }

    pub(super) fn review_targets(&self, u: &mut Ui, r: Rect, preset: &Preset, plan: &ProfilePlan) {
        scroll(u, r, "review profile targets", |u| {
            for (key, saved) in preset.targets(&self.prefs.profiles) {
                let w = u.available_width();
                let active = plan.tasks.iter().find(|(d, _)| d.key == key);
                let mut settings = match active {
                    Some((_, changes)) => changes
                        .iter()
                        .map(change_text)
                        .collect::<Vec<_>>()
                        .join("  ·  "),
                    None if saved.is_none() => "Profile unavailable".into(),
                    None => {
                        let reason = match self.devices.iter().find(|d| d.key == key) {
                            None => "Disconnected",
                            Some(d) if d.waiting => "Sleeping",
                            _ => "Unsupported",
                        };
                        format!(
                            "{reason} · Skipped\n{}",
                            saved
                                .unwrap_or_default()
                                .iter()
                                .map(change_text)
                                .collect::<Vec<_>>()
                                .join("  ·  ")
                        )
                    }
                };
                if let Some(link) = preset.links.get(key) {
                    settings = format!("{link}\n{settings}");
                }
                let p = u.painter().clone();
                let description = p.layout(settings, FontId::proportional(13.), MUTED, w - 24.);
                let (_, row) = u.allocate_space(vec2(w, 36. + description.size().y));
                glass(&p, row, 10., 0., 0., c(0x17222b));
                title(
                    &p,
                    row.left() + 12.,
                    row.top() + 15.,
                    &shortened(&p, &self.device_label(key), w - 24., bold(14.)),
                    14.,
                    if active.is_some() { WHITE } else { ORANGE },
                );
                p.galley(row.left_top() + vec2(12., 26.), description, MUTED);
            }
        });
    }
}

fn merge_device(existing: &mut Preset, updates: Preset) {
    if existing.device().is_some() && existing.device() == updates.device() {
        existing.device_names.extend(updates.device_names);
        for (key, changes) in updates.assignments {
            for op in changes {
                service::set(existing.assignments.get_mut(&key).unwrap(), op);
            }
        }
    }
}

#[test]
fn cable_and_dock_share_one_heading_but_keep_their_own_profiles() {
    let cable = Device {
        key: r"usb\vid_1532&pid_00aa\one|00aa|".into(),
        pid: 0xaa,
        kind: Kind::Mouse,
        ..Default::default()
    };
    let mouse = Device {
        key: r"usb\vid_1532&pid_00a4\two|00ab|".into(),
        pid: 0xab,
        kind: Kind::Mouse,
        ..Default::default()
    };
    let dock = Device {
        key: r"usb\vid_1532&pid_00a4\two|00a4|".into(),
        pid: 0xa4,
        kind: Kind::Dock,
        ..Default::default()
    };
    let mut prefs = Prefs::default();
    for (device, dpi) in [(&cable, 700), (&mouse, 400)] {
        prefs.profiles.push(Preset::selected(
            "Default",
            &[(device.clone(), vec![Change::Dpi(dpi, dpi)])],
            &Default::default(),
        ));
    }
    let profiles = &prefs.profiles;
    for (active, other) in [(&mouse, &cable), (&cable, &mouse)] {
        let devices = [active.clone(), dock.clone()];
        let groups = profile_groups(&devices, profiles);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].key, active.key);
        assert_eq!(groups[0].alternates, [other.key.as_str()]);
        assert_eq!(groups[1].key, dock.key);
        assert_eq!(
            groups[0].describe(&mouse.key, "Default"),
            "Mouse Dock Pro  ·  Default"
        );
        assert_eq!(
            groups[0].describe(&cable.key, "Default"),
            "USB cable  ·  Default"
        );
        let alternate = &profiles[prefs.default_index(&other.key).unwrap()];
        assert_eq!(
            ProfileState::for_device(alternate, Some(active), None),
            ProfileState::Unavailable
        );
    }
    let mut sleeping = mouse.clone();
    sleeping.waiting = true;
    assert_eq!(
        profile_groups(&[sleeping.clone(), cable.clone()], profiles)[0].key,
        cable.key
    );
    assert_eq!(profile_groups(&[sleeping], profiles)[0].key, mouse.key);
    assert_eq!(profile_groups(&[], profiles).len(), 1);
    assert_eq!(profile_groups(&[mouse, cable], profiles).len(), 2);
}

#[test]
fn ambiguous_or_unrelated_profile_routes_stay_separate() {
    let devices =
        ["one|00ab|", "two|00ab|", "three|00aa|", "four|00cc|", "old"].map(|key| Device {
            key: key.into(),
            name: "Basilisk V3 Pro".into(),
            ..Default::default()
        });
    let mut prefs = Prefs::default();
    for d in &devices {
        let i = prefs.ensure_default(d);
        prefs.profiles[i]
            .assignments
            .insert(d.key.clone(), vec![Change::Dpi(700, 700)]);
    }
    assert_eq!(
        profile_groups(&devices[..1], &prefs.profiles).len(),
        devices.len()
    );
    assert_eq!(profile_groups(&[], &prefs.profiles[..2]).len(), 2);
    assert_eq!(
        profile_groups(&devices[0..1], &prefs.profiles[3..]).len(),
        3
    );
}

#[test]
fn all_catalog_connections_group_by_model_and_distinct_transport() {
    let mut models = BTreeMap::<_, Vec<_>>::new();
    for line in include_str!("../../docs/lighting-compatibility.md").lines() {
        let Some(row) = line.strip_prefix("| 0x") else {
            continue;
        };
        let mut columns = row.split(" | ");
        let pid = u16::from_str_radix(columns.next().unwrap(), 16).unwrap();
        let name = columns.next().unwrap();
        let transport = columns.next().unwrap();
        let key = format!(r"usb\vid_1532&pid_{pid:04x}\sample|{pid:04x}|");
        let (family, route) = crate::hardware::profile_route(&key).unwrap();
        assert_eq!(family, name);
        let label = match transport {
            "Cable" | "USB" | "Usb" => "USB cable",
            "Receiver" => "Wireless receiver",
            "Bluetooth" => "Bluetooth",
            _ => panic!("Unknown transport {transport}"),
        };
        assert_eq!(route.label(), label, "{name} ({pid:04X})");
        if !gamepad::supported(pid) {
            models.entry(name).or_default().push((
                Device {
                    pid,
                    key,
                    ..Default::default()
                },
                label,
            ));
        }
    }
    let mut covered = 0;
    for (family, connections) in models {
        let mut grouped = false;
        for (live, a) in &connections {
            for (offline, b) in &connections {
                if live.pid == offline.pid {
                    continue;
                }
                let profiles = [Preset::selected(
                    "Default",
                    &[(offline.clone(), vec![Change::Brightness(50)])],
                    &Default::default(),
                )];
                let groups = profile_groups(std::slice::from_ref(live), &profiles);
                assert_eq!(groups[0].key, live.key);
                if a == b {
                    assert_eq!(groups.len(), 2, "{family}");
                } else {
                    assert_eq!(groups.len(), 1, "{family}");
                    assert_eq!(groups[0].alternates, [offline.key.as_str()]);
                    grouped = true;
                }
            }
        }
        covered += usize::from(grouped);
    }
    assert!(covered >= 36);
}

#[test]
fn mouse_can_use_cable_dock_and_receiver_in_any_order() {
    let devices = [
        r"usb\vid_1532&pid_00aa\cable|00aa|",
        r"usb\vid_1532&pid_00a4\dock|00ab|",
        r"usb\vid_1532&pid_00ab\receiver|00ab|",
    ]
    .map(|key| Device {
        key: key.into(),
        ..Default::default()
    });
    let profiles = devices.each_ref().map(|device| {
        Preset::selected(
            "Default",
            &[(device.clone(), vec![Change::Brightness(50)])],
            &Default::default(),
        )
    });
    for live in &devices {
        let groups = profile_groups(std::slice::from_ref(live), &profiles);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].key, live.key);
        assert_eq!(groups[0].routes().count(), 3);
        for device in &devices {
            assert!(groups[0].routes().any(|k| k == device.key));
        }
    }
    assert_eq!(profile_groups(&devices[..2], &profiles).len(), 3);
}

#[test]
fn unused_defaults_do_not_leave_empty_disconnected_rows() {
    for key in [
        "one|0501|",
        "two|0228|",
        "mat|0c04|",
        "mic|056f|",
        "unknown",
    ] {
        let device = Device {
            key: key.into(),
            ..Default::default()
        };
        let mut prefs = Prefs::default();
        let i = prefs.ensure_default(&device);
        assert!(profile_groups(&[], &prefs.profiles).is_empty());
        assert_eq!(
            profile_groups(std::slice::from_ref(&device), &prefs.profiles).len(),
            1
        );
        prefs.profiles[i]
            .assignments
            .insert(key.into(), vec![Change::Brightness(50)]);
        assert_eq!(profile_groups(&[], &prefs.profiles).len(), 1);
    }
}

#[test]
fn short_profiles_fit_without_a_tall_empty_list() {
    assert_eq!(option_height(5), 125.);
    assert_eq!(option_height(20), option_height(10));
    assert_eq!(change_text(&Change::Dpi(1200, 1200)), "1,200 DPI");
    assert_eq!(change_text(&Change::Dpi(800, 1200)), "800 × 1,200 DPI");
    assert_eq!(change_text(&Change::Rate(1000)), "Polling rate · 1,000 Hz");
    assert_eq!(change_text(&Change::Idle(180)), "Sleep after 3 minutes");
    assert_eq!(change_text(&Change::Idle(60)), "Sleep after 1 minute");
}

#[test]
fn dpi_capture_uses_current_values_then_pending_edits_without_applying() {
    let device = Device {
        dpi_max: Some(30000),
        rates: vec![500],
        ..Default::default()
    };
    let mut draft = Draft::default();
    draft.applied(&Change::Dpi(400, 400));
    draft.live.dpi = Some((800, 800));
    draft.live.rate = Some(500);
    assert!(
        draft
            .profile_options(&device)
            .contains(&Change::Dpi(800, 800))
    );
    draft.edit(Change::Dpi(900, 1200));
    assert_eq!(
        draft.profile_options(&device),
        [Change::Rate(500), Change::Dpi(900, 1200)]
    );
    assert_eq!(draft.live.dpi, Some((800, 800)));
    assert_eq!(draft.staged, [Change::Dpi(900, 1200)]);
}

#[test]
fn saved_studio_lighting_preserves_the_complete_scene_and_yields_to_new_edits() {
    let device = Device {
        kind: Kind::Keyboard,
        pid: 0x0228,
        key: "board".into(),
        effects: vec![Effect::Wave, Effect::Off],
        ..Default::default()
    };
    let mut leds = vec![Brush::default(); device.led_count()];
    leds[57].color = [8, 51, 75];
    let scene = std::sync::Arc::new(crate::model::Scene {
        layers: vec![],
        name: "Ocean".into(),
        leds,
    });
    let mut draft = Draft::default();
    draft.live.studio = Some(scene.clone());
    let profile = Preset::selected(
        "Keys",
        &[(device.clone(), draft.profile_options(&device))],
        &Default::default(),
    );
    let stored: Preset = serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
    assert!(stored.assignments["board"].contains(&Change::Studio(scene.clone())));
    draft.edit(Change::Light(Effect::Off, [0; 3]));
    assert!(
        !draft
            .profile_options(&device)
            .contains(&Change::Studio(scene))
    );
}

#[test]
fn setups_resolve_updated_children_after_reload_and_keep_unselected_settings() {
    let mut profiles: Vec<Preset> = serde_json::from_str(
        r#"[
        {"name":"Aim","assignments":{"m":[{"Dpi":[400,400]},{"Rate":500}]}},
        {"name":"Glow","assignments":{"k":[{"Brightness":120}]}},
        {"name":"Old","assignments":{"k":[{"Brightness":160}],"m":[{"Dpi":[800,800]}]}}
    ]"#,
    )
    .unwrap();
    let setup = Preset {
        name: "Night".into(),
        links: [("m".into(), "Aim".into()), ("k".into(), "Glow".into())].into(),
        ..Default::default()
    };
    assert!(setup.device().is_none());
    profiles.push(setup);
    let updates = Preset {
        assignments: [("m".into(), vec![Change::Dpi(1600, 1200)])].into(),
        ..Default::default()
    };
    merge_device(&mut profiles[0], updates);
    let mut profiles: Vec<Preset> =
        serde_json::from_slice(&serde_json::to_vec(&profiles).unwrap()).unwrap();
    let resolved = profiles[3].targets(&profiles);
    assert_eq!(
        resolved["m"].unwrap(),
        [Change::Rate(500), Change::Dpi(1600, 1200)]
    );
    assert_eq!(resolved["k"].unwrap(), [Change::Brightness(120)]);
    assert_eq!(
        profiles[2].targets(&profiles)["m"].unwrap(),
        [Change::Dpi(800, 800)]
    );
    profiles.push(profiles[0].clone());
    assert!(profiles[3].targets(&profiles)["m"].is_none());
    profiles.pop();
    for bad in ["Missing", "Glow", "Night", "Old"] {
        profiles[3].links.insert("m".into(), bad.into());
        assert!(profiles[3].targets(&profiles)["m"].is_none());
    }
}

#[test]
fn default_profiles_are_scoped_to_each_device_and_survive_reload() {
    let mut prefs = Prefs::default();
    let mut setup = Preset::default();
    for (key, brightness) in [("mouse", 85), ("keyboard", 31)] {
        let d = Device {
            key: key.into(),
            ..Device::default()
        };
        let index = prefs.ensure_default(&d);
        assert_eq!(prefs.ensure_default(&d), index);
        prefs.profiles[index]
            .assignments
            .get_mut(key)
            .unwrap()
            .push(Change::Brightness(brightness));
        setup.links.insert(key.into(), "Default".into());
    }
    let loaded: Prefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
    let targets = setup.targets(&loaded.profiles);
    assert_eq!(targets["mouse"].unwrap(), [Change::Brightness(85)]);
    assert_eq!(targets["keyboard"].unwrap(), [Change::Brightness(31)]);
}
#[test]
fn current_profile_uses_readings_and_acknowledged_write_only_settings() {
    let mut draft = Draft::default();
    let level = Change::Brightness(120);
    draft.edit(level.clone());
    assert!(!draft.matches_profile(&level));
    draft.accepted.push(level.clone());
    assert!(draft.matches_profile(&level));
    draft.live.brightness = Some(80);
    assert!(!draft.matches_profile(&level));
    draft.live.brightness = Some(120);
    assert!(draft.matches_profile(&level));
}

#[test]
fn device_heading_requires_a_live_match_and_prefers_the_active_link() {
    let mut d = Device {
        key: "mouse".into(),
        dpi_max: Some(30000),
        ..Device::default()
    };
    let mut draft = Draft::default();
    draft.live.dpi = Some((700, 700));
    let profiles = [("Default", 700), ("Work", 700), ("Precision", 400)].map(|(name, dpi)| {
        Preset::selected(
            name,
            &[(d.clone(), vec![Change::Dpi(dpi, dpi)])],
            &Default::default(),
        )
    });
    let selected = String::from("Work");
    let current = |device: &Device, draft: &Draft, preferred: Option<&String>| {
        current_profile(profiles.iter(), Some(device), Some(draft), preferred)
    };
    assert_eq!(current(&d, &draft, None), Some("Default"));
    assert_eq!(current(&d, &draft, Some(&selected)), Some("Work"));
    draft.live.dpi = Some((400, 400));
    assert_eq!(current(&d, &draft, Some(&selected)), Some("Precision"));
    d.waiting = true;
    assert_eq!(current(&d, &draft, None), None);
    d.waiting = false;
    draft.live.dpi = None;
    assert_eq!(current(&d, &draft, None), None);
    assert_eq!(
        ProfileState::for_device(&profiles[0], None, Some(&draft)),
        ProfileState::Offline
    );
    d.dpi_max = None;
    assert_eq!(
        ProfileState::for_device(&profiles[0], Some(&d), Some(&draft)),
        ProfileState::Unavailable
    );
}

#[test]
fn empty_firefly_preset_gets_a_wave_without_claiming_it_is_running() {
    let d = Device {
        pid: 0x0c04,
        kind: Kind::Mat,
        effects: vec![Effect::Wave],
        ..Default::default()
    };
    let draft = Draft {
        previous_wave: Some(65),
        ..Default::default()
    };
    assert_eq!(draft.initial_profile_options(&d), [Change::TimedWave(65)]);
    assert!(!draft.matches_profile(&Change::TimedWave(65)));
}

#[test]
fn save_only_shows_for_unsaved_edits_on_the_affected_device() {
    let mut prefs = Prefs::default();
    let device = Device {
        key: "mouse".into(),
        dpi_max: Some(30000),
        rates: vec![500],
        ..Default::default()
    };
    let i = prefs.ensure_default(&device);
    prefs.profiles[i].assignments.insert(
        device.key.clone(),
        vec![Change::Rate(500), Change::Dpi(800, 800)],
    );
    let mut draft = Draft::default();
    draft.live.dpi = Some((800, 800));
    draft.live.rate = Some(500);
    let original = Change::Dpi(800, 800);
    let new = Change::Dpi(1200, 1200);
    assert!(!draft.profile_changed(&device, &prefs, None));
    assert!(draft.profile_changed(&device, &prefs, Some(&new)));
    draft.edit(new.clone());
    assert!(draft.profile_changed(&device, &prefs, None));
    assert!(!draft.profile_changed(&device, &prefs, Some(&original)));
    draft.edit(original.clone());
    assert!(!draft.profile_changed(&device, &prefs, None));
    draft.applied(&original);
    draft.live.dpi = Some((1200, 1200));
    draft.applied(&new);
    assert!(draft.profile_changed(&device, &prefs, None));
    let update = Preset::selected(
        "Default",
        &[(device.clone(), draft.profile_options(&device))],
        &Default::default(),
    );
    merge_device(&mut prefs.profiles[i], update);
    assert!(!draft.profile_changed(&device, &prefs, None));
    draft.edit(original);
    assert!(draft.profile_changed(&device, &prefs, None));
}

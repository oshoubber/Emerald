use super::*;

// An option row is 18 points tall with 7 points of scroll-area spacing.
// Cap the visible list so larger profiles still fit at compact window sizes.
fn option_height(rows: usize) -> f32 {
    25. * rows.clamp(1, 10) as f32
}

fn setup_header(index: Option<usize>) -> f32 {
    if index.is_none() { 83. } else { 61. }
}

impl Draft {
    // Capture only readings the device actually returned. Pending edits win,
    // while session history fills in write-only settings such as key maps.
    fn profile_options(&self, d: &Device) -> Vec<Change> {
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
            d.blackwidow().then(|| Change::Keyboard(v.keyboard.clone())),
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
            key: "preview-mouse".into(),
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
            self.open_device_profile(&mouse, &draft, Some(Tab::Mouse), ctx);
            self.entry = "Fast tracking".into();
        }
        self.drafts.insert(mouse.key, draft);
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
        let has_sessions = self
            .devices
            .iter()
            .filter(|d| {
                self.drafts
                    .get(&d.key)
                    .is_some_and(|s| !s.applied.is_empty() || !s.staged.is_empty())
            })
            .count()
            > 1;
        if has_sessions && action(u, primary, "Save session", false, can_save) {
            self.entry.clear();
            self.profile_update = None;
            self.profile_excluded.clear();
            self.open_library_input(Overlay::Profile(self.profile_tasks().into()), u.ctx());
        }

        let has_profiles = self.prefs.profiles.iter().any(|p| p.device().is_some());
        if action(
            u,
            at(right.right() - 129., right.top() + 10., 113., 34.),
            "New setup",
            true,
            has_profiles && can_save,
        ) {
            self.open_setup(None, u.ctx());
        }

        let mut keys: Vec<&str> = self.devices.iter().map(|d| d.key.as_str()).collect();
        for key in self.prefs.profiles.iter().filter_map(Preset::device) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        let mut selected = None;
        let mut save_key = None;
        if keys.is_empty() {
            empty_state(
                &p,
                left.center(),
                0xe772,
                SKY,
                "No devices",
                "Connect a device to save its settings.",
            );
        }
        scroll(u, list_inset(left), "saved devices", |u| {
            for key in keys {
                u.push_id(key, |u| {
                    let device = self.devices.iter().find(|d| d.key == key);
                    let available = device.is_some_and(|d| !d.waiting);
                    let (_, row) = u.allocate_space(vec2(u.available_width(), 46.));
                    let p = u.painter();
                    let save = at(row.right() - 116., row.center().y - 16., 112., 32.);
                    p.circle_filled(
                        pos2(row.left() + 10., row.center().y),
                        3.5,
                        if available { MINT } else { MUTED },
                    );
                    title(
                        p,
                        row.left() + 23.,
                        row.center().y,
                        &shortened(p, &self.device_label(key), row.width() - 147., bold(15.)),
                        15.,
                        WHITE,
                    );
                    if available {
                        if action(u, save, "Save profile", false, can_save) {
                            save_key = Some(key.to_owned());
                        }
                    } else {
                        label(
                            p,
                            save.left() + 8.,
                            save.center().y,
                            if device.is_some() {
                                "Sleeping"
                            } else {
                                "Disconnected"
                            },
                            13.,
                            MUTED,
                        );
                    }
                    for (i, profile) in self
                        .prefs
                        .profiles
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.device() == Some(key))
                    {
                        let detail = profile.assignments[key]
                            .iter()
                            .map(change_text)
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                        self.profile_row(u, i, &detail, &mut selected);
                    }
                });
            }
        });

        let mut inset = list_inset(right);
        let help = if self.read_only {
            "Saving is disabled because Emerald could not read your preferences."
        } else if !has_profiles {
            "Save a device profile to start a linked setup."
        } else {
            "Link one profile per device. Updates to those profiles carry over to every linked setup."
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
        if self.prefs.profiles.iter().all(|p| p.device().is_some()) {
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
                    self.profile_row(u, i, &detail, &mut selected);
                }
            });
        }
        if let Some(d) =
            save_key.and_then(|key| self.devices.iter().find(|d| d.key == key).cloned())
        {
            let draft = self.drafts.remove(&d.key).unwrap_or_default();
            self.open_device_profile(&d, &draft, None, u.ctx());
            self.drafts.insert(d.key.clone(), draft);
        }
        match selected {
            Some(RowAction::Open(index)) => {
                self.open(Overlay::Apply(self.prefs.profiles[index].clone()), u.ctx())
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
    ) {
        u.push_id(index, |u| {
            let profile = &self.prefs.profiles[index];
            let (_, row) = u.allocate_space(vec2(u.available_width(), 61.));
            let setup = profile.device().is_none();
            if let Some(open) = library_row(
                u,
                row,
                if setup { PROFILE_COLOR } else { SKY },
                &profile.name,
                detail,
                None,
                "Review",
                true,
                !self.read_only,
                if setup {
                    "Delete setup"
                } else {
                    "Delete profile"
                },
            ) {
                *selected = Some(if open {
                    RowAction::Open(index)
                } else {
                    RowAction::Delete(index)
                });
            }
        });
    }

    pub(in crate::app) fn open_device_profile(
        &mut self,
        d: &Device,
        draft: &Draft,
        tab: Option<Tab>,
        ctx: &Context,
    ) {
        let mut options = draft.profile_options(d);
        if options.is_empty() {
            self.open(Overlay::Messages(
                "No settings to save yet".into(),
                format!("Choose a setting for {} on the Devices page, then select Save to profile. You can save before applying it.", name(d))
            ), ctx);
            return;
        }
        options.sort_by_key(|op| {
            (
                !tab.is_none_or(|t| t.contains(op)),
                !draft.staged.contains(op),
                !matches!(op, Change::Dpi(..)),
            )
        });
        let pending = options
            .iter()
            .any(|op| tab.is_none_or(|t| t.contains(op)) && draft.staged.contains(op));
        self.profile_excluded = options
            .iter()
            .enumerate()
            .filter(|(_, op)| {
                !tab.is_none_or(|t| t.contains(op)) || (pending && !draft.staged.contains(op))
            })
            .map(|(j, _)| (0, j))
            .collect();
        self.entry.clear();
        self.profile_update = None;
        self.open_library_input(Overlay::Profile(vec![(d.clone(), options)].into()), ctx);
    }

    pub(in crate::app) fn profile_body_height(&self, overlay: &Overlay) -> Option<f32> {
        match overlay {
            Overlay::Profile(tasks) => {
                let headings = if tasks.len() == 1 { 0 } else { tasks.len() };
                let rows = tasks.iter().map(|(_, ops)| ops.len()).sum::<usize>() + headings;
                Some(209. + option_height(rows))
            }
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
        let mut name_width = r.width();
        if single {
            let existing: Vec<_> = self
                .prefs
                .profiles
                .iter()
                .enumerate()
                .filter(|(_, p)| p.device() == Some(key.as_str()))
                .collect();
            if !existing.is_empty() {
                let width = if self.profile_update.is_some() {
                    r.width()
                } else {
                    138.
                };
                let mut child =
                    u.new_child(UiBuilder::new().max_rect(at(x, top + 22., width, 40.)));
                child.spacing_mut().interact_size.y = 40.;
                let before = self.profile_update;
                ComboBox::from_id_salt("destination profile")
                    .width(width)
                    .selected_text(before.map_or_else(
                        || "New profile".to_string(),
                        |i| shortened(&p, &self.prefs.profiles[i].name, width - 48., bold(15.)),
                    ))
                    .show_ui(&mut child, |u| {
                        u.selectable_value(&mut self.profile_update, None, "New profile");
                        for (i, preset) in existing {
                            u.selectable_value(
                                &mut self.profile_update,
                                Some(i),
                                shortened(&p, &preset.name, 360., bold(14.)),
                            )
                            .on_hover_text(&preset.name);
                        }
                    });
                if self.profile_update != before {
                    self.modal_error.clear();
                    u.ctx().request_repaint();
                    return;
                }
                name_width -= width + 10.;
            }
        }
        if self.profile_update.is_none() {
            let input = field(
                u,
                at(r.right() - name_width, top + 22., name_width, 40.),
                "profile name",
                &mut self.entry,
                if single {
                    "Device profile name"
                } else {
                    "e.g. Evening lights"
                },
                80,
            );
            focus_new_field(&input);
            if input.changed() {
                self.modal_error.clear();
            }
        }
        let total: usize = tasks.iter().map(|(_, ops)| ops.len()).sum();
        title(&p, x, top + 84., "Settings to include", 14., WHITE);
        scroll(
            u,
            at(x, top + 103., r.width(), r.height() - 209.),
            "profile settings",
            |u| {
                for (i, (d, changes)) in tasks.iter().enumerate() {
                    u.push_id(i, |u| {
                        if !single {
                            u.label(RichText::new(name(d)).font(bold(14.)).color(WHITE));
                        }
                        for (j, op) in changes.iter().enumerate() {
                            let mut checked = !self.profile_excluded.contains(&(i, j));
                            if u.checkbox(&mut checked, change_text(op)).changed() {
                                if checked {
                                    self.profile_excluded.remove(&(i, j));
                                } else {
                                    self.profile_excluded.insert((i, j));
                                }
                            }
                        }
                    });
                }
            },
        );
        let count = total - self.profile_excluded.len();
        right(
            &p,
            r.right(),
            top + 84.,
            &format!("{count} of {total} selected"),
            13.,
            MUTED,
        );
        let help = if self.profile_update.is_some() {
            "Only selected settings change in this profile and its linked setups. Nothing is applied to the device."
        } else if single {
            "Save the selected settings locally, including any pending edits. Nothing is applied to the device."
        } else {
            "Save edits from this session as a snapshot. Nothing is applied to your devices."
        };
        self.profile_help(u, r, help);
        let save_label = if self.profile_update.is_some() {
            "Update profile"
        } else if single {
            "Save profile"
        } else {
            "Save session"
        };
        if self.save_actions(u, r, save_label, count > 0) {
            let mut prefs = self.prefs.clone();
            let changes = Preset::selected(self.entry.trim(), tasks, &self.profile_excluded);
            if let Some(i) = self.profile_update {
                merge_device(&mut prefs.profiles[i], changes);
            } else {
                if !self.valid_name(&changes.name) {
                    return;
                }
                prefs.profiles.push(changes);
            }
            let saved_index = self.profile_update.unwrap_or(prefs.profiles.len() - 1);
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
            if let Some(key) = profile.device() {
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
        title(&p, x, y, "Choose one profile per device", 14., WHITE);
        right(
            &p,
            r.right(),
            y,
            &format!("{} linked", self.setup_edit.links.len()),
            13.,
            MUTED,
        );
        let groups = self.setup_choices();
        scroll(
            u,
            at(x, y + 18., r.width(), r.bottom() - y - 122.),
            "linked profiles",
            |u| {
                for (key, profiles) in groups {
                    u.push_id(&key, |u| {
                        u.label(
                            RichText::new(self.device_label(&key))
                                .font(bold(14.))
                                .color(SKY),
                        );
                        for profile in profiles {
                            let mut selected = self.setup_edit.links.get(&key) == Some(&profile);
                            if u.checkbox(&mut selected, &profile).changed() {
                                if selected {
                                    self.setup_edit.links.insert(key.clone(), profile);
                                } else {
                                    self.setup_edit.links.remove(&key);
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

use super::*;
#[path = "profiles.rs"]
mod profiles;

const PROFILE_COLOR: C = ICE;
const MACRO_COLOR: C = SKY;
const EXAMPLE_SEQUENCE: &str = "Ctrl+C, 150ms, Ctrl+V";

#[derive(Clone, Copy)]
enum RowAction {
    Open(usize),
    Delete(usize),
}

struct ProfilePlan {
    tasks: Vec<service::Task>,
    offline: usize,
    missing: usize,
    unsupported: usize,
    conflicts: usize,
}

pub(super) fn unique_target<'a>(
    names: impl Iterator<Item = &'a str>,
    wanted: &str,
) -> Option<usize> {
    let mut matches = names.enumerate().filter(|(_, name)| *name == wanted);
    let index = matches.next()?.0;
    matches.next().is_none().then_some(index)
}

impl App {
    pub(super) fn apply_key_assignments(&mut self) {
        use crate::keyboard::Assignment;
        if let Some(job) = &self.assigned_macro {
            let done = !job.is_running();
            if let Some(error) = job.poll_error() {
                self.alert = Some(("Macro playback".into(), error));
            }
            if done || !self.keyboard_runtime.active() {
                self.assigned_macro = None;
            }
        }
        // Writes are serialized through the normal service and receipts.
        // The runtime expires stale input and defers writes while busy.
        while let Some((binding, window, cancelled)) =
            self.keyboard_runtime.next_assignment(self.busy)
        {
            match binding {
                Assignment::Macro(name) => {
                    if self.assigned_macro.is_some() {
                        continue;
                    }
                    let Some(index) =
                        unique_target(self.prefs.macros.iter().map(|m| m.name.as_str()), &name)
                    else {
                        self.alert = Some((
                            "Macro unavailable".into(),
                            format!("Choose a unique saved macro for “{name}” in Customize."),
                        ));
                        continue;
                    };
                    match MacroRuntime::assigned(&self.prefs.macros, index, window, cancelled) {
                        Ok(job) => self.assigned_macro = Some(job),
                        Err(error) => self.alert = Some(("Macro playback".into(), error)),
                    }
                }
                Assignment::Profile(name) => {
                    let Some(index) =
                        unique_target(self.prefs.profiles.iter().map(|p| p.name.as_str()), &name)
                    else {
                        self.alert = Some((
                            "Profile unavailable".into(),
                            format!("Choose a unique saved profile for “{name}” in Customize."),
                        ));
                        continue;
                    };
                    let plan = self.plan_profile(&self.prefs.profiles[index]);
                    if plan.missing > 0 {
                        self.alert = Some((
                            "Setup unavailable".into(),
                            format!("Edit “{name}” to replace a missing device profile."),
                        ));
                    } else if plan.tasks.is_empty() {
                        self.alert = Some((
                            "Profile unavailable".into(),
                            format!("No connected device supports the settings in “{name}”."),
                        ));
                    } else {
                        self.send(Job::Write(plan.tasks));
                    }
                }
                Assignment::Effect(effect, color) => {
                    let change = Change::Light(effect, color);
                    if let Some(d) = self
                        .devices
                        .iter()
                        .find(|d| d.blackwidow() && service::valid(d, &change))
                    {
                        self.send(Job::Write(vec![(d.clone(), vec![change])]));
                    } else {
                        self.alert = Some((
                            "Lighting unavailable".into(),
                            "The BlackWidow cannot use this effect right now.".into(),
                        ));
                    }
                }
                Assignment::Key(_) | Assignment::Mouse(_) => (),
            }
        }
    }

    pub(super) fn library(&mut self, u: &mut Ui, rect: Rect) {
        let profiles = self.page == Page::Profiles;
        let (heading, description, accent, symbol) = if profiles {
            (
                "Profiles",
                "Save settings for each device, then combine profiles into a setup.",
                PROFILE_COLOR,
                0xf0e2,
            )
        } else {
            (
                "Macros",
                "Play keys and delays with a keyboard assignment or shortcut.",
                MACRO_COLOR,
                0xe756,
            )
        };

        let p = u.painter().clone();
        let mark = at(rect.left(), rect.top() + 10., 52., 52.);
        glass(&p, mark, 15., 0., 0., mix(c(0x202a34), accent, 0.14));
        glow(&p, mark.center(), 34., 30., accent.gamma_multiply(0.20));
        glyph(&p, mark.center(), symbol, 22., accent);
        title(
            &p,
            mark.right() + 16.,
            rect.top() + 25.,
            heading,
            30.,
            WHITE,
        );
        label(
            &p,
            mark.right() + 16.,
            rect.top() + 55.,
            description,
            15.,
            MUTED,
        );

        let body = Rect::from_min_max(pos2(rect.left(), rect.top() + 84.), rect.right_bottom());
        let primary = at(rect.right() - 152., rect.top() + 16., 152., 42.);
        if profiles {
            self.profile_page(u, body, primary);
            return;
        }
        let side_width = (body.width() * 0.30).clamp(232., 318.);
        let side = at(
            body.right() - side_width,
            body.top(),
            side_width,
            body.height(),
        );
        let list = at(
            body.left(),
            body.top(),
            body.width() - side_width - 16.,
            body.height(),
        );
        self.pane(&p, list, 24.);
        self.pane(&p, side, 24.);
        for r in [list, side] {
            p.rect_filled(r.shrink(1.), 23, C::from_black_alpha(122));
        }
        let editable = self.runtime.is_none() && self.assigned_macro.is_none() && !self.read_only;
        if action(u, primary, "New macro", true, editable) {
            self.editing = MacroDefinition::default();
            self.open_library_input(Overlay::Macro(None), u.ctx());
        }
        self.macros_list(u, list, editable);
        self.shortcut_panel(u, side);
    }

    fn macros_list(&mut self, u: &mut Ui, panel_rect: Rect, editable: bool) {
        let p = u.painter().clone();
        title(
            &p,
            panel_rect.left() + 18.,
            panel_rect.top() + 27.,
            "Saved macros",
            17.,
            WHITE,
        );
        if self.prefs.macros.is_empty() {
            empty_state(
                &p,
                panel_rect.center(),
                0xe756,
                MACRO_COLOR,
                "No saved macros",
                "Save a sequence of keys and delays.",
            );
            return;
        }

        let mut selected = None;
        scroll(u, list_inset(panel_rect), "macros list", |u| {
            for (index, entry) in self.prefs.macros.iter().enumerate() {
                u.push_id(index, |u| {
                    let (_, row) = u.allocate_space(vec2(u.available_width(), 66.));
                    if let Some(open) = library_row(
                        u,
                        row,
                        MACRO_COLOR,
                        &entry.name,
                        &entry.sequence,
                        Some(if entry.trigger.trim().is_empty() {
                            "Assign to key"
                        } else {
                            &entry.trigger
                        }),
                        "Edit",
                        editable,
                        editable,
                        "Delete macro",
                    ) {
                        selected = Some(if open {
                            RowAction::Open(index)
                        } else {
                            RowAction::Delete(index)
                        });
                    }
                });
            }
        });
        match selected {
            Some(RowAction::Open(index)) => {
                self.editing = self.prefs.macros[index].clone();
                self.open_library_input(Overlay::Macro(Some(index)), u.ctx());
            }
            Some(RowAction::Delete(index)) => self.open(Overlay::DeleteMacro(index), u.ctx()),
            None => {}
        }
    }

    fn shortcut_panel(&mut self, u: &mut Ui, r: Rect) {
        let p = u.painter().clone();
        let running = self.runtime.is_some();
        let x = r.left() + 18.;
        let y = r.top() + 29.;
        title(&p, x, y, "Global shortcuts", 17., WHITE);
        let has_shortcuts = self
            .prefs
            .macros
            .iter()
            .any(|m| !m.trigger.trim().is_empty());
        if has_shortcuts
            && toggle(
                u,
                at(r.right() - 63., y - 17., 47., 34.),
                "Enable global shortcuts",
                running,
            )
        {
            if let Some(mut runtime) = self.runtime.take() {
                runtime.stop();
            } else {
                match MacroRuntime::start(&self.prefs.macros) {
                    Ok(runtime) => self.runtime = Some(runtime),
                    Err(error) => self.open(
                        Overlay::Messages("Could not enable shortcuts".into(), error),
                        u.ctx(),
                    ),
                }
            }
        }

        let color = if running { MACRO_COLOR } else { MUTED };
        let state = if running {
            "Enabled for this session"
        } else {
            "Disabled"
        };
        p.circle_filled(pos2(x + 4., y + 30.), 3.4, color);
        label(&p, x + 15., y + 30., state, 13., color);
        let guidance = if running {
            "Disable shortcuts to edit your macros."
        } else if self.prefs.macros.is_empty() {
            "Add a macro to enable shortcuts."
        } else if !has_shortcuts {
            "Assign a macro in BlackWidow Customize, or edit one to add a global shortcut."
        } else {
            "Assigned keys work independently. Enable global shortcuts to use the saved triggers."
        };
        let height = paragraph(&p, x, y + 47., r.width() - 36., guidance, MUTED);
        let divider = y + 63. + height;
        p.hline(x..=r.right() - 18., divider, Stroke::new(1.0_f32, LINE));
        paragraph(
            &p,
            x,
            divider + 13.,
            r.width() - 36.,
            "Shortcuts start disabled each time you open Emerald.",
            MUTED,
        );
    }

    pub(super) fn library_modal(&mut self, u: &mut Ui, rect: Rect, overlay: &Overlay) {
        match overlay {
            Overlay::Profile(tasks) => self.save_profile_modal(u, rect, tasks),
            Overlay::Setup(index) => self.setup_modal(u, rect, *index),
            Overlay::Apply(profile) => self.apply_profile_modal(u, rect, profile),
            Overlay::DeleteProfile(index) => self.delete_profile_modal(u, rect, *index),
            Overlay::Macro(index) => self.edit_macro_modal(u, rect, *index),
            Overlay::DeleteMacro(index) => self.delete_macro_modal(u, rect, *index),
            _ => {}
        }
    }

    fn open_library_input(&mut self, overlay: Overlay, ctx: &Context) {
        self.open(overlay, ctx);
        ctx.data_mut(|data| data.insert_temp(Id::new("library modal first focus"), true));
    }

    fn profile_tasks(&self) -> Vec<service::Task> {
        self.devices
            .iter()
            .filter_map(|device| {
                let draft = self.drafts.get(&device.key)?;
                let changes = draft.profile_changes();
                (!changes.is_empty()).then(|| (device.clone(), changes))
            })
            .collect()
    }

    fn plan_profile(&self, profile: &Preset) -> ProfilePlan {
        let mut plan = ProfilePlan {
            tasks: vec![],
            offline: 0,
            missing: 0,
            unsupported: 0,
            conflicts: 0,
        };
        for (key, changes) in profile.targets(&self.prefs.profiles) {
            let Some(changes) = changes else {
                plan.missing += 1;
                continue;
            };
            let Some(device) = self
                .devices
                .iter()
                .find(|device| device.key == key && !device.waiting)
            else {
                plan.offline += 1;
                continue;
            };
            let mut supported = vec![];
            for change in changes {
                // Older profiles could save a speed the microphone never retained.
                if device.seiren()
                    && device.effects.contains(&Effect::Wave)
                    && matches!(change, Change::RainbowWave(WAVE_MIN..=100))
                {
                    service::set(&mut supported, Change::Light(Effect::Wave, [0; 3]));
                    continue;
                }
                if service::valid(device, change) {
                    service::set(&mut supported, change.clone());
                } else {
                    plan.unsupported += 1;
                }
            }
            if let Some(draft) = self.drafts.get(key) {
                plan.conflicts += supported
                    .iter()
                    .filter(|change| {
                        draft.staged.iter().any(|current| {
                            service::same_field(current, change) && current != *change
                        })
                    })
                    .count();
            }
            if !supported.is_empty() {
                plan.tasks.push((device.clone(), supported));
            }
        }
        plan
    }

    fn apply_profile_modal(&mut self, u: &mut Ui, r: Rect, profile: &Preset) {
        let p = u.painter().clone();
        let plan = self.plan_profile(profile);
        let x = r.left();
        let top = r.top();
        title(
            &p,
            x,
            top + 10.,
            if profile.device().is_some() {
                "Device profile"
            } else {
                "Setup"
            },
            17.,
            WHITE,
        );
        if !profile.links.is_empty()
            && action(
                u,
                at(r.right() - 102., top - 8., 102., 32.),
                "Edit setup",
                false,
                !self.read_only,
            )
            && let Some(index) = unique_target(
                self.prefs.profiles.iter().map(|p| p.name.as_str()),
                &profile.name,
            )
        {
            self.open_setup(Some(index), u.ctx());
            return;
        }
        let mut summary = settings_count(
            plan.tasks.len(),
            plan.tasks.iter().map(|(_, changes)| changes.len()).sum(),
        );
        if plan.offline != 0 {
            summary.push_str(&format!("  ·  {} disconnected", plan.offline));
        }
        if plan.unsupported != 0 {
            summary.push_str(&format!("  ·  {} unsupported", plan.unsupported));
        }
        label(&p, x, top + 36., &summary, 13., MUTED);
        self.review_targets(
            u,
            at(x, top + 52., r.width(), r.height() - 157.),
            profile,
            &plan,
        );
        let guidance = if plan.missing != 0 {
            "Edit this setup to replace the missing profile.".to_owned()
        } else if plan.tasks.is_empty() {
            "Connect a device that supports the saved settings.".to_owned()
        } else if self.busy {
            "Wait for the current device operation to finish.".to_owned()
        } else if plan.conflicts != 0 {
            format!(
                "Preview replaces {} overlapping pending {}. Apply keeps them staged and writes the listed settings.",
                plan.conflicts,
                if plan.conflicts == 1 { "edit" } else { "edits" },
            )
        } else {
            "Preview stages the listed edits. Apply writes them to the listed devices.".to_owned()
        };
        paragraph(
            &p,
            x,
            r.bottom() - 97.,
            r.width(),
            &guidance,
            if plan.conflicts == 0 && plan.missing == 0 {
                MUTED
            } else {
                ORANGE
            },
        );
        let y = r.bottom() - 43.;
        let enabled = !plan.tasks.is_empty() && plan.missing == 0 && !self.busy;
        if action(u, at(r.right() - 390., y, 92., 42.), "Cancel", false, true) {
            self.closing = true;
        }
        if action(
            u,
            at(r.right() - 286., y, 132., 42.),
            "Preview edits",
            false,
            enabled,
        ) {
            // Show the controls for an edit from this profile immediately.
            if let Some((device, changes)) = plan.tasks.first() {
                self.select(device, u.input(|i| i.time));
                if let Some(change) = changes.first() {
                    self.tab = match change {
                        Change::Keys(_) => Tab::Keys,
                        Change::Audio(_) => Tab::Audio,
                        Change::Mic(_) => Tab::Controls,
                        op if Tab::Mouse.contains(op) => Tab::Mouse,
                        op if op.customization() => Tab::Customize,
                        _ => Tab::Light,
                    };
                }
            }
            for (device, changes) in plan.tasks {
                let draft = self.drafts.entry(device.key.clone()).or_default();
                for change in changes {
                    if let Change::Keys(colors) = &change {
                        draft.keys.clone_from(colors);
                    }
                    draft.edit(change);
                }
            }
            self.page = Page::Devices;
            self.closing = true;
            return;
        }
        if action(
            u,
            at(r.right() - 142., y, 142., 42.),
            "Apply to devices",
            true,
            enabled,
        ) {
            self.send(Job::Write(plan.tasks));
            if self.writing {
                self.group_log = Some(Vec::new());
                self.closing = true;
            } else {
                self.modal_error =
                    "The device service could not start applying the profile.".into();
            }
        }
    }

    fn delete_profile_modal(&mut self, u: &mut Ui, r: Rect, index: usize) {
        let Some(profile) = self.prefs.profiles.get(index) else {
            self.closing = true;
            return;
        };
        if cancel_delete(u, r) {
            self.closing = true;
        }
        let used_by = self
            .prefs
            .profiles
            .iter()
            .filter(|p| p.links.values().any(|name| *name == profile.name))
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        let message = if !used_by.is_empty() {
            format!(
                "This profile is linked to “{}”. Edit or delete that setup first.",
                used_by[0]
            )
        } else if !profile.links.is_empty() {
            "This removes the setup. Its device profiles will stay in Emerald.".into()
        } else {
            "This removes the saved settings from Emerald.".into()
        };
        if confirm_delete(
            u,
            r,
            &profile.name,
            &message,
            !self.read_only && used_by.is_empty(),
        ) {
            let mut prefs = self.prefs.clone();
            prefs.profiles.remove(index);
            if self.save(prefs) {
                self.closing = true;
            }
        }
    }

    fn edit_macro_modal(&mut self, u: &mut Ui, r: Rect, index: Option<usize>) {
        let p = u.painter().clone();
        let x = r.left();
        let top = r.top();
        title(&p, x, top + 8., "Macro name", 14., WHITE);
        let name_input = field(
            u,
            at(x, top + 20., r.width(), 38.),
            "macro name",
            &mut self.editing.name,
            "Copy then paste",
            80,
        );
        focus_new_field(&name_input);
        title(&p, x, top + 70., "Global shortcut (optional)", 14., WHITE);
        let trigger = field(
            u,
            at(x, top + 82., r.width(), 38.),
            "macro trigger",
            &mut self.editing.trigger,
            "Leave blank to use a keyboard assignment",
            80,
        );
        title(&p, x, top + 133., "Key sequence", 14., WHITE);
        let sequence = sequence_field(
            u,
            at(x, top + 145., r.width(), 60.),
            &mut self.editing.sequence,
        );
        if name_input.changed() || trigger.changed() || sequence.changed() {
            self.modal_error.clear();
        }
        label(
            &p,
            x,
            top + 221.,
            "Separate steps with commas. Delays can use ms or s.",
            13.,
            MUTED,
        );

        let editable = self.runtime.is_none() && self.assigned_macro.is_none() && !self.read_only;
        let y = r.bottom() - 43.;
        let blank = index.is_none()
            && self.editing.name.is_empty()
            && self.editing.trigger.is_empty()
            && self.editing.sequence.is_empty();
        if blank && action(u, at(x, y, 120., 42.), "Use example", false, editable) {
            self.editing = MacroDefinition {
                name: "Copy then paste".into(),
                trigger: "Ctrl+Alt+F1".into(),
                sequence: EXAMPLE_SEQUENCE.into(),
            };
            self.modal_error.clear();
        }
        if action(u, at(r.right() - 218., y, 94., 42.), "Cancel", false, true) {
            self.closing = true;
        }
        if action(
            u,
            at(r.right() - 112., y, 112., 42.),
            "Save macro",
            true,
            editable,
        ) {
            let mut prefs = self.prefs.clone();
            let entry = MacroDefinition {
                name: self.editing.name.trim().to_owned(),
                trigger: self.editing.trigger.trim().to_owned(),
                sequence: self.editing.sequence.trim().to_owned(),
            };
            if prefs
                .macros
                .iter()
                .enumerate()
                .any(|(i, m)| Some(i) != index && m.name == entry.name)
            {
                self.modal_error = "Choose a unique macro name.".into();
                return;
            }
            if let Some(index) = index {
                let Some(existing) = prefs.macros.get_mut(index) else {
                    self.modal_error = "This macro is no longer available.".into();
                    return;
                };
                *existing = entry;
            } else {
                prefs.macros.push(entry);
            }
            if let Err(error) = macros::validate_definitions(&prefs.macros) {
                self.modal_error = error;
            } else if self.save(prefs) {
                self.closing = true;
            }
        }
    }

    fn delete_macro_modal(&mut self, u: &mut Ui, r: Rect, index: usize) {
        let Some(entry) = self.prefs.macros.get(index) else {
            self.closing = true;
            return;
        };
        if cancel_delete(u, r) {
            self.closing = true;
        }
        let editable = self.runtime.is_none() && self.assigned_macro.is_none() && !self.read_only;
        if confirm_delete(
            u,
            r,
            &entry.name,
            "This removes the saved trigger and its key sequence.",
            editable,
        ) {
            let mut prefs = self.prefs.clone();
            prefs.macros.remove(index);
            if self.save(prefs) {
                self.closing = true;
            }
        }
    }
}

fn settings_count(devices: usize, settings: usize) -> String {
    let device = if devices == 1 { "device" } else { "devices" };
    let setting = if settings == 1 { "setting" } else { "settings" };
    format!("{devices} {device}  ·  {settings} {setting}")
}

fn change_text(change: &Change) -> String {
    match change {
        Change::Studio(scene) if scene.name.is_empty() => "Studio lighting".into(),
        Change::Studio(scene) => format!("Studio · {}", scene.name),
        Change::Keyboard(cfg) => if cfg.enabled {
            "Software controls on · all keyboards"
        } else {
            "Software controls off"
        }
        .into(),
        Change::TrackingDistance(n) => format!("Tracking distance · {}", n.label()),
        Change::LowPowerThreshold(n) => format!("Low power mode · Below {n}%"),
        Change::ScrollMode(mode) => match mode {
            ScrollMode::Tactile => "Tactile scrolling",
            ScrollMode::FreeSpin => "Free-spin scrolling",
        }
        .into(),
        Change::SmartReel(on) | Change::ScrollAcceleration(on) => format!(
            "{} {}",
            service::field(change),
            if *on { "on" } else { "off" }
        ),
        Change::MouseButton(e) => format!(
            "{} · {} → {}",
            if e.shift { "Hypershift" } else { "Standard" },
            crate::hardware::mouse_bindings::name(e.slot),
            e.action.label()
        ),
        Change::Audio(setting) => setting.describe(),
        Change::Mic(setting) => setting.describe(),
        Change::Keys(_) => "Full keyboard lighting map".into(),
        Change::RainbowWave(speed) => format!("Rainbow Wave · {speed}% speed"),
        Change::PacedEffect(e, _, speed) => format!("{} · {speed}%", effect_name(*e)),
        Change::TimedWave(speed) => format!("Rainbow Wave · {speed}% · Emerald running"),
        Change::Light(Effect::Ambient, _) => "Ambient Awareness · samples primary display".into(),
        Change::Light(Effect::Ripple, color) => format!("Ripple {} · Windows input", hex(*color)),
        Change::Light(effect, color) if effect.colored() => {
            format!("{} {}", effect_name(*effect), hex(*color))
        }
        Change::Light(effect, _) => effect_name(*effect).into(),
        Change::Brightness(value) => format!("Brightness {}%", percent(*value)),
        Change::Dpi(x, y) if x == y => format!("{} DPI", devices::grouped_number(*x)),
        Change::Dpi(x, y) => format!(
            "{} × {} DPI",
            devices::grouped_number(*x),
            devices::grouped_number(*y)
        ),
        Change::Idle(seconds) => format!("Sleep after {}", devices::sleep_label(*seconds)),
        Change::Rate(hertz) => format!("Polling rate · {}", devices::polling_label(*hertz)),
    }
}

fn list_inset(rect: Rect) -> Rect {
    Rect::from_min_max(
        rect.left_top() + vec2(12., 49.),
        rect.right_bottom() - vec2(12., 12.),
    )
}

#[test]
fn profile_can_save_shared_wave_after_staged_edits_clear() {
    let mut tasks = vec![];
    for (i, rate) in [50, 65, 50, 50, 50, 50].into_iter().enumerate() {
        let mut draft = Draft::default();
        let op = Change::TimedWave(rate);
        // Only the source needs to have had a draft in Apply to all.
        if i == 0 {
            draft.edit(op.clone());
        }
        draft.applied(&op);
        assert!(draft.staged.is_empty());
        assert_eq!(draft.profile_changes(), vec![op]);
        tasks.push((
            Device {
                key: i.to_string(),
                ..Default::default()
            },
            draft.profile_changes(),
        ));
    }
    let p = Preset::selected("Wave", &tasks, &Default::default());
    let saved: Preset = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(saved.assignments.len(), 6);
    assert_eq!(saved.assignments["1"], vec![Change::TimedWave(65)]);
}

#[test]
fn assignments_require_a_unique_saved_target_and_follow_reordering() {
    assert_eq!(
        unique_target(["Day", "Night"].into_iter(), "Night"),
        Some(1)
    );
    assert_eq!(
        unique_target(["Night", "Day"].into_iter(), "Night"),
        Some(0)
    );
    assert_eq!(unique_target(["Day"].into_iter(), "Night"), None);
    assert_eq!(unique_target(["Night", "Night"].into_iter(), "Night"), None);
}

#[test]
fn newest_edit_wins_without_overwriting_live_values_or_other_fields() {
    let mut d = Draft::default();
    d.applied(&Change::Brightness(128));
    d.applied(&Change::TimedWave(50));
    d.edit(Change::Light(Effect::Ripple, [1, 2, 3]));
    let tasks = vec![(Device::default(), d.profile_changes())];
    let preset = Preset::selected("Ripple", &tasks, &[(0, 0)].into());
    assert_eq!(
        preset.assignments[""],
        vec![Change::Light(Effect::Ripple, [1, 2, 3])]
    );
    assert!(d.live.light.is_none());
    d.staged.clear();
    assert_eq!(
        d.profile_changes(),
        vec![Change::Brightness(128), Change::TimedWave(50)]
    );
}

fn scroll<R>(u: &mut Ui, r: Rect, id: &'static str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = u.new_child(UiBuilder::new().max_rect(r).id_salt(id));
    child.set_clip_rect(child.clip_rect().intersect(r));
    child.spacing_mut().item_spacing.y = 7.;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(r.height())
        .show(&mut child, add)
        .inner
}

fn empty_state(p: &Painter, center: Pos2, symbol: u32, accent: C, heading: &str, guidance: &str) {
    glow(
        p,
        center - vec2(0., 43.),
        64.,
        53.,
        accent.gamma_multiply(0.20),
    );
    let square = Rect::from_center_size(center - vec2(0., 43.), vec2(52., 52.));
    glass(p, square, 16., 0., 0., mix(c(0x24303b), accent, 0.15));
    glyph(p, square.center(), symbol, 24., accent);
    p.text(center, Align2::CENTER_CENTER, heading, bold(20.), WHITE);
    p.text(
        center + vec2(0., 28.),
        Align2::CENTER_CENTER,
        guidance,
        FontId::proportional(14.),
        MUTED,
    );
}

fn library_row(
    u: &Ui,
    r: Rect,
    accent: C,
    name: &str,
    details: &str,
    trigger: Option<&str>,
    open_label: &str,
    can_open: bool,
    can_delete: bool,
    delete_label: &str,
) -> Option<bool> {
    let p = u.painter();
    let over = anim(u, u.id().with("library row"), u.rect_contains_pointer(r));
    glass(p, r, 13., 0., over * 0.8, c(0x1c2932));
    let swatch = at(r.left() + 10., r.center().y - 14., 3., 28.);
    p.rect_filled(swatch, 2, accent.gamma_multiply(0.7 + over * 0.3));
    let x = r.left() + 23.;
    let y = r.center().y;
    let remove = at(r.right() - 44., y - 18., 35., 36.);
    let open = at(remove.left() - 82., y - 18., 76., 36.);
    let mut text_right = open.left() - 14.;
    if let Some(trigger) = trigger {
        let f = bold(12.);
        let trigger = shortened(p, trigger, 111., f.clone());
        let width = p
            .layout_no_wrap(trigger.clone(), f.clone(), accent)
            .size()
            .x
            + 18.;
        let bounds = at(text_right - width, y - 12., width, 24.);
        p.rect_filled(bounds, 7, c(0x173832));
        border(p, bounds, 7., c(0x30594f));
        p.text(bounds.center(), Align2::CENTER_CENTER, trigger, f, accent);
        text_right = bounds.left() - 12.;
    }
    let w = text_right - x;
    title(p, x, y - 10., &shortened(p, name, w, bold(15.)), 15., WHITE);
    label(
        p,
        x,
        y + 11.,
        &shortened(p, details, w, FontId::proportional(13.)),
        13.,
        MUTED,
    );
    if action(u, open, open_label, false, can_open) {
        return Some(true);
    }
    if can_delete {
        if icon(u, remove, delete_label, 0xe74d) {
            return Some(false);
        }
    } else {
        glyph(p, remove.center(), 0xe74d, 15., c(0x62717b));
    }
    None
}

fn focus_new_field(input: &Response) {
    let first = input
        .ctx
        .data_mut(|data| data.remove_temp::<bool>(Id::new("library modal first focus")));
    if first == Some(true) {
        input.request_focus();
    }
}

fn sequence_field(u: &mut Ui, r: Rect, sequence: &mut String) -> Response {
    let id = u.id().with("macro sequence");
    let hover = anim(
        u,
        id.with("h"),
        u.rect_contains_pointer(r) || u.memory(|m| m.has_focus(id)),
    );
    glass(u.painter(), r, 11., 0., hover, c(0x0e161d));
    let input = r.shrink2(vec2(10., 6.));
    scroll(u, input, "sequence editor", |u| {
        u.add(
            TextEdit::multiline(sequence)
                .id(id)
                .font(FontId::proportional(15.))
                .frame(false)
                .margin(Margin::ZERO)
                .desired_width(u.available_width())
                .desired_rows(2)
                .char_limit(4096)
                .hint_text(EXAMPLE_SEQUENCE),
        )
    })
}

fn cancel_delete(u: &Ui, r: Rect) -> bool {
    action(
        u,
        at(r.right() - 222., r.bottom() - 43., 96., 42.),
        "Cancel",
        false,
        true,
    )
}

fn confirm_delete(u: &Ui, r: Rect, title_text: &str, message: &str, enabled: bool) -> bool {
    let p = u.painter();
    let mark = at(r.left(), r.top() + 9., 44., 44.);
    glass(p, mark, 13., 0., 0., c(0x352a32));
    glyph(p, mark.center(), 0xe74d, 20., ORANGE);
    let x = mark.right() + 14.;
    let w = r.right() - x;
    title(
        p,
        x,
        r.top() + 18.,
        &shortened(p, title_text, w, bold(17.)),
        17.,
        WHITE,
    );
    paragraph(p, x, r.top() + 35., w, message, MUTED);

    let button = at(r.right() - 114., r.bottom() - 43., 114., 42.);
    let (clicked, hover, down) = if enabled {
        let (response, hover, down) = hit(u, button, "confirm delete", "Delete");
        (response.clicked(), hover, down)
    } else {
        (false, 0., 0.)
    };
    let button = button.shrink(down * 1.7);
    p.rect_filled(button, 11, mix(c(0x482533), c(0x743945), hover));
    border(p, button, 11., mix(c(0x735060), c(0xec8b94), hover));
    p.text(
        button.center(),
        Align2::CENTER_CENTER,
        "Delete",
        bold(14.),
        if enabled { c(0xffc7ca) } else { MUTED },
    );
    clicked
}

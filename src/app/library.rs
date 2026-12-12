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

fn compatible_setting<'a>(device: &Device, op: &'a Change) -> Option<std::borrow::Cow<'a, Change>> {
    use std::borrow::Cow;
    if device.seiren()
        && device.effects.contains(&Effect::Wave)
        && matches!(op, Change::RainbowWave(WAVE_MIN..=100))
    {
        Some(Cow::Owned(Change::Light(Effect::Wave, [0; 3])))
    } else {
        service::valid(device, op).then_some(Cow::Borrowed(op))
    }
}
struct ProfilePlan {
    tasks: Vec<service::Task>,
    offline: usize,
    missing: usize,
    unsupported: usize,
}

impl ProfilePlan {
    fn issues(&self) -> Vec<String> {
        let mut issues = Vec::new();
        if self.offline > 0 {
            issues.push(format!("Disconnected devices · {} skipped", self.offline));
        }
        if self.unsupported > 0 {
            issues.push(format!(
                "Unsupported settings · {} skipped",
                self.unsupported
            ));
        }
        issues
    }

    fn build(profile: &Preset, prefs: &Prefs, devices: &[Device]) -> Self {
        let mut plan = ProfilePlan {
            tasks: vec![],
            offline: 0,
            missing: 0,
            unsupported: 0,
        };
        for (key, changes) in profile.targets(&prefs.profiles) {
            let Some(changes) = changes else {
                plan.missing += 1;
                continue;
            };
            let Some(device) = devices
                .iter()
                .find(|device| device.key == key && !device.waiting)
            else {
                plan.offline += 1;
                continue;
            };
            let mut supported = vec![];
            for change in changes {
                if let Some(op) = compatible_setting(device, change) {
                    service::set(&mut supported, op.into_owned());
                } else {
                    plan.unsupported += 1;
                }
            }
            if !supported.is_empty() {
                plan.tasks.push((device.clone(), supported));
            }
        }
        plan
    }

    fn keep_pending(
        &mut self,
        pending: &mut std::collections::BTreeSet<String>,
        devices: &[Device],
    ) {
        // Only apply once per launch, even when a sleeping mouse wakes later.
        self.tasks
            .retain(|(device, _)| pending.contains(&device.key));
        pending.retain(|key| !devices.iter().any(|d| &d.key == key && !d.waiting));
    }

    // Automatic restoration can load key assignments and Snap Tap pairs, but
    // it must never start a system-wide keyboard hook without a session opt-in.
    fn respect_keyboard_session(&mut self, enabled: bool) {
        for (_, settings) in &mut self.tasks {
            for change in settings {
                if let Change::Keyboard(cfg) = change {
                    cfg.enabled &= enabled;
                }
            }
        }
    }
}

pub(super) fn unique_target<'a>(
    names: impl Iterator<Item = &'a str>,
    wanted: &str,
) -> Option<usize> {
    let mut matches = names.enumerate().filter(|(_, name)| *name == wanted);
    let index = matches.next()?.0;
    matches.next().is_none().then_some(index)
}

pub(super) fn setup_keys(prefs: &Prefs) -> std::collections::BTreeSet<String> {
    let Some(setup) = prefs.current_setup() else {
        return Default::default();
    };
    setup
        .assignments
        .keys()
        .chain(setup.links.keys())
        .cloned()
        .collect()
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
                    let setup = self.prefs.profiles[index].device().is_none();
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
                    } else if setup {
                        self.apply_setup_plan(&name, plan, false);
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
                        LibraryRow {
                            accent: MACRO_COLOR,
                            name: &entry.name,
                            details: &entry.sequence,
                            trigger: Some(if entry.trigger.trim().is_empty() {
                                "Assign to key"
                            } else {
                                &entry.trigger
                            }),
                            open_label: Some("Edit"),
                            can_open: editable,
                            can_delete: editable,
                            delete_label: "Delete macro",
                            setup_details: None,
                        },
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
        ProfilePlan::build(profile, &self.prefs, &self.devices)
    }
    fn select_setup(&mut self, name: Option<&str>) -> bool {
        if self.prefs.selected_setup.as_deref() != name {
            let mut prefs = self.prefs.clone();
            prefs.selected_setup = name.map(str::to_owned);
            if !self.save(prefs) {
                self.alert = Some((
                    "Could not save setup selection".into(),
                    self.modal_error.clone(),
                ));
                return false;
            }
        }
        self.pending_setup = setup_keys(&self.prefs);
        true
    }

    pub(super) fn resume_setup(&mut self, interactive: bool) {
        let tasks = self.pending_tasks(interactive);
        if !tasks.is_empty() {
            self.send(Job::Write(tasks));
            if interactive && !self.writing {
                self.batch = None;
            }
        }
    }

    pub(super) fn pending_tasks(&mut self, interactive: bool) -> Vec<service::Task> {
        let Some(setup) = self.prefs.current_setup() else {
            self.pending_setup.clear();
            return vec![];
        };
        let mut plan = self.plan_profile(setup);
        if plan.missing > 0 {
            self.pending_setup.clear();
            self.alert = Some((
                "Setup unavailable".into(),
                format!("Edit “{}” to replace a missing device profile.", setup.name),
            ));
            return vec![];
        }
        plan.keep_pending(&mut self.pending_setup, &self.devices);
        if interactive && !plan.tasks.is_empty() {
            self.batch = Some(receipt::Batch::new(
                receipt::Target::Profile(None, setup.name.clone()),
                plan.issues(),
            ));
        }
        if !interactive {
            plan.respect_keyboard_session(self.prefs.keyboard.enabled);
        }
        plan.tasks
    }

    fn apply_setup_plan(&mut self, name: &str, plan: ProfilePlan, show_results: bool) -> bool {
        if self.busy
            || plan.missing != 0
            || plan.tasks.is_empty()
            || self.prefs.setup(name).is_none()
        {
            return false;
        }
        if !self.read_only && !self.select_setup(Some(name)) {
            return false;
        }
        let issues = plan.issues();
        self.send(Job::Write(plan.tasks));
        if self.writing && show_results {
            self.batch = Some(receipt::Batch::new(
                receipt::Target::Profile(None, name.into()),
                issues,
            ));
        }
        self.writing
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
        } else {
            String::new()
        };
        if !guidance.is_empty() {
            paragraph(&p, x, r.bottom() - 97., r.width(), &guidance, MUTED);
        }
        let y = r.bottom() - 43.;
        let enabled = !plan.tasks.is_empty() && plan.missing == 0 && !self.busy;
        if action(u, at(r.right() - 245., y, 92., 42.), "Cancel", false, true) {
            self.closing = true;
        }
        if action(
            u,
            at(r.right() - 142., y, 142., 42.),
            "Apply setup",
            true,
            enabled,
        ) {
            if self.apply_setup_plan(&profile.name, plan, true) {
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
            .filter(|p| {
                profile
                    .device()
                    .is_some_and(|key| p.links.get(key) == Some(&profile.name))
            })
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
            if profile.device().is_none() && prefs.selected_setup.as_deref() == Some(&profile.name)
            {
                prefs.selected_setup = None;
            }
            prefs.profiles.remove(index);
            if self.save(prefs) {
                if self.prefs.selected_setup.is_none() {
                    self.pending_setup.clear();
                }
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
        Change::RainbowWave(speed) | Change::TimedWave(speed) => format!("Rainbow Wave · {speed}%"),
        Change::PacedEffect(e, _, speed) => format!("{} · {speed}%", effect_name(*e)),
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

struct LibraryRow<'a> {
    accent: C,
    name: &'a str,
    details: &'a str,
    trigger: Option<&'a str>,
    open_label: Option<&'a str>,
    can_open: bool,
    can_delete: bool,
    delete_label: &'a str,
    setup_details: Option<&'a mut bool>,
}

fn row_action_rect(r: Rect) -> Rect {
    at(r.right() - 146., r.center().y - 18., 96., 36.)
}

fn library_row(u: &Ui, r: Rect, row: LibraryRow<'_>) -> Option<bool> {
    let LibraryRow {
        accent,
        name,
        details,
        trigger,
        open_label,
        can_open,
        can_delete,
        delete_label,
        setup_details,
    } = row;
    let p = u.painter();
    let over = anim(u, u.id().with("library row"), u.rect_contains_pointer(r));
    glass(p, r, 13., 0., over * 0.8, c(0x1c2932));
    let swatch = at(r.left() + 10., r.center().y - 14., 3., 28.);
    p.rect_filled(swatch, 2, accent.gamma_multiply(0.7 + over * 0.3));
    let x = r.left() + 23.;
    let y = r.center().y;
    let remove = at(r.right() - 44., y - 18., 35., 36.);
    let open = row_action_rect(r);
    let mut text_right = open.left() - 14.;
    if let Some(clicked) = setup_details {
        let details = at(open.left() - 40., y - 18., 34., 36.);
        *clicked = icon(u, details, "Setup details", 0xe946);
        text_right = details.left() - 8.;
    }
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
    let heading = shortened(p, name, w, bold(15.));
    let summary = shortened(p, details, w, FontId::proportional(13.));
    title(p, x, y - 10., &heading, 15., WHITE);
    label(p, x, y + 11., &summary, 13., MUTED);
    if trigger.is_none() && (heading != name || summary != details) {
        u.interact(
            at(x, y - 22., w, 44.),
            u.id().with("full profile"),
            Sense::hover(),
        )
        .on_hover_ui(|u| {
            u.strong(name);
            for setting in details.split("  ·  ") {
                u.label(setting);
            }
        });
    }
    if let Some(open_label) = open_label {
        if matches!(open_label, "Current" | "Offline" | "Empty" | "Unavailable") {
            p.text(
                open.center(),
                Align2::CENTER_CENTER,
                open_label,
                bold(14.),
                if open_label == "Current" { MINT } else { MUTED },
            );
        } else if action(u, open, open_label, false, can_open) {
            return Some(true);
        }
    }
    if can_delete && icon(u, remove, delete_label, 0xe74d) {
        return Some(false);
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

#[test]
fn automatic_setup_keeps_saved_rules_without_arming_input() {
    let saved = crate::keyboard::Config {
        enabled: true,
        snap_enabled: true,
        snap_pairs: vec![[65, 68]],
        ..Default::default()
    };
    let mut plan = ProfilePlan {
        tasks: vec![(
            Device::default(),
            vec![Change::TimedWave(75), Change::Keyboard(saved.clone())],
        )],
        missing: 0,
        offline: 0,
        unsupported: 0,
    };
    plan.respect_keyboard_session(true);
    assert_eq!(plan.tasks[0].1[1], Change::Keyboard(saved.clone()));
    plan.respect_keyboard_session(false);
    let expected = crate::keyboard::Config {
        enabled: false,
        ..saved
    };
    assert_eq!(
        plan.tasks[0].1,
        [Change::TimedWave(75), Change::Keyboard(expected)]
    );
}

#[test]
fn launch_restores_only_the_selected_setup_once_per_ready_device() {
    let mut prefs: Prefs = serde_json::from_str(
        r#"{"profiles":[
        {"name":"Rainbow Wave","assignments":{"k":[{"Brightness":80}],"m":[{"Brightness":150}]}},
        {"name":"Other","assignments":{"k":[{"Brightness":10}]}}
    ]}"#,
    )
    .unwrap();
    assert!(setup_keys(&prefs).is_empty());
    prefs.selected_setup = Some("Rainbow Wave".into());
    let mut prefs: Prefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
    let mut pending = setup_keys(&prefs);
    let mut devices = [
        Device {
            key: "k".into(),
            brightness: true,
            ..Default::default()
        },
        Device {
            key: "m".into(),
            brightness: true,
            waiting: true,
            ..Default::default()
        },
    ];
    for expected in [Some(("k", 80)), None, Some(("m", 150)), None] {
        if expected == Some(("m", 150)) {
            devices[1].waiting = false;
        }
        let mut plan = ProfilePlan::build(prefs.current_setup().unwrap(), &prefs, &devices);
        plan.keep_pending(&mut pending, &devices);
        if let Some((key, level)) = expected {
            assert_eq!(plan.tasks.len(), 1);
            assert_eq!(plan.tasks[0].0.key, key);
            assert_eq!(plan.tasks[0].1, [Change::Brightness(level)]);
        } else {
            assert!(plan.tasks.is_empty());
        }
    }
    assert!(pending.is_empty());
    prefs.profiles.remove(0);
    assert!(prefs.current_setup().is_none());
}

use super::*;

impl App {
    pub(in crate::app) fn scene_library(&mut self, u: &mut Ui, r: Rect) {
        let devices = self.studio_devices();
        let x = r.left();
        let y = r.top();
        let p = u.painter().clone();
        field(
            u,
            at(x, y, 316., 40.),
            "scene name",
            &mut self.entry,
            "Name this scene",
            48,
        );
        let existing = self
            .prefs
            .scenes
            .iter()
            .position(|s| s.name == self.entry.trim());
        let can_save = !self.entry.trim().is_empty() && !self.read_only && !self.studio.demo;
        let save = action(
            u,
            at(x + 328., y, 136., 40.),
            if existing.is_some() {
                "Replace scene"
            } else {
                "Save scene"
            },
            true,
            can_save,
        );
        let mut set = self.studio.work.export(&self.entry);
        if set.devices.is_empty() {
            let mut work = self.studio.work.clone();
            work.included.extend(self.studio.selection.keys().cloned());
            set = work.export(&self.entry);
        }
        let n = set.devices.len();
        label(
            &p,
            x,
            y + 60.,
            &format!(
                "Saving {} device{}. Hardware stays unchanged.",
                n,
                if n == 1 { "" } else { "s" }
            ),
            14.,
            MUTED,
        );
        if save && n > 0 {
            let mut prefs = self.prefs.clone();
            if let Some(i) = existing {
                prefs.scenes[i] = set.clone()
            } else {
                prefs.scenes.push(set.clone())
            }
            if self.save(prefs) {
                self.studio.work = Work::loaded(set);
                self.closing = true;
            }
            return;
        }
        let mut child =
            u.new_child(UiBuilder::new().max_rect(at(x, y + 88., r.width(), r.height() - 154.)));
        let mut load = None;
        let mut remove = None;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |u| {
                if self.prefs.scenes.is_empty() {
                    u.label("No saved scenes yet");
                }
                for (i, scene) in self.prefs.scenes.iter().enumerate() {
                    let (_, row) = u.allocate_space(vec2(r.width() - 14., 42.));
                    let deleting = self.studio.delete == Some(i);
                    let title_box = at(
                        row.left(),
                        row.top(),
                        row.width() - if deleting { 158. } else { 50. },
                        42.,
                    );
                    let (resp, h, _) = hit(u, title_box, ("scene", i), &scene.name);
                    let p = u.painter();
                    p.rect_filled(title_box, 11., WHITE.gamma_multiply(0.04 + 0.08 * h));
                    title(
                        p,
                        x + 12.,
                        row.center().y,
                        &shortened(p, &scene.name, title_box.width() - 44., bold(15.)),
                        15.,
                        WHITE,
                    );
                    glyph(
                        p,
                        pos2(title_box.right() - 17., row.center().y),
                        0xe76c,
                        12.,
                        MUTED,
                    );
                    if resp.clicked() {
                        load = Some(Work::loaded(scene.clone()))
                    }
                    if deleting
                        && action(
                            u,
                            at(row.right() - 150., row.top(), 98., 42.),
                            "Delete",
                            false,
                            true,
                        )
                    {
                        remove = Some(i)
                    }
                    let mut buttons = u.new_child(UiBuilder::new().id_salt(i));
                    if self.read_only || self.studio.demo {
                        buttons.disable();
                    }
                    if icon(
                        &buttons,
                        at(row.right() - 42., row.top(), 42., 42.),
                        if deleting { "Cancel" } else { "Delete scene" },
                        if deleting { 0xe8bb } else { 0xe74d },
                    ) {
                        self.studio.delete = (!deleting).then_some(i);
                    }
                }
            });
        if let Some(i) = remove {
            let mut prefs = self.prefs.clone();
            prefs.scenes.remove(i);
            if self.save(prefs) {
                self.studio.delete = None;
            }
        }
        if action(
            u,
            at(x, r.bottom() - 42., 220., 42.),
            "New scene",
            false,
            true,
        ) {
            load = Some(Work::default())
        }
        if action(
            u,
            at(x + 236., r.bottom() - 42., 228., 42.),
            "Try Night shift",
            false,
            !devices.is_empty(),
        ) {
            load = Some(example(&devices));
            if let Some(d) = devices.iter().find(|d| d.basilisk()) {
                self.studio.select(d, vec![0]);
            }
        }
        if let Some(work) = load {
            self.studio.replace(work);
            self.closing = true;
        }
    }

    pub(in crate::app) fn scene_review(&mut self, u: &mut Ui, r: Rect) {
        let p = u.painter().clone();
        let x = r.left();
        title(
            &p,
            x,
            r.top() + 4.,
            &shortened(&p, &self.studio.work.set.name, r.width(), bold(17.)),
            17.,
            ACC,
        );
        label(
            &p,
            x,
            r.top() + 34.,
            "Replaces lighting on every zone of each checked device.",
            14.,
            WHITE,
        );
        label(
            &p,
            x,
            r.top() + 56.,
            "Keep Emerald running for Studio effects. Preview simulates input.",
            14.,
            MUTED,
        );
        let mut child = u.new_child(UiBuilder::new().max_rect(at(
            x,
            r.top() + 79.,
            r.width(),
            r.height() - 139.,
        )));
        let mut tasks = vec![];
        let devices = self.studio_devices();
        let ed = &mut self.studio;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |u| {
                for d in &devices {
                    let Some(scene) = ed.work.set.devices.get(&d.key) else {
                        continue;
                    };
                    let mut checked = ed.review.contains(&d.key);
                    let mut scene = scene.clone();
                    Arc::make_mut(&mut scene).name.clone_from(&ed.work.set.name);
                    let op = command(d, &scene);
                    let staged = self
                        .drafts
                        .get(&d.key)
                        .is_some_and(|v| v.staged.iter().any(|c| service::field(c) == "Lighting"));
                    let usable = op.is_some() && !staged;
                    checked &= usable;
                    let caption = if staged {
                        "Apply or discard lighting edits in Devices".into()
                    } else if !usable {
                        "Unsupported assignment".into()
                    } else {
                        let mut effects = vec![];
                        for i in indices(d) {
                            let label = effect_name(scene.leds[i].effect);
                            if !effects.contains(&label) {
                                effects.push(label)
                            }
                        }
                        effects.join("  ·  ")
                    };
                    let (_, row) = u.allocate_space(vec2(r.width() - 12., 49.));
                    let mut row_ui = u.new_child(UiBuilder::new().max_rect(row).id_salt(&d.key));
                    if !usable {
                        row_ui.disable();
                    }
                    let (a, h, _) = hit(&row_ui, row, "device", name(d));
                    if a.on_hover_text(&caption).clicked() {
                        checked = !checked;
                        if checked {
                            ed.review.insert(d.key.clone());
                        } else {
                            ed.review.remove(&d.key);
                        }
                    }
                    let p = row_ui.painter();
                    p.rect_filled(row, 11., WHITE.gamma_multiply(0.04 + 0.08 * h));
                    glyph(
                        p,
                        pos2(x + 21., row.center().y),
                        if checked { 0xe73d } else { 0xe739 },
                        16.,
                        if checked { ACC } else { MUTED },
                    );
                    title(p, x + 43., row.center().y - 10., name(d), 14., WHITE);
                    label(
                        p,
                        x + 43.,
                        row.center().y + 10.,
                        &shortened(p, &caption, row.width() - 57., bold(12.)),
                        12.,
                        if usable { ICE } else { ORANGE },
                    );
                    if checked && let Some(op) = op {
                        tasks.push((d.clone(), vec![op]))
                    }
                }
                let missing = ed
                    .work
                    .included
                    .iter()
                    .filter(|key| !devices.iter().any(|d| &d.key == *key))
                    .count();
                if missing > 0 {
                    u.colored_label(
                        ORANGE,
                        format!("{missing} disconnected or asleep. Skipped."),
                    );
                }
            });
        let n = tasks.len();
        let apply = format!("Apply to {n} device{}", if n == 1 { "" } else { "s" });
        if action(
            u,
            at(r.right() - 195., r.bottom() - 42., 195., 42.),
            &apply,
            true,
            n > 0 && !self.busy && !ed.demo,
        ) {
            ed.applying = true;
            self.group_log = Some(vec![]);
            self.send(Job::Write(tasks));
            self.closing = true;
            if !self.busy {
                self.studio.applying = false;
                self.group_log = None
            }
        }
    }
}

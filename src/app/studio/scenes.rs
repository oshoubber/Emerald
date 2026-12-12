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

    pub(super) fn apply_scene(&mut self) {
        if self.busy || self.studio.demo || self.studio.work.included.is_empty() {
            return;
        }
        let (tasks, issues) = self.studio.work.plan(&self.devices, |key| {
            self.drafts
                .get(key)
                .is_some_and(|v| v.staged.iter().any(|c| service::field(c) == "Lighting"))
        });
        let mut feedback = receipt::Batch::new(receipt::Target::Scene, issues);
        if tasks.is_empty() {
            feedback.finish(0);
        } else {
            self.send(Job::Write(tasks));
            if !self.writing {
                return;
            }
        }
        self.batch = Some(feedback);
    }
}

impl Work {
    fn plan(
        &self,
        devices: &[Device],
        staged: impl Fn(&str) -> bool,
    ) -> (Vec<service::Task>, Vec<String>) {
        let mut tasks = Vec::new();
        let mut issues = Vec::new();
        for key in &self.included {
            let Some(d) = devices.iter().find(|d| &d.key == key && !d.waiting) else {
                issues.push("A device is asleep or disconnected.".into());
                continue;
            };
            if staged(key) {
                issues.push(format!(
                    "{} · Finish the lighting edit in Devices first.",
                    name(d)
                ));
                continue;
            }
            let op = self.set.devices.get(key).and_then(|source| {
                let mut scene = source.clone();
                if scene.name != self.set.name {
                    Arc::make_mut(&mut scene).name.clone_from(&self.set.name);
                }
                command(d, &scene)
            });
            if let Some(op) = op {
                tasks.push((d.clone(), vec![op]));
            } else {
                issues.push(format!(
                    "{} · This lighting assignment is unavailable.",
                    name(d)
                ));
            }
        }
        (tasks, issues)
    }
}

#[test]
fn direct_apply_only_targets_scene_members_and_protects_pending_edits() {
    let devices = demo_devices();
    let mut work = example(&devices);
    work.included = BTreeSet::from([devices[0].key.clone()]);
    let (tasks, notes) = work.plan(&devices, |_| false);
    assert!(notes.is_empty());
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].0.key, devices[0].key);
    assert!(matches!(tasks[0].1.as_slice(), [Change::Studio(_)]));
    let (tasks, notes) = work.plan(&devices, |_| true);
    assert!(tasks.is_empty());
    assert_eq!(notes.len(), 1);
    assert!(work.plan(&[], |_| false).0.is_empty());
}

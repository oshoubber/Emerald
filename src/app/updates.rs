use super::*;
use crate::updater::{self, Action, Phase, Shared, View};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub(super) struct Updates {
    worker: Option<(Shared, Sender<Action>)>,
    changed: Arc<AtomicBool>,
    view: View,
    ready: u8,
    restart_at: Option<std::time::Instant>,
    pub(super) exiting: bool,
    blocked: Option<&'static str>,
    waiting_for_device: bool,
    focus: Option<Id>,
}
impl Updates {
    fn wait_for_device(&mut self, ctx: &Context, active: bool) -> bool {
        self.waiting_for_device = active;
        if active {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        active
    }

    pub(super) fn new(ctx: &Context, isolated: bool) -> Self {
        let mut updates = Self::default();
        updates.view.automatic = true;
        if !isolated && cfg!(all(target_arch = "x86_64", target_env = "msvc")) {
            let changed = updates.changed.clone();
            let ctx = ctx.clone();
            updates.worker = Some(updater::start(move || {
                changed.store(true, Ordering::Release);
                ctx.request_repaint();
            }));
        }
        #[cfg(feature = "visual-fixtures")]
        if isolated
            && let Some(preview) = std::env::args()
                .find_map(|a| a.strip_prefix("--update-preview=").map(str::to_owned))
        {
            updates.view.version = Some("0.4.1".into());
            updates.view.phase = match preview.as_str() {
                "progress"=> Phase::Downloading(6185000,10325000),
                "error"=> Phase::Failed("The download is incomplete or its checksum is wrong. Your installed version is unchanged.".into()),
                _=>Phase::Available,
            };
        }
        updates
    }
    pub(super) fn busy(&self) -> bool {
        self.waiting_for_device || self.view.phase.busy()
    }
    pub(super) fn modal(&self) -> bool {
        self.busy() || self.blocked.is_some() || matches!(self.view.phase, Phase::Failed(_))
    }
    fn send(&mut self, action: Action) {
        if self.busy() {
            return;
        }
        if let Some((_, tx)) = &self.worker {
            match action {
                Action::Check => self.view.phase = Phase::Checking,
                Action::Install => self.view.phase = Phase::Downloading(0, 0),
                Action::Auto(on) => self.view.automatic = on,
                Action::Dismiss => self.view.phase = Phase::Idle,
            }
            if tx.send(action).is_err() {
                self.view.phase =
                    Phase::CheckFailed("Restart Emerald to check for updates.".into());
            }
        }
    }
    fn offer(&self) -> Option<String> {
        self.view
            .version
            .as_ref()
            .map(|v| format!("Update available · v{v}"))
    }
}
impl App {
    fn device_operation_active(&self) -> bool {
        self.writing
            || self.busy
            || !self.applying.is_empty()
            || self
                .drafts
                .values()
                .filter_map(|d| d.controller.as_deref())
                .any(gamepad::Editor::busy)
            || self.razer_services.changing.is_some()
    }

    fn restart_blocker(&self) -> Option<&'static str> {
        let controller = || self.drafts.values().filter_map(|d| d.controller.as_deref());
        if self.read_only {
            Some("Restore access to your preferences before updating.")
        } else if self.editor.recording() || macros::playing() {
            Some("Finish recording or playing your macro before updating.")
        } else if self.overlay.is_some()
            || self.glass_preview.is_some()
            || self.studio.unsaved()
            || controller().any(gamepad::Editor::dirty)
            || self.drafts.values().any(|d| !d.staged.is_empty())
        {
            Some(
                "Save or discard your pending edits before updating. Emerald will restart to finish the update.",
            )
        } else {
            None
        }
    }
    fn begin_update(&mut self, ctx: &Context) {
        if self.updates.busy() || self.updates.view.phase == Phase::Checking {
            return;
        }
        if !self.updates.modal() {
            self.updates.focus = ctx.memory(|m| m.focused());
        }
        self.continue_update(ctx);
    }
    fn continue_update(&mut self, ctx: &Context) {
        self.updates.blocked = None;
        if self
            .updates
            .wait_for_device(ctx, self.device_operation_active())
        {
            return;
        }
        self.updates.blocked = self.restart_blocker();
        if self.updates.blocked.is_none() {
            if self.updates.view.version.is_some() {
                self.updates.send(Action::Install);
            } else {
                self.updates.send(Action::Check);
            }
        }
    }
    pub(super) fn poll_updates(&mut self, ctx: &Context) {
        let Some((host, _)) = &self.updates.worker else {
            return;
        };
        if self.updates.ready < 2 {
            self.updates.ready += 1;
            if self.updates.ready == 2 {
                updater::handoff::startup_ready();
            }
            ctx.request_repaint();
            return;
        }
        if self.updates.changed.swap(false, Ordering::Acquire) {
            // If the staged update expired, surface the failure instead of downloading again.
            if self.updates.view.phase == Phase::Restarting {
                self.updates.waiting_for_device = false;
            }
            self.updates.view = host.view.lock().unwrap().clone();
            self.updates.restart_at = None;
        }
        if self.updates.waiting_for_device {
            // The owning panels may be hidden while the update dialog is open.
            for editor in self
                .drafts
                .values_mut()
                .filter_map(|d| d.controller.as_deref_mut())
            {
                editor.poll_pending(ctx);
            }
            if self.razer_services.changing.is_some() {
                self.razer_services.refresh(ctx);
            }
        }
        if self.updates.waiting_for_device && self.updates.view.phase != Phase::Restarting {
            self.continue_update(ctx);
            return;
        }
        if self.updates.view.phase == Phase::Restarting {
            let now = std::time::Instant::now();
            let at = *self
                .updates
                .restart_at
                .get_or_insert_with(|| now + std::time::Duration::from_millis(280));
            if at > now {
                ctx.request_repaint_after(at - now);
                return;
            }
            if self
                .updates
                .wait_for_device(ctx, self.device_operation_active())
            {
                return;
            }
            let Some((host, _)) = &self.updates.worker else {
                return;
            };
            if let Some(reason) = self.restart_blocker() {
                host.fail(reason.into());
            } else if let Err(e) = host.install() {
                host.fail(format!("Unable to restart Emerald. {e}"));
            } else {
                self.updates.exiting = true;
                crate::windows::tray::exit_for_update(ctx);
            }
        }
    }
    pub(super) fn toggle_settings(&mut self, ctx: &Context) {
        self.settings = !self.settings;
        self.intro = ctx.input(|i| i.time);
        self.modal_error.clear();
        if self.settings {
            self.settings_focus = ctx.memory(|m| m.focused());
            self.startup_enabled = crate::windows::startup::enabled();
        } else if let Some(id) = self.settings_focus.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }
    pub(super) fn settings_header(&mut self, u: &Ui, w: f32, y: f32) {
        let p = u.painter();
        let cog = at(w - 198., y - 20., 40., 40.);
        let (response, h, pressed) = hit(u, cog, "settings", "Settings");
        let q = cog.center();
        let ink = if self.settings {
            ACC
        } else {
            mix(MUTED, WHITE, h)
        };
        p.circle_filled(q, 19. - pressed, C::from_white_alpha((h * 24.) as u8));
        if response.has_focus() {
            p.circle_stroke(q, 19., Stroke::new(1_f32, ACC));
        }
        const TOOTH: [(f32, f32); 6] = [
            (-0.29, 7.1),
            (-0.20, 7.6),
            (-0.15, 9.4),
            (0.15, 9.4),
            (0.20, 7.6),
            (0.29, 7.1),
        ];
        let outline = (0..8)
            .flat_map(|i| {
                TOOTH.map(|(a, r)| q + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4 + a) * r)
            })
            .collect();
        let stroke = Stroke::new(1.55_f32, ink);
        p.add(Shape::closed_line(outline, stroke));
        p.circle_stroke(q, 3.1, stroke);
        if response.on_hover_text("Settings").clicked()
            || (self.settings
                && self.overlay.is_none()
                && !self.updates.modal()
                && u.ctx()
                    .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.toggle_settings(u.ctx());
        }
        if let Some(name) = self.updates.offer() {
            let r = at(w - 236., y - 17., 34., 34.);
            let (resp, h, d) = hit(u, r, "install", &name);
            let center = r.center();
            p.circle_filled(center, 17. - d, ACC.gamma_multiply(0.07 + h * 0.12));
            if resp.has_focus() {
                p.circle_stroke(center, 16., Stroke::new(1_f32, ACC));
            }
            let at = |x, y| center + vec2(x, y);
            let pen = Stroke::new(1.65_f32, ACC);
            p.line_segment([at(0., -8.), at(0., 3.)], pen);
            p.add(Shape::line(
                vec![at(-5., -2.), at(0., 3.), at(5., -2.)],
                pen,
            ));
            p.line_segment([at(-7., 7.), at(7., 7.)], pen);
            p.circle_filled(at(12., -12.), 3., ACC);
            if resp.on_hover_text(name).clicked() {
                self.begin_update(u.ctx());
            }
        }
    }

    pub(super) fn about(&mut self, u: &Ui, r: Rect) {
        let p = u.painter();
        let x = r.left();
        let y = r.top();
        title(p, x, y + 11., "About Emerald", 20., WHITE);
        right(
            p,
            r.right(),
            y + 11.,
            concat!("v", env!("CARGO_PKG_VERSION")),
            16.,
            ICE,
        );
        let auto = self.updates.view.automatic;
        title(p, x, y + 63., "Check for updates daily", 17., WHITE);
        if toggle(
            u,
            at(r.right() - 58., y + 43., 52., 40.),
            "Check for updates daily",
            auto,
        ) {
            self.updates.send(Action::Auto(!auto));
        }
        let checking = self.updates.view.phase == Phase::Checking;
        let failed = matches!(self.updates.view.phase, Phase::CheckFailed(_));
        let enabled = !checking && !self.updates.busy();
        if action(
            u,
            at(x, y + 95., r.width(), 42.),
            if checking {
                "Checking…"
            } else if failed {
                "Retry check"
            } else {
                "Check for updates"
            },
            false,
            enabled,
        ) {
            self.updates.send(Action::Check);
        }
        if let Some(name) = self.updates.offer() {
            if action(u, at(x, y + 149., r.width(), 42.), &name, true, enabled) {
                self.begin_update(u.ctx());
            }
        } else if self.updates.view.phase == Phase::Current {
            label(p, x, y + 166., "You’re up to date.", 15., ACC);
        }
        if let Phase::CheckFailed(msg) = &self.updates.view.phase {
            let message = if msg.contains("preference") {
                "Couldn’t save your preference."
            } else {
                "Can’t check GitHub. Try again later."
            };
            label(p, x, y + 209., message, 14., ORANGE);
            u.interact(
                at(x, y + 192., r.width(), 32.),
                u.id().with("check error"),
                Sense::hover(),
            )
            .on_hover_text(msg);
        }
        if action(
            u,
            at(x, y + 236., 164., 38.),
            "Credits & licenses",
            false,
            true,
        ) {
            self.open(Overlay::Notices, u.ctx());
        }
        right(
            p,
            r.right(),
            y + 255.,
            "Unaffiliated with Razer",
            13.,
            MUTED,
        );
    }
    pub(super) fn update_dialog(&mut self, ctx: &Context) {
        if !self.updates.modal() {
            return;
        }
        let phase = self.updates.view.phase.clone();
        let waiting = self.updates.waiting_for_device;
        let message = self
            .updates
            .blocked
            .map(str::to_owned)
            .or_else(|| match &phase {
                Phase::Failed(s) if !waiting => Some(s.clone()),
                _ => None,
            });
        let mut close = false;
        let mut retry = false;
        let id = Id::new("update dialog");
        Modal::new(id)
            .frame(Frame::NONE)
            .backdrop_color(C::from_black_alpha(152))
            .show(ctx, |u| {
                let (_, r) = u.allocate_space(vec2(
                    424.,
                    if message.is_some() {
                        222.
                    } else if waiting {
                        202.
                    } else {
                        170.
                    },
                ));
                let p = u.painter();
                self.pane(p, r, 22.);
                p.rect_filled(r.shrink(1.), 21., C::from_black_alpha(160));
                let r = r.shrink(24.);
                let x = r.left();
                let y = r.top();
                let version = self
                    .updates
                    .view
                    .version
                    .as_deref()
                    .map(|v| format!("v{v}"))
                    .unwrap_or_default();
                title(
                    p,
                    x,
                    y + 12.,
                    if message.is_some() {
                        "Update paused"
                    } else {
                        "Updating Emerald"
                    },
                    21.,
                    WHITE,
                );
                right(p, r.right(), y + 12., &version, 16., ICE);
                if let Some(msg) = message {
                    paragraph(p, x, y + 46., r.width(), &msg, ORANGE);
                    close = action(
                        u,
                        at(r.right() - 224., r.bottom() - 40., 104., 40.),
                        "Close",
                        false,
                        true,
                    ) || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                    retry = action(
                        u,
                        at(r.right() - 108., r.bottom() - 40., 108., 40.),
                        "Retry",
                        true,
                        true,
                    );
                } else {
                    let status = match phase {
                        _ if waiting => "Waiting for your device…",
                        Phase::Verifying => "Verifying",
                        Phase::Installing => "Installing",
                        Phase::Restarting => "Restarting",
                        _ => "Downloading",
                    };
                    title(p, x, y + 62., status, 16., WHITE);
                    if waiting && phase != Phase::Restarting {
                        close = action(
                            u,
                            at(r.right() - 104., r.bottom() - 36., 104., 36.),
                            "Cancel",
                            false,
                            true,
                        ) || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                    }
                    if let Phase::Downloading(n, total) = phase
                        && total != 0
                    {
                        let ratio = (n as f32 / total as f32).min(1.);
                        right(
                            p,
                            r.right(),
                            y + 62.,
                            &format!(
                                "{:.1} / {:.1} MB   ·   {:.0}%",
                                n as f64 / 1e6,
                                total as f64 / 1e6,
                                100. * ratio
                            ),
                            15.,
                            ICE,
                        );
                        p.rect_filled(at(x, y + 96., r.width(), 6.), 3., C::from_white_alpha(36));
                        p.rect_filled(at(x, y + 96., r.width() * ratio, 6.), 3., ACC);
                    } else if !self.reduced {
                        Spinner::new()
                            .color(ACC)
                            .paint_at(u, at(r.right() - 22., y + 51., 22., 22.));
                    } else {
                        p.circle_stroke(
                            pos2(r.right() - 11., y + 62.),
                            8.,
                            Stroke::new(2_f32, ACC),
                        );
                    }
                }
            });
        if close {
            self.updates.waiting_for_device = false;
            self.updates.blocked = None;
            self.updates.send(Action::Dismiss);
            if let Some(id) = self.updates.focus.take() {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        } else if retry {
            self.begin_update(ctx);
        }
    }
}

#[test]
fn update_waits_for_device_without_losing_offer_or_staged_restart() {
    let ctx = Context::default();
    for phase in [Phase::Available, Phase::Restarting] {
        let mut updates = Updates::default();
        updates.view.phase = phase.clone();
        updates.view.version = Some("1.0.0".into());
        for active in [true, true, false] {
            assert_eq!(updates.wait_for_device(&ctx, active), active);
            assert_eq!(updates.busy(), active || phase == Phase::Restarting);
            assert_eq!(updates.view.phase, phase);
            assert!(updates.blocked.is_none());
            assert_eq!(updates.view.version.as_deref(), Some("1.0.0"));
        }
    }
}

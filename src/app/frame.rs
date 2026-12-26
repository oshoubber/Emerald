use super::*;
use crate::windows::tray;
fn visible_motion(aurora: bool, symbol: bool, active: bool, reduced: bool) -> bool {
    (aurora || symbol) && active && !reduced
}

fn smooth_idle(focused: bool, aurora: bool, model: bool, flat_preview: bool) -> bool {
    focused && !flat_preview && (model || aurora)
}

#[test]
fn preview_pacing_preserves_focused_3d_motion() {
    for aurora in [false, true] {
        assert!(smooth_idle(true, aurora, true, false));
        assert!(!smooth_idle(false, aurora, true, false));
        assert!(!smooth_idle(true, aurora, false, true));
    }
    assert!(smooth_idle(true, true, false, false));
    assert!(!smooth_idle(true, false, false, false));
}

fn idle_delay(smooth: bool, predicted: f32) -> Duration {
    // egui 0.31 subtracts predicted_dt from every delayed repaint. Without
    // compensation its 16.67 ms default turns a 16 ms request into zero.
    let target = Duration::from_micros(if smooth { 16_667 } else { 33_333 });
    target + Duration::try_from_secs_f32(predicted).unwrap_or_default()
}

#[test]
fn idle_motion_never_becomes_an_immediate_repaint() {
    for hz in [60., 144., 240., 480.] {
        let predicted = 1. / hz;
        let overhead = Duration::from_secs_f32(predicted);
        assert_eq!(
            idle_delay(true, predicted) - overhead,
            Duration::from_micros(16_667)
        );
        assert_eq!(
            idle_delay(false, predicted) - overhead,
            Duration::from_micros(33_333)
        );
    }
}

#[test]
fn background_toggle_does_not_pause_sparkles() {
    assert!(visible_motion(false, true, true, false));
    assert!(visible_motion(true, false, true, false));
    assert!(!visible_motion(false, false, true, false));
    assert!(!visible_motion(false, true, false, false));
    assert!(!visible_motion(true, true, true, true));
}
impl App {
    // Both views use the same model. A still releases its geometry after baking.
    fn sync_preview(&mut self, frame: &eframe::Frame) {
        let Some(gl) = frame.gl() else { return };
        if self.preview_available && self.hologram.is_none() && self.page == Page::Devices {
            match crate::graphics::hologram::Renderer::new(gl) {
                Ok(renderer) => self.hologram = Some(renderer),
                Err(error) => {
                    self.preview_available = false;
                    eprintln!("3D preview unavailable: {error}");
                }
            }
        }
    }

    pub(super) fn fade(&self, u: &mut Ui, now: f64) {
        if !self.reduced {
            let t = ((now - self.intro) / 0.255).clamp(0., 1.) as f32;
            if t < 1. {
                u.set_opacity(0.14 + 0.86 * (1. - (1. - t).powi(2)));
                u.ctx().request_repaint();
            }
        }
    }
}
impl eframe::App for App {
    fn defer_gl_until(&self) -> Option<std::time::Instant> {
        crate::windows::resume::render_deadline()
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        // The window is already cleared before painting. Reuse that black
        // base rather than filling the whole panel again.
        [0., 0., 0., 1.]
    }

    fn raw_input_hook(&mut self, _ctx: &Context, input: &mut egui::RawInput) {
        if let Some(Overlay::Assignment(editor)) = &mut self.overlay {
            editor.capture(
                input,
                self.closing || self.updates.modal() || tray::background(),
            );
        } else {
            assignment::disarm();
        }
        // Recorded clicks and keystrokes belong to the timeline, not the editor.
        if self.editor.recording() {
            input
                .events
                .retain(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
            input.modifiers = Default::default();
        }
        // egui uses the hardware limit as its text atlas row width. Compact
        // rows pack mixed text sizes better. Custom GL surfaces are independent.
        if let Some(side) = input.max_texture_side.as_mut() {
            *side = (*side).min(2048);
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        if self.updates.exiting {
            if ctx.input(|i| i.viewport().close_requested()) {
                tray::cancel_close(false);
            }
            return;
        }
        self.events(ctx, now);
        self.poll_macro_capture(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if tray::cancel_close(self.writing || (!self.snapshot_mode && self.updates.busy())) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            } else {
                return;
            }
        }
        if tray::background() {
            self.complete_lighting_preflight(ctx);
            tray::set_writing(self.writing || self.updates.busy());
            return;
        }
        tray::frame();
        self.poll_updates(ctx);
        if self.updates.exiting {
            return;
        }
        self.sync_preview(frame);
        self.reduced = self.sys_reduce;
        let symbol = !self.settings
            && self.page == Page::Devices
            && self.tab != Tab::Customize
            && !self.device.is_empty();
        // Short, opt-in draw test. No synthetic user input or persistent setting.
        static TEST: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
        let mode = *TEST.get_or_init(|| {
            std::env::var("EMERALD_MOTION_TEST")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
        });
        let motion_test = (mode == 1 && now < 34.) || (mode == 2 && now < 38.);
        if mode == 2 && motion_test {
            sample_intervals(now);
        }
        let (active, focused) =
            ctx.input(|i| (!i.viewport().minimized.unwrap_or(false), i.focused));
        if motion_test && (now >= 24. || mode == 2) && !self.reduced {
            ctx.request_repaint();
        }
        if visible_motion(self.prefs.continuous, symbol, active, self.reduced) {
            self.phase += ctx.input(|i| i.unstable_dt.min(0.06));
            let floating_model = symbol
                && self.hologram.is_some()
                && self.devices.iter().any(|d| d.key == self.device);
            // Only idle animation is paced here. Input, camera drags and
            // transitions continue to request immediate repaints.
            ctx.request_repaint_after(idle_delay(
                smooth_idle(
                    focused || motion_test,
                    self.prefs.continuous,
                    floating_model,
                    self.prefs.flat_preview && self.page == Page::Devices,
                ),
                ctx.input(|i| i.predicted_dt),
            ));
        }
        let duration = if self.reduced { 0.001 } else { 0.17 };
        if ctx.style().animation_time != duration {
            ctx.style_mut(|s| s.animation_time = duration);
        }
        CentralPanel::default().frame(Frame::NONE).show(ctx, |u| {
            let r = u.max_rect();
            let p = u.painter().clone();
            if let Some(stage) = &self.stage {
                if self.prefs.continuous {
                    stage.draw(&p, r, self.phase);
                } else {
                    stage.black(&p, r);
                }
            }
            #[cfg(feature = "visual-fixtures")]
            if self.snapshot_mode && self.preview_sheet(&p, r, now) {
                return;
            }
            let border_size = if r.width() < 1000. { 18. } else { 30. };
            self.header(u, r, now);
            let w = (r.width() - 2. * border_size).min(1500.);
            let h = (r.height() - 106.).min(965.);
            let body =
                Rect::from_center_size(r.center() + vec2(0., 37.), vec2(w.max(824.), h.max(485.)));
            let mut content = u.new_child(UiBuilder::new().id_salt(self.page).max_rect(body));
            if self.settings {
                self.fade(&mut content, now);
                self.options(&content, body);
            } else if self.page == Page::Devices {
                self.devices_panel(&mut content, body, now);
            } else if self.page == Page::Studio {
                self.fade(&mut content, now);
                self.studio_panel(&mut content, body, now);
            } else {
                self.fade(&mut content, now);
                self.library(&mut content, body);
            }
            if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) && !self.native_shell {
                edges(u, r);
            }
        });
        self.overlay_panel(ctx);
        self.update_dialog(ctx);
        self.complete_lighting_preflight(ctx);
        // Preview every frame. Commit the final finish once, after dragging.
        if self.glass_preview.is_some() && !ctx.input(|i| i.pointer.any_down()) {
            let mut prefs = self.prefs.clone();
            prefs.matte = self.glass_preview.take().unwrap();
            if self.save(prefs) {
                self.modal_error.clear();
            }
            ctx.request_repaint();
        }
        let radius = crate::windows::shell::corner_radius_px(ctx) / ctx.pixels_per_point();
        if radius > 0.
            && let Some(stage) = &self.stage
        {
            // Finish above dialogs and tooltips so dimming never fills the cutouts.
            let p = ctx.debug_painter();
            let rect = ctx.screen_rect();
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1. / ctx.pixels_per_point(), WHITE.gamma_multiply(0.21)),
                StrokeKind::Inside,
            );
            stage.clip_window(&p, rect, radius);
        }
        crate::windows::shell::set_caption_state(
            self.updates.modal()
                || self
                    .overlay
                    .as_ref()
                    .is_some_and(|m| !matches!(m, Overlay::Choices(..))),
            ctx.zoom_factor(),
        );
        tray::set_writing(self.writing || self.updates.busy());
        // Save a frame from the actual renderer for local verification only on request.
        if let Some(path) = self.capture.clone() {
            #[cfg(feature = "visual-fixtures")]
            let sampling = self.snapshot_mode && visual_sample(now, &path);
            #[cfg(not(feature = "visual-fixtures"))]
            let sampling = false;
            if !sampling && !self.capture_sent && !self.busy && now - self.intro > 1.2 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
                self.capture_sent = true;
            }
            if let Some(pic) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                #[cfg(feature = "visual-fixtures")]
                if std::env::args().any(|arg| arg == "--check-corners") {
                    crate::windows::shell::check_corners(&pic);
                }
                let data: Vec<_> = pic.pixels.iter().flat_map(|v| v.to_array()).collect();
                let _ = image::save_buffer(
                    &path,
                    &data,
                    pic.width() as u32,
                    pic.height() as u32,
                    image::ColorType::Rgba8,
                );
                self.capture = None;
                if std::env::var_os("EMERALD_CAPTURE_EXIT").is_some() {
                    // Take a second frame from the same window for motion comparisons.
                    if let Some(later) =
                        std::env::var_os("EMERALD_CAPTURE_LATER").map(std::path::PathBuf::from)
                        && later != path
                        && std::env::var_os("EMERALD_CAPTURE_ALL").is_none()
                    {
                        #[cfg(feature = "visual-fixtures")]
                        if self.snapshot_mode
                            && std::env::args().any(|arg| arg == "--switch-preview")
                        {
                            self.prefs.flat_preview = !self.prefs.flat_preview;
                        }
                        self.capture = Some(later);
                        self.capture_sent = false;
                        self.intro = now - 0.3;
                        ctx.request_repaint();
                        return;
                    }
                    // Optional visual QA run. Reuse discovery samples without sending device commands.
                    if std::env::var_os("EMERALD_CAPTURE_ALL").is_some()
                        && let Some(index) = self.devices.iter().position(|d| d.key == self.device)
                        && let Some(next) = self.devices.get(index + 1).cloned()
                    {
                        self.select(&next, now);
                        self.capture =
                            Some(path.with_file_name(format!("device-{}.png", index + 2)));
                        self.capture_sent = false;
                        ctx.request_repaint();
                        return;
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(90));
            }
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.editor = Default::default();
        self.keyboard_runtime = Default::default();
        self.stop_wave_streams();
        self.runtime = None;
        if let (Some(hologram), Some(gl)) = (self.hologram.take(), gl) {
            hologram.destroy(gl);
        }
        if let (Some(stage), Some(gl)) = (self.stage.take(), gl) {
            stage.destroy(gl);
        }
    }
}

#[cfg(feature = "visual-fixtures")]
fn visual_sample(now: f64, path: &std::path::Path) -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::args().any(|a| a == "--visual-benchmark")) {
        return false;
    }
    thread_local! { static TIMES: std::cell::RefCell<Vec<f64>> = const { std::cell::RefCell::new(Vec::new()) }; }
    TIMES.with_borrow_mut(|times| {
        if now < 8. {
            if now >= 2. {
                times.push(now);
            }
            return true;
        }
        if times.len() > 1 {
            let rate = (times.len() - 1) as f64 / (times.last().unwrap() - times[0]);
            let _ = std::fs::write(path.with_extension("fps"), format!("{rate:.2}"));
            times.clear();
        }
        false
    })
}

// No sampling, file access or allocations during ordinary launches.
fn sample_intervals(now: f64) {
    use std::{cell::RefCell, io::Write};
    thread_local! {static TIMES:RefCell<Vec<f64>>=const{RefCell::new(Vec::new())};}
    TIMES.with(|times| {
        let mut times=times.borrow_mut();
        if now<36. {
            times.push(now);
        } else if !times.is_empty() {
            let path=std::env::temp_dir().join(format!("Emerald-timing-{}.txt",std::process::id()));
            if let Ok(mut log)=std::fs::File::create_new(path) {
                for (name,from,to) in [("previous",5.,15.),("new",19.,35.)] {
                    let mut gaps:Vec<f64>=times.windows(2)
                        .filter(|t| t[0]>=from && t[1]<to && t[1]>t[0])
                        .map(|t|1000.*(t[1]-t[0])).collect();
                    let n=gaps.len();
                    if n==0 { continue; }
                    gaps.sort_unstable_by(f64::total_cmp);
                    let slow=gaps.iter().filter(|t| **t>6.25).count();
                    let _=writeln!(log,"{name}: {n} intervals, p50 {:.2}, p95 {:.2}, p99 {:.2}, max {:.2} ms, {slow} over 6.25 ms",gaps[n/2],gaps[n*95/100],gaps[n*99/100],gaps[n-1]);
                }
            }
            *times=Vec::new();
        }
    });
}
fn edges(u: &Ui, r: Rect) {
    use egui::viewport::ResizeDirection::*;
    let (w, h) = (r.width(), r.height());
    for (id, (box_, dir, cursor)) in [
        (at(16., 0., w - 32., 7.), North, CursorIcon::ResizeVertical),
        (
            at(16., h - 7., w - 32., 7.),
            South,
            CursorIcon::ResizeVertical,
        ),
        (at(0., 16., 7., h - 32.), West, CursorIcon::ResizeHorizontal),
        (
            at(w - 7., 16., 7., h - 32.),
            East,
            CursorIcon::ResizeHorizontal,
        ),
        (at(0., 0., 16., 16.), NorthWest, CursorIcon::ResizeNwSe),
        (at(w - 16., 0., 16., 16.), NorthEast, CursorIcon::ResizeNeSw),
        (at(0., h - 16., 16., 16.), SouthWest, CursorIcon::ResizeNeSw),
        (
            at(w - 16., h - 16., 16., 16.),
            SouthEast,
            CursorIcon::ResizeNwSe,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let a = u
            .interact(box_, Id::new(("edge", id)), Sense::drag())
            .on_hover_cursor(cursor);
        if a.drag_started() {
            u.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

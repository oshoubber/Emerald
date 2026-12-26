mod ui;
use crate::{
    graphics::{art, stage::Stage},
    macros::{self, MacroDefinition, MacroRuntime},
    model::*,
    service::{self, Event as Update, Job},
    storage::{self, LightingPower, Prefs, Preset},
};
use egui::*;
use ui::*;
pub(crate) mod assignment;
mod devices;
mod frame;
mod gamepad;
pub(crate) fn controller_demo() -> bool {
    std::env::args_os().any(|arg| arg == "--demo-wolverine")
}
mod info;
mod inventory;
mod library;
mod lighting;
mod panels;
#[cfg(feature = "visual-fixtures")]
mod preview_sheet;
mod receipt;
mod studio;
mod updates;
use std::{
    collections::BTreeMap,
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
enum Page {
    #[default]
    Devices,
    Studio,
    Profiles,
    Macros,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
enum Tab {
    #[default]
    Light,
    Mouse,
    Audio,
    Controls,
    Customize,
}
#[derive(Clone, Copy)]
enum ChoiceMenu {
    Gamepad(gamepad::Menu),
    Effects,
    Rate,
    Sleep,
    Tracking,
}
impl ChoiceMenu {
    fn count(self, device: &Device) -> usize {
        match self {
            Self::Gamepad(menu) => menu.count(),
            Self::Effects => device.effects.len(),
            Self::Rate => device.rates.len(),
            Self::Sleep => 15,
            Self::Tracking => 3,
        }
    }
}
#[derive(Clone)]
enum Overlay {
    Assignment(Box<assignment::Editor>),
    Scenes,
    Pairing,
    LightingBatch,
    LightingPower(Device),
    Info(Device),
    Choices(ChoiceMenu, Device, Id),
    Color(Device),
    Dpi(Device),
    Profile(std::sync::Arc<Vec<service::Task>>),
    Setup(Option<usize>),
    Apply(Preset),
    DeleteProfile(usize),
    Macro(Option<usize>),
    DeleteMacro(usize),
    Messages(String, String),
    Receipt(receipt::Details),
    Notices,
}
struct Draft {
    controller: Option<Box<gamepad::Editor>>,
    lighting_paused: bool,
    power_status: service::PowerStatus,
    refresh_mouse: bool,
    live: Reading,
    sampled_at: Option<f64>,
    charge_poll_after: f64,
    level_poll_after: f64,
    buttons_read_at: Option<f64>,
    previous_wave: Option<u8>,
    staged: Vec<Change>,
    // Session history for profiles only. Never override device readings with it.
    applied: Vec<Change>,
    accepted: Vec<Change>,
    ink: [u8; 3],
    result_since: Option<std::time::Instant>,
    result: Option<(String, bool)>,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            live: Default::default(),
            controller: None,
            sampled_at: None,
            charge_poll_after: 0.,
            level_poll_after: 0.,
            buttons_read_at: None,
            lighting_paused: false,
            power_status: service::PowerStatus::On,
            refresh_mouse: false,
            previous_wave: None,
            staged: vec![],
            applied: vec![],
            accepted: vec![],
            ink: INKS[0],
            result_since: None,
            result: None,
        }
    }
}
#[test]
fn docking_updates_just_the_battery_between_full_reads() {
    let mut draft = Draft::default();
    draft.live.dpi = Some((700, 700));
    draft.live.timed_wave = Some(75);
    draft.edit(Change::Rate(500));
    draft.update_battery(false, Some(6), 0.);
    draft.update_battery(true, None, 2.);
    assert_eq!(
        (draft.live.battery, draft.live.charging),
        (Some(6), Some(true))
    );
    draft.update_battery(true, Some(9), 30.);
    draft.update_battery(false, None, 32.);
    assert_eq!(
        (draft.live.battery, draft.live.charging),
        (Some(9), Some(false))
    );
    assert_eq!(draft.live.dpi, Some((700, 700)));
    assert_eq!(draft.live.timed_wave, Some(75));
    assert_eq!(draft.staged, [Change::Rate(500)]);
    assert!(draft.sampled_at.is_none());
}

impl Draft {
    fn update_battery(&mut self, charging: bool, level: Option<u8>, time: f64) {
        self.live.charging = Some(charging);
        if let Some(percent) = level {
            self.live.battery = Some(percent);
            self.level_poll_after = time + 30.;
        }
    }
    fn applied(&mut self, op: &Change) {
        self.staged.retain(|c| c != op);
        service::set(&mut self.applied, op.clone());
    }
    fn profile_changes(&self) -> Vec<Change> {
        let mut changes = self.applied.clone();
        for op in &self.staged {
            service::set(&mut changes, op.clone());
        }
        changes
    }
    fn saved_pace(&self) -> Option<u8> {
        self.live
            .wave_delay
            .and_then(|n| {
                let v = u8::try_from(wave_percent(n)).ok()?;
                (wave_delay(v) == n && (WAVE_MIN..=100).contains(&v)).then_some(v)
            })
            .or(self.previous_wave.filter(|v| (WAVE_MIN..=100).contains(v)))
    }
    fn edit(&mut self, change: Change) {
        self.result = None;
        service::set(&mut self.staged, change);
    }
    fn latest(&self, name: &str) -> Option<&Change> {
        self.staged
            .iter()
            .chain(&self.accepted)
            .find(|op| service::field(op) == name)
    }
    fn value(&self) -> Reading {
        let mut v = self.live.clone();
        for op in self.accepted.iter().chain(&self.staged) {
            if service::field(op) == "Lighting" {
                v.effect_speed = None;
                v.timed_wave = None;
                v.studio = None;
            }
            match op {
                Change::MouseButton(edit) => v.buttons.preview(edit),
                Change::Keyboard(config) => v.keyboard.clone_from(config),
                Change::TrackingDistance(level) => v.tracking_distance = Some(*level),
                Change::LowPowerThreshold(level) => v.low_power_threshold = Some(*level),
                Change::ScrollMode(mode) => v.scroll_mode = Some(*mode),
                Change::SmartReel(on) => v.smart_reel = Some(*on),
                Change::ScrollAcceleration(on) => v.scroll_acceleration = Some(*on),
                Change::PacedEffect(e, c, speed) => {
                    v.light = Some((*e, *c));
                    v.effect_speed = Some(*speed);
                }
                Change::TimedWave(speed) => {
                    v.timed_wave = Some(*speed);
                    v.wave_delay = None;
                    v.light = Some((Effect::Wave, [0; 3]));
                }
                Change::Audio(setting) => setting.preview(&mut v.audio),
                Change::Mic(setting) => setting.preview(&mut v.mic),
                Change::Light(e, c) => {
                    v.light = Some((*e, *c));
                    v.wave_delay = (*e == Effect::Wave && !v.wave_fixed).then_some(WAVE_BASE);
                }
                Change::RainbowWave(speed) => {
                    v.light = Some((Effect::Wave, [0; 3]));
                    v.wave_delay = Some(wave_delay(*speed));
                }
                Change::Brightness(b) => v.brightness = Some(*b),
                Change::Rate(h) => v.rate = Some(*h),
                Change::Idle(s) => v.idle = Some(*s),
                Change::Dpi(x, y) => v.dpi = Some((*x, *y)),
                Change::Keys(_) => v.light = None,
                Change::Studio(scene) => {
                    v.studio = Some(scene.clone());
                    v.light = None;
                }
            }
        }
        v
    }
    fn light(&self, d: &Device) -> (Effect, [u8; 3]) {
        let fallback = if d.effects.contains(&Effect::Wave) {
            Effect::Wave
        } else {
            Effect::Static
        };
        let (e, col) = self.value().light.unwrap_or((fallback, self.ink));
        (e, if e.colored() { col } else { self.ink })
    }
}
pub struct App {
    updates: updates::Updates,
    settings: bool,
    settings_focus: Option<Id>,
    native_shell: bool,
    lighting: lighting::Lighting,
    studio: studio::Editor,
    capture: Option<std::path::PathBuf>,
    capture_sent: bool,
    preview_wave: Option<u16>,
    wave_launch: Option<crate::wave_launch::Launch>,
    pending_setup: std::collections::BTreeSet<String>,
    stage: Option<Stage>,
    preview_available: bool,
    hologram: Option<crate::graphics::hologram::Renderer>,
    logo: TextureHandle,
    tx: Sender<Job>,
    rx: Receiver<Update>,
    devices: Vec<Device>,
    device: String,
    drafts: BTreeMap<String, Draft>,
    page: Page,
    tab: Tab,
    prefs: Prefs,
    startup_enabled: std::io::Result<bool>,
    razer_services: crate::windows::razer_services::Control,
    power_edit: LightingPower,
    glass_preview: Option<u16>,
    audio_poll_after: f64,
    runtime: Option<macros::Shortcuts>,
    resume_shortcuts: bool,
    keyboard_runtime: crate::keyboard::Runtime,
    assigned_macro: Option<MacroRuntime>,
    keyboard_apply_stopped: bool,
    read_only: bool,
    busy: bool,
    writing: bool,
    snapshot_mode: bool,
    isolated_capture: bool,
    setup_edit: Preset,
    expanded_profile_device: Option<String>,
    applying: std::collections::BTreeSet<String>,
    last_scan: Option<f64>,
    switching_controller: Option<(String, f64)>,
    scan_err: String,
    info_opened_at: f64,
    overlay: Option<Overlay>,
    choice_bounds: Rect,
    closing: bool,
    openness: f32,
    focus_back: Option<Id>,
    modal_error: String,
    editor: library::MacroEditor,
    entry: String,
    other: String,
    custom: [u8; 3],
    batch: Option<receipt::Batch>,
    alert: Option<(String, String)>,
    reduced: bool,
    sys_reduce: bool,
    phase: f32,
    intro: f64,
}
pub fn name(d: &Device) -> &str {
    d.name.strip_prefix("Razer ").unwrap_or(&d.name)
}
fn effect_name(e: Effect) -> &'static str {
    match e {
        Effect::Static => "Solid color",
        Effect::Wave => "Rainbow Wave",
        Effect::Spectrum => "Spectrum cycle",
        Effect::Breathing => "Breathing",
        Effect::Off => "Lights off",
        Effect::AudioMeter => "Audio Meter",
        Effect::Fire => "Fire",
        Effect::Reactive => "Reactive",
        Effect::Starlight => "Starlight",
        Effect::Tidal => "Tidal",
        Effect::Ripple => "Ripple",
        Effect::Radiate => "Radiate",
        Effect::Wheel => "Wheel",
        Effect::Ambient => "Ambient Awareness",
    }
}
fn percent(b: u8) -> u16 {
    (b as u16 * 100 + 127) / 255
}
fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
fn from_hex(s: &str) -> Option<[u8; 3]> {
    let digits = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(digits, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
fn device_icon(d: &Device) -> u32 {
    use crate::graphics::products::Product::*;
    match crate::graphics::products::Product::identify(d) {
        Keyboard(_) | Keypad => 0xe765,
        Controller(_) => 0xe7fc,
        Mouse(_) => 0xe962,
        Extended => MAT_WIDE,
        Firefly | Pad => MAT_STANDARD,
        Mic | DesktopMic { .. } => 0xe720,
        Headset(_) | Earbuds => 0xe7f6,
        Speakers | Soundbar => 0xe767,
        Stand | RoundStand => STAND,
        Cradle | Dock => DOCK,
        Monitor | Laptop | LaptopStand => 0xe7f4,
        Hub | Bungee | Module | Tower => 0xe88e,
    }
}
fn shortened(p: &Painter, text: &str, w: f32, font: FontId) -> String {
    let mut s = text.to_owned();
    if p.layout_no_wrap(s.clone(), font.clone(), WHITE).size().x > w {
        while !s.is_empty() && p.layout_no_wrap(s.clone(), font.clone(), WHITE).size().x > w - 18. {
            s.pop();
        }
        s.push('…');
    }
    s
}
fn system_reduced() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a Win32 BOOL into the supplied pointer.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0);
    }
    enabled == 0
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        setup(ctx);
        let mut alert = None;
        let native_shell = crate::windows::shell::attach(cc).is_ok();
        let stage = cc.gl.as_ref().and_then(|gl| {
            Stage::new(gl)
                .map_err(|e| {
                    alert = Some(("Simplified graphics".into(), e));
                })
                .ok()
        });
        let icon = crate::window_icon();
        let logo = ctx.load_texture(
            "emerald",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let profile_capture = std::env::var_os("EMERALD_SNAPSHOT").and_then(|_| {
            std::env::args().find(|a| {
                matches!(
                    a.as_str(),
                    "--save-device-profile" | "--edit-setup" | "--setup-status"
                )
            })
        });
        let studio_capture = std::env::var_os("EMERALD_SNAPSHOT").is_some()
            && std::env::args().any(|a| matches!(a.as_str(), "--studio" | "--studio-focus"));
        let settings_capture = std::env::var_os("EMERALD_SNAPSHOT").is_some()
            && std::env::args().any(|a| matches!(a.as_str(), "--settings" | "--preferences"));
        let product_capture = cfg!(feature = "visual-fixtures")
            && std::env::var_os("EMERALD_SNAPSHOT").is_some()
            && std::env::args().any(|a| a == "--product-fixture");
        let macro_fixture = cfg!(feature = "visual-fixtures")
            && std::env::var_os("EMERALD_SNAPSHOT").is_some()
            && std::env::args().any(|a| a == "--macro-fixture");
        let controller_demo = controller_demo();
        let isolated_capture = controller_demo
            || profile_capture.is_some()
            || studio_capture
            || settings_capture
            || product_capture
            || macro_fixture;
        let data = if isolated_capture {
            Ok(Prefs::default())
        } else {
            storage::load()
        };
        let read_only = data.is_err();
        let mut prefs = data.unwrap_or_else(|e| {
            alert = Some((
                "Preferences unavailable".into(),
                format!(
                    "Your existing data was left untouched. Saving is disabled this session.\n{e}"
                ),
            ));
            Prefs::default()
        });
        // Rules survive restarts. Desktop-wide input interception requires a fresh opt-in.
        prefs.keyboard.enabled = false;
        #[cfg(feature = "visual-fixtures")]
        if std::env::var_os("EMERALD_SNAPSHOT").is_some() {
            prefs.mouse_button_list = std::env::args().any(|a| a == "--button-list");
            prefs.flat_preview = std::env::args().any(|a| a == "--flat-preview");
            if std::env::args().any(|a| a == "--no-aurora") {
                prefs.continuous = false;
            }
        }
        let wave_launch = crate::wave_launch::Launch::requested();
        let pending_setup = if wave_launch.is_none()
            && std::env::var_os("EMERALD_SNAPSHOT").is_none()
            && !std::env::args().any(|arg| arg.starts_with("--preview-wave="))
        {
            library::setup_keys(&prefs)
        } else {
            Default::default()
        };
        let (tx, rx) = if isolated_capture {
            // Offline fixtures never start a hardware worker or persist preferences.
            let (events, receive) = std::sync::mpsc::channel();
            if controller_demo {
                let demo_pid = std::env::args()
                    .find_map(|a| u16::from_str_radix(a.strip_prefix("--device=")?, 16).ok())
                    .filter(|pid| gamepad::pad::pc_mode(*pid))
                    .unwrap_or(gamepad::pad::PID);
                let mut controller =
                    crate::hardware::preview_device(demo_pid).expect("Wolverine catalog entry");
                controller.connection = "Simulated".into();
                let _ = events.send(Update::Devices(vec![controller]));
                let _ = events.send(Update::Done);
            } else if product_capture {
                let mut devices = studio::demo_devices();
                for d in &mut devices {
                    d.connection = "USB".into();
                    d.brightness = true;
                    d.name = match d.pid {
                        0x0c02 => "Goliathus Extended Chroma".into(),
                        0x056f => "Seiren V3 Chroma".into(),
                        0x0f08 => "Base Station Chroma".into(),
                        _ => d.name.clone(),
                    };
                }
                #[cfg(feature = "visual-fixtures")]
                if let Some(sample) = std::env::args().find_map(|a| {
                    if let Some(name) = a.strip_prefix("--sample-name=") {
                        return Some(Device {
                            pid: 0xffff,
                            name: name.replace('_', " "),
                            key: "sample".into(),
                            connection: "USB".into(),
                            ..Device::default()
                        });
                    }
                    crate::hardware::preview_device(
                        u16::from_str_radix(a.strip_prefix("--device=")?, 16).ok()?,
                    )
                }) && !devices.iter().any(|d| d.pid == sample.pid)
                {
                    devices[0] = sample;
                }
                let _ = events.send(Update::Devices(devices));
                let _ = events.send(Update::Done);
            }
            (std::sync::mpsc::channel().0, receive)
        } else {
            let (tx, rx) = service::start(ctx.clone(), &prefs);
            crate::windows::tray::connect_service(tx.clone());
            let _ = tx.send(if pending_setup.is_empty() {
                Job::Scan(true)
            } else {
                Job::DiscoverSetup
            });
            (tx, rx)
        };
        let mut app = Self {
            native_shell,
            keyboard_runtime: crate::keyboard::Runtime::with_window(cc),
            assigned_macro: None,
            keyboard_apply_stopped: false,
            lighting: Default::default(),
            studio: Default::default(),
            capture: std::env::var_os("EMERALD_SNAPSHOT").map(Into::into),
            capture_sent: false,
            wave_launch,
            pending_setup,
            preview_wave: std::env::args()
                .find_map(|s| u16::from_str_radix(s.strip_prefix("--preview-wave=")?, 16).ok()),
            stage,
            preview_available: cc.gl.is_some(),
            hologram: None,
            logo,
            tx,
            rx,
            devices: vec![],
            device: String::new(),
            drafts: Default::default(),
            page: if std::env::args().any(|a| a == "--profiles") {
                Page::Profiles
            } else {
                Page::Devices
            },
            tab: Tab::Light,
            prefs,
            startup_enabled: crate::windows::startup::enabled(),
            razer_services: Default::default(),
            power_edit: LightingPower::default(),
            glass_preview: None,
            audio_poll_after: 0.,
            runtime: None,
            resume_shortcuts: false,
            read_only,
            busy: !(studio_capture || settings_capture),
            writing: false,
            snapshot_mode: controller_demo || std::env::var_os("EMERALD_SNAPSHOT").is_some(),
            isolated_capture,
            setup_edit: Default::default(),
            expanded_profile_device: None,
            applying: Default::default(),
            last_scan: None,
            switching_controller: None,
            scan_err: String::new(),
            info_opened_at: 0.,
            overlay: None,
            settings: std::env::args()
                .any(|a| matches!(a.as_str(), "--preferences" | "--settings")),
            settings_focus: None,
            updates: updates::Updates::new(
                ctx,
                isolated_capture || std::env::var_os("EMERALD_SNAPSHOT").is_some(),
            ),
            closing: false,
            openness: 0.,
            choice_bounds: Rect::EVERYTHING,
            focus_back: None,
            modal_error: String::new(),
            editor: Default::default(),
            entry: String::new(),
            other: String::new(),
            custom: INKS[0],
            batch: None,
            alert,
            reduced: false,
            sys_reduce: system_reduced(),
            phase: 0.,
            intro: 0.,
        };
        #[cfg(feature = "visual-fixtures")]
        if macro_fixture {
            app.macro_fixture(ctx);
        }
        if studio_capture {
            app.studio_snapshot(ctx);
        } else if let Some(view) = profile_capture {
            app.profile_capture_dialog(view != "--save-device-profile", ctx);
            #[cfg(feature = "visual-fixtures")]
            if view == "--setup-status" {
                app.overlay = None;
                let mut batch =
                    receipt::Batch::new(receipt::Target::Profile(None, "Gaming".into()), vec![]);
                if std::env::args().any(|a| a == "--unconfirmed") {
                    batch
                        .issues
                        .push("BlackWidow Elite · Device unavailable".into());
                    batch.finish(0);
                } else if std::env::args().any(|a| a == "--complete") {
                    batch.finish(0);
                }
                app.batch = Some(batch);
                if std::env::args().any(|a| a == "--profile-list") {
                    app.profile_list_fixture();
                }
            }
        }
        app
    }
    fn select(&mut self, d: &Device, time: f64) {
        self.switching_controller = None;
        self.device = d.key.clone();
        self.tab = if d.seiren() {
            Tab::Audio
        } else if d.dpi_max.is_some() || d.waiting || gamepad::supported(d.pid) {
            Tab::Mouse
        } else {
            Tab::Light
        };
        self.intro = time;
    }
    fn stop_wave_streams(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        if self
            .tx
            .send(Job::Stop {
                shutdown: false,
                done: tx,
            })
            .is_ok()
        {
            let _ = rx.recv_timeout(Duration::from_secs(3));
        }
    }
    fn send(&mut self, job: Job) {
        if self.busy {
            return;
        }
        self.writing = matches!(&job, Job::Write(_) | Job::RestoreSetup(_));
        if let Job::Write(tasks) | Job::RestoreSetup(tasks) = &job {
            self.applying = tasks.iter().map(|(device, _)| device.key.clone()).collect();
            for (d, _) in tasks {
                self.pending_setup.remove(&d.key);
            }
            self.keyboard_apply_stopped = false;
        }
        self.busy = self.tx.send(job).is_ok();
        if !self.busy {
            self.alert = Some((
                "Device service stopped".into(),
                "Restart Emerald to reconnect.".into(),
            ));
            self.writing = false;
            self.applying.clear();
        }
    }
    fn open(&mut self, m: Overlay, ctx: &Context) {
        if let Overlay::Choices(_, _, anchor) = &m {
            if matches!(&self.overlay, Some(Overlay::Choices(_, _, current)) if current == anchor) {
                self.closing = !self.closing;
                ctx.request_repaint();
                return;
            }
            self.openness = 0.;
            self.focus_back = Some(*anchor);
        } else if self.overlay.is_none() {
            self.focus_back = ctx.memory(|m| m.focused());
        }
        if matches!(m, Overlay::Info(_)) {
            self.info_opened_at = ctx.input(|i| i.time);
        }
        if matches!(
            m,
            Overlay::Macro(_) | Overlay::DeleteMacro(_) | Overlay::Assignment(_)
        ) && self.runtime.take().is_some()
        {
            // Release the global hotkeys and return Raw Input to the recorder.
            self.resume_shortcuts = true;
        }
        self.overlay = Some(m);
        self.closing = false;
        self.modal_error.clear();
        ctx.request_repaint();
    }
    fn open_pairing(&mut self, ctx: &Context) {
        self.open(Overlay::Pairing, ctx);
    }
    fn open_lighting_power(&mut self, d: &Device, ctx: &Context) {
        self.power_edit = self
            .prefs
            .lighting_power
            .get(&d.key)
            .copied()
            .unwrap_or_default();
        self.power_edit.minutes = self.power_edit.minutes();
        self.open(Overlay::LightingPower(d.clone()), ctx);
    }

    fn update_keyboard(&mut self, ctx: &Context) {
        let enabled = self.prefs.keyboard.enabled;
        // Listen to the original physical input during capture. Pausing the
        // existing worker also releases any remapped keys it was holding.
        self.keyboard_runtime.update(
            &mut self.prefs.keyboard,
            !self.editor.recording() && self.devices.iter().any(Device::software_keyboard),
        );
        if enabled && !self.prefs.keyboard.enabled {
            self.keyboard_apply_stopped = true;
            for d in self.devices.iter().filter(|d| d.software_keyboard()) {
                if let Some(s) = self.drafts.get_mut(&d.key) {
                    s.live.keyboard.enabled = false;
                    for op in &mut s.staged {
                        if let Change::Keyboard(config) = op {
                            config.enabled = false;
                        }
                    }
                    s.result_since = Some(std::time::Instant::now());
                    s.result = Some((self.keyboard_runtime.status().into(), true));
                }
            }
        }
        if self.prefs.keyboard.enabled {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
    fn save(&mut self, p: Prefs) -> bool {
        if self.snapshot_mode {
            self.modal_error = "Screenshot previews cannot save preferences.".into();
            return false;
        }
        if self.read_only {
            self.modal_error =
                "Saving is disabled because the preferences could not be read.".into();
            return false;
        }
        if let Err(e) = storage::save(&p) {
            self.modal_error = e;
            return false;
        }
        self.prefs = p;
        true
    }
    fn events(&mut self, ctx: &Context, time: f64) {
        let mut inventory_ready = false;
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Update::Power(key, status) => {
                    self.drafts.entry(key).or_default().power_status = status
                }
                Update::Buttons(key, buttons) => {
                    let s = self.drafts.entry(key).or_default();
                    s.live.buttons = buttons;
                    s.buttons_read_at = Some(time);
                }
                Update::MouseLink(key, state) => {
                    let s = self.drafts.entry(key).or_default();
                    s.lighting_paused = matches!(state, service::MouseLink::Paused);
                    s.refresh_mouse = matches!(state, service::MouseLink::Resumed);
                    if s.lighting_paused {
                        s.live.light = None;
                        s.live.studio = None;
                        s.live.timed_wave = None;
                        s.live.note.clear();
                    }
                }
                Update::WaveStopped(key, why) => {
                    if let Some(s) = self.drafts.get_mut(&key) {
                        s.lighting_paused = false;
                        s.refresh_mouse = false;
                        s.live.timed_wave = None;
                        s.live.light = None;
                        s.live.studio = None;
                        s.result_since = Some(std::time::Instant::now());
                        s.result = Some((format!("Lighting stopped · {why}"), true));
                    }
                }
                Update::Devices(mut devs) => {
                    inventory_ready = true;
                    self.last_scan = Some(time);
                    self.scan_err.clear();
                    if inventory::remember(&mut devs, &mut self.prefs)
                        && !self.read_only
                        && !self.snapshot_mode
                        && let Err(err) = storage::save(&self.prefs)
                    {
                        self.alert = Some(("Could not remember mouse".into(), err));
                    }
                    for d in &devs {
                        if d.waiting
                            && let Some(draft) = self.drafts.get_mut(&d.key)
                        {
                            draft.live = Reading::default();
                            draft.sampled_at = None;
                            draft.buttons_read_at = None;
                        }
                        self.drafts.entry(d.key.clone()).or_insert_with(|| {
                            let mut draft = Draft {
                                previous_wave: self
                                    .prefs
                                    .wave_speeds
                                    .get(&d.key)
                                    .or_else(|| self.prefs.last_wave.get(&d.key))
                                    .copied(),
                                ..Default::default()
                            };
                            if let Some(rate) = self.prefs.last_wave.get(&d.key) {
                                let op = Change::RainbowWave(*rate);
                                if service::valid(d, &op) {
                                    draft.accepted.push(op);
                                }
                            }
                            draft
                        });
                    }
                    // Optional one-shot preview. Restore a draft after an update
                    // without sending any device commands or selecting its tab.
                    if let Some(pid) = self.preview_wave.take() {
                        let mut matches = devs.iter().filter(|d| d.pid == pid);
                        if let Some(d) = matches.next()
                            && matches.next().is_none()
                        {
                            let op = Change::TimedWave(WAVE_DEFAULT);
                            if service::valid(d, &op) {
                                self.drafts.entry(d.key.clone()).or_default().edit(op);
                            }
                        }
                    }
                    // Windows can send an empty inventory between the Xbox and PC identities.
                    let missing = !devs.iter().any(|d| d.key == self.device);
                    if missing
                        && let Some(old) = self
                            .devices
                            .iter()
                            .find(|d| d.key == self.device && gamepad::mode_help(d.pid))
                    {
                        self.switching_controller = Some((old.name.clone(), time + 10.));
                    }
                    let switched =
                        self.switching_controller
                            .as_ref()
                            .and_then(|(name, deadline)| {
                                if time > *deadline {
                                    return None;
                                }
                                let mut matching = devs
                                    .iter()
                                    .filter(|d| d.name == *name && gamepad::pad::pc_mode(d.pid));
                                let only = matching.next()?;
                                matching.next().is_none().then_some(only)
                            });
                    if missing || switched.is_some() {
                        let preferred = std::env::args().find_map(|a| {
                            u16::from_str_radix(a.strip_prefix("--device=")?, 16).ok()
                        });
                        if let Some(first) = switched
                            .or_else(|| devs.iter().find(|d| Some(d.pid) == preferred))
                            .or_else(|| devs.first())
                        {
                            let reconnect = switched.is_some();
                            let pending = self.switching_controller.take();
                            self.select(first, time);
                            if !reconnect {
                                self.switching_controller =
                                    pending.filter(|(_, deadline)| *deadline >= time);
                            }
                            if std::env::args().any(|arg| arg == "--device-info") {
                                self.open(Overlay::Info(first.clone()), ctx);
                            }
                            if (std::env::args().any(|arg| arg == "--customize") || reconnect)
                                && (first.basilisk()
                                    || first.software_keyboard()
                                    || gamepad::supported(first.pid))
                            {
                                self.tab = Tab::Customize;
                            } else if self.capture.is_some()
                                && std::env::args().any(|arg| arg == "--lighting-power")
                                && crate::hardware::power_supported(first)
                            {
                                self.tab = Tab::Light;
                                self.open_lighting_power(first, ctx);
                            } else if std::env::args().any(|arg| arg == "--lighting")
                                && (!first.effects.is_empty() || gamepad::supported(first.pid))
                            {
                                self.tab = Tab::Light;
                            } else if first.seiren()
                                && std::env::args().any(|arg| arg == "--controls")
                            {
                                self.tab = Tab::Controls;
                            }
                        } else {
                            self.device.clear();
                        }
                    }
                    for (key, s) in &mut self.drafts {
                        if !devs.iter().any(|d| d.key == *key) {
                            s.controller = None;
                            s.sampled_at = None;
                            s.buttons_read_at = None;
                            s.live = Reading::default();
                            s.accepted.clear();
                            if s.lighting_paused {
                                s.lighting_paused = false;
                                s.result = None;
                            }
                        }
                    }
                    if !self.read_only
                        && !self.snapshot_mode
                        && devs.iter().any(|d| {
                            !d.waiting
                                && !gamepad::supported(d.pid)
                                && self.prefs.default_index(&d.key).is_none_or(|i| {
                                    d.pid == 0x0c04
                                        && crate::hardware::wave::supported(d)
                                        && self.prefs.profiles[i].assignments[&d.key].is_empty()
                                })
                        })
                    {
                        let mut prefs = self.prefs.clone();
                        for d in devs
                            .iter()
                            .filter(|d| !d.waiting && !gamepad::supported(d.pid))
                        {
                            let i = prefs.ensure_default(d);
                            if d.pid == 0x0c04
                                && prefs.profiles[i].assignments[&d.key].is_empty()
                                && let Some(draft) = self.drafts.get(&d.key)
                            {
                                prefs.profiles[i]
                                    .assignments
                                    .insert(d.key.clone(), draft.initial_profile_options(d));
                            }
                        }
                        self.save(prefs);
                    }
                    self.devices = devs;
                    self.studio_snapshot(ctx);
                }
                Update::Battery(key, charging, level) => {
                    if self
                        .devices
                        .iter()
                        .any(|d| d.key == key && d.basilisk() && !d.waiting)
                        && let Some(draft) = self.drafts.get_mut(&key)
                    {
                        draft.update_battery(charging, level, time);
                    }
                }
                Update::AudioState(key, state) => {
                    self.audio_poll_after = time + 2.;
                    if let Some(s) = self.drafts.get_mut(&key) {
                        s.live.audio =
                            state.unwrap_or_else(|note| crate::hardware::audio::SeirenAudioState {
                                note,
                                ..Default::default()
                            });
                        s.accepted
                            .retain(|c| service::matches_value(&s.live, c).is_none());
                    }
                }
                Update::Sample(key, mut v) => {
                    if v.audio.microphone.is_some() {
                        self.audio_poll_after = time + 2.;
                    }
                    if self
                        .devices
                        .iter()
                        .any(|d| d.key == key && d.software_keyboard())
                    {
                        v.keyboard.clone_from(&self.prefs.keyboard);
                    }
                    let s = self.drafts.entry(key.clone()).or_default();
                    s.sampled_at = Some(time);
                    if v.battery.is_some() {
                        s.level_poll_after = time + 30.;
                        s.charge_poll_after = time + 2.;
                    }
                    if v.buttons.profile.is_some() || !v.buttons.note.is_empty() {
                        s.buttons_read_at = Some(time);
                    } else {
                        v.buttons = std::mem::take(&mut s.live.buttons);
                    }
                    s.previous_wave = s.saved_pace();
                    s.accepted
                        .retain(|c| service::matches_value(&v, c).is_none());
                    s.live = v;
                    if !self.read_only
                        && let Some(i) = self.prefs.default_index(&key)
                        && self.prefs.profiles[i].assignments[&key].is_empty()
                        && let Some(d) = self.devices.iter().find(|d| d.key == key && !d.waiting)
                    {
                        let options = s.initial_profile_options(d);
                        if !options.is_empty() {
                            let mut prefs = self.prefs.clone();
                            prefs.profiles[i].assignments.insert(key.clone(), options);
                            self.save(prefs);
                        }
                    }
                }
                Update::Applied {
                    key,
                    keyboard,
                    mut confirmed,
                    mut text,
                    mut warn,
                } => {
                    if let Some(mut cfg) = keyboard {
                        self.update_keyboard(ctx);
                        if self.keyboard_apply_stopped && cfg.enabled {
                            cfg.enabled = false;
                            warn = true;
                            text.push_str("\nSoftware controls stayed off after being stopped.");
                        }
                        let mut prefs = self.prefs.clone();
                        prefs.keyboard.clone_from(&cfg);
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        if self.save(prefs) {
                            for d in self.devices.iter().filter(|d| d.software_keyboard()) {
                                if let Some(s) = self.drafts.get_mut(&d.key) {
                                    s.live.keyboard.clone_from(&cfg);
                                }
                            }
                            confirmed.push(Change::Keyboard(cfg));
                            text.push_str("Software keyboard settings saved");
                        } else {
                            warn = true;
                            text.push_str(&self.modal_error);
                            // A disk error must never prevent the user from disabling input rules.
                            if !cfg.enabled {
                                self.prefs.keyboard.enabled = false;
                                for s in self.drafts.values_mut() {
                                    s.live.keyboard.enabled = false;
                                }
                            }
                        }
                    }
                    self.applying.remove(&key);
                    self.lighting
                        .record(&key, &text, warn, !confirmed.is_empty());
                    let remember_level = self
                        .devices
                        .iter()
                        .find(|d| d.key == key)
                        .is_some_and(crate::hardware::remembers_brightness);
                    let s = self.drafts.entry(key.clone()).or_default();
                    let mut last = self.prefs.last_wave.get(&key).copied();
                    let mut pace = s.saved_pace();
                    let mut brightness = self.prefs.lighting_levels.get(&key).copied();
                    for op in confirmed {
                        if let Change::Brightness(level) = op
                            && remember_level
                        {
                            brightness = Some(level);
                        }
                        if let Change::RainbowWave(speed) | Change::TimedWave(speed) = &op {
                            pace = Some(*speed);
                        }
                        if service::field(&op) == "Lighting" && !matches!(op, Change::TimedWave(_))
                        {
                            last = match &op {
                                Change::RainbowWave(speed)
                                    if service::matches_value(&s.live, &op).is_none() =>
                                {
                                    Some(*speed)
                                }
                                _ => None,
                            };
                        }
                        s.applied(&op);
                        s.accepted.retain(|a| !service::same_field(a, &op));
                        if service::matches_value(&s.live, &op).is_none() {
                            service::set(&mut s.accepted, op);
                        }
                    }
                    s.result_since = Some(std::time::Instant::now());
                    s.result = Some((text.clone(), warn));
                    s.previous_wave = pace;
                    if !self.read_only
                        && (last != self.prefs.last_wave.get(&key).copied()
                            || pace != self.prefs.wave_speeds.get(&key).copied()
                            || brightness != self.prefs.lighting_levels.get(&key).copied())
                    {
                        let mut prefs = self.prefs.clone();
                        if let Some(rate) = pace {
                            prefs.wave_speeds.insert(key.clone(), rate);
                        }
                        if let Some(level) = brightness {
                            prefs.lighting_levels.insert(key.clone(), level);
                        }
                        if let Some(rate) = last {
                            prefs.last_wave.insert(key.clone(), rate);
                        } else {
                            prefs.last_wave.remove(&key);
                        }
                        if !self.save(prefs) {
                            self.alert = Some((
                                "Could not remember lighting".into(),
                                self.modal_error.clone(),
                            ));
                        }
                    }
                    if warn && let Some(batch) = self.batch.as_mut().filter(|b| b.running()) {
                        let model = self
                            .devices
                            .iter()
                            .find(|d| d.key == key)
                            .map(name)
                            .unwrap_or("Device");
                        batch.issues.push(format!("{model} · {text}"));
                    }
                }
                Update::Error(e) => {
                    if let Some(batch) = self.batch.as_mut().filter(|b| b.running()) {
                        batch.issues.push(e.clone());
                    }
                    self.last_scan = Some(time);
                    self.scan_err = e;
                }
                Update::SetupReady => {
                    self.busy = false;
                    let tasks = self.pending_tasks(false);
                    self.send(Job::RestoreSetup(tasks));
                }
                Update::Done => {
                    inventory_ready = true;
                    if let Some(batch) = &mut self.batch {
                        batch.finish(self.applying.len());
                    }
                    self.busy = false;
                    self.writing = false;
                    self.applying.clear();
                    self.lighting.finish();
                    if let Some(launch) = &mut self.wave_launch {
                        if time >= 300. || !self.scan_err.is_empty() {
                            crate::wave_launch::record(
                                "Batch",
                                "Discovery ended before all devices responded",
                            );
                            self.wave_launch = None;
                        } else {
                            let profile = launch.profile(&self.devices, &self.prefs.profiles);
                            let tasks = launch.tasks(&self.devices);
                            if launch.finished() {
                                self.wave_launch = None;
                            }
                            if let Some(profile) = profile {
                                let mut prefs = self.prefs.clone();
                                prefs.profiles.push(profile);
                                if self.save(prefs) {
                                    crate::wave_launch::record("Profile", "Saved");
                                } else {
                                    crate::wave_launch::record("Profile", &self.modal_error);
                                    self.alert = Some((
                                        "Could not save profile".into(),
                                        self.modal_error.clone(),
                                    ));
                                }
                            }
                            if !tasks.is_empty() {
                                self.send(Job::Write(tasks));
                            }
                        }
                    }
                    // Capture the review screen without ever submitting it.
                    if self.capture.is_some()
                        && self.overlay.is_none()
                        && std::env::args().any(|arg| arg == "--lighting-review")
                        && let Some(d) = self.devices.iter().find(|d| d.key == self.device).cloned()
                        && let Some(change) = self
                            .drafts
                            .get(&d.key)
                            .and_then(|v| lighting::source_change(&d, v))
                    {
                        self.tab = Tab::Light;
                        self.open_lighting_batch(&d, change, ctx);
                    }
                }
            }
        }
        if inventory_ready
            && !self.busy
            && self.scan_err.is_empty()
            && !self.pending_setup.is_empty()
        {
            self.resume_setup(false);
        }
        self.update_keyboard(ctx);
        self.apply_key_assignments();
        if self.overlay.is_none() && self.lighting.results_waiting() {
            self.open(Overlay::LightingBatch, ctx);
        }
        if let Some(runtime) = &mut self.runtime {
            if let Some(e) = runtime.poll(&self.prefs.macros) {
                self.alert = Some(("Macro playback".into(), e));
            }
            if !runtime.is_running() {
                self.runtime = None;
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.overlay.is_none()
            && let Some((heading, msg)) = self.alert.take()
        {
            self.open(Overlay::Messages(heading, msg), ctx);
        }
        // Offline previews have no hardware worker, even if their window gains focus.
        if self.isolated_capture {
            return;
        }
        if self.updates.busy() {
            // The service continues lighting and completes pending work. Avoid
            // scheduling fresh background polls during the short handoff.
            return;
        }
        if !self.busy
            && let Some((key, s)) = self.drafts.iter_mut().find(|(_, s)| s.refresh_mouse)
        {
            s.refresh_mouse = false;
            let job = self
                .devices
                .iter()
                .find(|d| d.key == *key && !d.waiting)
                .map_or(Job::Scan(false), |d| Job::Read(d.clone()));
            self.send(job);
        }
        let info = matches!(self.overlay, Some(Overlay::Info(_)));
        if !self.busy
            && self.page == Page::Devices
            && !self.settings
            && !crate::windows::tray::background()
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
        {
            self.poll_mouse_power(ctx, time);
        }
        if !self.busy
            && (self.wave_launch.is_some()
                || (!self.pending_setup.is_empty() && time < 300.)
                || (!crate::windows::tray::background()
                    && (self.overlay.is_none() || info)
                    && ctx.input(|i| i.focused)))
        {
            if !info
                && self.page == Page::Devices
                && self.tab == Tab::Audio
                && !self.device.is_empty()
            {
                if time >= self.audio_poll_after
                    && self.tx.send(Job::PollAudio(self.device.clone())).is_ok()
                {
                    self.audio_poll_after = time + 10.;
                }
                ctx.request_repaint_after(Duration::from_secs(2));
            }
            // A paused lighting worker already checks its own dock and
            // requests fresh readings on wake. Avoid duplicate fast scans.
            let interval = if self.devices.is_empty()
                || self.devices.iter().any(|d| {
                    d.waiting && !self.drafts.get(&d.key).is_some_and(|s| s.lighting_paused)
                }) {
                2.
            } else {
                20.
            };
            let discover_after = self.last_scan.map_or(time, |at| at + interval);
            if time >= discover_after {
                self.sys_reduce = system_reduced();
                self.send(Job::Scan(false));
            } else if self.page == Page::Devices
                && self.capture.is_none()
                && self.wave_launch.is_none()
            {
                self.poll_device(ctx, time);
            }
            ctx.request_repaint_after(Duration::from_secs_f64(
                (discover_after - time).clamp(0.3, interval),
            ));
        }
    }

    fn poll_mouse_power(&mut self, ctx: &Context, time: f64) {
        let Some(mouse) = self
            .devices
            .iter()
            .find(|d| d.key == self.device)
            .and_then(|d| inventory::battery_mouse(d, &self.devices))
        else {
            return;
        };
        let Some(draft) = self.drafts.get_mut(&mouse.key) else {
            return;
        };
        if time >= draft.charge_poll_after {
            // Only request the percentage on a transition or a slow refresh.
            let previous = draft
                .live
                .charging
                .filter(|_| draft.live.battery.is_some() && time < draft.level_poll_after);
            draft.charge_poll_after = time + 2.;
            let _ = self.tx.send(Job::PollBattery(mouse.key.clone(), previous));
        }
        ctx.request_repaint_after(Duration::from_secs_f64(
            (draft.charge_poll_after - time).clamp(0.05, 2.),
        ));
    }

    fn poll_device(&mut self, ctx: &Context, time: f64) {
        let info = if let Some(Overlay::Info(d)) = &self.overlay {
            Some(d)
        } else {
            None
        };
        let key = info.map_or(&self.device, |d| &d.key);
        let Some(d) = self.devices.iter().find(|d| &d.key == key && !d.waiting) else {
            return;
        };
        let Some(draft) = self.drafts.get(&d.key) else {
            return;
        };
        if ctx.memory(|m| m.any_popup_open()) || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let opened_at = info.map_or(self.intro, |_| self.info_opened_at);
        let sample_after =
            draft.sampled_at.map_or(
                time,
                |at| {
                    if opened_at - at >= 3. { time } else { at + 30. }
                },
            );
        let buttons_after = if info.is_none() && self.tab == Tab::Customize && d.basilisk() {
            draft.buttons_read_at.map_or(time, |at| at + 20.)
        } else {
            f64::INFINITY
        };
        if time >= buttons_after {
            self.send(Job::Buttons(d.clone()));
        } else if time >= sample_after {
            self.send(Job::Read(d.clone()));
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(
                sample_after.min(buttons_after) - time,
            ));
        }
    }
    fn header(&mut self, u: &Ui, r: Rect, time: f64) {
        let ctx = u.ctx();
        let p = u.painter();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let y = 37.;
        let w = r.width();
        if !self.native_shell {
            let drag = u.interact(
                at(8., 6., w - 16., 62.),
                Id::new("drag"),
                Sense::click_and_drag(),
            );
            if drag.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            } else if drag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
        p.image(
            self.logo.id(),
            at(37., 32., 32., 32.),
            at(0., 0., 1., 1.),
            C::WHITE,
        );
        title(p, 79., 46., "Emerald", 23., WHITE);
        let width = crate::windows::shell::nav_width(w);
        let step = (width - 10.) / 4.;
        let x = (w - width) * 0.5 + 5.;
        self.pane(p, at(x - 5., 23., width, 50.), 25.);
        let selected = ctx.animate_value_with_time(
            Id::new("page indicator"),
            self.page as usize as f32,
            u.style().animation_time,
        );
        if !self.settings {
            self.lens(p, at(x + selected * step, 28., step, 40.));
        }
        for (i, (page, label, code)) in [
            (Page::Devices, "Devices", 0xe772),
            (Page::Studio, "Studio", 0xe790),
            (Page::Profiles, "Profiles", 0xf0e2),
            (Page::Macros, "Macros", 0xe756),
        ]
        .into_iter()
        .enumerate()
        {
            if nav(
                u,
                at(x + step * i as f32, 28., step, 40.),
                label,
                code,
                self.page == page && !self.settings,
            ) {
                self.settings = false;
                if page == Page::Studio && self.page != Page::Studio {
                    self.enter_studio();
                }
                self.page = page;
                self.intro = time;
            }
        }
        self.settings_header(u, w, y);
        p.line_segment(
            [pos2(w - 149., y - 11.), pos2(w - 149., y + 11.)],
            Stroke::new(1.0f32, LINE),
        );
        for (i, (name, code, cmd)) in [
            ("Minimize", 0xe921, ViewportCommand::Minimized(true)),
            (
                if max { "Restore" } else { "Maximize" },
                if max { 0xe923 } else { 0xe922 },
                ViewportCommand::Maximized(!max),
            ),
            ("Minimize to tray", 0xe8bb, ViewportCommand::Close),
        ]
        .into_iter()
        .enumerate()
        {
            let box_ = at(w - 139. + i as f32 * 42., y - 20., 42., 40.);
            let (a, mut h, mut d) = hit(u, box_, name, name);
            if i == 1 && self.native_shell {
                let (hover, press) = crate::windows::shell::maximize_feedback();
                h = h.max(anim(u, a.id.with("oshover"), hover));
                d = d.max(anim(u, a.id.with("ospress"), press));
            }
            p.rect_filled(
                box_.shrink(d),
                10,
                if i == 2 {
                    c(0xc53952).gamma_multiply(h)
                } else {
                    WHITE.gamma_multiply(h * 0.10)
                },
            );
            glyph(p, box_.center(), code, 12., mix(MUTED, WHITE, h));
            if a.on_hover_text(name).clicked() {
                ctx.send_viewport_cmd(cmd);
            }
        }
    }
    fn matte(&self) -> f32 {
        self.glass_preview.unwrap_or(self.prefs.matte).min(100) as f32 * 0.01
    }
    fn pane(&self, p: &Painter, r: Rect, k: f32) {
        if let Some(stage) = &self.stage {
            stage.pane(p, r, k, self.matte());
        } else {
            glass(p, r, k, 0., 0., c(0x151c19));
        }
    }
    fn lens(&self, p: &Painter, r: Rect) {
        if let Some(stage) = &self.stage {
            stage.lens(p, r, self.matte());
        } else {
            glass(p, r, r.height() / 2., 0.55, 0., c(0x253831));
        }
    }
}

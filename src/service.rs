use crate::{hardware, model::*};
use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
#[path = "service_power.rs"]
mod power;
#[path = "wave_clock.rs"]
mod wave_clock;
pub use power::Status as PowerStatus;
use wave_clock::Clock;
type Streams = std::collections::BTreeMap<String, Clock>;

// A sleeping Basilisk disappears from discovery while its original USB
// dock remains. The worker retains that open handle and verifies the radio slot.
fn attached(key: &str, devices: &[Device]) -> bool {
    devices.iter().any(|d| {
        d.key == key
            || (d.kind == Kind::Dock
                && d.pid == 0x00a4
                && d.paired_mouse.is_none()
                && key
                    .strip_suffix("|00ab|")
                    .is_some_and(|parent| d.key.strip_suffix("|00a4|") == Some(parent)))
    })
}

#[test]
fn sleeping_stream_requires_original_dock() {
    let mut devices = [Device {
        key: "one|00a4|".into(),
        kind: Kind::Dock,
        pid: 0xa4,
        ..Device::default()
    }];
    assert!(attached("one|00ab|", &devices));
    assert!(!attached("two|00ab|", &devices));
    devices[0].paired_mouse = Some(0x1234);
    assert!(!attached("one|00ab|", &devices));
    assert!(!attached("one|00ab|", &[]));
}

fn sample(d: &Device, streams: &Streams, power: &power::Power) -> Reading {
    let mut v = hardware::read(d);
    power.preserve_reading(d, &mut v);
    if let Some(c) = streams
        .get(&d.key)
        .filter(|s| s.streaming() || (s.active() && power.stream_blanked(&d.key)))
    {
        v.effect_speed = c.effect_speed;
        v.timed_wave = c.speed;
        v.wave_delay = None;
        v.light = c.mode;
        v.studio = c.studio.clone();
        if c.onboard {
            v.note = format!("Rainbow Wave is running on the device. {}", v.note);
        } else if let Some(rate) = c.hz() {
            v.note = format!(
                "Emerald is sending {rate:.1} lighting frames per second. {}",
                v.note
            );
        }
    }
    v
}

pub type Task = (Device, Vec<Change>);
pub enum Job {
    Stop { shutdown: bool, done: Sender<()> },
    PowerSettings(std::collections::BTreeMap<String, crate::storage::LightingPower>),
    DisplayOff(bool),
    InventoryChanged,
    Scan(bool),
    DiscoverSetup,
    RestoreSetup(Vec<Task>),
    PollAudio(String),
    PollBattery(String, Option<bool>),
    Read(Device),
    Buttons(Device),
    Write(Vec<Task>),
}
pub enum MouseLink {
    Paused,
    Resumed,
    Canceled,
}
pub enum Event {
    Power(String, PowerStatus),
    MouseLink(String, MouseLink),
    WaveStopped(String, String),
    Devices(Vec<Device>),
    AudioState(String, Result<hardware::audio::SeirenAudioState, String>),
    Battery(String, bool, Option<u8>),
    Sample(String, Reading),
    Buttons(String, hardware::mouse_bindings::Buttons),
    Applied {
        key: String,
        keyboard: Option<crate::keyboard::Config>,
        confirmed: Vec<Change>,
        text: String,
        warn: bool,
    },
    Error(String),
    SetupReady,
    Done,
}

// Start independent USB devices together. A paired mouse shares its dock's
// command channel, so start both on the same lane, in the setup's order.
fn start_setup_streams(
    tasks: &[Task],
    streams: &Streams,
    power: &power::Power,
    events: &Sender<Event>,
    ctx: &egui::Context,
) -> std::collections::BTreeMap<String, Result<Clock, String>> {
    let mut lanes = std::collections::BTreeMap::new();
    for (device, changes) in tasks {
        let Some(effect) = changes.first() else {
            continue;
        };
        if !valid(device, effect) || !effect.streamed(device) || streams.contains_key(&device.key) {
            continue;
        }
        if power.needs_restore(&device.key) {
            continue;
        }
        let lane = if device.basilisk() {
            0x00a4
        } else {
            device.pid
        };
        lanes
            .entry(lane)
            .or_insert_with(Vec::new)
            .push((device, effect));
    }
    std::thread::scope(|scope| {
        let workers: Vec<_> = lanes
            .into_values()
            .map(|lane| {
                scope.spawn(move || {
                    lane.into_iter()
                        .map(|(device, effect)| {
                            let result = Clock::start(
                                device.clone(),
                                effect,
                                events.clone(),
                                ctx.clone(),
                                || {},
                            );
                            (device.key.clone(), result)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("lighting worker panicked"))
            .collect()
    })
}

pub fn start(ctx: egui::Context, prefs: &crate::storage::Prefs) -> (Sender<Job>, Receiver<Event>) {
    let (tx, jobs) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    let settings = if std::env::var_os("EMERALD_SNAPSHOT").is_some() {
        Default::default()
    } else {
        prefs.lighting_power.clone()
    };
    let levels = prefs.lighting_levels.clone();
    std::thread::spawn(move || {
        #[cfg(feature = "visual-fixtures")]
        let fixture = std::env::var_os("EMERALD_SNAPSHOT")
            .and_then(|_| std::env::args().find(|a| a == "--mouse-fixture"));
        let mut power = power::Power::default();
        power.settings = settings;
        power.levels = levels;
        let emit = |e| {
            let _ = events.send(e);
            ctx.request_repaint();
        };
        let mut known = Vec::<Device>::new();
        let mut streams = Streams::new();
        let mut power_due: Option<Instant> = None;
        let mut inventory_due: Option<Instant> = None;
        loop {
            let deadline = power_due.into_iter().chain(inventory_due).min();
            let incoming = match deadline {
                Some(deadline) => {
                    jobs.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                }
                None => jobs
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            let (job, background) = match incoming {
                Ok(job) => (job, false),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if inventory_due.is_some_and(|at| at <= Instant::now()) {
                        inventory_due = None;
                        (Job::Scan(false), true)
                    } else {
                        power_due = power
                            .sync(&known, &streams, |key, state| {
                                emit(Event::Power(key, state))
                            })
                            .map(|after| Instant::now() + after);
                        continue;
                    }
                }
            };
            #[cfg(feature = "visual-fixtures")]
            if fixture.is_some() && !matches!(job, Job::Stop { .. }) {
                if let Job::Scan(_) | Job::Read(_) | Job::Buttons(_) = job {
                    let key = "fixture".to_owned();
                    let (device, sample) = (
                        Device {
                            key: key.clone(),
                            name: "Razer Basilisk V3 Pro".into(),
                            pid: 0xab,
                            kind: Kind::Mouse,
                            connection: "Mouse Dock Pro".into(),
                            dpi_max: Some(30000),
                            idle: true,
                            rates: vec![1000],
                            effects: vec![Effect::Wave, Effect::Off],
                            brightness: true,
                            ..Default::default()
                        },
                        Reading {
                            dpi: Some((700, 700)),
                            rate: Some(1000),
                            idle: Some(180),
                            scroll_mode: Some(ScrollMode::Tactile),
                            scroll_acceleration: Some(false),
                            smart_reel: Some(true),
                            low_power_threshold: Some(30),
                            buttons: hardware::mouse_bindings::captured_buttons(),
                            ..Default::default()
                        },
                    );
                    emit(Event::Devices(vec![device]));
                    emit(Event::Sample(key, sample));
                }
                emit(Event::Done);
                continue;
            }
            let foreground = !background
                && matches!(
                    &job,
                    Job::Scan(_)
                        | Job::DiscoverSetup
                        | Job::Read(_)
                        | Job::Buttons(_)
                        | Job::Write(_)
                        | Job::RestoreSetup(_)
                );
            let restoring = matches!(job, Job::RestoreSetup(_));
            match job {
                Job::Stop { shutdown, done } => {
                    if shutdown {
                        for dock in known
                            .iter()
                            .filter(|d| d.pid == 0x00a4 && d.kind == Kind::Dock)
                        {
                            // Stop dock streams and release brightness overrides
                            // before issuing the final volatile Off command.
                            streams.remove(&dock.key);
                            let _ = power.restore(&dock.key, &streams);
                        }
                        hardware::shutdown_docks();
                    }
                    streams.clear();
                    power.restore_on_exit(&streams, shutdown, &known);
                    let _ = done.send(());
                    break;
                }
                Job::PowerSettings(settings) => {
                    power.settings = settings;
                    power.reset_failures(|key, state| emit(Event::Power(key, state)));
                }
                Job::DisplayOff(off) => {
                    power.display_off = off;
                    power.reset_failures(|key, state| emit(Event::Power(key, state)));
                }
                Job::InventoryChanged => {
                    inventory_due = Some(Instant::now() + Duration::from_millis(450));
                    continue;
                }
                Job::PollAudio(key) => {
                    emit(Event::AudioState(key, hardware::audio::read()));
                    continue;
                }
                Job::PollBattery(key, previous) => {
                    if let Some(d) = known.iter().find(|d| d.key == key)
                        && let Some((charging, level)) = hardware::mouse_battery(d, previous)
                    {
                        emit(Event::Battery(key, charging, level));
                    }
                    continue;
                }
                Job::Scan(_) | Job::DiscoverSetup => match hardware::discover() {
                    Ok(mut devices) => {
                        devices.sort_by_key(|d| {
                            (
                                match d.kind {
                                    Kind::Mouse => 0,
                                    Kind::Keyboard => 1,
                                    Kind::Dock if d.pid == 0x00a4 => 2,
                                    Kind::Mat => 3,
                                    Kind::Dock => 4,
                                    Kind::Audio => 5,
                                    Kind::Other => 6,
                                },
                                d.name.clone(),
                                d.key.clone(),
                            )
                        });
                        streams.retain(|k, c| {
                            c.active()
                                && (c.keyboard || attached(k, &devices) || c.waiting_for_usb())
                        });
                        // USB can enumerate in stages after wake. Don't depend
                        // on a second device-change notification from Windows.
                        if streams
                            .iter()
                            .any(|(k, c)| !attached(k, &devices) && c.waiting_for_usb())
                        {
                            inventory_due = Some(Instant::now() + Duration::from_secs(1));
                        }
                        power.inventory(&devices, &streams, |key, state| {
                            emit(Event::Power(key, state))
                        });
                        emit(Event::Devices(devices.clone()));
                        if matches!(job, Job::DiscoverSetup) {
                            known = devices;
                            emit(Event::SetupReady);
                            continue;
                        }
                        for d in &devices {
                            if matches!(job, Job::Scan(true)) || !known.contains(d) {
                                emit(Event::Sample(d.key.clone(), sample(d, &streams, &power)));
                            }
                        }
                        known = devices;
                    }
                    Err(e) => emit(Event::Error(e)),
                },
                Job::Read(d) => emit(Event::Sample(d.key.clone(), sample(&d, &streams, &power))),
                Job::Buttons(d) => emit(Event::Buttons(d.key.clone(), hardware::read_buttons(&d))),
                Job::Write(tasks) | Job::RestoreSetup(tasks) => {
                    let mut started = if restoring {
                        start_setup_streams(&tasks, &streams, &power, &events, &ctx)
                    } else {
                        Default::default()
                    };
                    let remaining: Vec<_> = known
                        .iter()
                        .filter(|d| {
                            restoring && !tasks.iter().any(|(target, _)| target.key == d.key)
                        })
                        .collect();
                    for (d, changes) in tasks {
                        let mut sent = vec![];
                        let mut held_outputs = Vec::new();
                        let mut lines = vec![];
                        let mut warn = false;
                        let mut keyboard = None;
                        for (index, op) in changes.iter().enumerate() {
                            if !valid(&d, op) {
                                warn = true;
                                lines.push(format!("{} unavailable on this device", field(op)));
                                break;
                            }
                            if matches!(field(op), "Lighting" | "Brightness") {
                                if let Err(e) = power.restore(&d.key, &streams) {
                                    warn = true;
                                    lines.push(format!("Could not resume lighting · {e}"));
                                    break;
                                }
                                emit(Event::Power(d.key.clone(), PowerStatus::On));
                            }
                            let mut release_previous = || {
                                if let Some(clock) = streams.remove(&d.key) {
                                    drop(clock);
                                    if d.kind == Kind::Mouse {
                                        emit(Event::MouseLink(d.key.clone(), MouseLink::Canceled));
                                    }
                                }
                            };
                            // This is a Windows software feature. The app thread owns its lifetime.
                            if let Change::Keyboard(cfg) = op {
                                keyboard = Some(cfg.clone());
                                continue;
                            }
                            let result = if op.streamed(&d) {
                                started
                                    .remove(&d.key)
                                    .unwrap_or_else(|| {
                                        Clock::start(
                                            d.clone(),
                                            op,
                                            events.clone(),
                                            ctx.clone(),
                                            release_previous,
                                        )
                                    })
                                    .map(|clock| {
                                        streams.insert(d.key.clone(), clock);
                                    })
                            } else {
                                if field(op) == "Lighting" {
                                    release_previous();
                                }
                                hardware::apply(&d, op)
                            };
                            match result {
                                Ok(()) => {
                                    if let Change::MouseButton(edit) = op
                                        && edit.output_down()
                                    {
                                        held_outputs.push(*edit);
                                    }
                                    sent.push(op.clone());
                                }
                                Err(e) => {
                                    // Chroma streams can overwrite the shared reply before GET_FEATURE.
                                    // Never resend the setter. Reconcile against effective state instead.
                                    std::thread::sleep(std::time::Duration::from_millis(150));
                                    if !op.streamed(&d)
                                        && !op.customization()
                                        && !matches!(
                                            op,
                                            Change::Audio(_)
                                                | Change::Mic(_)
                                                | Change::TrackingDistance(_)
                                                | Change::LowPowerThreshold(_)
                                        )
                                        && matches_value(&hardware::read(&d), op) == Some(true)
                                    {
                                        sent.push(op.clone());
                                        continue;
                                    }
                                    let stopped = if index + 1 < changes.len() {
                                        " Remaining edits were skipped."
                                    } else {
                                        ""
                                    };
                                    lines.push(format!(
                                        "{} · {}.{stopped}",
                                        field(op),
                                        e.trim_end_matches('.')
                                    ));
                                    warn = true;
                                    break;
                                }
                            }
                        }
                        if changes.iter().any(|op| !op.streamed(&d)) {
                            std::thread::sleep(std::time::Duration::from_millis(110));
                        }
                        let mut value = sample(&d, &streams, &power);
                        if changes
                            .iter()
                            .any(|op| matches!(op, Change::MouseButton(_)))
                        {
                            value.buttons = hardware::read_buttons(&d);
                        }
                        // Retry a missing numeric getter once. Some devices expose no lighting readback.
                        if sent.iter().any(|op| {
                            matches!(op, Change::Dpi(..) | Change::Idle(_) | Change::Rate(_))
                                && matches_value(&value, op).is_none()
                        }) {
                            let again = hardware::read(&d);
                            value.dpi = again.dpi.or(value.dpi);
                            value.rate = again.rate.or(value.rate);
                            value.idle = again.idle.or(value.idle);
                        }
                        let mut confirmed = vec![];
                        for op in sent {
                            let result = if op.streamed(&d)
                                && !streams.get(&d.key).is_some_and(Clock::streaming)
                            {
                                Some(false)
                            } else {
                                matches_value(&value, &op)
                            };
                            let status = match result {
                                Some(true)
                                    if matches!(op, Change::TimedWave(_))
                                        && streams
                                            .get(&d.key)
                                            .is_some_and(|clock| clock.onboard) =>
                                {
                                    "Onboard Wave acknowledged"
                                }
                                Some(true) if op.streamed(&d) => "Streaming from Emerald",
                                Some(true) => "confirmed by device",
                                Some(false) => "readback differs",
                                None => "sent, unverified",
                            };
                            warn |= result != Some(true);
                            let title = match &op {
                                Change::MouseButton(e) => format!(
                                    "{} · {}",
                                    if e.shift { "Hypershift" } else { "Standard" },
                                    hardware::mouse_bindings::name(e.slot)
                                ),
                                _ => field(&op).to_owned(),
                            };
                            lines.push(format!("{title} · {status}"));
                            if result == Some(true) || (result.is_none() && !op.customization()) {
                                if let Change::Brightness(level) = op
                                    && hardware::remembers_brightness(&d)
                                {
                                    power.levels.insert(d.key.clone(), level);
                                }
                                confirmed.push(op);
                            }
                        }
                        // Sample again after device readback. Report a possible stuck
                        // key separately from the confirmed assignment, without a retry.
                        for edit in held_outputs {
                            if edit.output_down()
                                && let Some(note) = edit.output_warning()
                            {
                                lines.push(note);
                                warn = true;
                            }
                        }
                        if matches!(changes.as_slice(), [Change::TimedWave(_)]) {
                            crate::wave_launch::record(&d.name, &lines.join(" "));
                        }
                        emit(Event::Sample(d.key.clone(), value));
                        emit(Event::Applied {
                            key: d.key,
                            keyboard,
                            confirmed,
                            text: lines.join("\n"),
                            warn,
                        });
                    }
                    for d in remaining {
                        emit(Event::Sample(d.key.clone(), sample(d, &streams, &power)));
                    }
                }
            }
            power_due = power
                .sync(&known, &streams, |key, state| {
                    emit(Event::Power(key, state))
                })
                .map(|after| Instant::now() + after);
            if foreground {
                emit(Event::Done);
            }
        }
    });
    (tx, rx)
}
pub fn field(op: &Change) -> &'static str {
    match op {
        Change::TrackingDistance(_) => "Tracking distance",
        Change::LowPowerThreshold(_) => "Low power mode",
        Change::ScrollMode(_) => "Scroll mode",
        Change::ScrollAcceleration(_) => "Scroll acceleration",
        Change::SmartReel(_) => "Smart-Reel",
        Change::MouseButton(_) => "Button assignment",
        Change::Keyboard(_) => "Keyboard controls",
        Change::Audio(setting) => setting.field(),
        Change::Mic(setting) => setting.field(),
        Change::Studio(_)
        | Change::PacedEffect(..)
        | Change::TimedWave(_)
        | Change::Keys(_)
        | Change::Light(..)
        | Change::RainbowWave(_) => "Lighting",
        Change::Brightness(_) => "Brightness",
        Change::Dpi(..) => "DPI",
        Change::Idle(_) => "Sleep timer",
        Change::Rate(_) => "Polling rate",
    }
}
pub fn matches_value(v: &Reading, op: &Change) -> Option<bool> {
    match op {
        Change::TrackingDistance(n) => v.tracking_distance.map(|x| x == *n),
        Change::LowPowerThreshold(n) => v.low_power_threshold.map(|x| x == *n),
        Change::ScrollMode(n) => v.scroll_mode.map(|x| x == *n),
        Change::SmartReel(n) => v.smart_reel.map(|x| x == *n),
        Change::ScrollAcceleration(n) => v.scroll_acceleration.map(|x| x == *n),
        Change::MouseButton(e) => v
            .buttons
            .get(e.slot, e.shift)
            .map(|_| v.buttons.confirmed(e)),
        Change::Keyboard(cfg) => Some(&v.keyboard == cfg),
        Change::Studio(scene) => Some(v.studio.as_ref() == Some(scene)),
        Change::Keys(_) | Change::Light(..) | Change::RainbowWave(_) if v.studio.is_some() => {
            Some(false)
        }
        Change::PacedEffect(e, color, speed) => {
            Some(v.effect_speed == Some(*speed) && v.light == Some((*e, *color)))
        }
        Change::Light(..) if v.effect_speed.is_some() => Some(false),
        Change::TimedWave(speed) => Some(v.timed_wave == Some(*speed)),
        Change::Light(..) | Change::RainbowWave(_) if v.timed_wave.is_some() => Some(false),
        Change::Audio(setting) => setting.matches(&v.audio),
        Change::Mic(setting) => setting.matches(&v.mic),
        Change::RainbowWave(_) | Change::Light(Effect::Wave, _) => {
            if v.light?.0 != Effect::Wave {
                return Some(false);
            }
            if v.wave_fixed && matches!(op, Change::Light(Effect::Wave, _)) {
                return Some(true);
            }
            let delay = if let Change::RainbowWave(rate) = op {
                wave_delay(*rate)
            } else {
                WAVE_BASE
            };
            v.wave_delay.map(|actual| actual == delay)
        }
        Change::Light(effect, rgb) => v.light.map(|(e, c)| {
            e == *effect
                && (matches!(e, Effect::Wave | Effect::Off | Effect::Spectrum) || c == *rgb)
        }),
        Change::Keys(_) => None,
        Change::Brightness(b) => v.brightness.map(|n| n == *b),
        Change::Dpi(x, y) => v.dpi.map(|n| n == (*x, *y)),
        Change::Idle(s) => v.idle.map(|n| n == *s),
        Change::Rate(h) => v.rate.map(|n| n == *h),
    }
}
pub fn valid(d: &Device, op: &Change) -> bool {
    if d.waiting {
        return false;
    }
    match op {
        Change::TrackingDistance(_) => d.basilisk(),
        Change::LowPowerThreshold(n) => d.basilisk() && (5..=100).contains(n),
        Change::ScrollMode(_) | Change::SmartReel(_) | Change::ScrollAcceleration(_) => {
            d.basilisk()
        }
        Change::MouseButton(e) => d.basilisk() && e.valid(),
        Change::Keyboard(cfg) => d.software_keyboard() && cfg.validate().is_ok(),
        Change::Studio(scene) => scene.valid(d),
        Change::PacedEffect(e, _, speed) => {
            hardware::wave::adjustable(d, *e) && (WAVE_MIN..=100).contains(speed)
        }
        Change::TimedWave(speed) => {
            hardware::wave::supported(d)
                && d.effects.contains(&Effect::Wave)
                && (WAVE_MIN..=100).contains(speed)
        }
        Change::Audio(setting) => d.seiren() && setting.valid(),
        Change::Mic(_) => d.seiren(),
        Change::RainbowWave(speed) => d.wave_speed() && (WAVE_MIN..=100).contains(speed),
        Change::Light(e, _) => {
            d.effects.contains(e)
                && (!op.streamed(d)
                    || hardware::wave::supported(d)
                    || (*e == Effect::Spectrum && hardware::wave::single_zone(d)))
        }
        Change::Keys(colors) => d.pid == 0x0228 && !d.effects.is_empty() && colors.len() == 132,
        Change::Brightness(_) => d.brightness,
        Change::Dpi(x, y) => d
            .dpi_max
            .is_some_and(|hi| (100..=hi).contains(x) && (100..=hi).contains(y)),
        Change::Idle(s) => d.idle && (60..=900).contains(s),
        Change::Rate(h) => d.rates.contains(h),
    }
}
/// Replace only the setting explicitly selected, preserving unrelated changes.
pub fn same_field(a: &Change, b: &Change) -> bool {
    if let (Change::MouseButton(x), Change::MouseButton(y)) = (a, b) {
        return x.slot == y.slot && x.shift == y.shift;
    }
    field(a) == field(b)
}
pub fn set(changes: &mut Vec<Change>, op: Change) {
    changes.retain(|c| !same_field(c, &op));
    changes.push(op);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_assignments_are_distinct_by_control_and_layer() {
        use hardware::mouse_bindings::{Action, captured_buttons};
        let v = captured_buttons();
        let mut edits = vec![];
        for (slot, shift, key) in [(4, false, 4), (5, false, 4), (4, true, 4), (4, false, 5)] {
            set(
                &mut edits,
                Change::MouseButton(v.edit(slot, shift, Action::Keyboard(0, key)).unwrap()),
            );
        }
        assert_eq!(edits.len(), 3);
        assert!(
            matches!(&edits[2], Change::MouseButton(e) if e.slot==4 && !e.shift && e.action==Action::Keyboard(0,5))
        );
    }
    #[test]
    fn never_imply_verification() {
        let v = Reading {
            rate: Some(500),
            light: Some((Effect::Static, [0; 3])),
            ..Default::default()
        };
        assert_eq!(matches_value(&v, &Change::Rate(1000)), Some(false));
        assert_eq!(matches_value(&v, &Change::Rate(500)), Some(true));
        assert_eq!(matches_value(&v, &Change::Brightness(0)), None);
        assert_eq!(
            matches_value(&v, &Change::Light(Effect::Static, [1, 2, 3])),
            Some(false)
        );
    }
    #[test]
    fn mode_switch_preserves_brightness() {
        let mut list = vec![Change::Keys(vec![]), Change::Brightness(45)];
        set(&mut list, Change::Light(Effect::Off, [0; 3]));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], Change::Brightness(45));
    }
    #[test]
    fn refuse_unsupported_profiles() {
        let d = Device::default();
        for op in [
            Change::Rate(1000),
            Change::RainbowWave(50),
            Change::Keys(vec![[0; 3]; 132]),
            Change::Light(Effect::Off, [0; 3]),
        ] {
            assert!(!valid(&d, &op));
        }
    }

    #[test]
    fn wave_timing_and_legacy_profiles() {
        let legacy: Change = serde_json::from_str(r#"{"Light":["Wave",[0,0,0]]}"#).unwrap();
        let op = Change::RainbowWave(50);
        let mut v = Reading {
            light: Some((Effect::Wave, [0; 3])),
            ..Default::default()
        };
        assert_eq!(matches_value(&v, &op), None);
        v.wave_delay = Some(40);
        assert_eq!(matches_value(&v, &legacy), Some(true));
        assert_eq!(matches_value(&v, &op), Some(false));
        v.wave_delay = Some(80);
        assert_eq!(matches_value(&v, &op), Some(true));
        for rate in (20..=100).step_by(5) {
            assert!(wave_percent(wave_delay(rate)).abs_diff(u16::from(rate)) <= 1);
        }
    }
}

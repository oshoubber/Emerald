use crate::windows::resume;
use crate::{
    hardware::patterns::{Animator, Frame},
    model::{Change, Effect, Scene},
};
use crate::{hardware::wave::Stream, model::Device, service::Event};
use std::{
    sync::{Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

// Keep the frame rate independent of the visible cycle. All devices sample
// the same monotonic clock, so a late transfer does not change the pace.
const FRAME_MS: u64 = 40;
// 100% is one cycle per second. Changing the selected default must never
// rescale the actual speed of an existing profile.
const UNITS: u64 = 1000 / FRAME_MS * 100;
fn phase(tick: u64, speed: u8) -> f32 {
    ((tick % UNITS * u64::from(speed)) % UNITS) as f32 / UNITS as f32
}

pub(super) fn synapse_active() -> bool {
    static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let Ok(mut cache) = CACHE.lock() else {
        return true;
    };
    if let Some((since, active)) = *cache
        && since.elapsed() < Duration::from_secs(2)
    {
        return active;
    }
    let active = crate::windows::synapse::status().conflict();
    *cache = Some((Instant::now(), active));
    active
}

fn keyboard_link_error(error: &str) -> bool {
    error.starts_with("Sending a HID feature report failed:")
        && [433, 1167, 31, 121]
            .iter()
            .any(|code| error.ends_with(&format!("(os error {code})")))
}

pub struct Clock {
    accessory: bool,
    pub(super) keyboard: bool,
    pub(super) onboard: bool,
    frames: std::sync::Arc<std::sync::atomic::AtomicU64>,
    // None while paused. Reset the rate measurement after waking.
    since: std::sync::Arc<Mutex<Option<Instant>>>,
    commands: mpsc::Sender<Command>,
    worker: Option<thread::JoinHandle<()>>,
    pub mode: Option<(Effect, [u8; 3])>,
    pub studio: Option<std::sync::Arc<Scene>>,
    pub speed: Option<u8>,
    pub effect_speed: Option<u8>,
}

enum Command {
    Stop,
    PowerBlank(bool, mpsc::Sender<Result<(), String>>),
}

// These two devices can lose their volatile effect without a disconnect.
// A surviving worker or successful row write alone doesn't prove it is lit.
struct AccessoryWake {
    epoch: usize,
    due: Option<Instant>,
    failures: u8,
}

impl AccessoryWake {
    fn new() -> Self {
        Self {
            epoch: resume::power_epoch(),
            due: None,
            failures: 0,
        }
    }

    fn poll(&mut self) {
        let epoch = resume::power_epoch();
        if self.epoch != epoch {
            self.epoch = epoch;
            self.due = resume::usb_ready();
            self.failures = 0;
        }
    }

    fn delay(&self, now: Instant) -> Option<Duration> {
        self.due
            .filter(|at| *at > now)
            .map(|at| (at - now).min(Duration::from_millis(500)))
    }

    fn finish(&mut self, success: bool, now: Instant) -> bool {
        if success {
            self.due = None;
            self.failures = 0;
            return false;
        }
        if self.failures >= 5 {
            return false;
        }
        self.due = Some(now + Duration::from_millis(500 << self.failures.min(2)));
        self.failures += 1;
        true
    }
}

// Hold the original handle for restoration and respond to display/idle
// changes. A timer tick here checks for Synapse but never sends a frame.
fn hold_onboard_wave(
    rx: &mpsc::Receiver<Command>,
    speed: u8,
    mut wake: Option<AccessoryWake>,
    mut set: impl FnMut(Option<u8>, bool) -> Result<(), String>,
    conflict: impl Fn() -> bool,
) -> Result<(), String> {
    let mut blank = false;
    loop {
        let delay = wake
            .as_ref()
            .and_then(|w| w.delay(Instant::now()))
            .unwrap_or(Duration::from_secs(2));
        let msg = rx.recv_timeout(delay);
        if conflict() {
            return Err("Synapse or Chroma started.".into());
        }
        if let Some(w) = &mut wake {
            w.poll();
        }
        match msg {
            Ok(Command::PowerBlank(wanted, done)) => {
                let result = if wanted == blank || wake.as_ref().is_some_and(|w| w.due.is_some()) {
                    Ok(())
                } else {
                    set((!wanted).then_some(speed), false)
                };
                if result.is_ok() {
                    blank = wanted;
                }
                let _ = done.send(result);
            }
            Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(w) = &mut wake
            && w.due.is_some_and(|at| at <= Instant::now())
        {
            let result = set((!blank).then_some(speed), true);
            if !w.finish(result.is_ok(), Instant::now()) {
                result?;
                resume::record("onboard accessory lighting restored");
            }
        }
    }
}

// Phase 1 acquires and samples inputs on their owning thread. Only then
// release the old HID stream. Phase 2 acknowledges the first device frame.
fn handoff(
    result: &mpsc::Receiver<Result<(), String>>,
    permit: mpsc::Sender<()>,
    release_previous: impl FnOnce(),
) -> Result<(), String> {
    result.recv().map_err(|e| e.to_string())??;
    release_previous();
    permit.send(()).map_err(|e| e.to_string())?;
    result.recv().map_err(|e| e.to_string())?
}

fn wait(
    rx: &mpsc::Receiver<Command>,
    delay: Duration,
    stream: &mut Stream,
    animator: &mut Animator,
    epoch: &Mutex<Option<Instant>>,
) -> bool {
    match rx.recv_timeout(delay) {
        Err(mpsc::RecvTimeoutError::Timeout) => true,
        Ok(Command::PowerBlank(true, done)) => {
            let result = stream.draw(Frame::default()).and_then(|delivered| {
                if delivered {
                    Ok(())
                } else {
                    Err("The mouse is unavailable for automatic lighting.".into())
                }
            });
            let blanked = result.is_ok();
            let _ = done.send(result);
            if !blanked {
                return true;
            }
            // Keep the effect, transport and original restoration state alive,
            // but stop all animation sampling and HID traffic until wake.
            *epoch.lock().unwrap() = None;
            animator.pause();
            stream.verify_after_power_pause();
            while let Ok(Command::PowerBlank(blank, done)) = rx.recv() {
                let _ = done.send(Ok(()));
                if !blank {
                    return true;
                }
            }
            false
        }
        Ok(Command::PowerBlank(false, done)) => {
            let _ = done.send(Ok(()));
            true
        }
        Ok(Command::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => false,
    }
}

impl Clock {
    pub fn waiting_for_usb(&self) -> bool {
        self.accessory
            && resume::usb_ready().is_some_and(|at| Instant::now() < at + Duration::from_secs(10))
    }

    pub fn hz(&self) -> Option<f64> {
        if self.onboard {
            return None;
        }
        let since = self.since.lock().unwrap();
        let elapsed = since.as_ref()?.elapsed().as_secs_f64();
        (elapsed >= 2.)
            .then(|| self.frames.load(std::sync::atomic::Ordering::Relaxed) as f64 / elapsed)
    }
    pub fn active(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| !w.is_finished())
    }
    pub fn streaming(&self) -> bool {
        self.active() && self.since.lock().unwrap().is_some()
    }
    pub fn set_power_blank(&self, blank: bool) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.commands
            .send(Command::PowerBlank(blank, tx))
            .map_err(|_| "Lighting stream stopped.")?;
        rx.recv()
            .map_err(|_| "Lighting stream stopped.".to_owned())?
    }
    pub fn start(
        d: Device,
        change: &Change,
        events: mpsc::Sender<Event>,
        ctx: egui::Context,
        release_previous: impl FnOnce(),
    ) -> Result<Self, String> {
        if synapse_active() {
            return Err("Exit Synapse and Chroma to stream lighting from Emerald.".into());
        }
        let (effect, color, speed, studio) = match *change {
            Change::Studio(ref scene) if scene.valid(&d) => {
                (Effect::Static, [0; 3], 0, Some(scene.clone()))
            }
            Change::PacedEffect(e, color, speed) if crate::service::valid(&d, change) => {
                (e, color, speed, None)
            }
            Change::TimedWave(speed) => (Effect::Wave, [0; 3], speed, None),
            Change::Light(effect, color) if change.streamed(&d) => (effect, color, 0, None),
            _ => return Err("Unsupported streaming effect.".into()),
        };
        let effect_speed = matches!(change, Change::PacedEffect(..)).then_some(speed);
        let scene = if effect_speed.is_some() {
            let brush = crate::model::Brush {
                effect,
                color,
                speed,
                ..Default::default()
            };
            Some(std::sync::Arc::new(Scene {
                layers: vec![],
                name: String::new(),
                leds: vec![brush; d.led_count().max(1)],
            }))
        } else {
            studio.clone()
        };
        let (commands, rx) = mpsc::channel();
        let (ready, result) = mpsc::channel();
        let (permit, begin) = mpsc::channel();
        let frames = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let count = frames.clone();
        let since = std::sync::Arc::new(Mutex::new(None));
        let epoch = since.clone();
        let onboard = crate::hardware::wave::onboard_wave(&d, change);
        let accessory = d.kind == crate::model::Kind::Dock && matches!(d.pid, 0x00a4 | 0x0f08);
        let mut wake = accessory.then(AccessoryWake::new);
        let keyboard = crate::hardware::keyboard_matrix(d.pid) && !onboard;
        let worker = thread::Builder::new()
            .name(if onboard { "Onboard Wave" } else { "Lighting" }.into())
            .spawn(move || {
                static START: OnceLock<Instant> = OnceLock::new();
                let start = *START.get_or_init(Instant::now);
                let mut animator = match Animator::new(effect, color, d.pid, scene) {
                    Ok(a) => a,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let tick = start.elapsed().as_millis() as u64 / FRAME_MS;
                let mut initial =
                    match animator.sample((tick * FRAME_MS) as f64 / 1000., phase(tick, speed)) {
                        Ok(frame) => Some(frame),
                        Err(e) => {
                            let _ = ready.send(Err(e));
                            return;
                        }
                    };
                if ready.send(Ok(())).is_err() || begin.recv().is_err() {
                    return;
                }
                if synapse_active() {
                    let _ = ready.send(Err("Synapse or Chroma started.".into()));
                    return;
                }
                let mut stream = match Stream::start(&d) {
                    Ok(stream) => stream,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                if onboard {
                    if let Err(e) = stream.set_onboard_wave(Some(speed)) {
                        let _ = ready.send(Err(e));
                        return;
                    }
                    *epoch.lock().unwrap() = Some(Instant::now());
                    crate::wave_launch::record(
                        &d.name,
                        &format!("Onboard Wave acknowledged at {speed}%"),
                    );
                    let _ = ready.send(Ok(()));
                    let held = hold_onboard_wave(
                        &rx,
                        speed,
                        wake,
                        |rate, reopen| {
                            if reopen {
                                stream.reopen()?;
                            }
                            stream.set_onboard_wave(rate)
                        },
                        synapse_active,
                    );
                    if let Err(error) = held {
                        stream.yield_to_synapse();
                        resume::record("onboard lighting stopped");
                        let _ = events.send(Event::WaveStopped(d.key, error));
                        ctx.request_repaint();
                    }
                    return;
                }
                let mut first = true;
                let mut waiting = false;
                let mut reconnects = 0u8;
                let mut report =
                    (effect == Effect::Wave && crate::wave_launch::reporting()).then(Instant::now);
                loop {
                    if !first && let Some(w) = &mut wake {
                        w.poll();
                        if let Some(delay) = w.delay(Instant::now()) {
                            if !wait(&rx, delay, &mut stream, &mut animator, &epoch) {
                                return;
                            }
                            continue;
                        }
                    }
                    let resuming = !first && wake.as_ref().is_some_and(|w| w.due.is_some());
                    let tick = start.elapsed().as_millis() as u64 / FRAME_MS;
                    let frame = if synapse_active() {
                        stream.yield_to_synapse();
                        Err("Synapse or Chroma started.".to_string())
                    } else {
                        // Avoid capturing any inputs on reconnect retries. The
                        // normal draw still checks the slot right before writing.
                        let ready = if reconnects > 0 || resuming {
                            stream.reopen().map(|()| true)
                        } else if waiting {
                            stream.ready()
                        } else {
                            Ok(true)
                        };
                        ready.and_then(|connected| {
                            if !connected {
                                return Ok(false);
                            }
                            let frame = match initial.take() {
                                Some(frame) => frame,
                                None => animator
                                    .sample((tick * FRAME_MS) as f64 / 1000., phase(tick, speed))?,
                            };
                            stream.draw(frame)
                        })
                    };
                    if first {
                        if frame != Ok(true) {
                            let error = frame
                                .err()
                                .unwrap_or_else(|| "Wake the mouse and reapply lighting.".into());
                            let _ = ready.send(Err(error));
                            return;
                        }
                        *epoch.lock().unwrap() = Some(Instant::now());
                        if crate::wave_launch::reporting() {
                            let at = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_millis();
                            crate::wave_launch::record(&d.name, &format!("First frame at {at}"));
                        }
                        let _ = ready.send(Ok(()));
                        first = false;
                    } else if let Err(e) = frame {
                        if let Some(w) = &mut wake
                            && !synapse_active()
                        {
                            // Suspend may have interrupted a transfer already in flight.
                            if w.epoch != resume::power_epoch()
                                || (resuming && w.finish(false, Instant::now()))
                            {
                                continue;
                            }
                            if resuming {
                                resume::record("accessory lighting recovery failed");
                                stream.yield_to_synapse();
                            }
                        }
                        if keyboard
                            && reconnects < 12
                            && !synapse_active()
                            && (keyboard_link_error(&e)
                                || (reconnects > 0
                                    && e.starts_with("Opening the HID collection failed:")))
                        {
                            reconnects += 1;
                            *epoch.lock().unwrap() = None;
                            count.store(0, std::sync::atomic::Ordering::Relaxed);
                            animator.pause();
                            if !wait(
                                &rx,
                                Duration::from_millis(500),
                                &mut stream,
                                &mut animator,
                                &epoch,
                            ) {
                                return;
                            }
                            continue;
                        }
                        crate::wave_launch::record(&d.name, &e);
                        drop(stream);
                        let _ = events.send(Event::WaveStopped(d.key, e));
                        ctx.request_repaint();
                        return;
                    } else if frame == Ok(false) {
                        animator.pause();
                        if !waiting {
                            waiting = true;
                            *epoch.lock().unwrap() = None;
                            crate::wave_launch::record(
                                &d.name,
                                "Lighting paused, waiting for mouse",
                            );
                            let _ = events
                                .send(Event::MouseLink(d.key.clone(), super::MouseLink::Paused));
                            ctx.request_repaint();
                        }
                        if !wait(
                            &rx,
                            Duration::from_secs(2),
                            &mut stream,
                            &mut animator,
                            &epoch,
                        ) {
                            return;
                        }
                        continue;
                    } else if waiting {
                        waiting = false;
                        count.store(0, std::sync::atomic::Ordering::Relaxed);
                        *epoch.lock().unwrap() = Some(Instant::now());
                        report = (effect == Effect::Wave && crate::wave_launch::reporting())
                            .then(Instant::now);
                        crate::wave_launch::record(
                            &d.name,
                            "Original mouse verified, lighting resumed",
                        );
                        let _ =
                            events.send(Event::MouseLink(d.key.clone(), super::MouseLink::Resumed));
                        ctx.request_repaint();
                    }
                    if resuming && let Some(w) = &mut wake {
                        w.finish(true, Instant::now());
                        resume::record("accessory lighting frames restored");
                    }
                    reconnects = 0;
                    if epoch.lock().unwrap().is_none() {
                        count.store(0, std::sync::atomic::Ordering::Relaxed);
                        *epoch.lock().unwrap() = Some(Instant::now());
                    }
                    let next = Duration::from_millis(
                        tick * FRAME_MS + if animator.still() { 1000 } else { FRAME_MS },
                    );
                    let previous = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if let Some(since) = report
                        && since.elapsed() >= Duration::from_secs(8)
                    {
                        let hz = previous as f64 / since.elapsed().as_secs_f64();
                        crate::wave_launch::record(
                            &d.name,
                            &format!("{speed}% active, {hz:.1} frames/s"),
                        );
                        report = None;
                    }
                    if !wait(
                        &rx,
                        next.saturating_sub(start.elapsed()),
                        &mut stream,
                        &mut animator,
                        &epoch,
                    ) {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let clock = Self {
            accessory,
            keyboard,
            onboard,
            commands,
            worker: Some(worker),
            mode: studio.is_none().then_some((effect, color)),
            studio,
            effect_speed,
            speed: (effect == Effect::Wave).then_some(speed),
            frames,
            since,
        };
        handoff(&result, permit, release_previous)?;
        Ok(clock)
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[test]
fn accessory_retries_are_bounded_and_reset_after_a_good_frame() {
    let now = Instant::now();
    let mut wake = AccessoryWake::new();
    assert!(wake.due.is_none());
    wake.due = Some(now);
    for ms in [500, 1000, 2000, 2000, 2000] {
        assert!(wake.finish(false, now));
        assert_eq!(wake.due, Some(now + Duration::from_millis(ms)));
        assert_eq!(wake.delay(now), Some(Duration::from_millis(500)));
    }
    assert!(!wake.finish(false, now));
    assert!(!wake.finish(true, now));
    assert!(wake.due.is_none());
    assert_eq!(wake.failures, 0);
}

#[test]
fn onboard_resume_reselects_the_effect_once_and_respects_display_off() {
    for blank in [false, true] {
        let (tx, rx) = mpsc::channel();
        let (done, _) = mpsc::channel();
        for _ in 0..3 {
            tx.send(Command::PowerBlank(blank, done.clone())).unwrap();
        }
        tx.send(Command::Stop).unwrap();
        let mut wake = AccessoryWake::new();
        wake.due = Some(Instant::now());
        let mut writes = Vec::new();
        hold_onboard_wave(
            &rx,
            75,
            Some(wake),
            |speed, reopen| {
                writes.push((speed, reopen));
                Ok(())
            },
            || false,
        )
        .unwrap();
        assert_eq!(writes, [((!blank).then_some(75), true)]);
    }
}

#[test]
fn onboard_wave_only_writes_on_power_transitions() {
    let (tx, rx) = mpsc::channel();
    let (done, replies) = mpsc::channel();
    for blank in [false, true, true, false, false] {
        tx.send(Command::PowerBlank(blank, done.clone())).unwrap();
    }
    tx.send(Command::Stop).unwrap();
    let mut writes = vec![];
    hold_onboard_wave(
        &rx,
        75,
        None,
        |rate, reopen| {
            assert!(!reopen);
            writes.push(rate);
            Ok(())
        },
        || false,
    )
    .unwrap();
    assert_eq!(writes, [None, Some(75)]);
    assert_eq!(replies.try_iter().collect::<Vec<_>>(), vec![Ok(()); 5]);
}

#[test]
#[ignore = "Opt-in only: drives the Firefly V2 and returns to onboard Wave"]
fn firefly_timed_wave() {
    assert_eq!(std::env::var("EMERALD_TIMED_FIREFLY").as_deref(), Ok("1"));
    let mut devices = crate::hardware::discover()
        .unwrap()
        .into_iter()
        .filter(|d| d.pid == 0x0c04);
    let device = devices.next().unwrap();
    assert!(devices.next().is_none());
    let (tx, events) = mpsc::channel();
    let clock = Clock::start(
        device,
        &Change::TimedWave(50),
        tx,
        egui::Context::default(),
        || {},
    )
    .unwrap();
    thread::sleep(Duration::from_secs(8));
    if let Ok(Event::WaveStopped(_, reason)) = events.try_recv() {
        panic!("{reason}");
    }
    let hz = clock.hz().unwrap();
    eprintln!("Firefly V2: {hz:.2} lighting frames/s, 50 ticks/cycle");
    assert!(clock.active() && (23.0..26.0).contains(&hz));
}

#[test]
fn default_wave_runs_three_cycles_in_four_seconds_without_rescaling_saved_speeds() {
    assert_eq!(phase(25, crate::model::WAVE_DEFAULT), 0.75);
    assert_eq!(phase(100, crate::model::WAVE_DEFAULT), 0.);
    assert_eq!(FRAME_MS, 40);
    for t in [0, 1, 24, 37, 2499, 2501, u64::MAX - 50] {
        assert_eq!(phase(t, 50), phase(t + 50, 50));
        assert_ne!(phase(t, 50), phase(t + 25, 50));
    }
    assert_eq!(phase(25, 25), 0.25);
    assert_eq!(phase(25, 50), 0.5);
    assert_eq!(phase(25, 75), 0.75);
    assert_eq!(phase(25, 100), 0.);
    assert_eq!(phase(100, 25), 0.);
}

#[test]
fn unavailable_studio_input_preserves_previous_stream() {
    let (ready, result) = mpsc::channel();
    let (permit, begin) = mpsc::channel();
    ready.send(Err("Playback unavailable".to_owned())).unwrap();
    let error = handoff(&result, permit, || panic!("Dropped active stream")).unwrap_err();
    assert_eq!(error, "Playback unavailable");
    assert!(begin.recv().is_err());
}

#[test]
fn handoff_releases_before_first_write_and_requires_device_ack() {
    for ack in [Ok(()), Err("Device unavailable".to_owned())] {
        let (ready, result) = mpsc::channel();
        let (permit, begin) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let expected = ack.clone();
        let worker = thread::spawn(move || {
            ready.send(Ok(())).unwrap();
            begin.recv().unwrap();
            released
                .try_recv()
                .expect("Two streams could write at once");
            ready.send(ack).unwrap();
        });
        assert_eq!(
            handoff(&result, permit, || release.send(()).unwrap()),
            expected
        );
        worker.join().unwrap();
    }
}

#[test]
fn keyboard_link_reset_is_distinct_from_a_protocol_or_synapse_error() {
    assert!(keyboard_link_error(
        "Sending a HID feature report failed: A device which does not exist was specified. (os error 433)"
    ));
    assert!(!keyboard_link_error("Synapse or Chroma started."));
    assert!(!keyboard_link_error("The device rejected the HID command"));
}

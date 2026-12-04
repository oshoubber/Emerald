use crate::{
    hardware::patterns::Animator,
    model::{Change, Effect},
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
const DEFAULT_CYCLE_MS: u64 = 2000;
const UNITS: u64 = DEFAULT_CYCLE_MS / FRAME_MS * crate::model::WAVE_DEFAULT as u64;
fn phase(tick: u64, speed: u8) -> f32 {
    ((tick % UNITS * u64::from(speed)) % UNITS) as f32 / UNITS as f32
}

fn synapse_active() -> bool {
    static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let Ok(mut cache) = CACHE.lock() else {
        return true;
    };
    if let Some((since, active)) = *cache
        && since.elapsed() < Duration::from_secs(2)
    {
        return active;
    }
    let active = matches!(
        crate::windows::synapse::status().0,
        "Synapse 3 detected"
            | "Synapse 4 detected"
            | "Synapse 3 and 4 detected"
            | "Razer AppEngine detected"
    );
    *cache = Some((Instant::now(), active));
    active
}

pub struct Clock {
    frames: std::sync::Arc<std::sync::atomic::AtomicU64>,
    // None while paused. Reset the rate measurement after waking.
    since: std::sync::Arc<Mutex<Option<Instant>>>,
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
    pub mode: (Effect, [u8; 3]),
    pub speed: Option<u8>,
}

impl Clock {
    pub fn hz(&self) -> Option<f64> {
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
    pub fn start(
        d: Device,
        change: &Change,
        events: mpsc::Sender<Event>,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        if synapse_active() {
            return Err("Exit Synapse and Chroma to stream lighting from Emerald.".into());
        }
        let (effect, color, speed) = match *change {
            Change::TimedWave(speed) => (Effect::Wave, [0; 3], speed),
            Change::Light(effect, color) if change.streamed(&d) => (effect, color, 0),
            _ => return Err("Unsupported streaming effect.".into()),
        };
        let (stop, rx) = mpsc::channel();
        let (ready, result) = mpsc::channel();
        let frames = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let count = frames.clone();
        let since = std::sync::Arc::new(Mutex::new(None));
        let epoch = since.clone();
        let worker = thread::Builder::new()
            .name("Lighting".into())
            .spawn(move || {
                static START: OnceLock<Instant> = OnceLock::new();
                let start = *START.get_or_init(Instant::now);
                let mut animator = match Animator::new(effect, color, d.pid) {
                    Ok(a) => a,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let mut stream = match Stream::start(&d) {
                    Ok(stream) => stream,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let mut first = true;
                let mut waiting = false;
                let mut report =
                    (effect == Effect::Wave && crate::wave_launch::reporting()).then(Instant::now);
                loop {
                    let tick = start.elapsed().as_millis() as u64 / FRAME_MS;
                    let frame = if synapse_active() {
                        stream.yield_to_synapse();
                        Err("Synapse or Chroma started.".to_string())
                    } else {
                        animator
                            .sample((tick * FRAME_MS) as f64 / 1000., phase(tick, speed))
                            .and_then(|frame| stream.draw(frame))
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
                        let _ = ready.send(Ok(()));
                        first = false;
                    } else if let Err(e) = frame {
                        crate::wave_launch::record(&d.name, &e);
                        drop(stream);
                        let _ = events.send(Event::WaveStopped(d.key, e));
                        ctx.request_repaint();
                        return;
                    } else if frame == Ok(false) {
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
                        if !matches!(
                            rx.recv_timeout(Duration::from_secs(2)),
                            Err(mpsc::RecvTimeoutError::Timeout)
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
                    let next = Duration::from_millis((tick + 1) * FRAME_MS);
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
                    if !matches!(
                        rx.recv_timeout(next.saturating_sub(start.elapsed())),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let clock = Self {
            stop,
            worker: Some(worker),
            mode: (effect, color),
            speed: (effect == Effect::Wave).then_some(speed),
            frames,
            since,
        };
        result.recv().map_err(|e| e.to_string())??;
        Ok(clock)
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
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
    let clock = Clock::start(device, &Change::TimedWave(50), tx, egui::Context::default()).unwrap();
    thread::sleep(Duration::from_secs(8));
    if let Ok(Event::WaveStopped(_, reason)) = events.try_recv() {
        panic!("{reason}");
    }
    let hz = clock.hz().unwrap();
    eprintln!("Firefly V2: {hz:.2} lighting frames/s, 50 ticks/cycle");
    assert!(clock.active() && (23.0..26.0).contains(&hz));
}

#[test]
fn default_wave_takes_two_seconds_even_when_frames_are_skipped() {
    assert_eq!(crate::model::WAVE_DEFAULT, 50);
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

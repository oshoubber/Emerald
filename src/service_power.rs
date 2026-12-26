use super::{Streams, attached, wave_clock::synapse_active};
use crate::{hardware, model::Device, storage::LightingPower};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    System::SystemInformation::GetTickCount,
    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    On,
    Blank,
    Error(String),
}

enum Blank {
    Hardware(hardware::PowerBlank),
    Stream,
}

#[derive(Default)]
pub struct Power {
    pub settings: BTreeMap<String, LightingPower>,
    pub levels: BTreeMap<String, u8>,
    pub display_off: bool,
    blanks: BTreeMap<String, (Device, Blank)>,
    // A failed action is attempted again on a new transition or write.
    failed: BTreeMap<String, bool>,
    restore_retry: BTreeMap<String, (u8, Instant)>,
}

impl Power {
    pub fn reset_failures(&mut self, mut emit: impl FnMut(String, Status)) {
        for key in std::mem::take(&mut self.failed).into_keys() {
            if !self.blanks.contains_key(&key) {
                emit(key, Status::On);
            }
        }
        self.restore_retry.clear();
    }

    pub fn inventory(
        &mut self,
        devices: &[Device],
        streams: &Streams,
        mut emit: impl FnMut(String, Status),
    ) {
        self.blanks.retain(|key, _| {
            let present =
                attached(key, devices) || streams.get(key).is_some_and(|s| s.waiting_for_usb());
            if !present {
                emit(key.clone(), Status::On);
            }
            present
        });
        self.reset_failures(emit);
    }

    pub fn preserve_reading(&self, device: &Device, reading: &mut crate::model::Reading) {
        if let Some((_, Blank::Hardware(blank))) = self.blanks.get(&device.key) {
            blank.keep_previous(reading);
        }
    }

    pub fn stream_blanked(&self, key: &str) -> bool {
        matches!(self.blanks.get(key), Some((_, Blank::Stream)))
    }

    pub fn needs_restore(&self, key: &str) -> bool {
        self.blanks.contains_key(key)
    }

    fn blank(&mut self, d: &Device, streams: &Streams) -> Result<(), String> {
        if synapse_active() {
            return Err("Exit Synapse and Chroma to use automatic lighting.".into());
        }
        if let Some(clock) = streams.get(&d.key).filter(|clock| clock.active()) {
            clock.set_power_blank(true)?;
            self.blanks
                .insert(d.key.clone(), (d.clone(), Blank::Stream));
        } else {
            let blank = hardware::PowerBlank::prepare(d, self.levels.get(&d.key).copied())?;
            if let Err(error) = blank.set(true) {
                // The command can take effect before its acknowledgement, or
                // fail after one zone. Retain the original values for recovery.
                if blank.set(false).is_err() {
                    self.blanks
                        .insert(d.key.clone(), (d.clone(), Blank::Hardware(blank)));
                }
                return Err(error);
            }
            self.blanks
                .insert(d.key.clone(), (d.clone(), Blank::Hardware(blank)));
        }
        Ok(())
    }

    pub fn restore(&mut self, key: &str, streams: &Streams) -> Result<(), String> {
        self.failed.remove(key);
        match self.blanks.get(key) {
            Some((_, Blank::Hardware(blank))) => blank.set(false)?,
            Some((_, Blank::Stream)) => {
                if let Some(clock) = streams.get(key).filter(|clock| clock.active()) {
                    clock.set_power_blank(false)?;
                }
            }
            None => {}
        }
        self.restore_retry.remove(key);
        self.blanks.remove(key);
        Ok(())
    }

    pub fn restore_on_exit(&mut self, streams: &Streams, skip_docks: bool, devices: &[Device]) {
        let keys: Vec<_> = self.blanks.keys().cloned().collect();
        for key in keys {
            if !skip_docks || !devices.iter().any(|d| d.key == key && d.pid == 0x00a4) {
                let _ = self.restore(&key, streams);
            }
        }
    }

    pub fn sync(
        &mut self,
        devices: &[Device],
        streams: &Streams,
        mut emit: impl FnMut(String, Status),
    ) -> Option<Duration> {
        let sleeping: Vec<_> = self
            .blanks
            .values()
            .map(|(device, _)| device)
            .filter(|d| !devices.iter().any(|device| device.key == d.key))
            .cloned()
            .collect();
        let targets = || {
            devices
                .iter()
                .chain(&sleeping)
                .filter(|d| hardware::power_supported(d))
        };
        let idle = targets()
            .any(|d| self.settings.get(&d.key).is_some_and(|p| p.idle))
            .then(idle_for)
            .flatten();
        let now = Instant::now();
        let mut next: Option<Duration> = None;
        let mut schedule = |duration| {
            next = Some(next.map_or(duration, |old| old.min(duration)));
        };
        for d in targets() {
            let prefs = self.settings.get(&d.key).copied().unwrap_or_default();
            let (wanted, check) = decision(prefs, self.display_off, idle);
            if let Some(check) = check {
                schedule(check);
            }
            let blanked = self.blanks.contains_key(&d.key);
            if self
                .failed
                .get(&d.key)
                .is_some_and(|state| *state != wanted)
            {
                self.failed.remove(&d.key);
                if !blanked {
                    emit(d.key.clone(), Status::On);
                }
            }
            if wanted == blanked {
                self.restore_retry.remove(&d.key);
                continue;
            }
            if wanted {
                if self.failed.contains_key(&d.key) {
                    continue;
                }
                match self.blank(d, streams) {
                    Ok(()) => emit(d.key.clone(), Status::Blank),
                    Err(error) => {
                        self.failed.insert(d.key.clone(), true);
                        emit(d.key.clone(), Status::Error(error));
                    }
                }
            } else {
                let (attempts, retry) = self.restore_retry.get(&d.key).copied().unwrap_or((0, now));
                let dock_mouse = d.basilisk() && d.connection == "Mouse Dock Pro";
                if attempts >= 5 && !dock_mouse {
                    continue;
                }
                if retry > now {
                    schedule(retry - now);
                    continue;
                }
                let result = if synapse_active() {
                    Err("Exit Synapse and Chroma to resume automatic lighting.".into())
                } else {
                    self.restore(&d.key, streams)
                };
                match result {
                    Ok(()) => emit(d.key.clone(), Status::On),
                    Err(error) => {
                        let delay = Duration::from_secs((1 << attempts).min(30));
                        self.restore_retry
                            .insert(d.key.clone(), ((attempts + 1).min(5), now + delay));
                        schedule(delay);
                        if attempts < 5 {
                            emit(d.key.clone(), Status::Error(error));
                        }
                    }
                }
            }
        }
        Some(next?.max(Duration::from_millis(40)))
    }
}

fn idle_for() -> Option<Duration> {
    let mut input = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        ..LASTINPUTINFO::default()
    };
    // The timestamps are 32-bit monotonic Windows tick counters.
    unsafe {
        (GetLastInputInfo(&mut input) != 0)
            .then(|| Duration::from_millis(u64::from(GetTickCount().wrapping_sub(input.dwTime))))
    }
}

fn decision(
    prefs: LightingPower,
    display_off: bool,
    idle: Option<Duration>,
) -> (bool, Option<Duration>) {
    if prefs.display && display_off {
        return (true, None);
    }
    if !prefs.idle {
        return (false, None);
    }
    let Some(elapsed) = idle else {
        return (false, Some(Duration::from_secs(10)));
    };
    let limit = Duration::from_secs(u64::from(prefs.minutes()) * 60);
    if elapsed >= limit {
        // Only while already due to blank, check the session input stamp at
        // one-second intervals so keyboard/mouse activity can wake the lights.
        (true, Some(Duration::from_secs(1)))
    } else {
        (false, Some(limit - elapsed))
    }
}

#[test]
fn display_and_idle_reasons_clear_independently() {
    let settings = LightingPower {
        display: true,
        idle: true,
        minutes: 5,
    };
    assert_eq!(
        decision(
            LightingPower::default(),
            true,
            Some(Duration::from_secs(1000))
        ),
        (false, None)
    );
    assert_eq!(decision(settings, true, Some(Duration::ZERO)), (true, None));
    assert_eq!(
        decision(settings, false, Some(Duration::from_secs(300))),
        (true, Some(Duration::from_secs(1)))
    );
    assert_eq!(
        decision(settings, false, Some(Duration::from_secs(2))),
        (false, Some(Duration::from_secs(298)))
    );
}

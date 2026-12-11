//! Explicit Wave recovery takes precedence over the selected startup setup.
use crate::{
    model::{Change, Device, WAVE_DEFAULT},
    service::{self, Task},
};
use std::{
    collections::BTreeSet,
    fs::File,
    io::Write,
    sync::{Mutex, OnceLock},
    time::Instant,
};

static RECEIPT: OnceLock<(Instant, Mutex<File>)> = OnceLock::new();

pub fn reporting() -> bool {
    RECEIPT
        .get()
        .is_some_and(|(t, _)| t.elapsed().as_secs() < 330)
}

pub fn record(name: &str, result: &str) {
    if reporting()
        && let Ok(mut f) = RECEIPT.get().unwrap().1.lock()
    {
        let _ = writeln!(f, "{name} | {result}");
    }
}

#[derive(Default)]
pub struct Launch {
    waiting: Option<BTreeSet<String>>,
    save_profile: bool,
}

impl Launch {
    pub fn requested() -> Option<Self> {
        let recovery = std::env::args().any(|a| a == "--apply-wave-defaults");
        if (!recovery && std::env::var_os("EMERALD_STARTUP_TIMING").is_none())
            || std::env::var_os("EMERALD_SNAPSHOT").is_some()
        {
            return None;
        }
        let path = std::env::temp_dir().join(format!("Emerald-wave-{}.log", std::process::id()));
        if let Ok(f) = File::create_new(path) {
            let _ = RECEIPT.set((Instant::now(), Mutex::new(f)));
        }
        recovery.then(|| Self {
            save_profile: std::env::args().any(|a| a == "--save-wave-profile"),
            ..Default::default()
        })
    }

    // Explicit recovery of a requested preset. A remembered, sleeping
    // Basilisk can belong to the preset without ever being written asleep.
    pub fn profile(
        &mut self,
        devices: &[Device],
        existing: &[crate::storage::Preset],
    ) -> Option<crate::storage::Preset> {
        if !std::mem::take(&mut self.save_profile) {
            return None;
        }
        let op = Change::TimedWave(WAVE_DEFAULT);
        let tasks: Vec<Task> = devices
            .iter()
            .filter(|d| service::valid(d, &op) || (d.waiting && d.basilisk()))
            .map(|d| (d.clone(), vec![op.clone()]))
            .collect();
        if tasks.is_empty() {
            return None;
        }
        let mut preset =
            crate::storage::Preset::selected("Rainbow Wave", &tasks, &Default::default());
        let mut suffix = 2;
        while let Some(p) = existing
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&preset.name))
        {
            if p.assignments == preset.assignments {
                return None;
            }
            preset.name = format!("Rainbow Wave {suffix}");
            suffix += 1;
        }
        Some(preset)
    }

    pub fn tasks(&mut self, devices: &[Device]) -> Vec<Task> {
        let first = self.waiting.is_none();
        let waiting = self.waiting.get_or_insert_with(BTreeSet::new);
        let op = Change::TimedWave(WAVE_DEFAULT);
        let mut tasks = Vec::new();
        for d in devices {
            if !first && !waiting.contains(&d.key) {
                continue;
            }
            if d.waiting {
                if waiting.insert(d.key.clone()) {
                    record(&d.name, "Waiting for wake");
                }
            } else if service::valid(d, &op) {
                waiting.remove(&d.key);
                tasks.push((d.clone(), vec![op.clone()]));
            } else if first {
                record(&d.name, "Unsupported, skipped");
            }
        }
        tasks
    }

    pub fn finished(&self) -> bool {
        self.waiting.as_ref().is_some_and(BTreeSet::is_empty)
    }
}

#[test]
fn recovery_includes_sleeping_mouse_without_overwriting_profiles() {
    let mouse = Device {
        kind: crate::model::Kind::Mouse,
        pid: 0xab,
        key: "mouse".into(),
        waiting: true,
        ..Default::default()
    };
    let mut launch = Launch {
        save_profile: true,
        ..Default::default()
    };
    let devices = [mouse, Device::default()];
    let existing = crate::storage::Preset {
        name: "Rainbow Wave".into(),
        ..Default::default()
    };
    let preset = launch.profile(&devices, &[existing]).unwrap();
    assert_eq!(preset.name, "Rainbow Wave 2");
    assert_eq!(preset.assignments.len(), 1);
    assert_eq!(
        preset.assignments["mouse"],
        vec![Change::TimedWave(WAVE_DEFAULT)]
    );
    assert!(launch.profile(&devices, &[]).is_none());
    assert!(launch.tasks(&devices).is_empty());
}

#[test]
fn batch_only_sends_wave_once_and_limits_wake_to_initial_targets() {
    use crate::model::{Effect, Kind};
    let mut launch = Launch::default();
    let d = Device {
        pid: 0x0c04,
        key: "mat".into(),
        kind: Kind::Mat,
        effects: vec![Effect::Wave],
        ..Default::default()
    };
    let mut asleep = Device {
        key: "waiting".into(),
        waiting: true,
        ..d.clone()
    };
    let tasks = launch.tasks(&[d.clone(), asleep.clone(), Device::default()]);
    assert_eq!(
        tasks,
        vec![(d.clone(), vec![Change::TimedWave(WAVE_DEFAULT)])]
    );
    assert!(!launch.finished());
    asleep.waiting = false;
    let new = Device {
        key: "new".into(),
        ..d.clone()
    };
    assert_eq!(
        launch.tasks(&[d, new, asleep.clone()]),
        vec![(asleep, vec![Change::TimedWave(WAVE_DEFAULT)])]
    );
    assert!(launch.finished());
}

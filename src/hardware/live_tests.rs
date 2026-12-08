//! Manually invoked hardware tests. Never run during normal build, test, or startup.
use crate::{hardware, model::*, service::matches_value};
use std::{thread::sleep, time::Duration};

#[test]
#[ignore = "Opt-in only: leaves the Basilisk's current Wave at half speed"]
fn basilisk_half_speed() {
    assert_eq!(std::env::var("EMERALD_KEEP_HALF_WAVE").as_deref(), Ok("1"));
    let device = local(0x00ab);
    assert_eq!(device.name, "Razer Basilisk V3 Pro");
    let read = || {
        (0..5)
            .find_map(|_| {
                sleep(Duration::from_millis(150));
                let r = hardware::read(&device);
                (r.wave_delay.is_some() && r.brightness.is_some()).then_some(r)
            })
            .expect("Complete Wave and brightness readings required")
    };
    let state = read();
    let op = Change::RainbowWave(50);
    if matches_value(&state, &op) != Some(true) {
        assert_eq!(matches_value(&state, &Change::RainbowWave(100)), Some(true));
        let ack = hardware::apply(&device, &op);
        eprintln!("Set half speed: {ack:?}");
    }
    assert_eq!(sample(&device, &op), Some(true));
    let after = read();
    eprintln!(
        "Delay {:?} to {:?}, brightness {:?} to {:?}",
        state.wave_delay, after.wave_delay, state.brightness, after.brightness
    );
    assert_eq!(after.wave_delay, Some(80));
    assert_eq!(after.brightness, state.brightness);
}

fn local(pid: u16) -> Device {
    let mut a: Vec<_> = hardware::discover()
        .expect("discovery")
        .into_iter()
        .filter(|d| d.pid == pid)
        .collect();
    assert_eq!(a.len(), 1, "Need exactly one matching device");
    a.remove(0)
}
fn sample(d: &Device, op: &Change) -> Option<bool> {
    for _ in 0..3 {
        sleep(Duration::from_millis(132));
        let r = hardware::read(d);
        if let Some(v) = matches_value(&r, op) {
            eprintln!("Device feedback for {op:?} = {v}");
            return Some(v);
        }
        eprintln!("Read failed: {}", r.note);
    }
    None
}
fn cycle(d: &Device, original: Change, proposed: Change) {
    assert_eq!(
        sample(d, &original),
        Some(true),
        "unexpected baseline; stopping before write"
    );
    let result = hardware::apply(d, &proposed);
    eprintln!("{} {proposed:?} {result:?}", d.name);
    let matches = sample(d, &proposed);
    // Even if acknowledgement was lost, restore the exact baseline.
    let mut restored = false;
    for _ in 0..3 {
        let restore = hardware::apply(d, &original);
        eprintln!("restore {original:?}: {restore:?}");
        if sample(d, &original) == Some(true) {
            restored = true;
            break;
        }
    }
    assert!(
        restored,
        "RESTORE UNCONFIRMED. Original setting {original:?}"
    );
    assert_eq!(matches, Some(true), "Temporary change unconfirmed");
}
#[test]
#[ignore = "Changes microphone LED level, then restores"]
fn seiren_brightness() {
    cycle(
        &local(0x056f),
        Change::Brightness(255),
        Change::Brightness(230),
    );
}
#[test]
#[ignore = "Changes only the mouse sleep timer, then restores"]
fn mouse_sleep() {
    cycle(&local(0x00ab), Change::Idle(180), Change::Idle(240));
}
#[test]
#[ignore = "Temporarily tests the Basilisk tracking presets and restores Medium"]
fn basilisk_tracking_presets() {
    let mouse = local(0x00ab);
    for level in [TrackingDistance::Low, TrackingDistance::High] {
        cycle(
            &mouse,
            Change::TrackingDistance(TrackingDistance::Medium),
            Change::TrackingDistance(level),
        );
    }
}
#[test]
#[ignore = "Changes mouse polling configuration, then restores"]
fn mouse_rate() {
    cycle(&local(0x00ab), Change::Rate(1000), Change::Rate(500));
}

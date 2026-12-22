use super::*;

/// Run only on the display copy. The service and HID route table continue to
/// contain exclusively devices the current scan actually found.
pub(super) fn remember(devices: &mut Vec<Device>, prefs: &mut Prefs) -> bool {
    let mut changed = false;
    if prefs.dock_mice.is_none() {
        // Older versions have no inventory. Migrate exact keys from applied
        // settings once, never inferring a mouse from the dock model alone.
        let keys: std::collections::BTreeSet<String> = prefs
            .wave_speeds
            .keys()
            .chain(prefs.last_wave.keys())
            .filter(|key| key.ends_with("|00ab|"))
            .cloned()
            .collect();
        changed = !keys.is_empty();
        prefs.dock_mice = Some(keys);
    }
    let seen = prefs.dock_mice.as_mut().unwrap();
    let mut waiting = vec![];
    for dock in devices
        .iter()
        .filter(|d| d.kind == Kind::Dock && d.pid == 0x00a4)
    {
        let Some(parent) = dock.key.strip_suffix("|00a4|") else {
            continue;
        };
        let key = format!("{parent}|00ab|");
        if dock.paired_mouse.is_some_and(|pid| pid != 0x00ab) {
            changed |= seen.remove(&key);
        } else if devices
            .iter()
            .any(|d| d.key == key && d.basilisk() && !d.waiting)
        {
            changed |= seen.insert(key);
        } else if seen.contains(&key) {
            waiting.push(Device {
                key,
                waiting: true,
                kind: Kind::Mouse,
                pid: 0x00ab,
                name: "Razer Basilisk V3 Pro".into(),
                connection: "Mouse Dock Pro".into(),
                note: "Previously connected through this dock. Waiting for the mouse to respond."
                    .into(),
                ..Default::default()
            });
        }
    }
    // Keep the same slot as the live mouse, ahead of keyboards and docks.
    let i = devices.partition_point(|d| d.kind == Kind::Mouse);
    devices.splice(i..i, waiting);
    changed
}

// The charging puck does not enumerate as another device. Only display
// telemetry from the live mouse on this exact dock's radio slot.
pub(super) fn battery_mouse<'a>(selected: &'a Device, devices: &'a [Device]) -> Option<&'a Device> {
    if selected.basilisk() && selected.pid == 0xab {
        return (!selected.waiting).then_some(selected);
    }
    if selected.kind != Kind::Dock || selected.pid != 0xa4 || selected.paired_mouse != Some(0xab) {
        return None;
    }
    let parent = selected.key.strip_suffix("|00a4|")?;
    devices.iter().find(|d| {
        !d.waiting && d.basilisk() && d.pid == 0xab && d.key.strip_suffix("|00ab|") == Some(parent)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dock(parent: &str, paired_mouse: Option<u16>) -> Device {
        Device {
            key: format!("{parent}|00a4|"),
            kind: Kind::Dock,
            pid: 0xa4,
            paired_mouse,
            ..Default::default()
        }
    }
    #[test]
    fn battery_follows_only_the_live_mouse_on_this_dock() {
        let mouse = Device {
            key: "one|00ab|".into(),
            kind: Kind::Mouse,
            pid: 0xab,
            ..Default::default()
        };
        let mut devices = [mouse];
        let matched = dock("one", Some(0xab));
        assert_eq!(battery_mouse(&matched, &devices), Some(&devices[0]));
        assert_eq!(battery_mouse(&devices[0], &devices), Some(&devices[0]));
        assert!(battery_mouse(&dock("two", Some(0xab)), &devices).is_none());
        assert!(battery_mouse(&dock("one", None), &devices).is_none());
        devices[0].waiting = true;
        assert!(battery_mouse(&matched, &devices).is_none());
        assert!(battery_mouse(&devices[0], &devices).is_none());
    }
    #[test]
    fn sleep_restart_wake_keep_identity_without_granting_write_access() {
        let mut prefs = Prefs::default();
        let mouse = Device {
            key: "one|00ab|".into(),
            kind: Kind::Mouse,
            pid: 0xab,
            ..Default::default()
        };
        let live = vec![mouse.clone(), dock("one", Some(0xab))];
        assert!(remember(&mut live.clone(), &mut prefs));
        let mut prefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        let mut asleep = vec![dock("one", None), dock("two", None)];
        assert!(!remember(&mut asleep, &mut prefs));
        assert_eq!(asleep.len(), 3);
        assert_eq!(asleep[0].key, mouse.key);
        assert!(asleep[0].waiting);
        assert!(!service::valid(&asleep[0], &Change::LowPowerThreshold(30)));
        let mut awake = live.clone();
        remember(&mut awake, &mut prefs);
        assert_eq!(awake, live);
    }
    #[test]
    fn legacy_mouse_only_on_exact_dock_and_forgotten_after_repairing() {
        let mut prefs = Prefs::default();
        prefs.wave_speeds.insert("one|00ab|".into(), 50);
        let mut absent = vec![dock("two", None)];
        remember(&mut absent, &mut prefs);
        assert_eq!(absent.len(), 1);
        let mut back = vec![dock("one", None)];
        remember(&mut back, &mut prefs);
        assert!(back[0].waiting);
        assert!(remember(&mut vec![dock("one", Some(0x1234))], &mut prefs));
        let mut back = vec![dock("one", None)];
        remember(&mut back, &mut prefs);
        assert_eq!(back.len(), 1);
    }
}

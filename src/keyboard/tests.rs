use super::engine::{Action, Engine};
use super::*;
use Action::{Block, Pass, Stop};

fn send(up: u16, down: u16) -> Action {
    Action::Send {
        up: up as usize,
        down: down as usize,
    }
}

fn step(e: &mut Engine, key: u16, down: bool, gaming: bool) -> Action {
    let action = e.event(key as usize, down, gaming, false);
    if let Action::Send { up, down } = action {
        e.accepted(up, down, usize::from(up != 0) + usize::from(down != 0));
    }
    action
}

fn run(e: &mut Engine, events: &[(u16, bool, Action)]) {
    for (key, down, expected) in events {
        assert_eq!(&step(e, *key, *down, false), expected);
    }
}

#[test]
fn config_defaults_and_invalid_settings_never_start_a_worker() {
    let mut c: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(c, Config::default());
    assert_eq!(c.snap_pairs, [[VK_A, VK_D]]);
    assert!(!c.enabled && !c.has_rules());
    let mut runtime = Runtime::default();
    runtime.update(&mut c, true);
    assert!(!runtime.active());
    c.enabled = true;
    c.snap_enabled = true;
    runtime.update(&mut c, false);
    assert!(!runtime.active());
    c.snap_pairs.push([VK_W, VK_A]);
    assert!(c.validate().is_err());
    runtime.update(&mut c, true);
    assert!(!c.enabled && !runtime.active());
    c.snap_pairs.pop();
    c.standard.insert(NUM_ENTER, VK_F12);
    c.hypershift.insert(VK_F2, 0);
    assert!(c.validate().is_ok());
    assert_eq!(
        serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(),
        c
    );
    c.standard.insert(c.layer_key, VK_SHIFT);
    assert!(c.validate().is_err());
    assert!(!supported_key(0) && !supported_key(VK_PAUSE) && !supported_key(65535));
}

#[test]
fn layer_fallback_and_remap_stay_pinned_until_release() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        layer_key: VK_SPACE,
        standard: [(VK_A, VK_D), (VK_D, VK_F)].into(),
        hypershift: [(VK_A, VK_H), (VK_B, 0)].into(),
        ..Default::default()
    });
    run(
        &mut e,
        &[
            (VK_A, true, send(0, VK_D)), // Never recursively map D to F.
            (VK_SPACE, true, Block),
            (VK_A, true, send(0, VK_D)),
            (VK_A, false, send(VK_D, 0)),
            (VK_A, true, send(0, VK_H)),
            (VK_B, true, Block),
            (VK_D, true, send(0, VK_F)),
            (VK_SPACE, false, Block),
            (VK_A, true, send(0, VK_H)),
            (VK_B, false, Block),
            (VK_A, false, send(VK_H, 0)),
            (VK_D, false, send(VK_F, 0)),
            (VK_W, true, Pass),
            (VK_W, false, Pass),
        ],
    );
    assert!(!e.release_due.contains(&true));
}

#[test]
fn snap_pairs_are_independent_and_repeats_do_not_steal_priority() {
    let mut e = Engine::new(&Config {
        snap_enabled: true,
        snap_pairs: vec![[VK_A, VK_D], [VK_W, VK_S]],
        ..Default::default()
    });
    run(
        &mut e,
        &[
            (VK_A, true, Pass),
            (VK_W, true, Pass),
            (VK_D, true, send(VK_A, VK_D)),
            (VK_A, true, Block),
            (VK_S, true, send(VK_W, VK_S)),
            (VK_D, false, send(VK_D, VK_A)),
            (VK_W, false, Block),
            (VK_S, false, Pass),
            (VK_A, false, Pass),
        ],
    );
    assert!(!e.release_due.contains(&true));
}

#[test]
fn overlapping_remaps_restore_newest_remaining_owner() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        standard: [(VK_X, VK_A), (VK_Y, VK_A)].into(),
        snap_enabled: true,
        ..Default::default()
    });
    run(
        &mut e,
        &[
            (VK_X, true, send(0, VK_A)),
            (VK_D, true, send(VK_A, VK_D)),
            (VK_Y, true, send(VK_D, VK_A)),
            (VK_Y, false, send(VK_A, VK_D)),
            (VK_D, false, send(VK_D, VK_A)),
            (VK_X, false, send(VK_A, 0)),
        ],
    );
    assert!(!e.release_due.contains(&true));
}

#[test]
fn snap_sequences_match_last_held_key_and_have_balanced_releases() {
    // Three sources for two outputs, including repeat, both possible release
    // orders, and a remap that shares a destination with a physical key.
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        standard: [(VK_X, VK_A)].into(),
        snap_enabled: true,
        ..Default::default()
    });
    let mut pressed = Vec::new();
    let mut output = None;
    let mut seed = 1u32;
    for _ in 0..10000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let key = [VK_A, VK_D, VK_X][(seed >> 16) as usize % 3];
        let held = pressed.contains(&key);
        let down = !held || seed & 0x1000 != 0;
        if !held {
            pressed.push(key);
        } else if !down {
            pressed.retain(|&k| k != key);
        }
        let (up, down) = match step(&mut e, key, down, false) {
            Pass if down => (0, key),
            Pass => (key, 0),
            Action::Send { up, down } => (up as u16, down as u16),
            Block => (0, 0),
            Stop => unreachable!(),
        };
        if up != 0 {
            assert_eq!(output.take(), Some(up));
        }
        if down != 0 {
            assert!(output.is_none_or(|key| key == down));
            output = Some(down);
        }
        let expected = pressed
            .last()
            .map(|&key| if key == VK_X { VK_A } else { key });
        assert_eq!(output, expected);
        for k in [VK_A, VK_D] {
            assert_eq!(e.release_due[k as usize], expected == Some(k));
        }
    }
}

#[test]
fn track_deferred_native_releases_and_partial_sendinput_cleanup() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        standard: [(VK_X, VK_RSHIFT)].into(),
        snap_enabled: true,
        ..Default::default()
    });
    run(
        &mut e,
        &[
            (VK_LCONTROL, true, Pass),
            (VK_RSHIFT, true, Pass),
            (VK_X, true, Block),
            (VK_RSHIFT, false, Block),
        ],
    );
    assert!(e.release_due[VK_RSHIFT as usize]);
    assert!(!e.release_due[VK_LCONTROL as usize]);
    run(
        &mut e,
        &[(VK_X, false, send(VK_RSHIFT, 0)), (VK_A, true, Pass)],
    );
    assert_eq!(e.event(VK_D as usize, true, false, false), send(VK_A, VK_D));
    e.accepted(VK_A as usize, VK_D as usize, 0);
    assert!(e.release_due[VK_A as usize]);
    e.accepted(VK_A as usize, VK_D as usize, 1);
    assert!(!e.release_due.contains(&true));
}

#[test]
fn gaming_decision_holds_through_changes_and_also_checks_remapped_outputs() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        standard: [(VK_X, VK_RMENU), (VK_Z, VK_LWIN)].into(),
        gaming: GamingMode::GameOnly,
        block_alt_tab: true,
        block_alt_f4: false,
        ..Default::default()
    });
    for key in [VK_LWIN, VK_RWIN, VK_APPS, VK_Z] {
        assert_eq!(step(&mut e, key, true, true), Block);
        assert_eq!(step(&mut e, key, false, false), Block);
    }
    assert_eq!(step(&mut e, VK_LWIN, true, false), Pass);
    assert_eq!(step(&mut e, VK_LWIN, false, true), Pass);
    assert_eq!(step(&mut e, VK_X, true, true), send(0, VK_RMENU));
    assert_eq!(step(&mut e, VK_F4, true, true), Pass);
    assert_eq!(step(&mut e, VK_TAB, true, true), Block);
    assert_eq!(step(&mut e, VK_X, false, true), send(VK_RMENU, 0));
    assert_eq!(step(&mut e, VK_TAB, true, true), Block);
    assert_eq!(step(&mut e, VK_TAB, false, true), Block);
    assert_eq!(step(&mut e, VK_TAB, true, true), Pass);
    let mut e = Engine::new(&Config {
        gaming: GamingMode::Always,
        block_alt_f4: true,
        ..Default::default()
    });
    assert_eq!(e.event(VK_F4 as usize, true, true, true), Block);
}

#[test]
fn physical_escape_hatch_wins_over_all_rules() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        standard: [(VK_RCONTROL, 0), (VK_LSHIFT, VK_Z), (VK_ESCAPE, 0)].into(),
        ..Default::default()
    });
    run(
        &mut e,
        &[
            (VK_RCONTROL, true, Block),
            (VK_LSHIFT, true, send(0, VK_Z)),
            (VK_ESCAPE, true, Stop),
        ],
    );
    assert_eq!(e.release_due.iter().filter(|&&owed| owed).count(), 1);
    assert!(e.release_due[VK_Z as usize]);
}

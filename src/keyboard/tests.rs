use super::engine::{Action, Engine};
use super::*;
use Action::{Block, Pass, Stop};

fn turbo(count: Option<u16>) -> Turbo {
    Turbo {
        output: Pulse::Mouse(MouseAction::Left),
        interval_ms: 100,
        count,
    }
}

#[test]
fn turbo_press_ignores_auto_repeat_and_preserves_the_initial_layer() {
    let cfg = Config {
        remaps_enabled: true,
        standard: [(VK_V, Assignment::Turbo(turbo(None)))].into(),
        hypershift: [(VK_V, Assignment::Turbo(turbo(Some(5))))].into(),
        ..Default::default()
    };
    let mut e = Engine::new(&cfg);
    run(
        &mut e,
        &[
            (VK_V, true, Action::Turbo(turbo(None))),
            (cfg.layer_key, true, Block),
            (VK_V, true, Block),
            (VK_V, false, Block),
            (VK_V, true, Action::Turbo(turbo(Some(5)))),
            (cfg.layer_key, false, Block),
            (VK_V, true, Block),
            (VK_V, false, Block),
        ],
    );
    assert!(!e.release_due.iter().any(|&v| v));
}

#[test]
fn turbo_releases_held_sources_and_completes_a_fixed_burst_after_release() {
    use std::time::{Duration, Instant};
    let mut runs = turbo::Repeats::new();
    let start = Instant::now();
    let time = |ms| start + Duration::from_millis(ms);
    let mut clicks = 0;
    let mut click = |pulse| {
        assert_eq!(pulse, Pulse::Mouse(MouseAction::Left));
        clicks += 1;
        true
    };
    runs.start(86, 1, turbo(None), start);
    runs.tick(start, 1, &mut click);
    assert_eq!(runs.wait_ms(time(10)), 90);
    runs.tick(time(99), 1, |_| unreachable!());
    runs.tick(time(100), 1, &mut click);
    runs.release(86);
    assert_eq!(runs.wait_ms(time(101)), u32::MAX);
    runs.start(86, 1, turbo(Some(3)), time(201));
    runs.tick(time(201), 1, &mut click);
    runs.release(86);
    runs.tick(time(301), 1, &mut click);
    runs.tick(time(401), 1, &mut click);
    assert_eq!(clicks, 5);
    assert_eq!(runs.wait_ms(time(402)), u32::MAX);
}

#[test]
fn turbo_never_catches_up_or_continues_in_another_window() {
    use std::time::{Duration, Instant};
    let mut runs = turbo::Repeats::new();
    let now = Instant::now();
    runs.start(86, 1, turbo(None), now);
    runs.tick(now + Duration::from_millis(375), 1, |_| true);
    assert_eq!(runs.wait_ms(now + Duration::from_millis(375)), 100);
    runs.tick(now + Duration::from_millis(475), 2, |_| unreachable!());
    assert_eq!(runs.wait_ms(now), u32::MAX);
    runs.start(86, 1, turbo(Some(20)), now);
    runs.tick(now + Duration::from_secs(30), 1, |_| unreachable!());
    assert_eq!(runs.wait_ms(now), u32::MAX);
    runs.start(86, 1, turbo(None), now);
    runs.clear();
    runs.tick(now, 1, |_| unreachable!());
}

#[test]
fn turbo_does_not_interrupt_held_buttons_or_bypass_gaming_mode() {
    let cfg = Config {
        remaps_enabled: true,
        standard: [
            (VK_V, Assignment::Turbo(turbo(None))),
            (VK_Z, Assignment::Mouse(MouseAction::Left)),
        ]
        .into(),
        snap_enabled: true,
        block_alt_tab: true,
        ..Default::default()
    };
    let mut e = Engine::new(&cfg);
    step(&mut e, VK_Z, true, false);
    assert!(!e.can_pulse(VK_LBUTTON as usize, false, false));
    step(&mut e, VK_Z, false, false);
    assert!(e.can_pulse(VK_LBUTTON as usize, false, false));
    step(&mut e, VK_D, true, false);
    assert!(!e.can_pulse(VK_A as usize, false, false));
    assert!(!e.can_pulse(VK_TAB as usize, true, true));
    assert!(e.can_pulse(VK_TAB as usize, true, false));
}

#[test]
fn turbo_roundtrips_and_rejects_unsafe_or_invalid_settings() {
    let mut cfg = Config {
        remaps_enabled: true,
        standard: [
            (VK_V, Assignment::Turbo(turbo(Some(5)))),
            (VK_Q, Assignment::Key(VK_B)),
        ]
        .into(),
        ..Default::default()
    };
    cfg.validate().unwrap();
    let json = serde_json::to_string(&cfg).unwrap();
    assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), cfg);
    for bad in [
        turbo(Some(0)),
        turbo(Some(101)),
        Turbo {
            output: Pulse::Key(VK_LCONTROL),
            ..turbo(None)
        },
        Turbo {
            interval_ms: 0,
            ..turbo(None)
        },
    ] {
        cfg.standard.insert(VK_V, Assignment::Turbo(bad));
        assert!(cfg.validate().is_err());
    }
}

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
fn profile_macro_and_lighting_dispatch_once_on_release_in_the_original_layer() {
    let config = Config {
        remaps_enabled: true,
        standard: [
            (VK_X, Assignment::Profile("Day".into())),
            (
                VK_Y,
                Assignment::Effect(crate::model::Effect::Breathing, [10, 20, 30]),
            ),
        ]
        .into(),
        hypershift: [(VK_X, Assignment::Macro("Copy".into()))].into(),
        ..Config::default()
    };
    assert_eq!(
        serde_json::from_str::<Config>(&serde_json::to_string(&config).unwrap()).unwrap(),
        config
    );
    let command = |source, shifted| Action::Command { source, shifted };
    let mut engine = Engine::new(&config);
    run(
        &mut engine,
        &[
            (VK_X, true, Block),
            (VK_X, true, Block),
            (VK_X, false, command(VK_X, false)),
            (VK_CAPITAL, true, Block),
            (VK_X, true, Block),
            (VK_Y, true, Block),
            (VK_CAPITAL, false, Block),
            (VK_X, true, Block),
            (VK_X, false, command(VK_X, true)),
            (VK_Y, false, command(VK_Y, false)),
        ],
    );
    assert!(engine.release_due.iter().all(|b| !b));
    let mut disabled = Engine::new(&Config {
        remaps_enabled: false,
        ..config
    });
    run(&mut disabled, &[(VK_X, true, Pass), (VK_X, false, Pass)]);
}

#[test]
fn mouse_buttons_share_holds_and_wheel_sends_one_notch_per_press() {
    let config = Config {
        remaps_enabled: true,
        standard: [
            (VK_X, Assignment::Mouse(MouseAction::Left)),
            (VK_Y, Assignment::Mouse(MouseAction::Left)),
            (VK_Z, Assignment::Mouse(MouseAction::ScrollUp)),
        ]
        .into(),
        ..Config::default()
    };
    let mut engine = Engine::new(&config);
    run(
        &mut engine,
        &[
            (VK_X, true, send(0, VK_LBUTTON)),
            (VK_X, true, Block),
            (VK_Y, true, Block),
            (VK_X, false, Block),
            (VK_Z, true, Action::Wheel(MouseAction::ScrollUp)),
            (VK_Z, true, Block),
            (VK_Z, false, Block),
        ],
    );
    assert!(engine.release_due[VK_LBUTTON as usize]);
    run(&mut engine, &[(VK_Y, false, send(VK_LBUTTON, 0))]);
    assert!(!engine.release_due[VK_LBUTTON as usize]);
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
    c.standard.insert(NUM_ENTER, Assignment::Key(VK_F12));
    c.hypershift.insert(VK_F2, Assignment::Key(0));
    assert!(c.validate().is_ok());
    assert_eq!(
        serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(),
        c
    );
    c.standard.insert(c.layer_key, Assignment::Key(VK_SHIFT));
    assert!(c.validate().is_err());
    assert!(!supported_key(0) && !supported_key(VK_PAUSE) && !supported_key(65535));
}

#[test]
fn existing_numeric_assignments_keep_their_saved_format() {
    let config: Config =
        serde_json::from_str(r#"{"standard":{"65":68},"hypershift":{"70":0},"snap_enabled":true}"#)
            .unwrap();
    assert_eq!(config.standard[&VK_A], Assignment::Key(VK_D));
    assert_eq!(config.hypershift[&VK_F], Assignment::Key(0));
    assert!(config.snap_enabled);
    let saved = serde_json::to_value(&config).unwrap();
    assert_eq!(saved["standard"]["65"], VK_D);
    assert_eq!(saved["hypershift"]["70"], 0);
}

#[test]
fn layer_fallback_and_remap_stay_pinned_until_release() {
    let mut e = Engine::new(&Config {
        remaps_enabled: true,
        layer_key: VK_SPACE,
        standard: [(VK_A, Assignment::Key(VK_D)), (VK_D, Assignment::Key(VK_F))].into(),
        hypershift: [(VK_A, Assignment::Key(VK_H)), (VK_B, Assignment::Key(0))].into(),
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
        standard: [(VK_X, Assignment::Key(VK_A)), (VK_Y, Assignment::Key(VK_A))].into(),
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
        standard: [(VK_X, Assignment::Key(VK_A))].into(),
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
            Stop | Action::Turbo(_) | Action::Wheel(_) | Action::Command { .. } => unreachable!(),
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
        standard: [(VK_X, Assignment::Key(VK_RSHIFT))].into(),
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
        standard: [
            (VK_X, Assignment::Key(VK_RMENU)),
            (VK_Z, Assignment::Key(VK_LWIN)),
        ]
        .into(),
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
        standard: [
            (VK_RCONTROL, Assignment::Key(0)),
            (VK_LSHIFT, Assignment::Key(VK_Z)),
            (VK_ESCAPE, Assignment::Key(0)),
        ]
        .into(),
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

use super::*;

// Representative feature replies from the wired PC layout. Reject malformed
// or unrelated readings without losing the rest of the controller.
#[test]
fn reads_partial_profile_and_guards_against_writes_on_load() {
    struct Replay;
    impl Channel for Replay {
        fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String> {
            assert!(id >= 0x80, "unexpected SET during discovery");
            Ok(match (class, id, args) {
                (5, 0x84, [0]) => vec![1],
                (5, 0x88, _) => vec![1, 0, 0, 0, 7, 0],
                (2, 0x8c, [1, 0x10, ..]) => vec![1, 0x10, 0, 2, 2, 0, 6, 0, 0, 0],
                (2, 0x8c, [1, 0x12, ..]) => vec![1, 0x12, 0, 16, 1, 32, 0, 0, 0, 0],
                (2, 0x8c, [1, 0x13, ..]) => vec![3, 0x13, 0, 16, 1, 33, 0, 0, 0, 0],
                (12, 0x82, [1, 1, 0]) => vec![1, 1, 40],
                (12, 0x82, [1, 2, 0]) => vec![1, 2, 160],
                (12, 0x92, [1, 1, 0]) => vec![1, 1, 0],
                (12, 0x93, [1, 1, 0, 0]) => vec![1, 1, 0, 100],
                (12, 0x92, [1, 2, 0]) => vec![1, 2, 1],
                (12, 0x97, _) => vec![1, 0],
                (0, 0x8e, [1, 0]) => vec![1, 4],
                (15, 0x84, [1, 5, 0]) => vec![1, 5, 255],
                (15, 0x82, [1, 0, 13, 0, 1]) => vec![1, 0, 13, 8, 1, 1, 0, 0, 255],
                (7, 0x80, _) => vec![0, 128],
                _ => return Err("Unavailable".into()),
            })
        }
    }
    let Response::Loaded(p) = execute(&mut Replay, Request::Load, 0).unwrap() else {
        panic!()
    };
    assert_eq!(p.battery, Some(50));
    assert_eq!(p.names, default_names());
    let v = p.values;
    assert_eq!(v.interval_scope, 1);
    assert_eq!(v.interval, Some(4));
    assert_eq!(v.sticks, [Some(40), None]);
    assert_eq!(v.buttons[0], Some(Binding::Key(0, 6)));
    assert_eq!(v.buttons[2], Some(Binding::Pad(32)));
    assert_eq!(v.buttons[3], None);
    assert_eq!(v.ranges, [Some([0, 100]), None]);
    assert_eq!(
        v.led,
        Some(Led {
            mode: 13,
            color: [0, 0, 255]
        })
    );
    assert_eq!(v.brightness, Some(255));
    assert_eq!(v.vibration, None);
}

fn collection(pid: u16) -> HidEndpoint {
    HidEndpoint {
        path: String::new(),
        pid,
        interface: Some(1),
        usage_page: 0xff00,
        usage: 1,
        feature_len: 91,
    }
}

#[test]
fn require_one_wired_configuration_collection() {
    assert!(endpoint(&[collection(PID)]).is_ok());
    assert!(endpoint(&[collection(PID), collection(PID)]).is_err());
    for pid in [0x0a3f, 0x0a57, 0x0a43] {
        assert!(endpoint(&[collection(pid)]).is_err());
    }
    for ep in [
        HidEndpoint {
            interface: Some(0),
            ..collection(PID)
        },
        HidEndpoint {
            feature_len: 90,
            ..collection(PID)
        },
        HidEndpoint {
            usage_page: 1,
            ..collection(PID)
        },
    ] {
        assert!(endpoint(&[ep]).is_err());
    }
}

#[test]
fn change_only_the_selected_paddle_and_leave_unknown_functions_alone() {
    let mut old = Settings {
        buttons: [Some(Binding::Default); 6],
        ..Settings::default()
    };
    old.buttons[5] = Some(Binding::Other([22; 7]));
    let mut new = old;
    new.buttons[2] = Some(Binding::Pad(0x23));
    assert_eq!(
        plan(1, old, new, 0).unwrap(),
        vec![Write(2, 12, vec![1, 0x12, 0, 16, 1, 0x23, 0, 0, 0, 0])]
    );
    new.buttons[2] = Some(Binding::Key(1, 4));
    assert_eq!(
        plan(3, old, new, 0).unwrap(),
        vec![Write(2, 12, vec![3, 0x12, 0, 2, 2, 1, 4, 0, 0, 0])]
    );
    for binding in [
        Binding::Key(1, 4),
        Binding::Disabled,
        Binding::Pad(0x22),
        Binding::Default,
    ] {
        assert_eq!(Binding::decode(binding.bytes().unwrap()), binding);
    }
    new.buttons[2] = Some(Binding::Pad(0xff));
    assert!(plan(1, old, new, 0).is_err());
    new.buttons[2] = Some(Binding::Other([1; 7]));
    assert!(plan(1, old, new, 0).is_err());
    assert!(plan(5, old, old, 0).is_err());
}

#[test]
fn require_two_matching_vibration_references_and_a_supported_channel() {
    let low = [Some(0), Some(55), None, Some(0)];
    let high = [Some(100), Some(55), None, Some(100)];
    assert!(linked_channels(low, low).is_err());
    assert!(linked_channels(low, [Some(100), Some(32), None, Some(100)]).is_err());
    let mask = linked_channels(low, high).unwrap();
    assert_eq!(mask, 9);
    let mut old = Settings {
        vibration: Some(100),
        ..Settings::default()
    };
    let new = Settings {
        vibration: Some(20),
        ..old
    };
    assert!(plan(4, old, new, 0).is_err());
    assert_eq!(
        plan(4, old, new, mask).unwrap(),
        vec![Write(12, 6, vec![4, 5, 20]), Write(12, 6, vec![4, 8, 20])]
    );
    old.vibration = None;
    assert!(plan(4, old, new, mask).is_err());
}

#[test]
fn scoped_intervals_and_analog_trigger_limits() {
    let old = Settings {
        ranges: [Some([0, 100]), None],
        interval: Some(1),
        interval_scope: 3,
        ..Settings::default()
    };
    let mut new = Settings {
        ranges: [Some([12, 76]), None],
        interval: Some(4),
        ..old
    };
    assert_eq!(
        plan(3, old, new, 0).unwrap(),
        vec![
            Write(12, 0x13, vec![3, 1, 12, 76]),
            Write(0, 14, vec![3, 4])
        ]
    );
    assert!(plan(1, old, new, 0).is_err());
    new.ranges[1] = Some([10, 90]);
    assert!(plan(3, old, new, 0).is_err());
    new.ranges = [Some([60, 60]), None];
    assert!(plan(3, old, new, 0).is_err());
}

#[test]
fn validate_lights_and_polling_before_writing() {
    let old = Settings {
        led: Some(Led {
            mode: 2,
            color: [0; 3],
        }),
        brightness: Some(0),
        interval: Some(4),
        ..Settings::default()
    };
    let mut new = Settings {
        led: Some(Led {
            mode: 13,
            color: [30, 255, 95],
        }),
        brightness: Some(180),
        interval: Some(1),
        ..old
    };
    assert_eq!(
        plan(2, old, new, 0).unwrap(),
        vec![
            Write(15, 2, vec![2, 0, 13, 8, 1, 1, 30, 255, 95]),
            Write(15, 4, vec![2, 0, 180]),
            Write(0, 14, vec![0, 1])
        ]
    );
    new.interval = Some(2);
    assert!(plan(2, old, new, 0).is_err());
    new.interval = Some(1);
    new.led.as_mut().unwrap().mode = 222;
    assert!(plan(2, old, new, 0).is_err());
}

struct Fake {
    slot: u8,
    sticks: [u8; 2],
    writes: usize,
    ignore: bool,
}
impl Channel for Fake {
    fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String> {
        match (class, id) {
            (5, 0x84) => Ok(vec![self.slot]),
            (5, 4) => {
                self.writes += 1;
                if !self.ignore {
                    self.slot = args[0];
                }
                Ok(vec![])
            }
            (5, 0x88) if args[0] == 2 => Ok(vec![2, 0, 0, 0, 4, b'H', 0, b'i', 0]),
            (12, 0x82) => Ok(vec![self.slot, args[1], self.sticks[args[1] as usize - 1]]),
            (12, 2) => {
                self.writes += 1;
                if !self.ignore {
                    self.sticks[args[1] as usize - 1] = args[2];
                }
                Ok(vec![])
            }
            _ => Err("Unsupported".into()),
        }
    }
}
fn fake() -> Fake {
    Fake {
        slot: 1,
        sticks: [40, 50],
        writes: 0,
        ignore: false,
    }
}
#[test]
fn stale_slot_or_changed_value_never_triggers_a_write() {
    let mut io = fake();
    let before = read(&mut io, 1, 0);
    let mut after = before;
    after.sticks[1] = Some(12);
    let req = Request::Apply {
        slot: 1,
        before,
        after,
    };
    io.slot = 3;
    assert!(execute(&mut io, req, 0).is_err());
    io.slot = 1;
    io.sticks[0] = 33;
    assert!(execute(&mut io, req, 0).is_err());
    assert_eq!(io.writes, 0);
    io.sticks[0] = 40;
    io.ignore = true;
    assert!(execute(&mut io, req, 0).is_err());
    io.ignore = false;
    let Response::Loaded(p) = execute(&mut io, req, 0).unwrap() else {
        panic!()
    };
    assert_eq!(p.values, after);
    assert_eq!(io.writes, 2);
}

#[test]
fn switching_requires_readback_and_preserves_slot_names() {
    let mut io = fake();
    io.ignore = true;
    assert!(execute(&mut io, Request::Switch(1, 2), 0).is_err());
    io.ignore = false;
    let Response::Loaded(p) = execute(&mut io, Request::Switch(1, 2), 0).unwrap() else {
        panic!()
    };
    assert_eq!(p.slot, 2);
    assert_eq!(p.names[1], "Hi");
    assert_eq!(p.names[2], "Profile 3");
    assert_eq!(io.writes, 2);
    assert!(execute(&mut io, Request::Switch(2, 6), 0).is_err());
    assert_eq!(io.writes, 2);
}

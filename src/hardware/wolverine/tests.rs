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
                (12, 0x95, [1, 1, 0]) => vec![1, 1, 0],
                (12, 0x93, [1, 1, 0, 0]) => vec![1, 1, 0, 100],
                (12, 0x95, [1, 2, 0]) => vec![1, 2, 1],
                (12, 0x97, _) => vec![1, 0],
                (0, 0x8e, [1, 0]) => vec![1, 4],
                (15, 0x84, [1, 5, 0]) => vec![1, 5, 255],
                (15, 0x82, [1, 0, 13, 0, 1]) => vec![1, 0, 13, 8, 1, 1, 0, 0, 255],
                (7, 0x80, _) => vec![0, 128],
                _ => return Err("Unavailable".into()),
            })
        }
    }
    let Response::Loaded(p) = execute(&mut Replay, Request::Load).unwrap() else {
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
    assert_eq!(v.haptics, [None; 4]);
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
    for pid in [0x0a3f, 0xffff, 0x0a43] {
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
        buttons: [Some(Binding::Default); 7],
        ..Settings::default()
    };
    old.buttons[5] = Some(Binding::Other([22; 7]));
    let mut new = old;
    new.buttons[2] = Some(Binding::Pad(0x23));
    assert_eq!(
        plan_for(PID, 1, old, new).unwrap(),
        vec![Write(2, 12, vec![1, 0x12, 0, 16, 1, 0x23, 0, 0, 0, 0])]
    );
    new.buttons[2] = Some(Binding::Key(1, 4));
    assert_eq!(
        plan_for(PID, 3, old, new).unwrap(),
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
    assert!(plan_for(PID, 1, old, new).is_err());
    new.buttons[2] = Some(Binding::Other([1; 7]));
    assert!(plan_for(PID, 1, old, new).is_err());
    assert!(plan_for(PID, 5, old, old).is_err());
}

#[test]
fn scoped_intervals_and_analog_trigger_limits() {
    let old = Settings {
        digital: [Some(false), None],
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
        plan_for(PID, 3, old, new).unwrap(),
        vec![
            Write(12, 0x13, vec![3, 1, 12, 76]),
            Write(0, 14, vec![3, 4])
        ]
    );
    assert!(plan_for(PID, 1, old, new).is_err());
    new.ranges[1] = Some([10, 90]);
    assert!(plan_for(PID, 3, old, new).is_err());
    new.ranges = [Some([60, 60]), None];
    assert!(plan_for(PID, 3, old, new).is_err());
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
        plan_for(PID, 2, old, new).unwrap(),
        vec![
            Write(15, 2, vec![2, 0, 13, 8, 1, 1, 30, 255, 95]),
            Write(15, 4, vec![2, 0, 180]),
            Write(0, 14, vec![0, 1])
        ]
    );
    new.interval = Some(2);
    assert!(plan_for(PID, 2, old, new).is_err());
    new.interval = Some(1);
    new.led.as_mut().unwrap().mode = 222;
    assert!(plan_for(PID, 2, old, new).is_err());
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
    let before = read(&mut io, 1);
    let mut after = before;
    after.sticks[1] = Some(12);
    let req = Request::Apply {
        slot: 1,
        before,
        after: Box::new(after),
    };
    io.slot = 3;
    assert!(execute(&mut io, req.clone()).is_err());
    io.slot = 1;
    io.sticks[0] = 33;
    assert!(execute(&mut io, req.clone()).is_err());
    assert_eq!(io.writes, 0);
    io.sticks[0] = 40;
    io.ignore = true;
    assert!(execute(&mut io, req.clone()).is_err());
    io.ignore = false;
    let Response::Loaded(p) = execute(&mut io, req).unwrap() else {
        panic!()
    };
    assert_eq!(p.values, after);
    assert_eq!(io.writes, 2);
}

#[test]
fn switching_requires_readback_and_preserves_slot_names() {
    let mut io = fake();
    io.ignore = true;
    assert!(execute(&mut io, Request::Switch(1, 2)).is_err());
    io.ignore = false;
    let Response::Loaded(p) = execute(&mut io, Request::Switch(1, 2)).unwrap() else {
        panic!()
    };
    assert_eq!(p.slot, 2);
    assert_eq!(p.names[1], "Hi");
    assert_eq!(p.names[2], "Profile 3");
    assert_eq!(io.writes, 2);
    assert!(execute(&mut io, Request::Switch(2, 6)).is_err());
    assert_eq!(io.writes, 2);
}

#[test]
fn controller_routes_and_periods_are_product_specific() {
    for pid in [
        0x0a7a, 0x0a7c, 0x0a7d, 0x0a74, 0x0a75, 0x0a78, 0x0a79, 0x0a57, 0x0a59,
    ] {
        assert_eq!(feature(pid), Some(10));
        assert!(
            endpoint(&[HidEndpoint {
                usage_page: 1,
                ..collection(pid)
            }])
            .is_ok()
        );
        assert_eq!(rate_label(pid, 8), "1,000 Hz");
        assert_eq!(rate_label(pid, 1), "8,000 Hz");
        assert!(!lighting(pid));
    }
    for pid in [PID, 0x0a45, 0x0a5a] {
        assert_eq!(feature(pid), Some(4));
    }
    for pid in [0x0a14, 0x0a29, 0x0a3f, 0x0a43, 0xffff] {
        assert_eq!(feature(pid), None);
        assert!(!supported(pid));
    }
    assert_eq!(rate_label(PID, 1), "1,000 Hz");
    assert_eq!(rate_label(0x0a5a, 1), "8,000 Hz");
    assert_eq!(Binding::Pad(36).label(), "Left bumper");
    assert_eq!(Binding::Pad(38).label(), "Left trigger");
    assert_eq!(Binding::Pad(52).label(), "View");
    assert_eq!(Binding::Pad(53).label(), "Menu");
    assert_eq!(
        Binding::Disabled.pack(0x0a59, 16).unwrap(),
        [16, 1, 0, 0, 0, 0, 0]
    );
    assert_eq!(Binding::Disabled.pack(0x0a7c, 16).unwrap(), [0; 7]);
}

struct Tournament {
    pid: u16,
    buttons: [[u8; 7]; 7],
    writes: Vec<Write>,
    ignore: bool,
}
impl Channel for Tournament {
    fn pid(&self) -> u16 {
        self.pid
    }
    fn command(&mut self, class: u8, id: u8, data: &[u8]) -> Result<Vec<u8>, String> {
        match (class, id, data) {
            (5, 0x84, [0]) => Ok(vec![2]),
            (2, 0x84, query) if query == [0; 80] => Ok([&[7][..], &BUTTON_IDS].concat()),
            (2, 0x8c, [2, k, 0, ..]) => {
                let index = BUTTON_IDS.iter().position(|b| b == k).unwrap();
                assert_eq!(data.len(), 10);
                Ok([&data[..3], &self.buttons[index]].concat())
            }
            (2, 0x0c, [2, k, 0, payload @ ..]) => {
                let i = BUTTON_IDS.iter().position(|b| b == k).unwrap();
                if !self.ignore {
                    self.buttons[i] = payload.try_into().unwrap();
                }
                self.writes.push(Write(class, id, data.to_vec()));
                Ok(vec![])
            }
            (0, 0xc0, [2, 0]) => Ok(vec![2, 8]),
            (0, 0x87, _) => Ok(vec![1, 3, 2, 0]),
            (12, 0x85, [2, i, ..]) => Ok(vec![2, *i, 0, 7, 0, 18, 0, 3, 1]),
            (12, 0x95, [2, i, _]) => Ok(vec![2, *i, 0]),
            (12, 0x93, [2, i, ..]) => Ok(vec![2, *i, 0, 100]),
            (12, 0x96, [2, i, ..]) => Ok(vec![2, *i, 25, 0]),
            (12, 0x9b, [2, 0]) => Ok(vec![2, 0]),
            (12, 0x86, [2, i, _]) => Ok(vec![2, *i, 67]),
            (15, _, _) => panic!("unexpected lighting request"),
            (_, cmd, _) if cmd >= 0x80 => Err("Unsupported".into()),
            _ => panic!("unexpected write"),
        }
    }
}
fn tournament(pid: u16) -> Tournament {
    Tournament {
        pid,
        buttons: [[16, 1, 0, 0, 0, 0, 0]; 7],
        writes: vec![],
        ignore: false,
    }
}
#[test]
fn v4_reloads_customizations_and_detects_ignored_writes() {
    for pid in [0x0a7c, 0x0a7d, 0x0a74, 0x0a79, 0x0a7a] {
        let mut pad = tournament(pid);
        let Response::Loaded(profile) = execute(&mut pad, Request::Load).unwrap() else {
            panic!()
        };
        assert_eq!(profile.firmware, Some([1, 3, 2]));
        assert!(pad.writes.is_empty());
        let before = profile.values;
        let mut after = before;
        after.buttons = [
            Binding::Pad(32),
            Binding::Key(1, 4),
            Binding::Turbo(2, 6, 100),
            Binding::Media(205),
            Binding::Profile(4),
            Binding::Disabled,
            Binding::Key(12, 70),
        ]
        .map(Some);
        let change = Request::Apply {
            slot: 2,
            before,
            after: Box::new(after),
        };
        pad.ignore = true;
        assert!(execute(&mut pad, change.clone()).is_err());
        pad.writes.clear();
        pad.ignore = false;
        execute(&mut pad, change).unwrap();
        assert_eq!(pad.writes.len(), 7);
        assert_eq!(
            pad.writes[2],
            Write(2, 12, vec![2, 18, 0, 13, 4, 2, 6, 0, 100, 0])
        );
        assert_eq!(
            pad.writes[6],
            Write(2, 12, vec![2, 61, 0, 2, 2, 12, 70, 0, 0, 0])
        );
        let Response::Loaded(profile) = execute(&mut pad, Request::Load).unwrap() else {
            panic!()
        };
        assert_eq!(profile.values, after);
    }
}
#[test]
fn modern_tuning_preserves_noneditable_bytes_and_guards_slot() {
    let mut pad = tournament(0x0a7d);
    let before = read(&mut pad, 2);
    let mut after = before;
    after.digital[0] = Some(true);
    after.points[0] = Some([35, 1]);
    after.zones[0].as_mut().unwrap()[1] = 9;
    after.socd = Some(1);
    after.interval = Some(2);
    after.haptics[3] = Some(33);
    let writes = plan_for(pad.pid, 2, before, after).unwrap();
    assert_eq!(
        writes,
        vec![
            Write(12, 5, vec![2, 1, 0, 9, 0, 18, 0, 3, 1]),
            Write(12, 0x15, vec![2, 1, 1]),
            Write(12, 0x16, vec![2, 1, 35, 1]),
            Write(12, 0x1b, vec![2, 1]),
            Write(12, 6, vec![2, 8, 33]),
            Write(0, 0x40, vec![2, 2])
        ]
    );
    assert!(plan_for(pad.pid, 1, before, after).is_err());
    after.zones[0].as_mut().unwrap()[3] = 0;
    assert!(plan_for(pad.pid, 2, before, after).is_err());
}

#[test]
fn controller_probe_uses_advertised_report_and_validates_before_applying() {
    for id in [0, 4, 10, 12] {
        let mut tried = vec![];
        assert_eq!(
            probe_profile(10, &[id], |report| {
                tried.push(report);
                Ok(2)
            }),
            Ok(2)
        );
        assert_eq!(tried, [id]);
    }
    assert_eq!(
        probe_profile(10, &[], |report| {
            assert_eq!(report, 10);
            Ok(1)
        }),
        Ok(1)
    );
    let mut tried = vec![];
    let result = probe_profile(10, &[4, 10], |id| {
        tried.push(id);
        Err("no response".into())
    });
    assert!(result.unwrap_err().contains("Report 4"));
    assert_eq!(tried, [10, 4]);
}

//! Transient extended matrix frames. See OpenRazer's razerchromacommon.c,
//! razermouse_driver.c and razeraccessory_driver.c (matrix_custom_frame).
//! No profile selection, brightness or charging-indicator writes.
use super::*;
use crate::hardware::{attached_device, patterns::Frame};

// DevicePos order and MatrixPos columns from Synapse 4's AddDevice LED
// layouts (171 and 164). The mouse logo and wheel are both in the middle.
pub(in crate::hardware) const MOUSE_X: [u8; 13] = [2, 2, 0, 0, 0, 0, 0, 2, 4, 4, 4, 4, 4];
pub(in crate::hardware) const DOCK_X: [u8; 8] = [0, 1, 2, 2, 2, 1, 0, 0];

pub(in crate::hardware) fn supported(d: &Device) -> bool {
    matches!(
        (d.kind, d.pid),
        (Kind::Dock, DOCK) | (Kind::Mouse, WIRED | WIRELESS)
    ) && d.effects.contains(&Effect::Wave)
}

fn row(dock: bool, frame: Frame) -> Reply {
    let (tx, xs, width, size) = if dock {
        (DOCK_TX, &DOCK_X[..], 3, 5 + DOCK_X.len() * 3)
    } else {
        (MOUSE_TX, &MOUSE_X[..], 5, 0x47)
    };
    // OpenRazer extended frame: zero storage, zero zone, row 0, columns
    // 0..last inclusive. The dock uses the exact length; the mouse is padded.
    let mut args = [0; 0x47];
    args[4] = (xs.len() - 1) as u8;
    for (led, (rgb, &col)) in args[5..]
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(xs)
        .enumerate()
    {
        rgb.copy_from_slice(&frame.rgb(col as usize, width, 0.6, led));
    }
    razer_payload(tx, 15, 3, &args[..size])
}

fn restore_args(led: u8, reply: &Reply) -> Vec<u8> {
    // Restore each recognized zone independently, always to storage zero.
    // Streamed lighting has no readable previous frame. Leave a moving
    // onboard Wave in that case instead of stranding the last software frame.
    let length = match (reply[10], reply[13]) {
        (0 | 3 | 4, _) => 6,
        (1 | 5, 1) => 9,
        (2, colors @ 0..=2) => 6 + usize::from(colors) * 3,
        _ => return effect_args(0, led, Effect::Wave, [0; 3]),
    };
    let mut args = reply[8..8 + length].to_vec();
    args[..2].copy_from_slice(&[0, led]);
    args
}

// OpenRazer razer_chroma_standard_get_serial. Only keep the identity in
// memory, for the lifetime of this stream. Never log the serial.
pub(super) type Serial = [u8; 22];
fn serial(h: &HidHandle, tx: u8) -> Option<Serial> {
    let reply = command(h, tx, 0, 0x82, &[0; 22]).ok()?;
    parse_serial(&reply[8..30])
}

pub(in crate::hardware) fn parse_serial(bytes: &[u8]) -> Option<Serial> {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    let id = &bytes[..end];
    if !(8..=22).contains(&end)
        || !id.iter().all(u8::is_ascii_alphanumeric)
        || !id.iter().any(u8::is_ascii_digit)
        || id.iter().all(|b| *b == id[0])
    {
        return None;
    }
    let mut value = [0; 22];
    value[..end].copy_from_slice(id);
    Some(value)
}

pub(super) fn mouse_identity(s: &Session) -> Option<Serial> {
    let dock = serial(&s.hid, DOCK_TX)?;
    serial(&s.hid, MOUSE_TX).filter(|id| *id != dock)
}

#[derive(Default)]
struct Link {
    id: Option<Serial>,
    paused: bool,
    failures: u8,
}

impl Link {
    fn retry(&mut self, error: String) -> Result<bool, String> {
        self.paused = true;
        self.failures += 1;
        if self.failures >= 8 {
            Err(error)
        } else {
            Ok(false)
        }
    }

    fn ready(
        &mut self,
        slot: Result<Option<u16>, String>,
        identity: impl FnOnce() -> Option<Serial>,
    ) -> Result<bool, String> {
        match slot {
            Ok(Some(WIRELESS)) if !self.paused => Ok(true),
            Ok(Some(WIRELESS)) => {
                let original = self
                    .id
                    .ok_or("Couldn't identify the original mouse. Reapply lighting.")?;
                match identity() {
                    Some(current) if current == original => Ok(true),
                    Some(_) => {
                        Err("A different mouse connected. Select it when it appears.".into())
                    }
                    None => {
                        self.retry("Couldn't verify the returning mouse. Reapply lighting.".into())
                    }
                }
            }
            Ok(Some(_)) => {
                self.paused = true;
                Err("A different mouse connected. Select it when it appears.".into())
            }
            Ok(None) => {
                self.paused = true;
                self.failures = 0;
                Ok(false)
            }
            Err(e) => self.retry(e),
        }
    }
}

pub(in crate::hardware) struct Stream {
    s: Session,
    dock_endpoint: Option<(HidEndpoint, Option<Serial>)>,
    link: Link,
    previous: Vec<Vec<u8>>,
    return_dock_to_normal: bool,
    sent: bool,
    frames_since_ack: u8,
}

impl Stream {
    pub(in crate::hardware) fn start(d: &Device) -> Result<Self, String> {
        if !supported(d) {
            return Err("Unsupported device for mouse lighting.".into());
        }
        let group = attached_device(d)?;
        let s = Session::open(d, &group.endpoints)?;
        let mut link = Link::default();
        if s.via_dock {
            link.id = mouse_identity(&s).or_else(|| mouse_identity(&s));
            if link.id.is_some() {
                crate::wave_launch::record(&d.name, "Mouse identity available for reconnect");
            }
        }
        let previous = s
            .leds()
            .iter()
            .map(|&led| s.led_read(led, true).map(|r| restore_args(led, &r)))
            .collect::<Result<_, _>>()?;
        let dock_endpoint = if s.dock {
            Some((
                endpoint(&group.endpoints)
                    .ok_or("Missing dock interface")?
                    .clone(),
                s.hid.usb_serial(),
            ))
        } else {
            None
        };
        let mut stream = Self {
            s,
            dock_endpoint,
            link,
            previous,
            return_dock_to_normal: false,
            sent: false,
            frames_since_ack: 0,
        };
        // Only the dock's own LEDs require driver mode. Address the dock
        // locally (0xff). Never set device mode on the paired mouse (0x1f).
        if stream.s.dock {
            stream.enable_dock_mode()?;
        }
        Ok(stream)
    }

    fn enable_dock_mode(&mut self) -> Result<(), String> {
        match self.s.send(0, 0x84, &[0; 2])?[8..10] {
            [3, 0] => {}
            [0, 0] => {
                // Arm cleanup before the write in case its ACK is lost.
                self.return_dock_to_normal = true;
                self.s.send(0, 4, &[3, 0])?;
                if self.s.send(0, 0x84, &[0; 2])?[8..10] != [3, 0] {
                    return Err("The dock didn't enable software lighting.".into());
                }
            }
            _ => return Err("Unrecognized dock mode. No changes made.".into()),
        }
        Ok(())
    }

    pub(in crate::hardware) fn reopen_dock(&mut self) -> Result<(), String> {
        let (ep, original) = self
            .dock_endpoint
            .as_ref()
            .ok_or("Not a dock lighting stream")?;
        let handle = HidHandle::open(ep)?;
        if original.is_some() && handle.usb_serial() != *original {
            return Err("Dock identity changed".into());
        }
        self.s.hid = handle;
        self.enable_dock_mode()?;
        // The first frame must select the custom effect again, even when
        // firmware retained driver mode. Keep the original exit settings.
        self.sent = false;
        Ok(())
    }

    fn can_restore(&self) -> bool {
        !self.s.via_dock
            || (self.link.id.is_some()
                && paired(&self.s.hid) == Ok(Some(WIRELESS))
                && self.link.id == mouse_identity(&self.s))
    }

    pub(in crate::hardware) fn ready(&mut self) -> Result<bool, String> {
        if !self.s.via_dock {
            return Ok(true);
        }
        self.link
            .ready(paired(&self.s.hid), || mouse_identity(&self.s))
    }

    pub(in crate::hardware) fn draw(&mut self, frame: Frame) -> Result<bool, String> {
        if !self.ready()? {
            return Ok(false);
        }
        let slow = frame.still();
        let frame = row(self.s.dock, frame);
        let first = !self.sent;
        self.sent = true;
        if self.s.dock && first {
            let custom = razer_payload(DOCK_TX, 15, 2, &[0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            return self
                .s
                .hid
                .wave_frame(0, &[frame, custom], true)
                .map(|()| true);
        }
        // Basilisk V3 Pro activates custom lighting implicitly on a row
        // write. Check ACKs roughly once per second to catch a sleeping
        // mouse even when its USB receiver stays connected. The pairing
        // check above still runs on every frame through a dock.
        let verify = first || slow || self.link.paused || self.frames_since_ack == 24;
        self.frames_since_ack = if verify { 0 } else { self.frames_since_ack + 1 };
        match self.s.hid.wave_frame(0, &[frame], verify) {
            Ok(()) => {
                self.link.paused = false;
                self.link.failures = 0;
                Ok(true)
            }
            Err(e) if self.s.via_dock && !first => self.link.retry(e),
            Err(e) => Err(e),
        }
    }

    pub(in crate::hardware) fn yield_to_synapse(&mut self) {
        self.return_dock_to_normal = false;
        self.sent = false;
    }

    pub(in crate::hardware) fn verify_after_power_pause(&mut self) {
        self.link.paused |= self.s.via_dock;
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if self.return_dock_to_normal {
            // Normal mode re-enables the saved hardware lighting on the dock.
            for _ in 0..2 {
                let _ = self.s.send(0, 4, &[0, 0]);
                match self.s.send(0, 0x84, &[0; 2]) {
                    Ok(r) if r[8..10] == [3, 0] => continue,
                    _ => break,
                }
            }
        }
        if self.sent && self.can_restore() {
            for args in &self.previous {
                let _ = self.s.send(15, 2, args);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Read-only comparison of accessory lighting before and after Windows sleep"]
    fn accessory_resume_readings() {
        for d in crate::hardware::discover()
            .unwrap()
            .into_iter()
            .filter(|d| d.kind == Kind::Dock)
        {
            if d.pid == DOCK {
                let s = Session::open(&d, &attached_device(&d).unwrap().endpoints).unwrap();
                let mode = s.send(0, 0x84, &[0; 2]).map(|r| [r[8], r[9]]);
                eprintln!("Dock mode {mode:?}");
            }
            let r = crate::hardware::read(&d);
            eprintln!(
                "Accessory {:04x}: {:?}, wave delay {:?}, brightness {:?}",
                d.pid,
                r.light.map(|l| l.0),
                r.wave_delay,
                r.brightness
            );
        }
    }

    #[test]
    #[ignore = "Read-only identity check on an awake docked Basilisk"]
    fn dock_mouse_identity_live() {
        let devices = crate::hardware::discover().unwrap();
        let d = devices
            .iter()
            .find(|d| d.pid == WIRELESS && d.connection == "Mouse Dock Pro")
            .expect("Mouse unavailable");
        let s = Session::open(d, &attached_device(d).unwrap().endpoints).unwrap();
        assert!(s.via_dock);
        let id = mouse_identity(&s).expect("No distinct identity");
        let mut link = Link {
            id: Some(id),
            ..Link::default()
        };
        assert!(!link.ready(Ok(None), || panic!()).unwrap());
        assert!(link.ready(paired(&s.hid), || mouse_identity(&s)).unwrap());
    }

    #[test]
    fn resume_only_a_verified_original_mouse() {
        let id = parse_serial(b"ABC123456");
        assert!(id.is_some());
        assert!(parse_serial(b"00000000000").is_none());
        let mut link = Link {
            id,
            ..Link::default()
        };
        assert!(link.ready(Ok(Some(WIRELESS)), || panic!()).unwrap());
        for _ in 0..100 {
            assert!(!link.ready(Ok(None), || panic!()).unwrap());
        }
        assert!(!link.ready(Ok(Some(WIRELESS)), || None).unwrap());
        assert!(link.ready(Ok(Some(WIRELESS)), || id).unwrap());
        assert!(link.paused); // remains paused until the resumed frame is acknowledged
        assert!(
            link.ready(Ok(Some(WIRELESS)), || parse_serial(b"ABC123457"))
                .is_err()
        );
        assert!(link.ready(Ok(Some(0x1234)), || panic!()).is_err());
        link.id = None;
        assert!(link.ready(Ok(Some(WIRELESS)), || id).is_err());
        let mut link = Link::default();
        for _ in 0..7 {
            assert!(!link.ready(Err("USB".into()), || panic!()).unwrap());
        }
        assert!(link.ready(Err("USB".into()), || panic!()).is_err());
    }

    #[test]
    fn temporary_rows_route_to_correct_target_and_match_synapse_layout() {
        for (dock, tx, cols, size) in [(true, 0xff, 8, 29), (false, 0x1f, 13, 71)] {
            let pid = if dock { DOCK } else { WIRELESS };
            let bytes = row(dock, Frame::test_wave(pid, 0.));
            assert_eq!(bytes[1], tx);
            assert_eq!(&bytes[5..13], &[size, 15, 3, 0, 0, 0, 0, cols - 1]);
            assert!(
                bytes[13 + 3 * usize::from(cols)..88]
                    .iter()
                    .all(|&b| b == 0)
            );
            assert_eq!(bytes[88], bytes[2..88].iter().fold(0, |a, b| a ^ b));
            assert_ne!(bytes, row(dock, Frame::test_wave(pid, 0.5)));
            let start = if dock { 0 } else { 2 };
            let n = usize::from(cols) - start;
            for i in 0..n {
                let offset = 13 + 3 * (i + start);
                assert_eq!(
                    bytes[offset..offset + 3],
                    crate::hardware::wave::rainbow(i as f32 / n as f32)
                );
            }
        }
        let mouse = row(false, Frame::test_wave(WIRELESS, 0.));
        assert_eq!(mouse[13..16], mouse[16..19]); // center
        assert_eq!(mouse[19..22], row(true, Frame::test_wave(DOCK, 0.))[13..16]);
        assert!(!supported(&basilisk(0x9999, DIRECT_RATES)));
    }

    #[test]
    fn restores_only_live_effect_and_remaps_dock_address() {
        let previous = razer_payload(0xff, 15, 0x82, &[1, 15, 4, 2, 88, 0]);
        assert_eq!(restore_args(0, &previous), [0, 0, 4, 2, 88, 0]);
        let custom = razer_payload(0x1f, 15, 0x82, &[4, 10, 8]);
        assert_eq!(&restore_args(10, &custom)[..3], &[0, 10, 4]);
    }

    #[test]
    fn studio_wheel_ripple_and_dock_tidal_reach_separate_report_addresses() {
        use crate::model::Brush;
        let mut leds = vec![Brush::default(); 13];
        leds[0].effect = Effect::Ripple;
        let mouse = |time| row(false, Frame::test_studio(WIRELESS, leds.clone(), 0., time));
        assert_eq!(mouse(0.)[1], MOUSE_TX);
        assert_eq!(&mouse(0.)[13..16], &Brush::default().color);
        assert_eq!(&mouse(0.8)[13..16], &[0; 3]);
        assert_eq!(mouse(0.)[16..52], mouse(0.8)[16..52]);
        let dock = |time| {
            row(
                true,
                Frame::test_studio(
                    DOCK,
                    vec![
                        Brush {
                            effect: Effect::Tidal,
                            ..Brush::default()
                        };
                        8
                    ],
                    0.,
                    time,
                ),
            )
        };
        assert_eq!(dock(0.)[1], DOCK_TX);
        assert_ne!(dock(0.)[13..37], dock(0.8)[13..37]);
    }
}

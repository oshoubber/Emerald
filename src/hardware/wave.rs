//! Volatile Chroma frames. The service supplies the clock, including after a skipped frame.
//! Report formats: OpenRazer's extended matrix and 1x10 Seiren implementation.
//! https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c
//! https://github.com/openrazer/openrazer/pull/2896
//! https://github.com/user-attachments/files/33941857/seiren-synapse-commands.txt
use super::mouse::wave as mouse;
use super::{
    BASE_STATION, FIREFLY, HidHandle, KEYBOARD_COLS, KEYBOARD_ROWS, Lighting, MATRIX_EFFECT,
    SEIREN, attached_device, lighting_endpoint, read_effect_reply,
};
use crate::model::{Device, Effect, Reading, WAVE_BASE};

#[cfg(test)]
use super::{BLACKWIDOW_V3, KEYBOARD};
type Packet = [u8; 90];
use super::patterns::Frame;

// Only quick Wave on these models can bypass continuous matrix writes.
// Studio needs software frames even when one of its brushes is Wave.
pub fn onboard_wave(d: &Device, change: &crate::model::Change) -> bool {
    matches!(
        change,
        crate::model::Change::TimedWave(crate::model::WAVE_MIN..=100)
    ) && (super::keyboard_matrix(d.pid) || d.pid == BASE_STATION)
        && d.effects.contains(&Effect::Wave)
        && supported(d)
}

fn onboard_packet(light: &Lighting, speed: Option<u8>) -> Result<Packet, String> {
    let delay = match speed {
        Some(rate @ crate::model::WAVE_MIN..=100) => crate::model::wave_delay(rate),
        Some(_) => return Err("Unsupported Wave speed".into()),
        None => 0,
    };
    let (mode, direction) = if speed.is_some() { (4, 1) } else { (0, 0) };
    Ok(light.payload(MATRIX_EFFECT, &[0, light.zone, mode, direction, delay, 0]))
}

pub fn supported(d: &Device) -> bool {
    !single_zone(d)
        && (d.effects.contains(&Effect::Wave)
            || (super::keyboard_matrix(d.pid) && d.effects.contains(&Effect::Static)))
        && (mouse::supported(d)
            || (Layout::new(d.pid).is_some()
                && Lighting::for_pid(d.pid).is_some_and(|l| l.kind == d.kind)))
}

pub fn single_zone(d: &Device) -> bool {
    matches!(
        (d.pid, d.kind),
        (super::GOLIATHUS, crate::model::Kind::Mat) | (super::MOUSE_DOCK, crate::model::Kind::Dock)
    )
}

pub fn adjustable(d: &Device, effect: Effect) -> bool {
    d.effects.contains(&effect)
        && !matches!(
            effect,
            Effect::Off | Effect::Static | Effect::Ambient | Effect::AudioMeter | Effect::Wave
        )
        && (supported(d) || single_zone(d))
}

pub fn add_effects(d: &mut Device) {
    if supported(d) {
        d.effects
            .retain(|e| *e != Effect::Off && !Effect::EXTRA.contains(e));
        d.effects.extend(Effect::EXTRA);
        d.effects.push(Effect::Off);
    }
}

pub struct Stream(Transport);

enum Transport {
    Matrix(Matrix),
    Mouse(mouse::Stream),
}

impl Stream {
    pub fn start(d: &Device) -> Result<Self, String> {
        if !supported(d) && !adjustable(d, Effect::Spectrum) {
            return Err("Timed Wave is unavailable for this device".into());
        }
        if mouse::supported(d) {
            return Ok(Self(Transport::Mouse(mouse::Stream::start(d)?)));
        }
        let group = attached_device(d)?;
        if group.pid != d.pid {
            return Err("The lighting device changed. Wait for it to reconnect.".into());
        }
        let endpoint =
            lighting_endpoint(d.pid, &group.endpoints).ok_or("Lighting interface unavailable")?;
        let handle = HidHandle::open(endpoint)?;
        let layout = Layout::new(d.pid).ok_or("Unsupported Wave layout")?;
        let light = Lighting::for_pid(d.pid).ok_or("Unsupported Wave device")?;
        light.verify_interface(&handle)?;
        // Snapshot only the known effect. Never replay unvalidated firmware bytes,
        // write a profile or change the device's brightness.
        let reply = light.effect_query(d.pid).and_then(|q| {
            if d.pid == SEIREN {
                handle.exchange_seiren(q).ok()
            } else {
                handle.exchange_razer(0, q).ok().map(|r| r.to_vec())
            }
        });
        let restore = restore_packet(d.pid, &light, reply.as_deref().unwrap_or_default());
        Ok(Self(Transport::Matrix(Matrix {
            reconnect: (super::keyboard_matrix(d.pid) || d.pid == BASE_STATION)
                .then(|| (endpoint.clone(), handle.usb_serial())),
            resync: false,
            handle,
            light,
            layout,
            restore: Some(restore),
            started: false,
        })))
    }

    // False means the dock is waiting for the original mouse.
    pub fn ready(&mut self) -> Result<bool, String> {
        match &mut self.0 {
            Transport::Mouse(m) => m.ready(),
            Transport::Matrix(_) => Ok(true),
        }
    }

    pub fn set_onboard_wave(&mut self, speed: Option<u8>) -> Result<(), String> {
        let Transport::Matrix(m) = &mut self.0 else {
            return Err("Onboard Wave unavailable".into());
        };
        let packet = onboard_packet(&m.light, speed)?;
        m.handle.exchange_razer(0, packet)?;
        m.started = true;
        Ok(())
    }

    pub fn draw(&mut self, frame: Frame) -> Result<bool, String> {
        match &mut self.0 {
            Transport::Mouse(m) => m.draw(frame),
            Transport::Matrix(m) => {
                let first = !m.started || m.resync;
                let mut buffer = [[0; 90]; KEYBOARD_ROWS + 1];
                let count = m.layout.frame(&m.light, frame, first, &mut buffer);
                // Partial writes can enter custom mode before a later report fails.
                m.started = true;
                m.handle
                    .wave_frame(m.layout.report_id(), &buffer[..count], first)
                    .map(|()| {
                        m.resync = false;
                        true
                    })
            }
        }
    }

    pub fn reopen(&mut self) -> Result<(), String> {
        let m = match &mut self.0 {
            Transport::Matrix(m) => m,
            Transport::Mouse(mouse) => return mouse.reopen_dock(),
        };
        let (ep, serial) = m.reconnect.as_ref().ok_or("Unavailable lighting stream")?;
        let handle = HidHandle::open(ep)?;
        if serial.is_some() && handle.usb_serial() != *serial {
            return Err("Lighting device identity changed".into());
        }
        m.handle = handle;
        m.resync = true;
        Ok(())
    }

    pub fn yield_to_synapse(&mut self) {
        match &mut self.0 {
            Transport::Matrix(m) => m.restore = None,
            Transport::Mouse(m) => m.yield_to_synapse(),
        }
    }

    pub fn verify_after_power_pause(&mut self) {
        if let Transport::Mouse(mouse) = &mut self.0 {
            mouse.verify_after_power_pause();
        }
    }
}

struct Matrix {
    reconnect: Option<(super::HidEndpoint, Option<[u8; 22]>)>,
    resync: bool,
    handle: HidHandle,
    light: Lighting,
    layout: Layout,
    restore: Option<Packet>,
    started: bool,
}

impl Drop for Matrix {
    fn drop(&mut self) {
        // Best effort through the original handle only. Do not reopen a replacement.
        if self.started
            && let Some(restore) = self.restore
        {
            if self.layout.compact {
                let _ = self.handle.exchange_seiren(restore);
            } else {
                let _ = self.handle.exchange_razer(0, restore);
            }
        }
    }
}

fn restore_packet(pid: u16, light: &Lighting, reply: &[u8]) -> Packet {
    let mut previous = Reading::default();
    read_effect_reply(pid, reply, &mut previous);
    let (effect, color) = previous.light.unwrap_or((
        if light.wave {
            Effect::Wave
        } else {
            Effect::Spectrum
        },
        [0; 3],
    ));
    let mut p = light.effect(effect, color);
    p[8] = 0;
    if pid == FIREFLY {
        // No getter on Firefly. Use the default onboard timing as a fallback.
        p[12] = crate::model::wave_delay(crate::model::WAVE_DEFAULT);
    }
    if effect == Effect::Wave && previous.light.is_some() {
        p[11] = if reply[11] <= 2 { reply[11] } else { 1 };
        p[12] = previous.wave_delay.unwrap_or(WAVE_BASE);
    }
    if effect == Effect::Reactive && (1..=4).contains(&reply[12]) {
        p[12] = reply[12];
    }
    light.payload(MATRIX_EFFECT, &p[8..8 + p[5] as usize])
}

// Horizontal cells for planar effects. Rainbow Wave follows the LED strip
// instead, so lights on a vertical edge can have distinct hues.
const MAT_X: &[u8] = &[3, 2, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6, 6, 5, 4];
const STAND_X: &[u8] = &[0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6, 6];
const MIC_X: &[u8] = &[6, 4, 2, 0, 10, 8, 0, 3, 6, 9];

// These strips are wired consecutively around the housing. Divide by N,
// not N-1, so the wrap from the last LED to the first is one normal step.
// Wheel and logo are separate from the Basilisk's underglow.
pub(super) fn perimeter_phase(pid: u16, led: usize) -> Option<f32> {
    let (first, end) = match pid {
        FIREFLY => (0, MAT_X.len()),
        BASE_STATION => (0, STAND_X.len()),
        super::DOCK | super::DOCK_V2 => (0, mouse::DOCK_X.len()),
        super::BASILISK_WIRED | super::BASILISK_WIRELESS => (2, mouse::MOUSE_X.len()),
        _ => return None,
    };
    (first..end)
        .contains(&led)
        .then(|| (led - first) as f32 / (end - first) as f32)
}

fn strip(pid: u16) -> Option<(&'static [u8], usize)> {
    match pid {
        FIREFLY => Some((MAT_X, 7)),
        BASE_STATION => Some((STAND_X, 7)),
        SEIREN => Some((MIC_X, 12)),
        super::DOCK | super::DOCK_V2 => Some((&mouse::DOCK_X, 3)),
        super::BASILISK_WIRED | super::BASILISK_WIRELESS => Some((&mouse::MOUSE_X, 5)),
        _ => None,
    }
}

impl Device {
    pub fn led_count(&self) -> usize {
        if self.waiting || !supported(self) {
            0
        } else if let Some(b) = super::keymap::board(self.pid) {
            b.len()
        } else {
            strip(self.pid).map_or(0, |s| s.0.len())
        }
    }

    /// The same physical centers used to sample light in report order.
    pub fn led_point(&self, led: usize) -> [f32; 2] {
        if super::keyboard_matrix(self.pid) {
            return super::rings::point(self.pid, led, 0.);
        }
        if let Some((xs, width)) = strip(self.pid)
            && let Some(&x) = xs.get(led)
        {
            return super::rings::point(self.pid, led, x as f32 / (width - 1) as f32);
        }
        [0.; 2]
    }
}

fn key_x(row: usize, col: usize) -> usize {
    match (row, col) {
        (0, 1 | 20) | (1 | 2, 1..=14) | (3, 14) | (4, 3..=12 | 14) | (5, 1..=3) => col - 1,
        (0, 18) | (5, 10 | 11) => col + 1,
        _ => col,
    }
}

struct Layout {
    strip: Option<&'static [u8]>,
    width: usize,
    compact: bool,
}

impl Layout {
    fn new(pid: u16) -> Option<Self> {
        let (strip, width) = match pid {
            super::GOLIATHUS | super::MOUSE_DOCK => (Some(&[0][..]), 1),
            _ if super::keyboard_matrix(pid) => (None, KEYBOARD_COLS),
            FIREFLY | BASE_STATION | SEIREN | super::DOCK_V2 => {
                let (coords, width) = strip(pid)?;
                (Some(coords), width)
            }
            _ => return None,
        };
        Some(Self {
            strip,
            width,
            compact: pid == SEIREN,
        })
    }

    fn report_id(&self) -> u8 {
        if self.compact { 7 } else { 0 }
    }

    fn frame(
        &self,
        light: &Lighting,
        frame: Frame,
        first: bool,
        out: &mut [Packet; KEYBOARD_ROWS + 1],
    ) -> usize {
        if light.pid == super::GOLIATHUS {
            let [r, g, b] = frame.rgb(0, 1, 0.5, 0);
            out[0] = light.payload(MATRIX_EFFECT, &[0, light.zone, 1, 0, 0, 1, r, g, b]);
            return 1;
        }
        let mut n = 0;
        // Huntsman V3 Pro TKL uses 1F for both custom operations, independent
        // of its onboard quick effect transaction.
        let commit_tx = if light.pid == 0x02a7 {
            0x1f
        } else {
            light.transaction
        };
        if let Some(board) = super::keymap::board(light.pid) {
            // Keep the scene and key triggers in logical coordinates. V4 has
            // a 23rd column. Narrower models retain the padded row report.
            let mut matrix = [[0u8; 5 + 23 * 3]; KEYBOARD_ROWS];
            for led in 0..board.len() {
                let Some((row, col)) = board.cell(led) else {
                    continue;
                };
                let (x, width, y) = if board.named_keys() {
                    (key_x(led / 22, led % 22), 22, (led / 22) as f32 / 5.)
                } else {
                    let (r, c) = board.display_cell(led);
                    let (h, w) = board.display_size();
                    (c, w, r as f32 / (h - 1).max(1) as f32)
                };
                let i = 5 + col * 3;
                matrix[row][i..i + 3].copy_from_slice(&frame.rgb(x, width, y, led));
            }
            let tx = match light.pid {
                // The wired V3 family uses 1F for rows and 3F for the commit.
                0x024e | 0x025a | 0x0a24 => 0x1f,
                _ => commit_tx,
            };
            let len = 5 + 3 * board.cols.max(22);
            for (row, args) in matrix.iter_mut().take(board.rows).enumerate() {
                args[2] = row as u8;
                args[4] = (board.cols - 1) as u8;
                out[n] = super::razer_payload(tx, super::MATRIX_CLASS, 3, &args[..len]);
                n += 1;
            }
        } else if let Some(coords) = self.strip {
            // Seiren activates custom mode once, before the first row.
            if self.compact && first {
                out[n] = light.payload(MATRIX_EFFECT, &[0, 0, 8, 0, 0, 0]);
                n += 1;
            }
            let mut args = [0; 5 + KEYBOARD_COLS * 3];
            args[4] = (coords.len() - 1) as u8;
            for (col, &x) in coords.iter().enumerate() {
                let i = 5 + 3 * col;
                args[i..i + 3].copy_from_slice(&frame.rgb(x as usize, self.width, 0.6, col));
            }
            if self.compact {
                // Include the last LED's blue channel despite the declared length (#2896).
                out[n] = light.payload(3, &args[..35]);
                out[n][5] = 34;
                out[n][88] ^= 35 ^ 34;
            } else if light.pid == super::DOCK_V2 {
                out[n] = light.payload(3, &args[..5 + 3 * coords.len()]);
            } else {
                out[n] = light.payload(3, &args);
            }
            n += 1;
        }
        // The extended matrix protocol commits the buffered rows after each frame.
        if !self.compact {
            let mut commit = [0; 12];
            commit[2] = 8;
            out[n] = super::razer_payload(commit_tx, super::MATRIX_CLASS, MATRIX_EFFECT, &commit);
            n += 1;
        }
        n
    }
}

/// Saturated HSV. At the left edge, rightward motion cycles red, blue, green.
pub(super) fn rainbow(hue: f32) -> [u8; 3] {
    let h = hue.rem_euclid(1.0) * 6.0;
    let v = (h.fract() * 255.0).round() as u8;
    match h as u8 % 6 {
        0 => [255, v, 0],
        1 => [255 - v, 255, 0],
        2 => [0, 255, v],
        3 => [0, 255 - v, 255],
        4 => [v, 0, 255],
        _ => [255, 0, 255 - v],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::hid::volatile_frame;

    #[test]
    fn every_keyboard_layout_has_distinct_cells_and_valid_volatile_reports() {
        use super::super::keymap::board;
        use crate::model::Brush;
        for pid in 0..=u16::MAX {
            let Some(b) = board(pid) else { continue };
            let mut device = crate::hardware::preview_device(pid).unwrap();
            add_effects(&mut device);
            assert!(supported(&device), "{pid:04x}");
            assert_eq!(device.led_count(), b.len());
            let light = Lighting::for_pid(pid).unwrap();
            let layout = Layout::new(pid).unwrap();
            let mut out = [[0; 90]; KEYBOARD_ROWS + 1];
            let leds = (0..b.len())
                .map(|i| Brush {
                    effect: Effect::Static,
                    color: [i as u8, 55, 71],
                    ..Default::default()
                })
                .collect();
            let frame = Frame::test_studio(pid, leds, 0., 0.);
            let n = layout.frame(&light, frame, true, &mut out);
            assert_eq!(n, b.rows + 1);
            for (row, p) in out[..b.rows].iter().enumerate() {
                assert_eq!(&p[6..13], &[15, 3, 0, 0, row as u8, 0, b.cols as u8 - 1]);
                assert_eq!(
                    p[1],
                    match pid {
                        0x024e | 0x025a | 0x0a24 | 0x02a7 => 0x1f,
                        _ => light.transaction,
                    }
                );
            }
            for p in &out[..n] {
                assert!(volatile_frame(p, false), "{pid:04x}");
                assert_eq!(p[88], p[2..88].iter().fold(0, |a, b| a ^ b));
            }
            assert_eq!(
                out[n - 1][1],
                if pid == 0x02a7 {
                    0x1f
                } else {
                    light.transaction
                }
            );
            assert_eq!(&out[n - 1][6..11], &[15, 2, 0, 0, 8]);
            let mut cells = std::collections::BTreeSet::new();
            for i in 0..b.len() {
                if let Some((r, c)) = b.cell(i) {
                    assert!(r < b.rows && c < b.cols);
                    assert!(cells.insert((r, c)), "{pid:04x} duplicated cell {r} {c}");
                    let j = 13 + 3 * c;
                    assert_eq!(&out[r][j..j + 3], &[i as u8, 55, 71], "{pid:04x} LED {i}");
                }
            }
            if b.named_keys() {
                assert!(cells.len() >= 61, "{pid:04x} {}", cells.len());
                for i in [1, 46, 55, 68, 69, 70, 80, 116] {
                    assert!(b.cell(i).is_some(), "{pid:04x} {i}");
                }
            }
        }
        for (pid, a, p) in [
            (0x024e, (3, 2), (2, 11)),
            (0x025a, (3, 1), (2, 10)),
            (0x025c, (3, 1), (2, 10)),
            (0x028d, (3, 3), (2, 12)),
            (0x0257, (2, 2), (1, 11)),
            (0x0271, (2, 1), (1, 10)),
        ] {
            let b = board(pid).unwrap();
            assert_eq!(b.cell(68), Some(a));
            assert_eq!(b.cell(55), Some(p));
        }
    }
    #[test]
    fn onboard_routing_is_scoped_to_quick_wave_on_compatible_models() {
        use crate::model::Change;
        for pid in [KEYBOARD, BLACKWIDOW_V3, BASE_STATION, FIREFLY, SEIREN] {
            let mut d = Device {
                pid,
                kind: Lighting::for_pid(pid).unwrap().kind,
                effects: vec![Effect::Wave],
                ..Default::default()
            };
            assert_eq!(
                onboard_wave(&d, &Change::TimedWave(75)),
                matches!(pid, KEYBOARD | BLACKWIDOW_V3 | BASE_STATION)
            );
            assert!(!onboard_wave(&d, &Change::TimedWave(0)));
            assert!(!onboard_wave(&d, &Change::Light(Effect::Spectrum, [0; 3])));
            d.effects.clear();
            assert!(!onboard_wave(&d, &Change::TimedWave(75)));
        }
    }

    #[test]
    fn onboard_wave_uses_only_volatile_effect_commands() {
        for (pid, zone) in [(KEYBOARD, 5), (BASE_STATION, 0)] {
            let light = Lighting::for_pid(pid).unwrap();
            let wave = onboard_packet(&light, Some(75)).unwrap();
            assert_eq!(&wave[5..14], &[6, 0x0f, 2, 0, zone, 4, 1, 53, 0]);
            let off = onboard_packet(&light, None).unwrap();
            assert_eq!(&off[5..14], &[6, 0x0f, 2, 0, zone, 0, 0, 0, 0]);
            assert!(onboard_packet(&light, Some(0)).is_err());
            assert!(onboard_packet(&light, Some(101)).is_err());
        }
    }

    #[test]
    fn extended_mat_cycles_the_full_spectrum_at_default_speed() {
        use crate::hardware::patterns::Animator;
        use crate::model::{Change, Kind};
        let pid = super::super::GOLIATHUS;
        let mat = Device {
            pid,
            kind: Kind::Mat,
            effects: vec![Effect::Spectrum, Effect::Static],
            ..Default::default()
        };
        let effect = Change::Light(Effect::Spectrum, [0; 3]);
        assert!(effect.streamed(&mat) && crate::service::valid(&mat, &effect));
        assert!(!Change::Light(Effect::Static, [0; 3]).streamed(&mat));
        let mut animator = Animator::new(Effect::Spectrum, [0; 3], pid, None).unwrap();
        let layout = Layout::new(pid).unwrap();
        let light = Lighting::for_pid(pid).unwrap();
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        let mut colors = std::collections::BTreeSet::new();
        for tick in 0..200 {
            let frame = animator.sample(tick as f64 / 25., 0.).unwrap();
            assert_eq!(layout.frame(&light, frame, tick == 0, &mut packets), 1);
            assert!(volatile_frame(&packets[0], false));
            colors.insert(<[u8; 3]>::try_from(&packets[0][14..17]).unwrap());
        }
        assert_eq!(colors.len(), 200);
        for rgb in [
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [255, 255, 0],
            [0, 255, 255],
            [255, 0, 255],
        ] {
            assert!(
                colors
                    .iter()
                    .any(|c| c.iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 3))
            );
        }
    }

    #[test]
    fn frames_are_volatile_and_match_the_wire_dimensions() {
        for (pid, tx, rows, cols) in [
            (KEYBOARD, 0x1f, 6, 22),
            (FIREFLY, 0x3f, 1, 19),
            (BASE_STATION, 0x3f, 1, 15),
            (SEIREN, 0x52, 1, 10),
            (super::super::MOUSE_DOCK, 0x3f, 1, 1),
            (super::super::DOCK_V2, 0xff, 1, 8),
        ] {
            let light = Lighting::for_pid(pid).unwrap();
            let layout = Layout::new(pid).unwrap();
            let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
            for first in [true, false] {
                let n = layout.frame(&light, Frame::test_wave(pid, 0.), first, &mut packets);
                assert_eq!(n, rows + usize::from(first || pid != SEIREN));
                let mut row = 0;
                for (i, p) in packets[..n].iter().enumerate() {
                    assert!(volatile_frame(p, layout.compact));
                    assert!(!volatile_frame(p, !layout.compact));
                    assert_eq!(p[1], tx);
                    assert_eq!(p[88], p[2..88].iter().fold(0, |a, b| a ^ b));
                    if p[7] == 2 {
                        assert_eq!(i, if pid == SEIREN { 0 } else { rows });
                        assert_eq!(&p[8..14], &[0, 0, 8, 0, 0, 0]);
                    } else {
                        assert_eq!(&p[8..13], &[0, 0, row, 0, cols - 1]);
                        assert_eq!(
                            p[5],
                            match pid {
                                SEIREN => 34,
                                super::super::DOCK_V2 => 29,
                                _ => 71,
                            }
                        );
                        if pid == SEIREN {
                            assert_eq!(&p[40..43], &rainbow(0.75)); // includes final blue
                        }
                        row += 1;
                    }
                }
                assert_eq!(row as usize, rows);
            }
            assert!(!volatile_frame(&light.wave_payload(80), layout.compact));
        }
    }

    #[test]
    fn keyboard_ripple_lights_the_pressed_key_then_surrounding_rows_and_columns() {
        let layout = Layout::new(KEYBOARD).unwrap();
        let light = Lighting::for_pid(KEYBOARD).unwrap();
        let origin = super::super::rings::key_center(3 * 22 + 6);
        let render = |age| {
            let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
            let frame = Frame::test_ripple(KEYBOARD, origin, age);
            assert_eq!(layout.frame(&light, frame, true, &mut packets), 7);
            assert!(packets.iter().all(|p| volatile_frame(p, false)));
            packets
        };
        let green = |p: &[Packet; 7], r: usize, c: usize| p[r][14 + c * 3];
        let first = render(0.);
        assert_eq!(green(&first, 3, 6), 245);
        assert_eq!(green(&first, 3, 8), 0);
        let later = render(0.05 + 2. / 13.);
        for (row, col) in [(3, 4), (3, 8), (1, 7), (5, 6)] {
            assert!(green(&later, row, col) > 190);
        }
        assert!(green(&later, 3, 6) < 40);
        let expired = render(2.);
        assert!(
            expired[..6]
                .iter()
                .all(|p| p[13..79].iter().all(|v| *v == 0))
        );
    }

    #[test]
    fn wired_v3_buffers_six_key_rows_then_commits_with_its_effect_transaction() {
        use crate::model::Brush;
        let layout = Layout::new(BLACKWIDOW_V3).unwrap();
        let light = Lighting::for_pid(BLACKWIDOW_V3).unwrap();
        let mut leds = vec![
            Brush {
                effect: Effect::Static,
                color: [7, 8, 9],
                ..Default::default()
            };
            132
        ];
        leds[68].color = [35, 212, 95]; // A
        leds[55].color = [83, 51, 223]; // P
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        let frame = Frame::test_studio(BLACKWIDOW_V3, leds, 0., 0.);
        assert_eq!(layout.frame(&light, frame, true, &mut packets), 7);
        for (row, p) in packets[..6].iter().enumerate() {
            assert_eq!(p[1], 0x1f);
            assert_eq!(&p[5..13], &[71, 15, 3, 0, 0, row as u8, 0, 21]);
        }
        assert_eq!(&packets[3][19..22], &[35, 212, 95]);
        assert_eq!(&packets[2][46..49], &[83, 51, 223]);
        assert_eq!(&packets[0][67..79], &[0; 12]);
        assert_eq!(packets[6][1], 0x3f);
        assert_eq!(&packets[6][6..14], &[15, 2, 0, 0, 8, 0, 0, 0]);
        for p in packets {
            assert!(volatile_frame(&p, false));
            assert_eq!(p[88], p[2..88].iter().fold(0, |a, b| a ^ b));
        }
    }

    #[test]
    fn studio_keyboard_routes_mixed_sources_to_exact_report_cells_and_blanks() {
        use crate::model::Brush;
        let layout = Layout::new(KEYBOARD).unwrap();
        let light = Lighting::for_pid(KEYBOARD).unwrap();
        let mut leds = vec![Brush::default(); 132];
        leds[68].effect = Effect::AudioMeter; // A
        leds[69].effect = Effect::Reactive; // S
        leds[70].effect = Effect::Reactive; // D
        leds[71].effect = Effect::Ambient; // F
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        for level in [0., 1.] {
            let frame = Frame::test_studio(KEYBOARD, leds.clone(), level, 0.);
            layout.frame(&light, frame, false, &mut packets);
            assert!(packets.iter().all(|p| volatile_frame(p, false)));
            assert_eq!(
                &packets[3][19..22],
                if level > 0. { &[255, 0, 0] } else { &[0; 3] }
            );
            assert_eq!(&packets[3][22..25], &Brush::default().color);
            assert_eq!(&packets[3][25..28], &[0; 3]);
            assert_eq!(&packets[3][28..31], &[123, 45, 67]);
            assert_eq!(&packets[3][31..34], &Brush::default().color);
        }
        layout.frame(&light, Frame::default(), false, &mut packets);
        assert!(
            packets[..6]
                .iter()
                .all(|p| p[13..79].iter().all(|v| *v == 0))
        );
    }

    #[test]
    fn wave_advances_one_led_and_wraps_around_the_strip() {
        assert_eq!(rainbow(0.), [255, 0, 0]);
        assert_eq!(rainbow(-1. / 3.), [0, 0, 255]);
        assert_eq!(rainbow(-2. / 3.), [0, 255, 0]);
        assert_eq!(rainbow(-1.), rainbow(0.));
        for (pid, count) in [(FIREFLY, 19), (BASE_STATION, 15)] {
            let light = Lighting::for_pid(pid).unwrap();
            let layout = Layout::new(pid).unwrap();
            let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
            layout.frame(&light, Frame::test_wave(pid, 0.), false, &mut packets);
            let initial = packets[0];
            layout.frame(
                &light,
                Frame::test_wave(pid, 1. / count as f32),
                false,
                &mut packets,
            );
            for led in 0..count {
                let from = 13 + led * 3;
                let to = 13 + ((led + 1) % count) * 3;
                assert_eq!(initial[from..from + 3], rainbow(led as f32 / count as f32));
                for channel in 0..3 {
                    assert!(initial[from + channel].abs_diff(packets[0][to + channel]) <= 1);
                }
            }
        }
    }

    #[test]
    fn restoration_is_volatile_even_when_the_getter_reads_a_saved_profile() {
        let light = Lighting::for_pid(KEYBOARD).unwrap();
        let previous = light.effect(Effect::Static, [20, 30, 40]);
        let p = restore_packet(KEYBOARD, &light, &previous);
        assert_eq!(&p[8..17], &[0, 5, 1, 0, 0, 1, 20, 30, 40]);
        let unknown = restore_packet(FIREFLY, &Lighting::for_pid(FIREFLY).unwrap(), &[]);
        assert_eq!(&unknown[8..14], &[0, 0, 4, 1, 53, 0]);
        let mat = Lighting::for_pid(super::super::GOLIATHUS).unwrap();
        let layout = Layout::new(super::super::GOLIATHUS).unwrap();
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        let count = layout.frame(
            &mat,
            Frame::test_wave(super::super::GOLIATHUS, 0.),
            true,
            &mut packets,
        );
        assert_eq!(count, 1);
        assert!(volatile_frame(&packets[0], false));
        assert_eq!(&packets[0][8..17], &[0, 0, 1, 0, 0, 1, 255, 0, 0]);
        assert!(!volatile_frame(
            &mat.effect(Effect::Static, [255, 0, 0]),
            false
        ));
        let mut missing = light.device(KEYBOARD, &[]);
        assert!(!supported(&missing));
        missing.effects.push(Effect::Wave);
        missing.kind = crate::model::Kind::Other;
        assert!(!supported(&missing));
    }
}

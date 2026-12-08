//! Volatile Chroma frames. The service supplies the clock, including after a skipped frame.
//! Report formats: OpenRazer's extended matrix and 1x10 Seiren implementation.
//! https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c
//! https://github.com/openrazer/openrazer/pull/2896
//! https://github.com/user-attachments/files/33941857/seiren-synapse-commands.txt
use super::mouse::wave as mouse;
use super::{
    BASE_STATION, FIREFLY, HidHandle, KEYBOARD, KEYBOARD_COLS, KEYBOARD_ROWS, Lighting,
    MATRIX_EFFECT, SEIREN, attached_device, lighting_endpoint, read_effect_reply,
};
use crate::model::{Device, Effect, Reading, WAVE_BASE};

type Packet = [u8; 90];
use super::patterns::Frame;

pub fn supported(d: &Device) -> bool {
    d.pid != super::GOLIATHUS
        && d.effects.contains(&Effect::Wave)
        && (mouse::supported(d)
            || (Layout::new(d.pid).is_some()
                && Lighting::for_pid(d.pid).is_some_and(|l| l.kind == d.kind)))
}

pub fn adjustable(d: &Device, effect: Effect) -> bool {
    d.effects.contains(&effect)
        && !matches!(
            effect,
            Effect::Off | Effect::Static | Effect::Ambient | Effect::AudioMeter | Effect::Wave
        )
        && (supported(d) || (d.pid == super::GOLIATHUS && d.kind == crate::model::Kind::Mat))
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

    pub fn draw(&mut self, frame: Frame) -> Result<bool, String> {
        match &mut self.0 {
            Transport::Mouse(m) => m.draw(frame),
            Transport::Matrix(m) => {
                let first = !m.started;
                let mut buffer = [[0; 90]; KEYBOARD_ROWS + 1];
                let count = m.layout.frame(&m.light, frame, first, &mut buffer);
                // Partial writes can enter custom mode before a later report fails.
                m.started = true;
                m.handle
                    .wave_frame(m.layout.report_id(), &buffer[..count], first)
                    .map(|()| true)
            }
        }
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

// Horizontal cell by LED index in the Synapse 4 layouts. Several LEDs share an
// x coordinate on a vertical edge. A flat gradient in wire order would rotate.
const MAT_X: &[u8] = &[3, 2, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6, 6, 5, 4];
const STAND_X: &[u8] = &[0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6, 6];
const MIC_X: &[u8] = &[6, 4, 2, 0, 10, 8, 0, 3, 6, 9];

fn strip(pid: u16) -> Option<(&'static [u8], usize)> {
    match pid {
        FIREFLY => Some((MAT_X, 7)),
        BASE_STATION => Some((STAND_X, 7)),
        SEIREN => Some((MIC_X, 12)),
        super::DOCK => Some((&mouse::DOCK_X, 3)),
        super::BASILISK_WIRED | super::BASILISK_WIRELESS => Some((&mouse::MOUSE_X, 5)),
        _ => None,
    }
}

impl Device {
    pub fn led_count(&self) -> usize {
        if self.waiting || !supported(self) {
            0
        } else if self.pid == KEYBOARD {
            KEYBOARD_COLS * KEYBOARD_ROWS
        } else {
            strip(self.pid).map_or(0, |s| s.0.len())
        }
    }

    /// The same physical centers used to sample light in report order.
    pub fn led_point(&self, led: usize) -> [f32; 2] {
        if self.pid == KEYBOARD {
            return super::rings::key_center(led);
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
            super::GOLIATHUS => (Some(&[0][..]), 1),
            KEYBOARD => (None, KEYBOARD_COLS),
            FIREFLY | BASE_STATION | SEIREN => {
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
        frame: impl Into<Frame>,
        first: bool,
        out: &mut [Packet; KEYBOARD_ROWS + 1],
    ) -> usize {
        let frame = frame.into();
        if self.width == 1 {
            let [r, g, b] = frame.rgb(0, 1, 0.5, 0);
            out[0] = light.payload(MATRIX_EFFECT, &[0, light.zone, 1, 0, 0, 1, r, g, b]);
            return 1;
        }
        let rows = if self.strip.is_some() {
            1
        } else {
            KEYBOARD_ROWS
        };
        let cols = self.strip.map_or(KEYBOARD_COLS, |x| x.len());
        let mut n = 0;
        // Synapse on Seiren activates custom mode once, BEFORE the first row.
        if self.compact && first {
            out[n] = light.payload(MATRIX_EFFECT, &[0, 0, 8, 0, 0, 0]);
            n += 1;
        }
        for row in 0..rows {
            let mut args = [0; 5 + KEYBOARD_COLS * 3];
            args[2] = row as u8;
            args[4] = (cols - 1) as u8;
            for col in 0..cols {
                let x = self
                    .strip
                    .map_or_else(|| key_x(row, col), |s| s[col] as usize);
                let i = 5 + 3 * col;
                let y = if rows == 1 {
                    0.6
                } else {
                    row as f32 / (rows - 1) as f32
                };
                args[i..i + 3].copy_from_slice(&frame.rgb(x, self.width, y, row * cols + col));
            }
            if self.compact {
                // The 10-LED report carries 35 bytes but declares 34 (#2896).
                // Include all 30 RGB bytes, including the final LED's blue channel.
                out[n] = light.payload(3, &args[..35]);
                out[n][5] = 34;
                out[n][88] ^= 35 ^ 34;
            } else {
                out[n] = light.payload(3, &args);
            }
            n += 1;
        }
        // The extended matrix protocol commits the buffered rows after each frame.
        if !self.compact {
            let mut commit = [0; 12];
            commit[2] = 8;
            out[n] = light.payload(MATRIX_EFFECT, &commit);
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
    fn frames_are_volatile_and_match_the_wire_dimensions() {
        for (pid, tx, rows, cols) in [
            (KEYBOARD, 0x1f, 6, 22),
            (FIREFLY, 0x3f, 1, 19),
            (BASE_STATION, 0x3f, 1, 15),
            (SEIREN, 0x52, 1, 10),
        ] {
            let light = Lighting::for_pid(pid).unwrap();
            let layout = Layout::new(pid).unwrap();
            let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
            for first in [true, false] {
                let n = layout.frame(&light, 0., first, &mut packets);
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
                        assert_eq!(p[5], if pid == SEIREN { 34 } else { 71 });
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
    fn wave_moves_right_and_wraps() {
        assert_eq!(rainbow(0.), [255, 0, 0]);
        assert_eq!(rainbow(-1. / 3.), [0, 0, 255]);
        assert_eq!(rainbow(-2. / 3.), [0, 255, 0]);
        assert_eq!(rainbow(-1.), rainbow(0.));
        let light = Lighting::for_pid(FIREFLY).unwrap();
        let layout = Layout::new(FIREFLY).unwrap();
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        layout.frame(&light, 0., false, &mut packets);
        let initial = packets[0];
        layout.frame(&light, 1. / 7., false, &mut packets);
        // LED 6 is on the left edge. LED 7 is one column to its right.
        assert_eq!(initial[31..34], packets[0][34..37]);
        assert_ne!(initial[31..34], packets[0][31..34]);
    }

    #[test]
    fn restoration_is_volatile_even_when_the_getter_reads_a_saved_profile() {
        let light = Lighting::for_pid(KEYBOARD).unwrap();
        let previous = light.effect(Effect::Static, [20, 30, 40]);
        let p = restore_packet(KEYBOARD, &light, &previous);
        assert_eq!(&p[8..17], &[0, 5, 1, 0, 0, 1, 20, 30, 40]);
        let unknown = restore_packet(FIREFLY, &Lighting::for_pid(FIREFLY).unwrap(), &[]);
        assert_eq!(&unknown[8..14], &[0, 0, 4, 1, 80, 0]);
        let mat = Lighting::for_pid(super::super::GOLIATHUS).unwrap();
        let layout = Layout::new(super::super::GOLIATHUS).unwrap();
        let mut packets = [[0; 90]; KEYBOARD_ROWS + 1];
        let count = layout.frame(&mat, 0., true, &mut packets);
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

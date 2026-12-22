//! Basilisk V3 Pro and Mouse Dock Pro. Protocol references
//! https://github.com/openrazer/openrazer/wiki/Unknown-commands
//! https://github.com/OpenMouse-Project/mouse-protocol/blob/main/docs/razer-testing.md
//! https://github.com/gh123man/OpenSnek/blob/main/docs/protocol/USB_PROTOCOL.md
//! https://github.com/gh123man/OpenSnek/blob/main/captures/usb/2026-10-17-mouse-dock-pro/README.md

use crate::hardware::{HidEndpoint, HidHandle, decode_effect, razer_payload};
use crate::model::{Change, Device, Effect, Kind, Reading};

#[path = "mouse_controls.rs"]
mod controls;

#[path = "mousewave.rs"]
pub(super) mod wave;

const DOCK: u16 = 0x00a4;
const WIRED: u16 = 0x00aa;
const WIRELESS: u16 = 0x00ab;
const MOUSE_TX: u8 = 0x1f;
const DOCK_TX: u8 = 0xff;
const MAX_DPI: u16 = 30_000;
const DIRECT_RATES: &[u16] = &[125, 500, 1000];
const DOCK_RATES: &[u16] = &[125, 500, 1000, 2000, 4000, 8000];
const MOUSE_LEDS: &[u8] = &[1, 4, 0x0a]; // Wheel, logo and underglow

type Reply = [u8; 90];

fn endpoint(endpoints: &[HidEndpoint]) -> Option<&HidEndpoint> {
    endpoints.iter().find(|e| {
        matches!(e.pid, DOCK | WIRED | WIRELESS)
            && e.interface == Some(0)
            && e.feature_len == 91
            && e.usage_page == 1
            && e.usage == 2
    })
}

fn command(h: &HidHandle, tx: u8, class: u8, id: u8, args: &[u8]) -> Result<Reply, String> {
    // The dock responds locally. Mouse requests cross the radio link, and
    // need more time before polling for the response.
    let delay = std::time::Duration::from_millis(if tx == DOCK_TX { 1 } else { 5 });
    let reply = h.exchange_razer_with_delay(0, razer_payload(tx, class, id, args), delay)?;
    if reply[1] != tx || reply[5] > 80 {
        return Err("Unexpected device response. Close other device utilities and retry.".into());
    }
    if id >= 0x80 && (reply[5] as usize) < args.len() {
        return Err("Incomplete device response.".into());
    }
    Ok(reply)
}

fn paired_pid(data: &[u8]) -> Option<u16> {
    // Slot 1 alone is addressed by MOUSE_TX. Do not search another slot for a match.
    if data.len() < 4
        || !(1..=10).contains(&data[0])
        || data.len() < 1 + usize::from(data[0]) * 3
        || data[1] != 1
    {
        return None;
    }
    let pid = u16::from_be_bytes([data[2], data[3]]);
    (pid != 0 && pid != 0xffff).then_some(pid)
}

fn paired(h: &HidHandle) -> Result<Option<u16>, String> {
    let reply = command(h, DOCK_TX, 0, 0xbf, &[0; 31])?;
    Ok(paired_pid(&reply[8..39]))
}

fn effects() -> Vec<Effect> {
    vec![
        Effect::Static,
        Effect::Spectrum,
        Effect::Breathing,
        Effect::Wave,
        Effect::Off,
    ]
}

fn basilisk(transport: u16, rates: &[u16]) -> Device {
    Device {
        pid: if transport == DOCK {
            WIRELESS
        } else {
            transport
        },
        name: "Razer Basilisk V3 Pro".into(),
        kind: Kind::Mouse,
        connection: match transport {
            DOCK => "Mouse Dock Pro",
            WIRED => "USB cable",
            _ => "HyperSpeed receiver",
        }
        .into(),
        effects: effects(),
        brightness: true,
        dpi_max: Some(MAX_DPI),
        rates: rates.to_vec(),
        idle: true,
        note: if transport == DOCK {
            "DPI and lighting changes update the active mouse profile."
        } else {
            "Untested USB connection. DPI and lighting changes update the active mouse profile."
        }
        .into(),
        ..Device::default()
    }
}

pub fn devices(pid: u16, endpoints: &[HidEndpoint]) -> Vec<Device> {
    let Some(ep) = endpoint(endpoints).filter(|e| e.pid == pid) else {
        return Vec::new();
    };
    if pid != DOCK {
        return vec![basilisk(pid, DIRECT_RATES)];
    }
    let mut dock = Device {
        pid,
        name: "Razer Mouse Dock Pro".into(),
        connection: "USB".into(),
        kind: Kind::Dock,
        effects: effects(),
        brightness: true,
        ..Device::default()
    };
    let h = match HidHandle::open(ep) {
        Ok(h) => h,
        Err(e) => {
            dock.note = e;
            return vec![dock];
        }
    };
    match paired(&h) {
        Ok(Some(WIRELESS)) => {
            dock.paired_mouse = Some(WIRELESS);
            // Firmware 2.01 on this dock supports 8 kHz. Earlier docks shipped at 4 kHz.
            let rates = match command(&h, DOCK_TX, 0, 0x81, &[0; 2]) {
                Ok(r) if (r[8], r[9]) >= (2, 1) => DOCK_RATES,
                _ => &DOCK_RATES[..5],
            };
            return vec![dock, basilisk(DOCK, rates)];
        }
        Ok(Some(other)) => {
            dock.paired_mouse = Some(other);
            dock.note = format!("Paired mouse {other:04X} is unsupported.");
        }
        Ok(None) => dock.note = "No awake mouse detected. Move the mouse to wake it.".into(),
        Err(e) => {
            dock.note = format!("Unable to identify the paired mouse. Move it to wake it. {e}")
        }
    }
    vec![dock]
}

pub(super) struct Session {
    hid: HidHandle,
    dock: bool,
    via_dock: bool,
}

impl Session {
    pub(super) fn open(device: &Device, endpoints: &[HidEndpoint]) -> Result<Self, String> {
        let ep = endpoint(endpoints).ok_or("The mouse control interface is unavailable.")?;
        let hid = HidHandle::open(ep)?;
        let via_dock = ep.pid == DOCK && device.kind == Kind::Mouse;
        if via_dock {
            // Check the current radio slot again for every operation. A dock can be
            // re-paired without its USB identity changing.
            if device.pid != WIRELESS || paired(&hid)? != Some(WIRELESS) {
                return Err(
                    "Mouse pairing changed or is unavailable. Check its connection.".into(),
                );
            }
        } else if ep.pid != device.pid
            || device.kind
                != if ep.pid == DOCK {
                    Kind::Dock
                } else {
                    Kind::Mouse
                }
        {
            return Err("The selected device no longer matches the USB connection.".into());
        }
        Ok(Self {
            hid,
            via_dock,
            dock: device.kind == Kind::Dock,
        })
    }

    pub(super) fn send(&self, class: u8, id: u8, args: &[u8]) -> Result<Reply, String> {
        command(
            &self.hid,
            if self.dock { DOCK_TX } else { MOUSE_TX },
            class,
            id,
            args,
        )
    }

    fn battery_percent(&self) -> Option<u8> {
        self.send(7, 0x80, &[0; 2])
            .ok()
            .map(|r| ((u16::from(r[9]) * 100 + 127) / 255) as u8)
    }

    fn charging(&self) -> Option<bool> {
        match self.send(7, 0x84, &[0; 2]).ok()?[9] {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn dpi(&self) -> Result<(u16, u16), String> {
        let reply = self.send(4, 0x85, &[0; 7])?;
        let x = u16::from_be_bytes([reply[9], reply[10]]);
        let y = u16::from_be_bytes([reply[11], reply[12]]);
        if reply[8] != 0 || !valid_dpi(x, y) {
            return Err("Invalid DPI reading.".into());
        }
        Ok((x, y))
    }

    fn rate(&self) -> Result<u16, String> {
        let divisor = if self.via_dock {
            self.send(0, 0xc0, &[0; 2])?[9]
        } else {
            self.send(0, 0x85, &[0])?[8]
        };
        decode_rate(self.via_dock, divisor).ok_or_else(|| "Invalid polling rate.".into())
    }

    pub(super) fn active_profile(&self) -> Result<u8, String> {
        if self.dock {
            return Ok(1);
        }
        // This getter can report size zero and still return the profile in byte 8.
        let reply = self.send(5, 0x84, &[])?;
        match reply[8] {
            p @ 1..=5 => Ok(p),
            _ => Err("Could not identify the active mouse profile. No changes made.".into()),
        }
    }

    fn leds(&self) -> &'static [u8] {
        if self.dock { &[0] } else { MOUSE_LEDS }
    }

    fn led_read(&self, led: u8, effect: bool) -> Result<Reply, String> {
        // The dock writes LED zero but its readback is only valid at 0x0f.
        // The mouse reports its effective profile at storage zero.
        let mut args = [0; 12];
        args[0] = u8::from(self.dock);
        args[1] = if self.dock { 0x0f } else { led };
        let reply = if effect {
            self.send(15, 0x82, &args)?
        } else {
            self.send(15, 0x84, &args[..3])?
        };
        if reply[9] != args[1] || (!effect && reply[8] != args[0]) {
            return Err("Lighting response from a different zone or profile.".into());
        }
        Ok(reply)
    }
}

fn valid_dpi(x: u16, y: u16) -> bool {
    [x, y].iter().all(|v| (100..=MAX_DPI).contains(v))
}

fn decode_rate(dock: bool, divisor: u8) -> Option<u16> {
    let rates = if dock { DOCK_RATES } else { DIRECT_RATES };
    let clock = if dock { 8000 } else { 1000 };
    rates
        .iter()
        .copied()
        .find(|r| clock / *r == u16::from(divisor))
}

fn effect_args(store: u8, led: u8, mode: Effect, color: [u8; 3]) -> Vec<u8> {
    let [r, g, b] = color;
    match mode {
        Effect::Static => vec![store, led, 1, 0, 0, 1, r, g, b],
        Effect::Breathing => vec![store, led, 2, 1, 0, 1, r, g, b],
        Effect::Spectrum => vec![store, led, 3, 0, 0, 0],
        Effect::Wave => wave_args(store, led, 1, crate::model::WAVE_BASE).to_vec(),
        Effect::Off => vec![store, led, 0, 0, 0, 0],
        _ => unreachable!("software lighting cannot be encoded as a firmware effect"),
    }
}

fn wave_args(store: u8, led: u8, direction: u8, delay: u8) -> [u8; 6] {
    [store, led, 4, direction, delay, 0]
}

pub(super) struct PowerBlank {
    session: Session,
    levels: Vec<u8>,
    identity: Option<wave::Serial>,
    profile: u8,
}

impl PowerBlank {
    pub(super) fn prepare(d: &Device, endpoints: &[HidEndpoint]) -> Result<Self, String> {
        let session = Session::open(d, endpoints)?;
        let identity = if session.via_dock {
            Some(wave::mouse_identity(&session).ok_or("Could not identify the paired mouse.")?)
        } else {
            None
        };
        let profile = session.active_profile()?;
        let levels = session
            .leds()
            .iter()
            .map(|&led| session.led_read(led, false).map(|r| r[10]))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            session,
            levels,
            identity,
            profile,
        })
    }

    pub(super) fn set(&self, blank: bool) -> Result<(), String> {
        if let Some(id) = self.identity {
            match paired(&self.session.hid)? {
                Some(WIRELESS) => match wave::mouse_identity(&self.session) {
                    Some(current) if current != id => return Ok(()),
                    Some(_) => {}
                    None => return Err("Waiting for the original mouse.".into()),
                },
                None => return Err("Waiting for the original mouse.".into()),
                Some(_) => return Ok(()),
            }
        }
        if self.session.active_profile()? != self.profile {
            return Ok(());
        }
        for (&led, &level) in self.session.leds().iter().zip(&self.levels) {
            if level != 0 {
                self.session
                    .send(15, 4, &[0, led, if blank { 0 } else { level }])?;
            }
        }
        Ok(())
    }

    pub(super) fn brightness(&self) -> Option<u8> {
        uniform(self.levels.iter().copied().map(Some))
    }
}

pub(super) fn shutdown_dock(endpoints: &[HidEndpoint]) -> Result<(), String> {
    let ep = endpoint(endpoints)
        .filter(|ep| ep.pid == DOCK)
        .ok_or("Dock unavailable")?;
    let handle = HidHandle::open(ep)?;
    let off = razer_payload(DOCK_TX, 15, 2, &effect_args(0, 0, Effect::Off, [0; 3]));
    let dark = razer_payload(DOCK_TX, 15, 4, &[0, 0, 0]);
    // Both commands target the dock's own RGB zone. Acknowledge Off before
    // trying the volatile brightness command as a fallback.
    handle
        .exchange_razer(0, off)
        .or_else(|_| handle.exchange_razer(0, dark))?;
    Ok(())
}

// A whole-device setting is confirmed only when every physical zone agrees.
fn uniform<T: PartialEq>(mut samples: impl Iterator<Item = Option<T>>) -> Option<T> {
    let value = samples.next()??;
    samples.all(|v| v.as_ref() == Some(&value)).then_some(value)
}

// Docking does not change the USB inventory. Check the mouse's own power
// register without reading DPI, bindings, profiles or lighting zones.
pub(super) fn battery_status(
    device: &Device,
    endpoints: &[HidEndpoint],
    previous: Option<bool>,
) -> Option<(bool, Option<u8>)> {
    let s = Session::open(device, endpoints).ok()?;
    let charging = s.charging()?;
    let level = if previous != Some(charging) {
        s.battery_percent()
    } else {
        None
    };
    Some((charging, level))
}

pub fn read(device: &Device, endpoints: &[HidEndpoint]) -> Reading {
    let mut value = Reading::default();
    let s = match Session::open(device, endpoints) {
        Ok(s) => s,
        Err(e) => {
            value.note = e;
            return value;
        }
    };
    let mut notes = Vec::new();
    if !s.dock {
        value.dpi = s.dpi().ok();
        value.battery = s.battery_percent();
        if value.dpi.is_none() && value.battery.is_none() {
            value.note =
                "No mouse readings. Wake the mouse and close other device utilities.".into();
            return value;
        }
        value.charging = s.charging();
        value.idle = s
            .send(7, 0x83, &[0; 2])
            .ok()
            .map(|r| u16::from_be_bytes([r[8], r[9]]))
            .filter(|v| (60..=900).contains(v));
        controls::read(&s, &mut value);
        value.rate = s.rate().ok();
        if value.dpi.is_none()
            || value.rate.is_none()
            || value.idle.is_none()
            || value.battery.is_none()
            || value.charging.is_none()
        {
            notes.push("Some mouse readings are unavailable.");
        }
    }
    value.brightness = uniform(
        s.leds()
            .iter()
            .map(|&led| s.led_read(led, false).ok().map(|r| r[10])),
    );
    if value.brightness.is_none() {
        notes.push(if s.dock {
            "Dock brightness unavailable."
        } else {
            "Brightness is unavailable or differs across zones."
        });
    }
    let zones: Vec<_> = s
        .leds()
        .iter()
        .map(|&led| s.led_read(led, true).ok())
        .collect();
    value.light = uniform(zones.iter().map(|reply| decode_effect(reply.as_ref()?)));
    if matches!(value.light, Some((Effect::Wave, _))) {
        value.wave_delay = uniform(zones.iter().map(|reply| {
            let delay = reply.as_ref()?[12];
            (delay > 0).then_some(delay)
        }));
    }
    if s.send(0, 0x84, &[0; 2]).is_ok_and(|r| r[8] == 3) {
        notes.push(
            "Software lighting may override onboard effects. Exit Synapse or other lighting apps.",
        );
    }
    value.note = notes.join(" ");
    value
}

pub fn apply(device: &Device, endpoints: &[HidEndpoint], change: &Change) -> Result<(), String> {
    let s = Session::open(device, endpoints)?;
    match *change {
        Change::Dpi(x, y) if !s.dock && valid_dpi(x, y) => {
            s.dpi()?;
            let [xh, xl] = x.to_be_bytes();
            let [yh, yl] = y.to_be_bytes();
            s.send(4, 5, &[s.active_profile()?, xh, xl, yh, yl, 0, 0])?;
        }
        Change::Rate(hz) if !s.dock && device.rates.contains(&hz) => {
            let supported = if s.via_dock { DOCK_RATES } else { DIRECT_RATES };
            if !supported.contains(&hz) {
                return Err("Unsupported polling rate on this connection.".into());
            }
            s.rate()?;
            if s.via_dock {
                if hz == 8000 {
                    let r = command(&s.hid, DOCK_TX, 0, 0x81, &[0; 2])?;
                    if (r[8], r[9]) < (2, 1) {
                        return Err(
                            "This dock firmware has not been confirmed to support 8000 Hz.".into(),
                        );
                    }
                }
                s.send(0, 0x40, &[0, (8000 / hz) as u8])?;
            } else {
                s.send(0, 5, &[(1000 / hz) as u8])?;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        Change::Idle(seconds @ 60..=900) if !s.dock => {
            s.send(7, 0x83, &[0; 2])?;
            s.send(7, 3, &seconds.to_be_bytes())?;
        }
        Change::TrackingDistance(distance) if !s.dock => {
            return controls::set_tracking(&s, distance);
        }
        Change::LowPowerThreshold(percent) if !s.dock => {
            return controls::set_threshold(&s, percent);
        }
        Change::ScrollMode(_) | Change::SmartReel(_) | Change::ScrollAcceleration(_) if !s.dock => {
            return controls::set_scroll(&s, change);
        }
        Change::MouseButton(ref edit) if !s.dock => {
            return super::mouse_bindings::apply(&s, edit);
        }
        Change::Brightness(_) | Change::Light(..) | Change::RainbowWave(_) => {
            // Check every zone before changing any of them. Never replace a profile,
            // switch device modes, or change charging indicators to apply lighting.
            let previous: Vec<_> = s
                .leds()
                .iter()
                .map(|&led| s.led_read(led, !matches!(change, Change::Brightness(_))))
                .collect::<Result<_, _>>()?;
            let store = s.active_profile()?;
            for (n, &led) in s.leds().iter().enumerate() {
                let result = match *change {
                    Change::RainbowWave(rate) => {
                        let prior = &previous[n];
                        let direction = if prior[10] == 4 && prior[11] <= 2 {
                            prior[11]
                        } else {
                            1
                        };
                        s.send(
                            15,
                            2,
                            &wave_args(store, led, direction, crate::model::wave_delay(rate)),
                        )
                    }
                    Change::Brightness(level) => s.send(15, 4, &[store, led, level]),
                    Change::Light(mode, color) => {
                        s.send(15, 2, &effect_args(store, led, mode, color))
                    }
                    _ => unreachable!(),
                };
                if let Err(e) = result {
                    return Err(format!(
                        "{e}. Received acknowledgments for {n} of {} zones",
                        s.leds().len()
                    ));
                }
            }
        }
        _ => return Err("Unsupported setting or value for this device.".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Read-only: requires a Basilisk V3 Pro. Exit Emerald before probing."]
    fn basilisk_battery_live() -> Result<(), String> {
        let mut read = false;
        for c in crate::hardware::hid::collections()? {
            let eps = std::slice::from_ref(&c.endpoint);
            if endpoint(eps).is_none() {
                continue;
            }
            let mouse = basilisk(c.pid, DIRECT_RATES);
            if let Some((charging, Some(level))) = battery_status(&mouse, eps, None) {
                println!("{}: {level}%, charging={charging}", mouse.connection);
                read = true;
            }
        }
        read.then_some(())
            .ok_or("No valid Basilisk battery reply".into())
    }
    #[test]
    fn slot_one_is_required() {
        assert_eq!(paired_pid(&[2, 1, 0, 0xab, 0, 255, 255]), Some(WIRELESS));
        assert_eq!(paired_pid(&[2, 0, 255, 255, 1, 0, 0xab]), None);
        assert_eq!(paired_pid(&[2, 1, 0, 0xab]), None);
        assert_eq!(paired_pid(&[]), None);
        assert_eq!(paired_pid(&[1, 1, 255, 255]), None);
    }
    #[test]
    fn rate_depends_on_receiver() {
        assert_eq!(decode_rate(true, 8), Some(1000));
        assert_eq!(decode_rate(false, 8), Some(125));
        assert_eq!(decode_rate(true, 1), Some(8000));
        assert_eq!(decode_rate(true, 0), None);
        assert_eq!(decode_rate(false, 4), None);
        assert!(!valid_dpi(99, 100));
        assert!(!valid_dpi(100, 30_001));
    }
    #[test]
    fn lighting_readback_requires_all_zones() {
        let color = [37, 145, 250];
        for mode in effects() {
            let r = razer_payload(MOUSE_TX, 15, 2, &effect_args(1, 4, mode, color));
            let expected_color = match mode {
                Effect::Static | Effect::Breathing => color,
                _ => [0; 3],
            };
            assert_eq!(decode_effect(&r), Some((mode, expected_color)));
        }
        let streamed = razer_payload(MOUSE_TX, 15, 0x82, &[0, 1, 8]);
        assert_eq!(decode_effect(&streamed), None);
        assert_eq!(uniform([Some(25), None].into_iter()), None);
        assert_eq!(uniform([Some(32), Some(0)].into_iter()), None);
        assert_eq!(uniform([Some(32), Some(32)].into_iter()), Some(32));
    }
}

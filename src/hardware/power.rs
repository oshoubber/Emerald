use super::*;

pub fn power_supported(d: &Device) -> bool {
    // These two docks have no verified volatile brightness restore path.
    !matches!(d.pid, MOUSE_DOCK | DOCK_V2)
        && d.brightness
        && d.effects.contains(&Effect::Off)
        && !d.waiting
}

pub fn remembers_brightness(d: &Device) -> bool {
    Lighting::for_pid(d.pid).is_some_and(|lighting| !lighting.brightness_readable)
}

pub struct PowerBlank {
    transport: Transport,
}

enum Transport {
    Matrix(Box<MatrixBlank>),
    Mouse(mouse::PowerBlank),
}

struct MatrixBlank {
    pid: u16,
    handle: HidHandle,
    off: [u8; 90],
    restore: [u8; 90],
    reading: Reading,
}

impl PowerBlank {
    pub fn prepare(d: &Device, last_brightness: Option<u8>) -> Result<Self, String> {
        if !power_supported(d) {
            return Err("Lighting power controls are unavailable.".into());
        }
        let group = attached_device(d)?;
        let transport = if matches!(group.pid, DOCK | BASILISK_WIRED | BASILISK_WIRELESS) {
            Transport::Mouse(mouse::PowerBlank::prepare(d, &group.endpoints)?)
        } else {
            let light = Lighting::for_pid(group.pid).ok_or("Lighting interface unavailable.")?;
            let endpoint = lighting_endpoint(group.pid, &group.endpoints)
                .ok_or("Lighting interface unavailable.")?;
            Transport::Matrix(Box::new(MatrixBlank::prepare(
                d.pid,
                &light,
                endpoint,
                last_brightness,
            )?))
        };
        Ok(Self { transport })
    }

    pub fn set(&self, blank: bool) -> Result<(), String> {
        match &self.transport {
            Transport::Matrix(matrix) => {
                matrix.exchange(if blank { matrix.off } else { matrix.restore })?;
                Ok(())
            }
            Transport::Mouse(mouse) => mouse.set(blank),
        }
    }

    pub fn keep_previous(&self, reading: &mut Reading) {
        match &self.transport {
            Transport::Matrix(matrix) => {
                reading.brightness = matrix.reading.brightness.or(reading.brightness);
                reading.light = matrix.reading.light.or(reading.light);
                reading.wave_delay = matrix.reading.wave_delay.or(reading.wave_delay);
            }
            Transport::Mouse(mouse) => reading.brightness = mouse.brightness(),
        }
    }
}

impl MatrixBlank {
    fn prepare(
        pid: u16,
        light: &Lighting,
        endpoint: &HidEndpoint,
        last_brightness: Option<u8>,
    ) -> Result<Self, String> {
        let handle = HidHandle::open(endpoint)?;
        let query = |packet| exchange(pid, &handle, packet);
        let get = |store| {
            let reply =
                query(light.payload(MATRIX_READ_BRIGHTNESS, &[store, light.zone, 0])).ok()?;
            (reply.len() >= 11 && reply[5] >= 3 && reply[8..10] == [store, light.zone])
                .then(|| reply[10])
        };
        // Take the effective brightness when available, before the stored level.
        // Dimming only touches brightness and preserves painted keys and effects.
        let brightness = get(0).or_else(|| get(STORE));
        let mut reading = Reading::default();
        let brightness_packet =
            |level| light.payload(MATRIX_WRITE_BRIGHTNESS, &[0, light.zone, level]);
        let (off, restore) = if let Some(level) = brightness {
            reading.brightness = Some(level);
            (brightness_packet(0), brightness_packet(level))
        } else if let Some(reply) = light
            .effect_query(pid)
            .and_then(|packet| query(packet).ok())
            && let Some(packet) = restorable_effect(pid, light, &reply, &mut reading)
        {
            (
                light.payload(MATRIX_EFFECT, &[0, light.zone, 0, 0, 0, 0]),
                packet,
            )
        } else if let Some(level) = last_brightness.filter(|_| !light.brightness_readable) {
            reading.brightness = Some(level);
            (brightness_packet(0), brightness_packet(level))
        } else {
            let remedy = if light.brightness_readable {
                "Check its connection and try again."
            } else {
                "Apply a brightness level in Emerald first."
            };
            return Err(format!("Could not read the previous lighting. {remedy}"));
        };
        Ok(Self {
            pid,
            handle,
            off,
            restore,
            reading,
        })
    }

    fn exchange(&self, packet: [u8; 90]) -> Result<Vec<u8>, String> {
        exchange(self.pid, &self.handle, packet)
    }
}

fn exchange(pid: u16, handle: &HidHandle, packet: [u8; 90]) -> Result<Vec<u8>, String> {
    if pid == SEIREN {
        handle.exchange_seiren(packet)
    } else {
        handle.exchange_razer(0, packet).map(|r| r.to_vec())
    }
}

fn restorable_effect(
    pid: u16,
    light: &Lighting,
    reply: &[u8],
    reading: &mut Reading,
) -> Option<[u8; 90]> {
    read_effect_reply(pid, reply, reading);
    // Preserve direction, speed and other parameters, while limiting the
    // replay to a recognized effect and rewriting it to volatile storage.
    let length = match reading.light?.0 {
        Effect::Off | Effect::Spectrum | Effect::Wave => 6,
        Effect::Static | Effect::Breathing | Effect::Reactive => 9,
        _ => return None,
    };
    if usize::from(reply[5]) < length {
        return None;
    }
    let mut args = reply.get(8..8 + length)?.to_vec();
    args[..2].copy_from_slice(&[0, light.zone]);
    Some(light.payload(MATRIX_EFFECT, &args))
}

pub fn shutdown_docks() {
    // Enumerate physical docks directly so an unseen or sleeping paired mouse
    // cannot delay or redirect the dock's own shutdown command.
    if let Ok(devices) = physical_devices() {
        for device in devices.values().filter(|d| d.pid == DOCK) {
            let _ = mouse::shutdown_dock(&device.endpoints);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_restore_keeps_timing_and_uses_volatile_storage() {
        let light = Lighting::for_pid(BASE_STATION).unwrap();
        let mut reading = Reading::default();
        let reply = light.payload(MATRIX_READ_EFFECT, &[0, 5, 4, 2, 88, 0]);
        let restore = restorable_effect(BASE_STATION, &light, &reply, &mut reading).unwrap();
        assert_eq!(&restore[8..14], &[0, 0, 4, 2, 88, 0]);
        assert_eq!(reading.wave_delay, Some(88));
        let custom = light.payload(MATRIX_READ_EFFECT, &[0, 5, 8, 0, 0, 0]);
        assert!(restorable_effect(BASE_STATION, &light, &custom, &mut reading).is_none());
    }

    #[test]
    #[ignore = "Opt-in only: briefly blanks and restores the Mouse Dock Pro RGB zone"]
    fn dock_power_blank_live() {
        assert_eq!(std::env::var("EMERALD_DOCK_POWER_TEST").as_deref(), Ok("1"));
        let devices = super::super::discover().unwrap();
        let mut docks = devices.iter().filter(|d| d.pid == DOCK);
        let dock = docks.next().expect("Connect one Mouse Dock Pro");
        assert!(docks.next().is_none(), "Connect only one Mouse Dock Pro");
        let blank = PowerBlank::prepare(dock, None).expect("Read current dock brightness");
        let off = blank.set(true);
        std::thread::sleep(std::time::Duration::from_secs(2));
        let restored = blank.set(false);
        off.expect("Blank dock");
        restored.expect("Restore dock");
    }
}

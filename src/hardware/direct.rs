use std::{thread, time::Duration};

use crate::hardware::{HidEndpoint, HidHandle, razer_payload};
use crate::model::{Change, Device, Kind, Reading};

const STANDARD_RATES: &[u16] = &[125, 500, 1000];
const HYPERPOLLING_RATES: &[u16] = &[125, 500, 1000, 2000, 4000, 8000];
const DPI_MIN: u16 = 100;
const SLEEP_SECONDS: std::ops::RangeInclusive<u16> = 60..=900;
const DPI_STORE: u8 = 1;
const TRANSACTION: u8 = 0x1f;
const FEATURE_REPORT_LENGTH: u16 = 91;

// Protocol facts and hardware evidence:
// https://github.com/OpenMouse-Project/mouse-protocol/blob/main/docs/razer-testing.md
// https://github.com/MatthewSaintBull/freenapse/blob/main/src/device.rs
// The Viper V3 Pro's included HyperPolling receiver has its own product ID.
// Other wireless PIDs below are the stock 1 kHz receivers, even when the
// mouse could reach a higher rate with a different accessory.
struct MouseSpec {
    name: &'static str,
    connection: &'static str,
    dpi_max: u16,
    hyperpolling: bool,
    has_charging: bool,
}

fn spec(pid: u16) -> Option<MouseSpec> {
    let (name, connection, dpi_max) = match pid {
        0x00b6 => ("Razer DeathAdder V3 Pro", "USB cable", 30_000),
        0x00b7 => ("Razer DeathAdder V3 Pro", "HyperSpeed receiver", 30_000),
        0x00b8 => ("Razer Viper V3 HyperSpeed", "HyperSpeed receiver", 30_000),
        0x00c0 => ("Razer Viper V3 Pro", "USB cable", 35_000),
        0x00c1 => ("Razer Viper V3 Pro", "HyperPolling receiver", 35_000),
        0x00de => ("Razer Viper V3 Pro SE", "USB cable", 35_000),
        0x00df => ("Razer Viper V3 Pro SE", "HyperSpeed receiver", 35_000),
        _ => return None,
    };
    Some(MouseSpec {
        name,
        connection,
        dpi_max,
        hyperpolling: pid == 0x00c1,
        has_charging: pid != 0x00b8,
    })
}

impl MouseSpec {
    fn rates(&self) -> &'static [u16] {
        if self.hyperpolling {
            HYPERPOLLING_RATES
        } else {
            STANDARD_RATES
        }
    }

    fn valid_dpi(&self, dpi: u16) -> bool {
        (DPI_MIN..=self.dpi_max).contains(&dpi)
    }

    fn rate_from_divisor(&self, divisor: u8) -> Result<u16, String> {
        let clock_hz: u16 = if self.hyperpolling { 8000 } else { 1000 };
        let divisor = u16::from(divisor);
        let rate = clock_hz.checked_div(divisor);
        // Some firmware can already be set to 250 Hz by another app. It is
        // readable without offering it as a write on any of these endpoints.
        rate.filter(|rate| {
            clock_hz.is_multiple_of(divisor) && (*rate == 250 || self.rates().contains(rate))
        })
        .ok_or_else(|| "The mouse returned an invalid polling rate".into())
    }
}

pub fn device(pid: u16, endpoints: &[HidEndpoint]) -> Option<Device> {
    let spec = spec(pid)?;
    let control_available = control_endpoint(endpoints).is_some();
    let note = if control_available {
        "Experimental adapter. Emerald has not been tested on this hardware."
    } else {
        "The supported USB control interface is unavailable."
    };
    Some(Device {
        pid,
        name: spec.name.into(),
        kind: Kind::Mouse,
        connection: spec.connection.into(),
        note: note.into(),
        dpi_max: control_available.then_some(spec.dpi_max),
        rates: if control_available {
            spec.rates().to_vec()
        } else {
            Default::default()
        },
        idle: control_available,
        ..Device::default()
    })
}

fn exchange(
    handle: &HidHandle,
    class: u8,
    command: u8,
    request: &[u8],
    min_response: u8,
) -> Result<[u8; 90], String> {
    let response =
        handle.exchange_razer_slow(0, razer_payload(TRANSACTION, class, command, request))?;
    if response[1] != TRANSACTION || !(min_response..=80).contains(&response[5]) {
        return Err("The mouse returned an unexpected control reply".into());
    }
    Ok(response)
}

fn read_dpi(handle: &HidHandle, spec: &MouseSpec) -> Result<(u16, u16), String> {
    let reply = exchange(handle, 0x04, 0x85, &[DPI_STORE, 0, 0, 0, 0, 0, 0], 5)?;
    decode_dpi(&reply, spec)
}

fn decode_dpi(reply: &[u8; 90], spec: &MouseSpec) -> Result<(u16, u16), String> {
    if reply[8] != DPI_STORE {
        return Err("The mouse replied from a different DPI storage slot".into());
    }
    let x = u16::from_be_bytes([reply[9], reply[10]]);
    let y = u16::from_be_bytes([reply[11], reply[12]]);
    if !spec.valid_dpi(x) || !spec.valid_dpi(y) {
        return Err("The mouse returned an invalid DPI setting".into());
    }
    Ok((x, y))
}

fn read_rate(handle: &HidHandle, spec: &MouseSpec) -> Result<u16, String> {
    let divisor = if spec.hyperpolling {
        let reply = exchange(handle, 0, 0xc0, &[0, 0], 2)?;
        reply[9]
    } else {
        let reply = exchange(handle, 0, 0x85, &[0], 1)?;
        reply[8]
    };
    spec.rate_from_divisor(divisor)
}

fn read_idle(handle: &HidHandle) -> Result<u16, String> {
    let reply = exchange(handle, 0x07, 0x83, &[0, 0], 2)?;
    let seconds = u16::from_be_bytes([reply[8], reply[9]]);
    if !(30..=900).contains(&seconds) {
        return Err("The mouse returned an idle time outside the supported range".into());
    }
    Ok(seconds)
}

fn control_endpoint(endpoints: &[HidEndpoint]) -> Option<&HidEndpoint> {
    // OpenMouse identifies the first USB interface's Generic Desktop Mouse
    // collection. The native Windows implementation uses a 91-byte feature
    // buffer. Require both so other HID collections never receive a probe.
    let mut candidates = endpoints.iter().filter(|endpoint| {
        endpoint.interface == Some(0)
            && (endpoint.usage_page, endpoint.usage) == (1, 2)
            && endpoint.feature_len == FEATURE_REPORT_LENGTH
    });
    let endpoint = candidates.next()?;
    candidates.next().is_none().then_some(endpoint)
}

fn open_mouse(
    spec: &MouseSpec,
    endpoints: &[HidEndpoint],
) -> Result<(HidHandle, (u16, u16)), String> {
    let endpoint =
        control_endpoint(endpoints).ok_or("The supported USB control interface is unavailable")?;
    let handle = HidHandle::open(endpoint)?;
    let dpi = read_dpi(&handle, spec)?;
    Ok((handle, dpi))
}

pub fn read(pid: u16, endpoints: &[HidEndpoint]) -> Result<Reading, String> {
    let spec = spec(pid).ok_or("This mouse adapter does not support the device")?;
    let (handle, dpi) = open_mouse(&spec, endpoints)?;
    let rate = read_rate(&handle, &spec).ok();
    let idle = read_idle(&handle).ok();
    let battery = exchange(&handle, 0x07, 0x80, &[0, 0], 2)
        .ok()
        .map(|reply| ((u16::from(reply[9]) * 100 + 127) / 255) as u8);
    let charging = if spec.has_charging {
        exchange(&handle, 0x07, 0x84, &[0, 0], 2)
            .ok()
            .and_then(|reply| match reply[9] {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            })
    } else {
        None
    };
    Ok(Reading {
        dpi: Some(dpi),
        rate,
        idle,
        battery,
        charging,
        ..Reading::default()
    })
}

pub fn apply(pid: u16, endpoints: &[HidEndpoint], change: &Change) -> Result<(), String> {
    let spec = spec(pid).ok_or("This mouse adapter does not support the device")?;
    let (handle, current_dpi) = open_mouse(&spec, endpoints)?;
    match *change {
        Change::Dpi(x, y) if spec.valid_dpi(x) && spec.valid_dpi(y) => {
            if current_dpi != (x, y) {
                let [x_high, x_low] = x.to_be_bytes();
                let [y_high, y_low] = y.to_be_bytes();
                exchange(
                    &handle,
                    0x04,
                    0x05,
                    &[DPI_STORE, x_high, x_low, y_high, y_low, 0, 0],
                    0,
                )?;
                if read_dpi(&handle, &spec)? != (x, y) {
                    return Err("The mouse did not report the requested DPI after writing".into());
                }
            }
        }
        Change::Rate(rate) if spec.rates().contains(&rate) => {
            if read_rate(&handle, &spec)? != rate {
                if spec.hyperpolling {
                    exchange(&handle, 0, 0x40, &[0, (8000 / rate) as u8], 0)?;
                    // The wireless link renegotiates and cannot answer immediately.
                    thread::sleep(Duration::from_millis(150));
                } else {
                    exchange(&handle, 0, 0x05, &[(1000 / rate) as u8], 0)?;
                }
                if read_rate(&handle, &spec)? != rate {
                    return Err(
                        "The mouse did not report the requested polling rate after writing".into(),
                    );
                }
            }
        }
        Change::Idle(seconds) if SLEEP_SECONDS.contains(&seconds) => {
            if read_idle(&handle)? != seconds {
                exchange(&handle, 0x07, 0x03, &seconds.to_be_bytes(), 0)?;
                if read_idle(&handle)? != seconds {
                    return Err(
                        "The mouse did not report the requested idle time after writing".into(),
                    );
                }
            }
        }
        _ => return Err("This mouse and connection do not support the requested change".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(path: &str, interface: Option<u8>, usage: u16, len: u16) -> HidEndpoint {
        HidEndpoint {
            path: path.into(),
            pid: 0x00C1,
            interface,
            usage_page: 1,
            usage,
            feature_len: len,
        }
    }

    #[test]
    fn requires_an_unambiguous_91_byte_mouse_collection_on_interface_zero() {
        let unusable = [
            endpoint("wrong interface", Some(1), 2, 91),
            endpoint("unreported interface", None, 2, 91),
            endpoint("wrong usage", Some(0), 6, 91),
            endpoint("oversized report", Some(0), 2, 92),
            endpoint("no feature report", Some(0), 2, 0),
        ];
        assert!(control_endpoint(&unusable).is_none());
        let device = device(0xc1, &unusable).unwrap();
        assert!(device.dpi_max.is_none());
        assert!(device.rates.is_empty());
        assert!(!device.idle);

        let mut endpoints = unusable.to_vec();
        endpoints.push(endpoint("control interface", Some(0), 2, 91));
        assert_eq!(
            control_endpoint(&endpoints).unwrap().path,
            "control interface"
        );
        endpoints.push(endpoint("ambiguous interface", Some(0), 2, 91));
        assert!(control_endpoint(&endpoints).is_none());
    }

    #[test]
    fn only_the_viper_v3_pro_hyperpolling_receiver_offers_8khz() {
        let endpoints = [endpoint("control interface", Some(0), 2, 91)];
        assert_eq!(device(0xc1, &endpoints).unwrap().rates, HYPERPOLLING_RATES);
        assert_eq!(spec(0xc1).unwrap().rate_from_divisor(1), Ok(8000));
        for pid in [0xb6, 0xb7, 0xb8, 0xc0, 0xde, 0xdf] {
            assert_eq!(device(pid, &endpoints).unwrap().rates, STANDARD_RATES);
            let spec = spec(pid).unwrap();
            assert_eq!(spec.rate_from_divisor(1), Ok(1000));
            assert_eq!(spec.rate_from_divisor(4), Ok(250));
            assert!(spec.rate_from_divisor(0).is_err());
            assert!(spec.rate_from_divisor(3).is_err());
        }
    }

    #[test]
    fn dpi_reply_must_echo_the_store_and_provide_valid_axes() {
        let spec = spec(0xc0).unwrap();
        let mut reply = [0; 90];
        reply[9..11].copy_from_slice(&800u16.to_be_bytes());
        reply[11..13].copy_from_slice(&1600u16.to_be_bytes());
        assert!(decode_dpi(&reply, &spec).is_err());
        reply[8] = DPI_STORE;
        assert_eq!(decode_dpi(&reply, &spec), Ok((800, 1600)));
        reply[11..13].copy_from_slice(&35_001u16.to_be_bytes());
        assert!(decode_dpi(&reply, &spec).is_err());
    }
}

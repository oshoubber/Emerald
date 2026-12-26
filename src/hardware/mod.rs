//! USB Chroma interoperability references:
//! - https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c
//! - https://github.com/openrazer/openrazer/blob/master/driver/razerkbd_driver.c
//! - https://github.com/openrazer/openrazer/blob/master/driver/razeraccessory_driver.c
//! - https://github.com/openrazer/openrazer/pull/2896

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

mod ambient;
pub mod audio;
mod catalog;
mod direct;
mod hid;
mod lighting_catalog;
#[cfg(test)]
mod live_tests;
mod mouse;
pub mod mouse_bindings;
pub mod patterns;
mod power;
mod rings;
pub mod seiren;
pub mod wave;
pub mod wolverine;

pub use self::hid::{HidEndpoint, HidHandle, collections as hid_collections, razer_payload};
pub use self::power::{PowerBlank, power_supported, remembers_brightness, shutdown_docks};
use crate::model::{Change, Device, Effect, Kind, Reading};

const KEYBOARD: u16 = 0x0228;
#[cfg(test)]
const BLACKWIDOW_V3: u16 = 0x024E;

pub(crate) mod keymap;
pub(crate) use keymap::{has_matrix_slot, keyboard_matrix};
#[cfg(test)]
const V4_PRO: u16 = 0x028D;
#[cfg(test)]
const V3_PRO_WIRED: u16 = 0x025A;
#[cfg(test)]
const V3_PRO_RECEIVER: u16 = 0x025C;
const FIREFLY: u16 = 0x0C04;
const GOLIATHUS: u16 = 0x0C02;
const BASE_STATION: u16 = 0x0F08;
const SEIREN: u16 = 0x056F;
const MOUSE_DOCK: u16 = 0x007E;
const DOCK: u16 = 0x00A4;
const DOCK_V2: u16 = 0x00F1;
const BASILISK_WIRED: u16 = 0x00AA;
const BASILISK_WIRELESS: u16 = 0x00AB;
const MATRIX_CLASS: u8 = 0x0F;
const MATRIX_EFFECT: u8 = 0x02;
const MATRIX_READ_EFFECT: u8 = 0x82;
const MATRIX_WRITE_BRIGHTNESS: u8 = 0x04;
const MATRIX_READ_BRIGHTNESS: u8 = 0x84;
const STORE: u8 = 0x01;
const KEYBOARD_ROWS: usize = 6;
const KEYBOARD_COLS: usize = 22;
static ATTACHED: Mutex<BTreeMap<String, DeviceRoute>> = Mutex::new(BTreeMap::new());

struct Lighting {
    pid: u16,
    name: &'static str,
    kind: Kind,
    transaction: u8,
    zone: u8,
    wave: bool,
    brightness_readable: bool,
    storage: u8,
    breathing: bool,
}

impl Lighting {
    fn for_pid(pid: u16) -> Option<Self> {
        let (name, kind, transaction, zone, wave, brightness_readable) = match pid {
            KEYBOARD => (
                "Razer BlackWidow Elite",
                Kind::Keyboard,
                0x1F,
                5,
                true,
                true,
            ),
            MOUSE_DOCK => ("Razer Mouse Dock", Kind::Dock, 0x3F, 0, false, false),
            DOCK_V2 => ("Razer Mouse Dock V2 Pro", Kind::Dock, 0xFF, 0, true, true),
            FIREFLY => ("Razer Firefly V2", Kind::Mat, 0x3F, 0, true, false),
            GOLIATHUS => (
                "Razer Goliathus Extended Chroma",
                Kind::Mat,
                0x3F,
                0,
                false,
                false,
            ),
            BASE_STATION => (
                "Razer Base Station Chroma",
                Kind::Dock,
                0x3F,
                0,
                true,
                false,
            ),
            SEIREN => ("Razer Seiren V3 Chroma", Kind::Audio, 0x52, 0, true, true),
            _ => {
                // The extended effect and brightness protocol is shared. Studio maps
                // the physical rows independently for each family.
                let model = catalog::lookup(pid)?;
                if let Some(tx) = model.lighting_tx {
                    (model.name, model.kind, tx, 5, true, true)
                } else {
                    let (transaction, zone, breathing, wave) =
                        lighting_catalog::extended_lighting(pid)?;
                    return Some(Self {
                        pid,
                        name: model.name,
                        kind: model.kind,
                        transaction,
                        zone,
                        breathing,
                        wave,
                        storage: 0,
                        brightness_readable: false,
                    });
                }
            }
        };
        Some(Self {
            pid,
            name,
            kind,
            transaction,
            zone,
            wave,
            brightness_readable,
            storage: STORE,
            breathing: true,
        })
    }

    fn effects(&self) -> Vec<Effect> {
        let mut effects = vec![Effect::Static, Effect::Spectrum];
        if self.breathing {
            effects.push(Effect::Breathing);
        }
        if self.wave {
            effects.push(Effect::Wave);
        }
        effects.push(Effect::Off);
        effects
    }

    fn device(&self, pid: u16, endpoints: &[HidEndpoint]) -> Device {
        let connected = lighting_endpoint(pid, endpoints).is_some();
        let note = if !connected {
            "Lighting interface unavailable"
        } else if pid == SEIREN {
            "Microphone and lighting controls"
        } else if matches!(pid, MOUSE_DOCK | DOCK_V2) {
            "Experimental onboard lighting"
        } else if self.kind == Kind::Keyboard && pid != KEYBOARD {
            "Hardware testing pending"
        } else {
            "On-device lighting"
        };
        Device {
            pid,
            name: self.name.into(),
            kind: self.kind,
            connection: catalog::lookup(pid)
                .map_or("USB", |m| m.link.label())
                .into(),
            note: note.into(),
            effects: if connected {
                self.effects()
            } else {
                Default::default()
            },
            brightness: connected,
            ..Device::default()
        }
    }

    fn payload(&self, command: u8, args: &[u8]) -> [u8; 90] {
        razer_payload(self.transaction, MATRIX_CLASS, command, args)
    }

    fn effect(&self, effect: Effect, rgb: [u8; 3]) -> [u8; 90] {
        let [r, g, b] = rgb;
        let led = self.zone;
        match effect {
            Effect::Off => self.payload(MATRIX_EFFECT, &[self.storage, led, 0, 0, 0, 0]),
            // Reclusa uses a separate transaction for its onboard static effect.
            Effect::Static if self.pid == 0x02e3 => razer_payload(
                0x3f,
                MATRIX_CLASS,
                MATRIX_EFFECT,
                &[self.storage, led, 1, 0, 0, 1, r, g, b],
            ),
            Effect::Static => {
                self.payload(MATRIX_EFFECT, &[self.storage, led, 1, 0, 0, 1, r, g, b])
            }
            Effect::Breathing => {
                self.payload(MATRIX_EFFECT, &[self.storage, led, 2, 1, 0, 1, r, g, b])
            }
            Effect::Spectrum => self.payload(MATRIX_EFFECT, &[self.storage, led, 3, 0, 0, 0]),
            Effect::Wave => self.wave_payload(crate::model::WAVE_BASE),
            Effect::Reactive => {
                self.payload(MATRIX_EFFECT, &[self.storage, led, 5, 0, 2, 1, r, g, b])
            }
            _ => unreachable!("software lighting cannot be encoded as a firmware effect"),
        }
    }

    fn wave_payload(&self, delay: u8) -> [u8; 90] {
        let direction = if self.pid == DOCK_V2 { 2 } else { 1 };
        self.payload(
            MATRIX_EFFECT,
            &[self.storage, self.zone, 4, direction, delay, 0],
        )
    }

    fn brightness_query(&self) -> (u8, [u8; 90]) {
        // The V2 Pro reports brightness on the docked LED but writes to the whole ring.
        let zone = if self.pid == DOCK_V2 { 0x0F } else { self.zone };
        (
            zone,
            self.payload(MATRIX_READ_BRIGHTNESS, &[STORE, zone, 0]),
        )
    }

    fn verify_interface(&self, handle: &HidHandle) -> Result<(), String> {
        if self.pid == DOCK_V2 {
            // Validate both Studio and onboard writes on the actual V2 Pro handle.
            let (zone, request) = self.brightness_query();
            read_brightness_reply(&handle.exchange_razer(0, request)?, zone)?;
        }
        Ok(())
    }

    fn effect_query(&self, pid: u16) -> Option<[u8; 90]> {
        effect_selector(pid)?;
        // Synapse uses 80 argument bytes. The microphone needs a shorter
        // request to fit its 64-byte report.
        let mut args = [0; 80];
        args[..2].copy_from_slice(&[STORE, self.zone]);
        let len = if pid == SEIREN { 12 } else { 80 };
        Some(self.payload(MATRIX_READ_EFFECT, &args[..len]))
    }

    fn change_payload(&self, change: &Change) -> Result<[u8; 90], String> {
        match *change {
            Change::Brightness(value) => {
                Ok(self.payload(MATRIX_WRITE_BRIGHTNESS, &[self.storage, self.zone, value]))
            }
            Change::RainbowWave(speed) if self.wave => {
                Ok(self.wave_payload(crate::model::wave_delay(speed)))
            }
            Change::Light(effect, rgb) if self.effects().contains(&effect) => {
                Ok(self.effect(effect, rgb))
            }
            _ => Err("This setting is unavailable for this device".into()),
        }
    }
}

struct PhysicalDevice {
    pid: u16,
    name: Option<String>,
    endpoints: Vec<HidEndpoint>,
}

struct DeviceRoute {
    pid: u16,
    kind: Kind,
    physical: Arc<PhysicalDevice>,
}

fn physical_devices() -> Result<BTreeMap<String, PhysicalDevice>, String> {
    let mut devices = BTreeMap::new();
    for item in hid_collections()? {
        let device = devices
            .entry(item.physical_key)
            .or_insert_with(|| PhysicalDevice {
                pid: item.pid,
                name: None,
                endpoints: Vec::new(),
            });
        if device.name.is_none() {
            device.name = item.name;
        }
        device.endpoints.push(item.endpoint);
    }
    for device in devices.values_mut() {
        device
            .endpoints
            .sort_by(|left, right| left.path.cmp(&right.path));
    }
    merge_connection_routes(&mut devices, |device| {
        if catalog::lookup(device.pid)?.lighting_tx.is_some()
            && let Some(id) = lighting_endpoint(device.pid, &device.endpoints)
                .and_then(|ep| HidHandle::open(ep).ok())
                .and_then(|h| {
                    h.exchange_razer(0, razer_payload(0xFF, 0, 0x82, &[0; 22]))
                        .ok()
                })
                .and_then(|reply| mouse::wave::parse_serial(&reply[8..30]))
        {
            return Some(id);
        }
        device
            .endpoints
            .iter()
            .find_map(|ep| HidHandle::open(ep).ok()?.usb_serial())
    });
    Ok(devices)
}

fn add_usb_controllers(
    devices: &mut BTreeMap<String, PhysicalDevice>,
    parents: Vec<(String, u16, String)>,
) {
    for (key, pid, name) in parents {
        // If a HID parent couldn't be resolved, prefer the existing entry to
        // duplicating it. Distinct resolved instances of one model stay distinct.
        if let Some(existing) = devices.get_mut(&key) {
            if existing.name.is_none() || name.to_ascii_lowercase().contains("wolverine") {
                existing.name = Some(name);
            }
            continue;
        }
        if devices
            .iter()
            .any(|(id, d)| d.pid == pid && !id.starts_with(r"usb\"))
        {
            continue;
        }
        devices.insert(
            key,
            PhysicalDevice {
                pid,
                name: Some(name),
                endpoints: Vec::new(),
            },
        );
    }
}

fn merge_connection_routes(
    devices: &mut BTreeMap<String, PhysicalDevice>,
    mut identity: impl FnMut(&PhysicalDevice) -> Option<[u8; 22]>,
) {
    use catalog::Link;
    let mut families: BTreeMap<_, (Vec<_>, Vec<_>)> = BTreeMap::new();
    for (key, device) in devices.iter() {
        let Some(model) = catalog::lookup(device.pid) else {
            continue;
        };
        match model.link {
            Link::Cable => families.entry(model.name).or_default().0.push(key.clone()),
            Link::Receiver => families.entry(model.name).or_default().1.push(key.clone()),
            _ => {}
        }
    }
    for (wired, receivers) in families
        .values()
        .filter(|(w, r)| !w.is_empty() && !r.is_empty())
    {
        let mut ids: BTreeMap<_, (usize, Vec<_>)> = BTreeMap::new();
        for key in wired {
            if let Some(id) = identity(&devices[key]) {
                ids.entry(id).or_default().0 += 1;
            }
        }
        for key in receivers {
            if let Some(id) = identity(&devices[key]) {
                ids.entry(id).or_default().1.push(key);
            }
        }
        for (count, receivers) in ids.values() {
            if *count == 1 && receivers.len() == 1 {
                devices.remove(receivers[0]);
            }
        }
    }
}

pub(crate) fn keyboard_product(pid: u16) -> bool {
    catalog::lookup(pid).is_some_and(|model| model.kind == Kind::Keyboard)
}

pub(crate) fn preview_device(pid: u16) -> Option<Device> {
    let entry = catalog::lookup(pid)?;
    let lighting = Lighting::for_pid(pid);
    Some(Device {
        brightness: lighting.is_some(),
        effects: lighting.map_or_else(Vec::new, |l| l.effects()),
        pid,
        name: entry.name.into(),
        kind: entry.kind,
        connection: entry.link.label().into(),
        key: format!("sample-{pid:04x}"),
        ..Device::default()
    })
}

pub(crate) fn product_name(pid: u16) -> Option<&'static str> {
    catalog::lookup(pid).map(|model| model.name)
}

// Display metadata only. A route family cannot establish hardware identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileRoute {
    Cable,
    Dock(&'static str),
    Receiver,
    Bluetooth,
}

impl ProfileRoute {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cable => "USB cable",
            Self::Dock(model) => model.strip_prefix("Razer ").unwrap_or(model),
            Self::Receiver => "Wireless receiver",
            Self::Bluetooth => "Bluetooth",
        }
    }
}

pub(crate) fn profile_route(key: &str) -> Option<(&'static str, ProfileRoute)> {
    let (parent, pid) = key.strip_suffix('|')?.rsplit_once('|')?;
    if parent.is_empty() || pid.len() != 4 {
        return None;
    }
    let pid = u16::from_str_radix(pid, 16).ok()?;
    let model = catalog::lookup(pid)?;
    // A dock and a standalone receiver can expose the same wireless PID.
    // Resolve the USB parent separately from the logical device.
    let route = match model.link {
        catalog::Link::Usb | catalog::Link::Cable => ProfileRoute::Cable,
        catalog::Link::Bluetooth => ProfileRoute::Bluetooth,
        catalog::Link::Receiver => ProfileRoute::Receiver,
    };
    if route == ProfileRoute::Receiver
        && let Some(usb) = parent.strip_prefix(r"usb\vid_1532&pid_")
        && let Some((hex, _)) = usb.split_once('\\')
        && let Ok(usb_pid) = u16::from_str_radix(hex, 16)
        && let Some(dock) = catalog::lookup(usb_pid)
        && dock.kind == Kind::Dock
    {
        return Some((model.name, ProfileRoute::Dock(dock.name)));
    }
    Some((model.name, route))
}

pub fn discover() -> Result<Vec<Device>, String> {
    let mut found = Vec::new();
    let mut routes = BTreeMap::new();
    let mut devices = physical_devices()?;
    add_usb_controllers(&mut devices, hid::usb_controllers());
    for (key, device) in devices {
        let pid = device.pid;
        let mut entries = mouse::devices(pid, &device.endpoints);
        if entries.is_empty() {
            let entry = match Lighting::for_pid(pid) {
                Some(lighting) => lighting.device(pid, &device.endpoints),
                None => direct::device(pid, &device.endpoints).unwrap_or_else(|| {
                    let model = catalog::lookup(pid);
                    Device {
                        pid,
                        name: model
                            .as_ref()
                            .map(|m| m.name.to_owned())
                            .or_else(|| device.name.clone())
                            .unwrap_or_else(|| format!("Razer USB device {pid:04X}")),
                        kind: model.as_ref().map_or(Kind::Other, |m| m.kind),
                        connection: model.map_or("USB", |m| m.link.label()).into(),
                        note: if keyboard_product(pid) {
                            "Windows keyboard controls"
                        } else if wolverine::supported(pid) {
                            "Experimental controller support. Use PC mode for onboard changes."
                        } else {
                            "No controls available for this device"
                        }
                        .into(),
                        ..Device::default()
                    }
                }),
            };
            entries.push(entry);
        }
        let physical = Arc::new(device);
        for mut entry in entries {
            wave::add_effects(&mut entry);
            entry.key = format!("{key}|{:04x}|{}", entry.pid, entry.key);
            routes.insert(
                entry.key.clone(),
                DeviceRoute {
                    pid: entry.pid,
                    kind: entry.kind,
                    physical: Arc::clone(&physical),
                },
            );
            found.push(entry);
        }
    }
    *ATTACHED
        .lock()
        .map_err(|_| "Device inventory is unavailable")? = routes;
    Ok(found)
}

pub fn read_buttons(device: &Device) -> mouse_bindings::Buttons {
    match attached_device(device) {
        Ok(group) if device.basilisk() => mouse_bindings::read(device, &group.endpoints),
        _ => {
            let mut buttons = mouse_bindings::Buttons::default();
            buttons.note = "Mouse disconnected. Check its connection or wake it.".into();
            buttons
        }
    }
}

pub fn mouse_battery(device: &Device, previous: Option<bool>) -> Option<(bool, Option<u8>)> {
    if !device.basilisk() || device.pid != BASILISK_WIRELESS {
        return None;
    }
    mouse::battery_status(device, &attached_device(device).ok()?.endpoints, previous)
}

pub fn read(device: &Device) -> Reading {
    let mut reading = match read_device(device) {
        Ok(reading) => reading,
        Err(note) => Reading {
            note,
            ..Reading::default()
        },
    };
    reading.wave_fixed = device.seiren();
    reading
}

fn read_device(device: &Device) -> Result<Reading, String> {
    let group = attached_device(device)?;
    if matches!(group.pid, DOCK | BASILISK_WIRED | BASILISK_WIRELESS) {
        return Ok(mouse::read(device, &group.endpoints));
    }
    if let Some(lighting) = Lighting::for_pid(group.pid) {
        if group.pid == SEIREN {
            // Audio endpoints can stay available when the lighting interface is missing.
            let mut reading =
                read_light(group.pid, &lighting, &group.endpoints).unwrap_or_else(|note| Reading {
                    note,
                    ..Reading::default()
                });
            match audio::read() {
                Ok(state) => reading.audio = state,
                Err(note) if reading.note.is_empty() => reading.note = note,
                Err(note) => reading.note.push_str(&format!(" · {note}")),
            }
            return Ok(reading);
        }
        return read_light(group.pid, &lighting, &group.endpoints);
    }
    if direct::device(group.pid, &group.endpoints).is_some() {
        return direct::read(group.pid, &group.endpoints);
    }
    Ok(Reading::default())
}

fn read_light(pid: u16, lighting: &Lighting, endpoints: &[HidEndpoint]) -> Result<Reading, String> {
    let endpoint = lighting_endpoint(pid, endpoints).ok_or("Lighting interface unavailable")?;
    let mut reading = Reading::default();
    if !lighting.brightness_readable {
        reading.note = "Current brightness unavailable from the device".into();
        if effect_selector(pid).is_none() {
            return Ok(reading);
        }
    }
    let handle = HidHandle::open(endpoint)?;
    let query = |request| match pid {
        SEIREN => handle.exchange_seiren(request),
        KEYBOARD => handle
            .exchange_razer_with_delay(0, request, std::time::Duration::ZERO)
            .map(|r| r.to_vec()),
        _ => handle.exchange_razer(0, request).map(|r| r.to_vec()),
    };
    if pid == SEIREN {
        reading.mic = seiren::read(&handle);
    }
    if lighting.brightness_readable {
        let (zone, request) = lighting.brightness_query();
        match query(request).and_then(|r| read_brightness_reply(&r, zone)) {
            Ok(level) => reading.brightness = Some(level),
            Err(note) => reading.note = note,
        }
    }
    if let Some(request) = lighting.effect_query(pid)
        && let Ok(reply) = query(request)
    {
        read_effect_reply(pid, &reply, &mut reading);
    }
    Ok(reading)
}

// Only these models returned validated effect reports. Two single-zone
// accessories translate a stored, whole-device query into the effective LED
// at profile zero. Firefly V2 explicitly rejects the getter.
fn effect_selector(pid: u16) -> Option<[u8; 2]> {
    match pid {
        KEYBOARD => Some([STORE, 5]),
        SEIREN => Some([STORE, 0]),
        GOLIATHUS => Some([0, 4]),
        BASE_STATION => Some([0, 5]),
        _ => None,
    }
}

fn read_effect_reply(pid: u16, reply: &[u8], reading: &mut Reading) {
    if reply.len() < 14 || reply[5] < 6 || effect_selector(pid) != Some([reply[8], reply[9]]) {
        return;
    }
    reading.light = decode_effect(reply);
    if pid == KEYBOARD && reply[5] >= 9 && reply.len() >= 17 && reply[10] == 5 && reply[13] == 1 {
        reading.light = Some((Effect::Reactive, [reply[14], reply[15], reply[16]]));
    }
    // Zero is the Seiren's placeholder for timing. It echoes the mode only.
    reading.wave_delay =
        (pid != SEIREN && matches!(reading.light, Some((Effect::Wave, _))) && reply[12] != 0)
            .then_some(reply[12]);
}

fn decode_effect(reply: &[u8]) -> Option<(Effect, [u8; 3])> {
    let args = reply.get(8..8 + usize::from(*reply.get(5)?))?;
    Some(match args {
        [_, _, 0, ..] => (Effect::Off, [0; 3]),
        [_, _, 1, _, _, 1, r, g, b, ..] => (Effect::Static, [*r, *g, *b]),
        [_, _, 2, 1, _, 1, r, g, b, ..] => (Effect::Breathing, [*r, *g, *b]),
        [_, _, 3, ..] => (Effect::Spectrum, [0; 3]),
        [_, _, 4, _, _, _, ..] => (Effect::Wave, [0; 3]),
        _ => return None, // Includes streamed frames, two-color effects and reactive modes.
    })
}

fn read_brightness_reply(reply: &[u8], zone: u8) -> Result<u8, String> {
    if reply.len() < 11 || reply[5] < 3 || reply[8..10] != [STORE, zone] {
        return Err("The device returned an incomplete or mismatched brightness reply".into());
    }
    Ok(reply[10])
}

pub fn apply(device: &Device, change: &Change) -> Result<(), String> {
    if change.streamed(device) {
        return Err("This effect requires Emerald’s lighting stream.".into());
    }
    if let Change::RainbowWave(speed) = change
        && (!device.effects.contains(&Effect::Wave)
            || !(crate::model::WAVE_MIN..=100).contains(speed))
    {
        return Err("Unsupported Rainbow Wave speed".into());
    }
    let group = attached_device(device)?;
    if matches!(change, Change::Audio(_) | Change::Mic(_)) {
        if !device.seiren() || group.pid != SEIREN {
            return Err("This setting requires a Seiren V3 Chroma".into());
        }
        // Reject a stale selection, replacement device or second connected Seiren.
        let inventory = physical_devices()?;
        let mut mics = inventory.iter().filter(|(_, d)| d.pid == SEIREN);
        let (key, current) = mics.next().ok_or("The Seiren is disconnected")?;
        if mics.next().is_some() || device.key != format!("{key}|{SEIREN:04x}|") {
            return Err("Connect only the selected Seiren and wait for it to appear".into());
        }
        if let Change::Audio(setting) = change {
            return audio::apply(*setting);
        }
        if let Change::Mic(setting) = change {
            let endpoint = lighting_endpoint(SEIREN, &current.endpoints)
                .ok_or("Seiren control interface unavailable")?;
            return seiren::apply(&HidHandle::open(endpoint)?, *setting);
        }
    }
    if matches!(group.pid, DOCK | BASILISK_WIRED | BASILISK_WIRELESS) {
        return mouse::apply(device, &group.endpoints, change);
    }
    if let Some(lighting) = Lighting::for_pid(group.pid) {
        return apply_light(group.pid, &lighting, &group.endpoints, change);
    }
    if direct::device(group.pid, &group.endpoints).is_some() {
        return direct::apply(group.pid, &group.endpoints, change);
    }
    Err("Controls are unavailable for this device".into())
}

fn attached_device(device: &Device) -> Result<Arc<PhysicalDevice>, String> {
    if device.waiting {
        return Err("Wake the mouse before changing settings.".into());
    }
    let routes = ATTACHED
        .lock()
        .map_err(|_| "Device inventory is unavailable")?;
    routes
        .get(&device.key)
        .filter(|route| (route.pid, route.kind) == (device.pid, device.kind))
        .map(|route| Arc::clone(&route.physical))
        .ok_or_else(|| "Device disconnected. Check its connection.".into())
}

fn lighting_endpoint(pid: u16, endpoints: &[HidEndpoint]) -> Option<&HidEndpoint> {
    let routes = lighting_catalog::routes(pid);
    if !routes.is_empty() {
        let mut candidates = endpoints.iter().filter(|ep| {
            ep.pid == pid
                && ep.feature_len == 91
                && ep
                    .interface
                    .is_some_and(|i| routes.contains(&(i, ep.usage_page, ep.usage)))
        });
        if let Some(endpoint) = candidates.next() {
            return candidates.next().is_none().then_some(endpoint);
        }
        // Keep the established V3 Pro interface-2 fallback for older Windows descriptors.
        if matches!(pid, 0x025A | 0x025C) {
            let mut legacy = endpoints
                .iter()
                .filter(|ep| ep.pid == pid && ep.feature_len == 91 && ep.interface == Some(2));
            let ep = legacy.next()?;
            return legacy.next().is_none().then_some(ep);
        }
        return None;
    }
    if matches!(pid, 0x02ba | 0x02cf | 0x02e3 | 0x02ea) {
        // No fixed Windows interface index for these firmware variants.
        // Require one unambiguous extended report on a known usage pair.
        let mut candidates = endpoints.iter().filter(|ep| {
            ep.pid == pid
                && ep.feature_len == 91
                && ep.interface.is_some()
                && matches!((ep.usage_page, ep.usage), (1, 2) | (12, 1))
        });
        let ep = candidates.next()?;
        return candidates.next().is_none().then_some(ep);
    }
    if pid == SEIREN {
        let mut matches = endpoints.iter().filter(|ep| {
            ep.pid == SEIREN
                && ep.interface == Some(3)
                && ep.usage_page == 0xFF53
                && ep.usage == 4
                && ep.feature_len == 64
        });
        let endpoint = matches.next()?;
        matches.next().is_none().then_some(endpoint)
    } else {
        endpoints
            .iter()
            .find(|ep| ep.pid == pid && ep.feature_len == 91 && ep.usage_page == 1 && ep.usage == 2)
    }
}

fn apply_light(
    pid: u16,
    lighting: &Lighting,
    endpoints: &[HidEndpoint],
    change: &Change,
) -> Result<(), String> {
    let endpoint = lighting_endpoint(pid, endpoints).ok_or("Lighting interface unavailable")?;
    let handle = HidHandle::open(endpoint)?;
    lighting.verify_interface(&handle)?;
    if let Change::Keys(colors) = change
        && pid == KEYBOARD
    {
        return handle.exchange_razer_sequence(0, &keyboard_packets(colors, lighting)?);
    }
    // Choose the transport by device for every single-command edit, including Wave speed.
    let payload = match change {
        Change::Light(Effect::Reactive, rgb) if pid == KEYBOARD => {
            lighting.effect(Effect::Reactive, *rgb)
        }
        _ => lighting.change_payload(change)?,
    };
    if pid == SEIREN {
        handle.exchange_seiren(payload)?;
    } else {
        handle.exchange_razer(0, payload)?;
    }
    Ok(())
}

fn keyboard_packets(colors: &[[u8; 3]], lighting: &Lighting) -> Result<Vec<[u8; 90]>, String> {
    if colors.len() != KEYBOARD_ROWS * KEYBOARD_COLS {
        return Err("The keyboard matrix requires 132 RGB colors".into());
    }
    let mut packets = Vec::with_capacity(KEYBOARD_ROWS + 1);
    for (row, colors) in colors.as_chunks::<KEYBOARD_COLS>().0.iter().enumerate() {
        let mut args = [0; 5 + KEYBOARD_COLS * 3];
        args[2] = row as u8;
        args[4] = KEYBOARD_COLS as u8 - 1;
        args[5..].copy_from_slice(colors.as_flattened());
        packets.push(lighting.payload(0x03, &args));
    }
    let mut custom = [0; 12];
    custom[2] = 8;
    packets.push(lighting.payload(MATRIX_EFFECT, &custom));
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_inventory_preserves_two_units_without_duplicate_hid_entries() {
        let mut map = BTreeMap::new();
        let unit = (
            r"usb\vid_1532&pid_0a4c\one".to_owned(),
            0x0a4c,
            "Razer Wolverine V3 Pro".into(),
        );
        add_usb_controllers(
            &mut map,
            vec![
                unit.clone(),
                unit,
                (
                    r"usb\vid_1532&pid_0a4c\two".into(),
                    0x0a4c,
                    "Razer Wolverine V3 Pro".into(),
                ),
            ],
        );
        assert_eq!(map.len(), 2);
        assert!(map.values().all(|d| d.endpoints.is_empty()));
    }

    #[test]
    fn v4_usb_name_is_preserved_with_or_without_a_generic_hid_interface() {
        let key = r"usb\vid_1532&pid_ffff\one".to_owned();
        let name = "Razer Wolverine V4 Tournament Edition";
        for hid in [false, true] {
            let mut map = BTreeMap::new();
            if hid {
                map.insert(
                    key.clone(),
                    PhysicalDevice {
                        pid: 0xffff,
                        name: Some("Controller".into()),
                        endpoints: vec![],
                    },
                );
            }
            add_usb_controllers(&mut map, vec![(key.clone(), 0xffff, name.into())]);
            assert_eq!(map.len(), 1);
            assert_eq!(map[&key].name.as_deref(), Some(name));
            assert!(Lighting::for_pid(map[&key].pid).is_none());
        }
    }

    #[test]
    fn published_compatibility_matches_available_controls() {
        let mut catalog: BTreeMap<_, _> = (0..=u16::MAX)
            .filter_map(|pid| catalog::lookup(pid).map(|entry| (pid, entry)))
            .collect();
        let mut counts = [0; 5];
        for row in include_str!("../../docs/lighting-compatibility.md")
            .lines()
            .filter_map(|line| line.strip_prefix("| 0x"))
        {
            let mut cells = row.split(" | ");
            let pid = u16::from_str_radix(cells.next().unwrap(), 16).unwrap();
            let entry = catalog
                .remove(&pid)
                .expect("unknown or duplicate product ID");
            assert_eq!(cells.next(), Some(entry.name));
            let controls = cells.nth(1).unwrap();
            let (expected, category) = match pid {
                _ if wolverine::pc_mode(pid) => ("Controller (experimental)", 3),
                _ if keyboard_product(pid) && Lighting::for_pid(pid).is_some() => {
                    ("Keys + lighting", 0)
                }
                _ if keyboard_product(pid) => ("Keys", 4),
                0x00a4 => ("Dock + lighting", 0),
                0x00aa | 0x00ab => ("Mouse + lighting", 0),
                _ if Lighting::for_pid(pid).is_some() => ("Lighting", 0),
                _ if direct::device(pid, &[]).is_some() => ("DPI, polling, sleep", 1),
                _ => ("Preview only", 2),
            };
            assert_eq!(controls, expected, "{pid:04X} {}", entry.name);
            counts[category] += 1;
        }
        assert!(
            catalog.is_empty(),
            "missing product IDs in the compatibility table"
        );
        assert_eq!(
            counts,
            [79, 7, 133, 11, 72],
            "update published coverage counts"
        );
    }

    #[test]
    fn all_keyboard_products_expose_software_controls_independently_of_lighting() {
        let mut count = 0;
        for pid in 0..=u16::MAX {
            let Some(d) = preview_device(pid) else {
                continue;
            };
            let keyboard = d.kind == Kind::Keyboard;
            assert_eq!(d.software_keyboard(), keyboard, "{}", d.name);
            assert_eq!(
                crate::service::valid(&d, &Change::Keyboard(Default::default())),
                keyboard
            );
            count += usize::from(keyboard);
            assert_eq!(
                crate::service::valid(&d, &Change::Keys(vec![[0; 3]; 132])),
                pid == KEYBOARD
            );
        }
        assert_eq!(count, 125);
    }

    #[test]
    fn keyboard_reactive_reads_back_exact_color() {
        let l = Lighting::for_pid(KEYBOARD).unwrap();
        let p = l.effect(Effect::Reactive, [12, 34, 56]);
        assert_eq!(&p[8..17], &[STORE, 5, 5, 0, 2, 1, 12, 34, 56]);
        let mut r = Reading::default();
        read_effect_reply(KEYBOARD, &p, &mut r);
        assert_eq!(r.light, Some((Effect::Reactive, [12, 34, 56])));
    }

    #[test]
    fn matrix_getter_checks_each_devices_effective_zone() {
        for (pid, store, led, wave, delay) in [
            (SEIREN, 1, 0, true, 0),
            (KEYBOARD, 1, 5, true, 53),
            (BASE_STATION, 0, 5, true, 53),
            (GOLIATHUS, 0, 4, false, 0),
        ] {
            let mode = if wave { 4 } else { 3 };
            let mut reply = [2, 0, 0, 0, 0, 6, 15, 0x82, store, led, mode, 1, delay, 0];
            let mut r = Reading::default();
            read_effect_reply(pid, &reply, &mut r);
            assert_eq!(
                r.light.unwrap().0,
                if wave { Effect::Wave } else { Effect::Spectrum }
            );
            assert_eq!(r.wave_delay, (delay != 0).then_some(delay));
            reply[9] ^= 1;
            let mut r = Reading {
                brightness: Some(99),
                ..Reading::default()
            };
            read_effect_reply(pid, &reply, &mut r);
            assert_eq!(r.light, None);
            assert_eq!(r.brightness, Some(99));
        }
        assert_eq!(effect_selector(FIREFLY), None);
    }

    #[test]
    fn unrelated_models_and_duplicate_serials_keep_their_own_routes() {
        let make = |pid| PhysicalDevice {
            pid,
            endpoints: vec![],
            name: None,
        };
        let mut devices = BTreeMap::from([
            ("viper cable".into(), make(0x00C0)),
            ("viper receiver".into(), make(0x00C1)),
            ("second receiver".into(), make(0x00C1)),
            ("deathadder cable".into(), make(0x00B6)),
            ("widow receiver".into(), make(V3_PRO_RECEIVER)),
        ]);
        merge_connection_routes(&mut devices, |_| Some([1; 22]));
        assert_eq!(devices.len(), 5);
        devices.remove("second receiver");
        merge_connection_routes(&mut devices, |_| Some([1; 22]));
        assert_eq!(devices.len(), 3);
        assert!(!devices.contains_key("viper receiver"));
        assert!(devices.contains_key("widow receiver"));
    }

    #[test]
    fn original_dock_has_single_zone_effects_and_no_firmware_wave() {
        let l = Lighting::for_pid(MOUSE_DOCK).unwrap();
        let mut ep = HidEndpoint {
            pid: MOUSE_DOCK,
            interface: Some(0),
            usage_page: 1,
            usage: 2,
            feature_len: 91,
            path: String::new(),
        };
        let d = l.device(MOUSE_DOCK, std::slice::from_ref(&ep));
        assert_eq!(
            d.effects,
            [
                Effect::Static,
                Effect::Spectrum,
                Effect::Breathing,
                Effect::Off
            ]
        );
        assert!(d.brightness && wave::single_zone(&d));
        assert!(!d.wave_speed());
        let p = l.change_payload(&Change::Brightness(145)).unwrap();
        assert_eq!(p[1], 0x3f);
        assert_eq!(&p[6..11], &[15, 4, 1, 0, 145]);
        assert!(l.change_payload(&Change::RainbowWave(75)).is_err());
        ep.interface = Some(3);
        assert!(!l.device(MOUSE_DOCK, &[ep]).brightness);
    }

    #[test]
    fn dock_v2_lighting_uses_only_the_control_collection() {
        let light = Lighting::for_pid(DOCK_V2).unwrap();
        let mut ep = HidEndpoint {
            pid: DOCK_V2,
            interface: Some(3),
            feature_len: 91,
            usage_page: 12,
            usage: 1,
            path: String::new(),
        };
        let device = light.device(DOCK_V2, std::slice::from_ref(&ep));
        assert!(device.brightness && device.wave_speed());
        assert!(!power_supported(&device));
        assert!(wave::supported(&device));
        assert_eq!(device.led_count(), 8);
        for effect in [
            Effect::Static,
            Effect::Breathing,
            Effect::Spectrum,
            Effect::Wave,
            Effect::Off,
        ] {
            let op = Change::Light(effect, [1, 2, 3]);
            assert!(crate::service::valid(&device, &op));
            let report = light.change_payload(&op).unwrap();
            assert_eq!(report[1], 0xff);
            assert_eq!(&report[6..10], &[15, 2, 1, 0]);
        }
        let (zone, query) = light.brightness_query();
        assert_eq!(&query[6..11], &[15, 0x84, 1, 15, 0]);
        assert!(read_brightness_reply(&query, zone).is_ok());
        assert!(read_brightness_reply(&query, 0).is_err());
        assert_eq!(
            &light.change_payload(&Change::Brightness(120)).unwrap()[6..11],
            &[15, 4, 1, 0, 120]
        );
        assert_eq!(&light.wave_payload(40)[8..14], &[1, 0, 4, 2, 40, 0]);
        assert!(lighting_endpoint(DOCK_V2, &[ep.clone(), ep.clone()]).is_none());
        ep.feature_len = 64;
        assert!(lighting_endpoint(DOCK_V2, std::slice::from_ref(&ep)).is_none());
        ep.feature_len = 91;
        ep.interface = Some(2);
        assert!(light.device(DOCK_V2, &[ep]).effects.is_empty());
    }

    #[test]
    fn newer_keyboard_routes_reject_ambiguous_or_unrelated_collections() {
        for pid in [0x02ba, 0x02cf, 0x02e3, 0x02ea] {
            let ep = HidEndpoint {
                pid,
                interface: Some(3),
                usage_page: 12,
                usage: 1,
                feature_len: 91,
                path: String::new(),
            };
            assert!(lighting_endpoint(pid, std::slice::from_ref(&ep)).is_some());
            let mut other = ep.clone();
            other.interface = Some(2);
            other.usage_page = 1;
            other.usage = 2;
            assert!(lighting_endpoint(pid, &[ep, other.clone()]).is_none());
            other.usage = 6;
            assert!(lighting_endpoint(pid, &[other]).is_none());
        }
        let light = Lighting::for_pid(0x02e3).unwrap();
        assert_eq!(light.effect(Effect::Static, [1, 2, 3])[1], 0x3f);
        assert_eq!(light.effect(Effect::Off, [0; 3])[1], 0x1f);
    }

    #[test]
    fn keyboard_studio_requires_a_matching_lighting_collection() {
        for pid in 0..=u16::MAX {
            let Some(light) = Lighting::for_pid(pid).filter(|l| l.kind == Kind::Keyboard) else {
                continue;
            };
            let routes = lighting_catalog::routes(pid);
            let routes = if routes.is_empty() {
                &[(2, 1, 2)][..]
            } else {
                routes
            };
            for &(interface, usage_page, usage) in routes {
                let mut ep = HidEndpoint {
                    pid,
                    interface: Some(interface),
                    usage_page,
                    usage,
                    feature_len: 91,
                    path: String::new(),
                };
                let mut d = light.device(pid, std::slice::from_ref(&ep));
                wave::add_effects(&mut d);
                assert!(!d.effects.is_empty(), "{pid:04x}");
                assert_eq!(d.led_count() > 0, keyboard_matrix(pid), "{pid:04x}");
                ep.feature_len = 64;
                let mut missing = light.device(pid, &[ep]);
                wave::add_effects(&mut missing);
                assert!(
                    missing.effects.is_empty() && missing.led_count() == 0,
                    "{pid:04x}"
                );
            }
        }
    }

    #[test]
    fn v4_pro_exposes_basic_lighting_on_both_firmware_interfaces() {
        let light = Lighting::for_pid(V4_PRO).unwrap();
        let mut ep = HidEndpoint {
            pid: V4_PRO,
            interface: Some(3),
            usage_page: 1,
            usage: 0,
            feature_len: 91,
            path: String::new(),
        };
        for (page, usage) in [(1, 0), (12, 1)] {
            ep.usage_page = page;
            ep.usage = usage;
            let device = light.device(V4_PRO, std::slice::from_ref(&ep));
            assert!(device.brightness && device.effects.contains(&Effect::Static));
            assert_eq!(
                light
                    .change_payload(&Change::Light(Effect::Static, [1, 2, 3]))
                    .unwrap()[14..17],
                [1, 2, 3]
            );
        }
        assert!(lighting_endpoint(V4_PRO, &[ep.clone(), ep.clone()]).is_none());
        ep.feature_len = 64;
        assert!(lighting_endpoint(V4_PRO, std::slice::from_ref(&ep)).is_none());
        ep.feature_len = 91;
        ep.interface = Some(2);
        assert!(lighting_endpoint(V4_PRO, &[ep]).is_none());
    }

    #[test]
    fn v3_pro_inventory_and_lighting() {
        for (pid, tx, link) in [
            (V3_PRO_WIRED, 0x3F, "USB"),
            (V3_PRO_RECEIVER, 0x9F, "Wireless"),
        ] {
            let light = Lighting::for_pid(pid).unwrap();
            let endpoint = HidEndpoint {
                pid,
                interface: Some(2),
                feature_len: 91,
                usage_page: 0xff00,
                usage: 1,
                path: String::new(),
            };
            let device = light.device(pid, &[endpoint]);
            assert_eq!(device.kind, Kind::Keyboard);
            assert_eq!(device.connection, link);
            assert!(device.brightness && device.effects.contains(&Effect::Wave));
            assert_eq!(light.effect(Effect::Spectrum, [0; 3])[1], tx);
        }
        for (receiver_id, count) in [(Some([1; 22]), 1), (Some([2; 22]), 2), (None, 2)] {
            let mut devices = BTreeMap::from_iter(
                [("wired", V3_PRO_WIRED), ("receiver", V3_PRO_RECEIVER)].map(|(key, pid)| {
                    (
                        key.to_owned(),
                        PhysicalDevice {
                            pid,
                            name: None,
                            endpoints: vec![],
                        },
                    )
                }),
            );
            merge_connection_routes(&mut devices, |d| {
                if d.pid == V3_PRO_WIRED {
                    Some([1; 22])
                } else {
                    receiver_id
                }
            });
            assert_eq!(devices.len(), count);
            assert!(devices.contains_key("wired"));
        }
    }

    #[test]
    #[ignore = "Opt-in only: leaves the Seiren V3 Chroma on Rainbow Wave"]
    fn seiren_wave() {
        assert_eq!(std::env::var("EMERALD_SEIREN_WAVE").as_deref(), Ok("1"));
        let devices: Vec<_> = discover()
            .unwrap()
            .into_iter()
            .filter(|d| d.pid == SEIREN)
            .collect();
        assert_eq!(devices.len(), 1);
        let d = &devices[0];
        let before = read(d);
        assert!(before.light.is_some() && before.brightness.is_some());
        let op = Change::Light(Effect::Wave, [0; 3]);
        if crate::service::matches_value(&before, &op) != Some(true) {
            let result = apply(d, &op);
            eprintln!("Seiren Wave acknowledgement {result:?}");
            result.unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        let after = read(d);
        eprintln!(
            "Seiren mode {:?} → {:?}, brightness {:?}",
            before.light, after.light, after.brightness
        );
        assert_eq!(crate::service::matches_value(&after, &op), Some(true));
        assert_eq!(after.brightness, before.brightness);
    }

    #[test]
    #[ignore = "Opt-in only: leaves the Firefly V2 at half Wave speed"]
    fn firefly_half_speed() {
        assert_eq!(std::env::var("EMERALD_KEEP_HALF_WAVE").as_deref(), Ok("1"));
        let list: Vec<_> = discover()
            .unwrap()
            .into_iter()
            .filter(|d| d.pid == FIREFLY)
            .collect();
        assert_eq!(list.len(), 1);
        let d = &list[0];
        let query = || {
            let group = attached_device(d).unwrap();
            let handle =
                HidHandle::open(lighting_endpoint(FIREFLY, &group.endpoints).unwrap()).unwrap();
            let mut args = [0; 12];
            args[0] = STORE;
            let req = Lighting::for_pid(FIREFLY).unwrap().payload(0x82, &args);
            handle.exchange_razer(0, req).map(|r| r[8..14].to_vec())
        };
        eprintln!("Before: {:?}", query());
        let result = apply(d, &Change::RainbowWave(50));
        eprintln!("Firefly V2 acknowledgement: {result:?}");
        std::thread::sleep(std::time::Duration::from_millis(250));
        eprintln!("After: {:?}", query());
        result.unwrap();
    }

    #[test]
    fn lighting_packet_matches_wire_format() {
        let keyboard = Lighting::for_pid(KEYBOARD).unwrap();
        let packet = keyboard.effect(Effect::Static, [255, 64, 32]);
        assert_eq!(
            &packet[..17],
            &[0, 0x1F, 0, 0, 0, 9, 0x0F, 2, 1, 5, 1, 0, 0, 1, 255, 64, 32]
        );
        assert_eq!(packet[88], 0x9F);
    }

    #[test]
    fn brightness_rejects_the_wrong_zone_storage_or_payload_length() {
        let seiren_reply = [2, 0x52, 0, 0, 0, 3, 0x0F, 0x84, STORE, 0, 255];
        assert_eq!(read_brightness_reply(&seiren_reply, 0), Ok(255));
        assert!(read_brightness_reply(&seiren_reply, 5).is_err());
        assert!(read_brightness_reply(&seiren_reply[..10], 0).is_err());
        let mut invalid = seiren_reply;
        invalid[5] = 2;
        assert!(read_brightness_reply(&invalid, 0).is_err());
        invalid = seiren_reply;
        invalid[8] = 0;
        assert!(read_brightness_reply(&invalid, 0).is_err());
    }

    #[test]
    fn keyboard_rows_preserve_color_order_and_finish_in_custom_mode() {
        let keyboard = Lighting::for_pid(KEYBOARD).unwrap();
        let colors: Vec<[u8; 3]> = (0..132).map(|index| [index, 0, 255 - index]).collect();
        let packets = keyboard_packets(&colors, &keyboard).unwrap();
        assert_eq!(packets.len(), 7);
        for (row, report) in packets[..6].iter().enumerate() {
            assert_eq!(&report[5..13], &[71, 0x0F, 3, 0, 0, row as u8, 0, 21]);
            assert_eq!(&report[13..16], &colors[row * 22]);
            assert_eq!(&report[76..79], &colors[row * 22 + 21]);
        }
        assert_eq!(&packets[6][5..11], &[12, 0x0F, 2, 0, 0, 8]);
        assert!(keyboard_packets(&colors[..131], &keyboard).is_err());
    }
}

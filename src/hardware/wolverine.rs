//! Wolverine V3 Pro for Xbox in PC mode. Only the vendor feature collection,
//! never the XInput data stream. See docs/wolverine.md for packet provenance.
use super::{Device, HidEndpoint, HidHandle, attached_device, razer_payload};

#[cfg(test)]
mod tests;

pub const PID: u16 = 0x0a4c;
pub const TARGETS: &[(u8, &str)] = &[
    (0x20, "A"),
    (0x21, "B"),
    (0x22, "X"),
    (0x23, "Y"),
    (0x2c, "D-pad up"),
    (0x2d, "D-pad down"),
    (0x2e, "D-pad left"),
    (0x2f, "D-pad right"),
    (0x26, "Left bumper"),
    (0x27, "Right bumper"),
    (0x24, "Left trigger"),
    (0x25, "Right trigger"),
    (0x28, "Left stick click"),
    (0x29, "Right stick click"),
    (0x34, "Menu"),
    (0x35, "View"),
];
pub const EFFECTS: &[(u8, &str)] = &[
    (13, "Solid color"),
    (3, "Spectrum cycle"),
    (8, "Breathing"),
    (4, "Rainbow Wave"),
    (11, "Reactive"),
    (2, "Lights off"),
];
pub const PALETTE: [[u8; 3]; 8] = [
    [0, 255, 0],
    [0, 255, 255],
    [0, 0, 255],
    [128, 0, 128],
    [255, 0, 0],
    [255, 165, 0],
    [255, 255, 0],
    [255; 3],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Default,
    Disabled,
    Pad(u8),
    Key(u8, u8),
    Other([u8; 7]),
}
impl Binding {
    pub fn label(self) -> String {
        match self {
            Self::Default => "Default".into(),
            Self::Disabled => "Disabled".into(),
            Self::Pad(code) => TARGETS
                .iter()
                .find(|t| t.0 == code)
                .map_or_else(|| "Custom".into(), |t| t.1.into()),
            Self::Key(m, k) => super::mouse_bindings::chord(m, k),
            Self::Other(_) => "Custom".into(),
        }
    }
    fn decode(b: [u8; 7]) -> Self {
        match b {
            [0, 0, 0, 0, 0, 0, 0] => Self::Disabled,
            [16, 5, 0, 0, 0, 0, 0] => Self::Default,
            [16, 1, k, 0, 0, 0, 0] => Self::Pad(k),
            [2, 2, m, k, 0, 0, 0] => Self::Key(m, k),
            _ => Self::Other(b),
        }
    }
    fn bytes(self) -> Result<[u8; 7], String> {
        match self {
            Self::Default => Ok([16, 5, 0, 0, 0, 0, 0]),
            Self::Disabled => Ok([0; 7]),
            Self::Pad(code) if TARGETS.iter().any(|t| t.0 == code) => Ok([16, 1, code, 0, 0, 0, 0]),
            Self::Key(m, k @ (4..=100 | 103..=115 | 224..=231)) => Ok([2, 2, m, k, 0, 0, 0]),
            _ => Err("Choose a supported assignment.".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Led {
    pub mode: u8,
    pub color: [u8; 3],
}
impl Led {
    pub fn name(self) -> &'static str {
        EFFECTS
            .iter()
            .find(|e| e.0 == self.mode)
            .map_or("Custom", |e| e.1)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub sticks: [Option<u8>; 2],
    pub ranges: [Option<[u8; 2]>; 2],
    pub interval: Option<u8>,
    pub interval_scope: u8,
    pub four_way: Option<bool>,
    pub buttons: [Option<Binding>; 6],
    pub led: Option<Led>,
    pub brightness: Option<u8>,
    pub vibration: Option<u8>,
}
#[derive(Clone, Debug)]
pub struct Profile {
    pub slot: u8,
    pub battery: Option<u8>,
    pub names: [String; 4],
    pub values: Settings,
}

pub fn default_names() -> [String; 4] {
    std::array::from_fn(|i| format!("Profile {}", i + 1))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Load,
    Switch(u8, u8),
    Apply {
        slot: u8,
        before: Settings,
        after: Settings,
    },
    Pulse(u8),
    Measure(u8),
}
pub enum Response {
    Loaded(Profile),
    Pulse,
    Sample([Option<u8>; 4]),
}

trait Channel {
    fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String>;
}
struct Connection {
    hid: HidHandle,
    seq: u8,
}
impl Channel for Connection {
    fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String> {
        self.seq = self.seq % 30 + 1;
        let packet = razer_payload(self.seq, class, id, args);
        let reply = self.hid.exchange_razer(4, packet)?;
        Ok(reply[8..8 + reply[5] as usize].to_vec())
    }
}

fn endpoint(endpoints: &[HidEndpoint]) -> Result<&HidEndpoint, String> {
    let mut candidates = endpoints.iter().filter(|e| {
        e.pid == PID && e.interface == Some(1) && e.feature_len == 91 && e.usage_page == 0xff00
    });
    match (candidates.next(), candidates.next()) {
        (Some(ep), None) => Ok(ep),
        (Some(_), Some(_)) => Err(
            "Multiple controller interfaces matched. Reconnect just one controller in PC mode."
                .into(),
        ),
        _ => {
            // A tester can share these capabilities without sharing any instance IDs.
            let summary = endpoints
                .iter()
                .filter(|e| e.pid == PID && e.feature_len > 0)
                .take(4)
                .map(|e| {
                    format!(
                        "{} / {:04X} / {} bytes",
                        e.interface.map_or_else(|| "?".into(), |v| v.to_string()),
                        e.usage_page,
                        e.feature_len
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let detail = if summary.is_empty() {
                "Windows reported no configuration interface.".into()
            } else {
                format!("Interface / page / size — {summary}.")
            };
            Err(format!(
                "Connect the Wolverine V3 Pro over USB in PC mode. {detail}"
            ))
        }
    }
}

pub fn run(device: &Device, req: Request, channels: u8) -> Result<Response, String> {
    if device.pid != PID {
        return Err("This controller connection is preview only.".into());
    }
    let route = attached_device(device)?;
    let ep = endpoint(&route.endpoints)?;
    if let Request::Pulse(intensity) = req {
        if super::ATTACHED
            .lock()
            .map_err(|_| "Device inventory unavailable")?
            .values()
            .filter(|d| d.pid == PID)
            .count()
            != 1
        {
            return Err("Connect just one Wolverine V3 Pro to test vibration.".into());
        }
        pulse(intensity)?;
        return Ok(Response::Pulse);
    }
    let mut io = Connection {
        hid: HidHandle::open(ep)?,
        seq: 0,
    };
    execute(&mut io, req, channels)
}

fn active(io: &mut impl Channel) -> Result<u8, String> {
    match io.command(5, 0x84, &[0])?.as_slice() {
        [n @ 1..=4, ..] => Ok(*n),
        _ => Err("The controller did not identify a valid profile.".into()),
    }
}
fn names(io: &mut impl Channel) -> [String; 4] {
    let mut names = default_names();
    for (i, name) in names.iter_mut().enumerate() {
        let mut query = [0; 69];
        query[0] = i as u8 + 1;
        if let Ok(reply) = io.command(5, 0x88, &query)
            && let [slot, _, _, _, size, data @ ..] = reply.as_slice()
            && *slot == query[0]
            && *size % 2 == 0
            && let Some(bytes) = data.get(..*size as usize)
        {
            let raw: Vec<_> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            let text = String::from_utf16_lossy(&raw);
            let text = text.trim_matches(|c: char| c.is_control() || c.is_whitespace());
            if !text.is_empty() && !text.chars().any(char::is_control) {
                *name = text.into();
            }
        }
    }
    names
}

fn channel_level(io: &mut impl Channel, slot: u8, index: u8) -> Option<u8> {
    match io.command(12, 0x86, &[slot, index, 0]).ok()?.as_slice() {
        [p, i, v @ 0..=100] if *p == slot && *i == index => Some(*v),
        _ => None,
    }
}
// Only use the channels whose responses followed the user's two reference
// levels. The public packet notes do not establish the function of 0C/06.
pub fn linked_channels(low: [Option<u8>; 4], high: [Option<u8>; 4]) -> Result<u8, String> {
    let mut mask = 0;
    for i in 0..4 {
        match (low[i], high[i]) {
            (Some(0), Some(100)) => mask |= 1 << i,
            (a, b) if a == b => (),
            _ => {
                return Err(
                    "The reference values did not match. Leave other controls unchanged.".into(),
                );
            }
        }
    }
    if mask == 0 {
        return Err("No vibration levels could be verified on this firmware.".into());
    }
    Ok(mask)
}
fn read(io: &mut impl Channel, slot: u8, channels: u8) -> Settings {
    let mut values = Settings::default();
    for i in 1..=2 {
        if let Ok(v) = io.command(12, 0x82, &[slot, i, 0])
            && matches!(v.as_slice(),[p,s,0..=100] if *p==slot && *s==i)
        {
            values.sticks[(i - 1) as usize] = Some(v[2]);
        }
        // Only expose travel limits when the controller confirms analog mode.
        if let Ok(mode) = io.command(12, 0x92, &[slot, i, 0])
            && mode == [slot, i, 0]
            && let Ok(range) = io.command(12, 0x93, &[slot, i, 0, 0])
            && let [p, t, min, max] = range.as_slice()
            && *p == slot
            && *t == i
            && min < max
            && *max <= 100
        {
            values.ranges[(i - 1) as usize] = Some([*min, *max]);
        }
    }
    // Prefer the documented global rate. Fall back to the per-slot query
    // used by the PC utility only when the global read is unavailable.
    for scope in [0, slot] {
        if let Ok(v) = io.command(0, 0x8e, &[scope, 0])
            && matches!(v.as_slice(), [p, 1 | 4] if *p==scope)
        {
            values.interval = Some(v[1]);
            values.interval_scope = scope;
            break;
        }
    }
    if let Ok(v) = io.command(12, 0x97, &[slot, 0])
        && matches!(v.as_slice(),[p,0|1] if *p==slot)
    {
        values.four_way = Some(v[1] == 1);
    }
    for (i, button) in values.buttons.iter_mut().enumerate() {
        let mut query = [0; 10];
        query[0] = slot;
        query[1] = 0x10 + i as u8;
        if let Ok(v) = io.command(2, 0x8c, &query)
            && v.len() == 10
            && v[..3] == query[..3]
        {
            *button = Some(Binding::decode(v[3..].try_into().unwrap()));
        }
    }
    if let Ok(v) = io.command(15, 0x84, &[slot, 5, 0])
        && matches!(v.as_slice(),[p,0|5,_] if *p==slot)
    {
        values.brightness = Some(v[2]);
    }
    if let Ok(v) = io.command(15, 0x82, &[slot, 0, 13, 0, 1])
        && let [p, 0 | 5, mode, index, _, count, bytes @ ..] = v.as_slice()
        && *p == slot
        && (*count == 0 || bytes.len() >= usize::from(*count) * 3)
    {
        let color = if *count == 0 && *mode == 13 {
            PALETTE.get(*index as usize).copied()
        } else if *count == 0 {
            Some(PALETTE[0])
        } else {
            Some([bytes[0], bytes[1], bytes[2]])
        };
        // Slot eight can be an empty custom palette entry. Do not invent a
        // color or verify a solid-color write against that response.
        values.led = color.map(|color| Led { mode: *mode, color });
    }
    if channels != 0 {
        let mut levels = (0..4)
            .filter(|i| channels & (1 << i) != 0)
            .map(|i| channel_level(io, slot, 5 + i));
        if let Some(Some(level)) = levels.next()
            && levels.all(|v| v == Some(level))
        {
            values.vibration = Some(level);
        }
    }
    values
}
#[derive(Debug, PartialEq)]
struct Write(u8, u8, Vec<u8>);

fn plan(slot: u8, old: Settings, new: Settings, channels: u8) -> Result<Vec<Write>, String> {
    let mut batch = Vec::new();
    if !(1..=4).contains(&slot) {
        return Err("Invalid profile".into());
    }
    fn changed<T: Copy + Eq>(a: Option<T>, b: Option<T>) -> Result<Option<T>, String> {
        if a == b {
            Ok(None)
        } else if a.is_some() && b.is_some() {
            Ok(b)
        } else {
            Err("A setting is unavailable. Reload the controller.".into())
        }
    }
    for i in 0..6 {
        if let Some(button) = changed(old.buttons[i], new.buttons[i])? {
            let mut args = vec![slot, 16 + i as u8, 0];
            args.extend(button.bytes()?);
            batch.push(Write(2, 12, args));
        }
    }
    for i in 0..2 {
        if let Some(v) = changed(old.sticks[i], new.sticks[i])? {
            if v > 100 {
                return Err("Invalid stick level.".into());
            }
            batch.push(Write(12, 2, vec![slot, 1 + i as u8, v]));
        }
        if let Some([low, high]) = changed(old.ranges[i], new.ranges[i])? {
            if low >= high || high > 100 {
                return Err("Trigger travel must start below the end point.".into());
            }
            batch.push(Write(12, 0x13, vec![slot, 1 + i as u8, low, high]));
        }
    }
    if let Some(four) = changed(old.four_way, new.four_way)? {
        batch.push(Write(12, 0x17, vec![slot, four as u8]));
    }
    if let Some(v) = changed(old.vibration, new.vibration)? {
        if v > 100 || !(1..16).contains(&channels) {
            return Err("Link vibration first.".into());
        }
        for i in 0..4 {
            if channels & (1 << i) != 0 {
                batch.push(Write(12, 6, vec![slot, i + 5, v]));
            }
        }
    }
    if let Some(led) = changed(old.led, new.led)? {
        if !EFFECTS.iter().any(|e| e.0 == led.mode) {
            return Err("Choose a supported lighting effect.".into());
        }
        let args = if led.mode == 13 {
            let [r, g, b] = led.color;
            vec![slot, 0, 13, 8, 1, 1, r, g, b]
        } else {
            vec![slot, 0, led.mode, 0, 1, 0]
        };
        batch.push(Write(15, 2, args));
    }
    if let Some(brightness) = changed(old.brightness, new.brightness)? {
        batch.push(Write(15, 4, vec![slot, 0, brightness]));
    }
    if let Some(interval) = changed(old.interval, new.interval)? {
        if !matches!(interval, 1 | 4)
            || new.interval_scope != old.interval_scope
            || (old.interval_scope != 0 && old.interval_scope != slot)
        {
            return Err("Unsupported polling rate.".into());
        }
        batch.push(Write(0, 0x0e, vec![old.interval_scope, interval]));
    }
    Ok(batch)
}
fn execute(io: &mut impl Channel, req: Request, channels: u8) -> Result<Response, String> {
    let mut slot = active(io)?;
    let conflict = "The active profile or its settings changed. Reload before applying.";
    let mut expected = None;
    match req {
        Request::Load => {}
        Request::Switch(from, to) if slot == from && (1..=4).contains(&to) => {
            if from != to {
                io.command(5, 4, &[to])?;
                if active(io)? != to {
                    return Err("Profile switch unconfirmed. Reload the controller.".into());
                }
                slot = to;
            }
        }
        Request::Apply {
            slot: target,
            before,
            after,
        } if slot == target => {
            let writes = plan(slot, before, after, channels)?;
            if read(io, slot, channels) != before || active(io)? != slot {
                return Err(conflict.into());
            }
            for Write(class, id, data) in writes {
                if active(io)? != slot {
                    return Err(conflict.into());
                }
                io.command(class,id,&data).map_err(|e|format!("Only some settings may have reached the controller. Reload before retrying. {e}"))?;
            }
            expected = Some(after);
        }
        Request::Measure(target) if slot == target => {
            let levels = std::array::from_fn(|i| channel_level(io, slot, 5 + i as u8));
            if active(io)? != slot {
                return Err(conflict.into());
            }
            return Ok(Response::Sample(levels));
        }
        _ => return Err(conflict.into()),
    }
    let values = read(io, slot, channels);
    if values == Settings::default() {
        return Err(
            "No controller settings returned. Check PC mode and close other controller apps."
                .into(),
        );
    }
    if let Some(mut wants) = expected {
        if let (Some(a), Some(b)) = (&mut wants.led, &values.led)
            && a.mode != 13
        {
            a.color = b.color;
        }
        if values != wants {
            return Err("Readback differs from your edits. Some settings may have applied. Reload to check.".into());
        }
    }
    let names = names(io);
    let battery = io
        .command(7, 0x80, &[0, 0])
        .ok()
        .and_then(|reply| match reply.as_slice() {
            [0, v] => Some(((u16::from(*v) * 100 + 127) / 255) as u8),
            _ => None,
        });
    if active(io)? != slot {
        return Err(conflict.into());
    }
    Ok(Response::Loaded(Profile {
        slot,
        battery,
        names,
        values,
    }))
}

fn pulse(level: u8) -> Result<(), String> {
    use windows::{
        Gaming::Input::{Gamepad, GamepadVibration, RawGameController},
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    };
    struct Runtime;
    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let _runtime = Runtime;
    let mut pads = Gamepad::Gamepads()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|pad| {
            RawGameController::FromGameController(pad).is_ok_and(|raw| {
                raw.HardwareVendorId().ok() == Some(0x1532)
                    && raw.HardwareProductId().ok() == Some(PID)
            })
        });
    let (Some(pad), None) = (pads.next(), pads.next()) else {
        return Err(
            "Windows couldn't identify a single wired Wolverine V3 Pro for testing.".into(),
        );
    };
    let old = pad.Vibration().map_err(|e| e.to_string())?;
    if old != GamepadVibration::default() {
        return Err("Another app is using the motors.".into());
    }
    let gain = f64::from(level.min(100)) / 100.;
    let test = GamepadVibration {
        LeftMotor: gain,
        RightMotor: gain,
        ..Default::default()
    };
    pad.SetVibration(test).map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(280));
    pad.SetVibration(old).map_err(|e| e.to_string())
}

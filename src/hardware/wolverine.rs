//! Wolverine USB configuration. See docs/wolverine.md for scope and packet provenance.
use super::{Device, HidEndpoint, HidHandle, attached_device, razer_payload};

pub mod calibration;
#[cfg(test)]
mod tests;

pub const PID: u16 = 0x0a4c;

pub fn v4(pid: u16) -> bool {
    matches!(
        pid,
        0x0a74 | 0x0a75 | 0x0a76 | 0x0a78 | 0x0a79 | 0x0a7a | 0x0a7c | 0x0a7d
    )
}
pub fn pc_mode(pid: u16) -> bool {
    matches!(
        pid,
        PID | 0x0a45
            | 0x0a57
            | 0x0a59
            | 0x0a5a
            | 0x0a74
            | 0x0a75
            | 0x0a78
            | 0x0a79
            | 0x0a7c
            | 0x0a7d
    )
}
pub fn supported(pid: u16) -> bool {
    pc_mode(pid) || matches!(pid, 0x0a7a | 0x0a76)
}
pub fn lighting(pid: u16) -> bool {
    pid == PID
}
pub fn motors(pid: u16) -> bool {
    v4(pid) || matches!(pid, PID | 0x0a45)
}
pub fn wireless(pid: u16) -> bool {
    matches!(pid, 0x0a59 | 0x0a78 | 0x0a79 | 0x0a76)
}
fn feature(pid: u16) -> Option<u8> {
    match pid {
        PID | 0x0a45 | 0x0a5a => Some(4),
        0x0a57 | 0x0a59 => Some(10),
        _ if v4(pid) => Some(10),
        _ => None,
    }
}
pub fn fast(pid: u16) -> bool {
    v4(pid) || matches!(pid, 0x0a57 | 0x0a59 | 0x0a5a)
}
pub fn rates(pid: u16) -> &'static [(u8, &'static str)] {
    if fast(pid) {
        &[
            (32, "250 Hz"),
            (16, "500 Hz"),
            (8, "1,000 Hz"),
            (4, "2,000 Hz"),
            (2, "4,000 Hz"),
            (1, "8,000 Hz"),
        ]
    } else {
        &[(4, "250 Hz"), (1, "1,000 Hz")]
    }
}
pub fn rate_label(pid: u16, code: u8) -> &'static str {
    rates(pid)
        .iter()
        .find(|r| r.0 == code)
        .map_or("Unknown", |r| r.1)
}
pub const SOCD: &[&str] = &[
    "Neutral",
    "Last pressed",
    "First pressed",
    "Both directions",
    "Up priority",
];
pub const BUTTON_IDS: [u8; 7] = [16, 17, 18, 19, 20, 21, 61];
pub const TARGETS: &[(u8, &str)] = &[
    (0x20, "A"),
    (0x21, "B"),
    (0x22, "X"),
    (0x23, "Y"),
    (0x2c, "D-pad up"),
    (0x2d, "D-pad down"),
    (0x2e, "D-pad left"),
    (0x2f, "D-pad right"),
    (0x24, "Left bumper"),
    (0x25, "Right bumper"),
    (0x26, "Left trigger"),
    (0x27, "Right trigger"),
    (0x28, "Left stick click"),
    (0x29, "Right stick click"),
    (0x35, "Menu"),
    (0x34, "View"),
    (55, "Left sensitivity clutch"),
    (56, "Right sensitivity clutch"),
    (58, "Both sensitivity clutches"),
    (128, "Left stick up"),
    (129, "Left stick down"),
    (130, "Left stick left"),
    (131, "Left stick right"),
    (132, "Right stick up"),
    (133, "Right stick down"),
    (134, "Right stick left"),
    (135, "Right stick right"),
];
pub const EXTRAS: &[(Binding, &str)] = &[
    (Binding::Media(233), "Volume up"),
    (Binding::Media(234), "Volume down"),
    (Binding::Media(226), "Mute volume"),
    (Binding::Media(205), "Play / pause"),
    (Binding::Media(182), "Previous track"),
    (Binding::Media(181), "Next track"),
    (Binding::Profile(1), "Next profile"),
    (Binding::Profile(2), "Previous profile"),
    (Binding::Profile(4), "Cycle profiles forward"),
    (Binding::Profile(5), "Cycle profiles backward"),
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
    Media(u8),
    Profile(u8),
    Turbo(u8, u8, u16),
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
            Self::Media(_) | Self::Profile(_) => EXTRAS
                .iter()
                .find(|v| v.0 == self)
                .map_or("Custom", |v| v.1)
                .into(),
            Self::Turbo(m, k, ms) => format!(
                "{} · {} per second",
                super::mouse_bindings::chord(m, k),
                1000 / ms.max(1)
            ),
            Self::Other(_) => "Custom".into(),
        }
    }
    pub fn default_for(pid: u16, id: u8) -> Self {
        if id == 61 {
            Self::Key(12, 70)
        } else if matches!(pid, 0x0a57 | 0x0a59) {
            Self::Disabled
        } else {
            Self::Default
        }
    }

    fn unpack(pid: u16, id: u8, b: [u8; 7]) -> Self {
        match b {
            [16, 1, 0, 0, 0, 0, 0] if matches!(pid, 0x0a57 | 0x0a59) => Self::Disabled,
            [16, 1, 0, 0, 0, 0, 0] => Self::Default,
            [16, 1, target, 0, 0, 0, 0] if target == id => Self::Default,
            _ => Self::decode(b),
        }
    }
    fn pack(self, pid: u16, id: u8) -> Result<[u8; 7], String> {
        match self {
            Self::Default if id == 61 => Self::default_for(pid, id).bytes(),
            Self::Disabled if matches!(pid, 0x0a57 | 0x0a59) => Ok([16, 1, 0, 0, 0, 0, 0]),
            Self::Default if fast(pid) => Ok([16, 1, 0, 0, 0, 0, 0]),
            _ => self.bytes(),
        }
    }
    fn decode(b: [u8; 7]) -> Self {
        match b {
            [0, 0, 0, 0, 0, 0, 0] => Self::Disabled,
            [16, 5, 0, 0, 0, 0, 0] => Self::Default,
            [16, 1, k, 0, 0, 0, 0] => Self::Pad(k),
            [2, 2, m, k, 0, 0, 0] => Self::Key(m, k),
            [10, 2, 0, k, 0, 0, 0] => Self::Media(k),
            [7, 1, k, 0, 0, 0, 0] => Self::Profile(k),
            [13, 4, m, k, h, l, 0] => Self::Turbo(m, k, u16::from_be_bytes([h, l])),
            _ => Self::Other(b),
        }
    }
    fn bytes(self) -> Result<[u8; 7], String> {
        match self {
            Self::Default => Ok([16, 5, 0, 0, 0, 0, 0]),
            Self::Disabled => Ok([0; 7]),
            Self::Pad(code) if TARGETS.iter().any(|t| t.0 == code) => Ok([16, 1, code, 0, 0, 0, 0]),
            Self::Key(m, k @ (4..=100 | 103..=115 | 224..=231)) => Ok([2, 2, m, k, 0, 0, 0]),
            Self::Media(k) if EXTRAS.iter().any(|v| v.0 == self) => Ok([10, 2, 0, k, 0, 0, 0]),
            Self::Profile(k @ (1 | 2 | 4 | 5)) => Ok([7, 1, k, 0, 0, 0, 0]),
            Self::Turbo(m, k @ (4..=100 | 103..=115), delay @ 50..=1000) => {
                let [h, l] = delay.to_be_bytes();
                Ok([13, 4, m, k, h, l, 0])
            }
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
    // Keep soft-bumper and threshold fields byte-for-byte during dead zone edits.
    pub zones: [Option<[u8; 7]>; 2],
    pub circular: [Option<bool>; 2],
    pub digital: [Option<bool>; 2],
    pub points: [Option<[u8; 2]>; 2],
    pub socd: Option<u8>,
    pub haptics: [Option<u8>; 4],
    pub ranges: [Option<[u8; 2]>; 2],
    pub interval: Option<u8>,
    pub interval_scope: u8,
    pub four_way: Option<bool>,
    pub buttons: [Option<Binding>; 7],
    pub led: Option<Led>,
    pub brightness: Option<u8>,
}
#[derive(Clone, Debug)]
pub struct Profile {
    pub slot: u8,
    pub battery: Option<u8>,
    pub firmware: Option<[u8; 3]>,
    pub charging: Option<bool>,
    pub names: [String; 4],
    pub values: Settings,
}

pub fn default_names() -> [String; 4] {
    std::array::from_fn(|i| format!("Profile {}", i + 1))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Load,
    Switch(u8, u8),
    Apply {
        slot: u8,
        before: Settings,
        after: Box<Settings>,
    },
    Pulse(u8),
    Measure(u8, calibration::Axis),
    Calibrate(u8, calibration::Sample),
}
pub enum Response {
    Loaded(Box<Profile>),
    Calibration(calibration::Sample),
    Pulse,
}

trait Channel {
    fn pid(&self) -> u16 {
        PID
    }
    fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String>;
}
struct Connection {
    hid: HidHandle,
    pid: u16,
    report: u8,
    seq: u8,
}
impl Channel for Connection {
    fn pid(&self) -> u16 {
        self.pid
    }
    fn command(&mut self, class: u8, id: u8, args: &[u8]) -> Result<Vec<u8>, String> {
        self.seq = self.seq % 31 + 1;
        let packet = razer_payload(self.seq, class, id, args);
        let reply = self.hid.exchange_controller(self.report, packet)?;
        Ok(reply[8..8 + reply[5] as usize].to_vec())
    }
}

fn endpoint(endpoints: &[HidEndpoint]) -> Result<&HidEndpoint, String> {
    let mut candidates = endpoints.iter().filter(|e| {
        supported(e.pid)
            && e.interface == Some(1)
            && e.feature_len == 91
            && (e.usage_page == 0xff00 || (feature(e.pid) == Some(10) && e.usage_page == 1))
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
                .filter(|e| supported(e.pid) && e.feature_len > 0)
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
                "Select PC mode and reconnect the controller. {detail}"
            ))
        }
    }
}

pub fn run(device: &Device, req: Request) -> Result<Response, String> {
    let report = feature(device.pid).ok_or("Unsupported controller connection.")?;
    let route = attached_device(device)?;
    let ep = endpoint(&route.endpoints)?;
    if ep.pid != device.pid {
        return Err("Controller identity changed. Reconnect it in PC mode.".into());
    }
    let hid = HidHandle::open(ep)?;
    let ids = hid.controller_reports();
    let mut io = Connection {
        hid,
        pid: device.pid,
        report,
        seq: 0,
    };
    let slot = probe_profile(report, &ids, |id| {
        io.report = id;
        active(&mut io)
    })
    .map_err(|why| {
        format!(
            "{:04X} · Interface 1 · 90-byte reports {ids:?}. {why}",
            device.pid
        )
    })?;
    if let Request::Pulse(intensity) = req {
        if !motors(device.pid) {
            return Err("Vibration unavailable.".into());
        }
        if super::ATTACHED
            .lock()
            .map_err(|_| "Device inventory unavailable")?
            .values()
            .filter(|d| d.pid == device.pid)
            .count()
            != 1
        {
            return Err("Connect just one controller of this model to test vibration.".into());
        }
        pulse(device.pid, intensity)?;
        return Ok(Response::Pulse);
    }
    execute_loaded(&mut io, req, slot)
}

// Only query the active profile during discovery. Never retry a setting write on another ID.
fn probe_profile(
    preferred: u8,
    ids: &[u8],
    mut query: impl FnMut(u8) -> Result<u8, String>,
) -> Result<u8, String> {
    let mut candidates = vec![preferred];
    if let [only] = ids
        && *only != preferred
    {
        candidates.insert(0, *only);
    } else {
        for id in [4, 10] {
            if id != preferred && (ids.contains(&id) || (preferred == 10 && ids.is_empty())) {
                candidates.push(id);
            }
        }
    }
    let mut errors = Vec::new();
    for id in candidates {
        match query(id) {
            Ok(slot) => return Ok(slot),
            Err(err) => errors.push(format!("Report {id} · {err}")),
        }
    }
    Err(errors.join(" / "))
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

fn read(io: &mut impl Channel, slot: u8) -> Settings {
    let pid = io.pid();
    let mut values = Settings::default();
    for i in 1..=2 {
        let index = usize::from(i - 1);
        let mut get = |cmd: u8, size: usize| -> Option<Vec<u8>> {
            let mut q = vec![0; size];
            q[..2].copy_from_slice(&[slot, i]);
            let reply = io.command(12, cmd, &q).ok()?;
            (reply.len() == size && reply[..2] == q[..2]).then_some(reply)
        };
        if let Some(v) = get(0x82, 3)
            && v[2] <= 100
        {
            values.sticks[index] = Some(v[2]);
        }
        if let Some(v) = get(0x85, 9)
            && v[2] == 0
            && v[3] <= 100
            && v[8] <= 1
        {
            values.zones[index] = v[2..].try_into().ok();
        }
        if let Some(v) = get(0x92, 3)
            && v[2] <= 1
        {
            values.circular[index] = Some(v[2] != 0);
        }
        if pid != 0x0a5a
            && let Some(v) = get(0x95, 3)
            && v[2] <= 1
        {
            values.digital[index] = Some(v[2] != 0);
            if let Some(r) = get(0x93, 4)
                && r[2] < r[3]
                && r[3] <= 100
            {
                values.ranges[index] = Some([r[2], r[3]]);
            }
            if let Some(r) = get(0x96, 4)
                && r[2] <= 100
                && r[3] <= 1
            {
                values.points[index] = Some([r[2], r[3]]);
            }
        }
    }
    if motors(pid) {
        values.haptics = std::array::from_fn(|i| channel_level(io, slot, 5 + i as u8));
    }
    let (command, scopes) = if fast(pid) {
        (0xc0, vec![slot])
    } else {
        (0x8e, vec![0, slot])
    };
    for scope in scopes {
        if let Ok(v) = io.command(0, command, &[scope, 0])
            && v.len() == 2
            && v[0] == scope
            && rates(pid).iter().any(|r| r.0 == v[1])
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
    if v4(pid)
        && let Ok(v) = io.command(12, 0x9b, &[slot, 0])
        && matches!(v.as_slice(),[p,0..=4] if *p==slot)
    {
        values.socd = Some(v[1]);
    }
    // Trust advertised input IDs. Older firmware may only support individual queries.
    let advertised = io.command(2, 0x84, &[0; 80]).ok();
    for (button, id) in values.buttons.iter_mut().zip(BUTTON_IDS) {
        if let Some(list) = &advertised
            && !list
                .split_first()
                .and_then(|(n, data)| data.get(..*n as usize))
                .is_some_and(|ids| ids.contains(&id))
        {
            continue;
        }
        let mut query = [0; 10];
        query[..2].copy_from_slice(&[slot, id]);
        if let Ok(v) = io.command(2, 0x8c, &query)
            && v.len() == 10
            && v[..3] == query[..3]
            && v[4] <= 5
        {
            *button = Some(Binding::unpack(pid, id, v[3..].try_into().unwrap()));
        }
    }
    if !lighting(pid) {
        return values;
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
    values
}
#[derive(Debug, PartialEq)]
struct Write(u8, u8, Vec<u8>);

fn plan_for(pid: u16, slot: u8, old: Settings, new: Settings) -> Result<Vec<Write>, String> {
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
    for (i, id) in BUTTON_IDS.into_iter().enumerate() {
        if let Some(button) = changed(old.buttons[i], new.buttons[i])? {
            let mut args = vec![slot, id, 0];
            args.extend(button.pack(pid, id)?);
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
        let id = 1 + i as u8;
        if let Some(zone) = changed(old.zones[i], new.zones[i])? {
            if zone[0] != 0
                || zone[1] > 100
                || zone[6] > 1
                || old.zones[i].is_none_or(|z| z[2..6] != zone[2..6])
            {
                return Err("Invalid stick dead zone.".into());
            }
            let mut args = vec![slot, id];
            args.extend(zone);
            batch.push(Write(12, 5, args));
        }
        if let Some(circular) = changed(old.circular[i], new.circular[i])? {
            batch.push(Write(12, 0x12, vec![slot, id, circular as u8]));
        }
        if let Some(mode) = changed(old.digital[i], new.digital[i])? {
            if (mode && new.points[i].is_none()) || (!mode && new.ranges[i].is_none()) {
                return Err("Trigger mode unavailable.".into());
            }
            batch.push(Write(12, 0x15, vec![slot, id, mode as u8]));
        }
        if let Some([point, rapid]) = changed(old.points[i], new.points[i])? {
            if point > 100 || rapid > 1 || new.digital[i] != Some(true) {
                return Err("Invalid digital trigger.".into());
            }
            batch.push(Write(12, 0x16, vec![slot, id, point, rapid]));
        }
        if let Some([low, high]) = changed(old.ranges[i], new.ranges[i])? {
            if low >= high || high > 100 || new.digital[i] != Some(false) {
                return Err("Trigger travel must start below the end point.".into());
            }
            batch.push(Write(12, 0x13, vec![slot, 1 + i as u8, low, high]));
        }
    }
    if let Some(four) = changed(old.four_way, new.four_way)? {
        batch.push(Write(12, 0x17, vec![slot, four as u8]));
    }
    if let Some(socd) = changed(old.socd, new.socd)? {
        if !v4(pid) || usize::from(socd) >= SOCD.len() {
            return Err("Invalid opposite directions setting.".into());
        }
        batch.push(Write(12, 0x1b, vec![slot, socd]));
    }
    for i in 0..4 {
        if let Some(v) = changed(old.haptics[i], new.haptics[i])? {
            if !motors(pid) || v > 100 {
                return Err("Invalid vibration level.".into());
            }
            batch.push(Write(12, 6, vec![slot, 5 + i as u8, v]));
        }
    }
    if !lighting(pid) && (old.led != new.led || old.brightness != new.brightness) {
        return Err("No configurable status light.".into());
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
        if !rates(pid).iter().any(|r| r.0 == interval)
            || (fast(pid) && new.interval_scope != slot)
            || new.interval_scope != old.interval_scope
            || (old.interval_scope != 0 && old.interval_scope != slot)
        {
            return Err("Unsupported polling rate.".into());
        }
        batch.push(Write(
            0,
            if fast(pid) { 0x40 } else { 0x0e },
            vec![old.interval_scope, interval],
        ));
    }
    Ok(batch)
}
#[cfg(test)]
fn execute(io: &mut impl Channel, req: Request) -> Result<Response, String> {
    let slot = active(io)?;
    execute_loaded(io, req, slot)
}
fn execute_loaded(io: &mut impl Channel, req: Request, mut slot: u8) -> Result<Response, String> {
    let conflict = "The active profile or its settings changed. Reload before applying.";
    let mut expected = None;
    match req {
        Request::Load => {}
        Request::Measure(from, axis) if slot == from => {
            return calibration::measure(io, slot, axis).map(Response::Calibration);
        }
        Request::Calibrate(from, sample) if slot == from => {
            return calibration::apply(io, slot, sample).map(Response::Calibration);
        }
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
            let after = *after;
            let writes = plan_for(io.pid(), slot, before, after)?;
            if read(io, slot) != before || active(io)? != slot {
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
        _ => return Err(conflict.into()),
    }
    let values = read(io, slot);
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
    let firmware = io
        .command(0, 0x87, &[0; 4])
        .ok()
        .and_then(|v| v.get(..3)?.try_into().ok());
    let (battery, charging) = if matches!(
        io.pid(),
        PID | 0x0a57 | 0x0a59 | 0x0a74 | 0x0a75 | 0x0a76 | 0x0a78 | 0x0a79
    ) {
        let battery = io
            .command(7, 0x80, &[0, 0])
            .ok()
            .and_then(|reply| match reply.as_slice() {
                [0, v] => Some(((u16::from(*v) * 100 + 127) / 255) as u8),
                _ => None,
            });
        let charging = io
            .command(7, 0x84, &[0, 0])
            .ok()
            .and_then(|v| match v.as_slice() {
                [0, 0] => Some(false),
                [0, 1 | 4] => Some(true),
                _ => None,
            });
        (battery, charging)
    } else {
        (None, None)
    };
    if active(io)? != slot {
        return Err(conflict.into());
    }
    Ok(Response::Loaded(Box::new(Profile {
        slot,
        battery,
        firmware,
        charging,
        names,
        values,
    })))
}

fn pulse(pid: u16, level: u8) -> Result<(), String> {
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
                    && raw.HardwareProductId().ok() == Some(pid)
            })
        });
    let (Some(pad), None) = (pads.next(), pads.next()) else {
        return Err("Windows couldn't identify one matching controller for testing.".into());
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

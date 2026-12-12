use super::*;
use windows_sys::Win32::{
    Foundation::POINT, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*,
};

pub const MAX_EVENTS: usize = 4096;
pub const MAX_POINTS: usize = 30000;
pub const NUM_ENTER: u16 = 0x10D;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
pub enum Motion {
    #[default]
    Off,
    Relative,
    Raw,
    Screen,
    Window,
}

impl Motion {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Clicks only",
            Self::Raw => "Raw input",
            Self::Relative => "Relative",
            Self::Screen => "Screen",
            Self::Window => "Window",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
    pub ms: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum Button {
    Key(u16),
    Mouse(u16),
    Wheel { horizontal: bool, positive: bool },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub struct Binding {
    pub vid: u16,
    pub pid: u16,
    pub button: Button,
}

impl Binding {
    pub fn valid(self) -> bool {
        self.vid != 0 && self.button.valid() && !matches!(self.button, Button::Key(VK_F12))
    }
    pub fn label(self) -> String {
        let name = if self.vid == 0x1532 {
            crate::hardware::product_name(self.pid)
        } else {
            None
        };
        format!(
            "{}  ·  {}",
            name.map(|s| s.trim_start_matches("Razer ").to_owned())
                .unwrap_or_else(|| format!("USB {:04X}:{:04X}", self.vid, self.pid)),
            self.button.label()
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Step {
    Chord(Chord),
    Delay(Duration),
    Press(Button, bool),
    Click(u16),
    Scroll(i16, bool),
    Move(Motion, Vec<Point>),
}

pub fn key_valid(key: u16) -> bool {
    matches!(key, 8..=254 | NUM_ENTER) && !matches!(key, VK_PACKET | VK_PROCESSKEY)
}

pub fn key_name(key: u16) -> String {
    match key {
        VK_A..=VK_Z | VK_0..=VK_9 => char::from(key as u8).to_string(),
        VK_F1..=VK_F24 => format!("F{}", key - VK_F1 + 1),
        VK_NUMPAD0..=VK_NUMPAD9 => format!("Numpad{}", key - VK_NUMPAD0),
        NUM_ENTER => "Numpad Enter".into(),
        _ => {
            let code = unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC_EX) };
            let mut name = [0u16; 64];
            let scan = ((code & 255) << 16) | if code >> 8 == 0xe0 { 1 << 24 } else { 0 };
            let n = unsafe { GetKeyNameTextW(scan as i32, name.as_mut_ptr(), name.len() as i32) };
            if n > 0 {
                String::from_utf16_lossy(&name[..n as usize])
            } else {
                format!("VK{key}")
            }
        }
    }
}
pub fn modifier(key: u16) -> u32 {
    match key {
        VK_LCONTROL | VK_RCONTROL | VK_CONTROL => MOD_CONTROL,
        VK_LSHIFT | VK_RSHIFT | VK_SHIFT => MOD_SHIFT,
        VK_MENU | VK_LMENU | VK_RMENU => MOD_ALT,
        VK_LWIN | VK_RWIN => MOD_WIN,
        _ => 0,
    }
}
impl Chord {
    pub fn text(self) -> String {
        let mut parts = vec![];
        for (bit, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
            (MOD_WIN, "Win"),
        ] {
            if self.modifiers & bit != 0 {
                parts.push(name.to_owned());
            }
        }
        let key = key_name(self.key);
        parts.push(if parse_key(&key.to_ascii_lowercase()) == Some(self.key) {
            key
        } else {
            format!("VK{}", self.key)
        });
        parts.join("+")
    }
}
impl Button {
    fn valid(self) -> bool {
        match self {
            Self::Key(k) => key_valid(k),
            Self::Mouse(n) => (1..=5).contains(&n),
            Self::Wheel { .. } => true,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Key(k) => return key_name(k),
            Self::Mouse(1) => "Left button",
            Self::Mouse(2) => "Right button",
            Self::Mouse(3) => "Middle button",
            Self::Mouse(4) => "Mouse 4",
            Self::Mouse(_) => "Mouse 5",
            Self::Wheel {
                horizontal: true,
                positive: true,
            } => "Scroll right",
            Self::Wheel {
                horizontal: true,
                positive: false,
            } => "Scroll left",
            Self::Wheel { positive: true, .. } => "Scroll up",
            Self::Wheel { .. } => "Scroll down",
        }
        .into()
    }
    fn vk(self) -> u16 {
        match self {
            Self::Key(NUM_ENTER) => VK_RETURN,
            Self::Key(k) => k,
            Self::Mouse(1) => VK_LBUTTON,
            Self::Mouse(2) => VK_RBUTTON,
            Self::Mouse(3) => VK_MBUTTON,
            Self::Mouse(4) => VK_XBUTTON1,
            Self::Mouse(_) => VK_XBUTTON2,
            Self::Wheel { .. } => 0,
        }
    }
    fn input(self, down: bool) -> INPUT {
        match self {
            Self::Key(k) => keyboard_input(k, !down),
            Self::Mouse(n) => {
                let (press, release, data) = match n {
                    1 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
                    2 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
                    3 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
                    _ => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, (n - 3) as u32),
                };
                mouse_input(if down { press } else { release }, 0, 0, data)
            }
            Self::Wheel { .. } => unreachable!("a wheel has no held state"),
        }
    }
}

impl MacroDefinition {
    // The Basilisk firmware can send one USB keyboard shortcut. It never
    // receives the recorded sequence. Emerald plays that on the PC.
    pub(crate) fn mouse_shortcut(&self) -> Option<(u8, u8)> {
        let chord = parse_chord(&self.trigger).ok()?;
        let usage = match chord.key {
            VK_A..=VK_Z => 4 + chord.key - VK_A,
            VK_1..=VK_9 => 30 + chord.key - VK_1,
            VK_0 => 39,
            VK_F1..=VK_F11 => 58 + chord.key - VK_F1,
            VK_F13..=VK_F24 => 104 + chord.key - VK_F13,
            VK_RETURN => 40,
            VK_ESCAPE => 41,
            VK_BACK => 42,
            VK_TAB => 43,
            VK_SPACE => 44,
            VK_INSERT => 73,
            VK_HOME => 74,
            VK_PRIOR => 75,
            VK_DELETE => 76,
            VK_END => 77,
            VK_NEXT => 78,
            VK_RIGHT => 79,
            VK_LEFT => 80,
            VK_DOWN => 81,
            VK_UP => 82,
            VK_DIVIDE => 84,
            VK_MULTIPLY => 85,
            VK_SUBTRACT => 86,
            VK_ADD => 87,
            VK_NUMPAD1..=VK_NUMPAD9 => 89 + chord.key - VK_NUMPAD1,
            VK_NUMPAD0 => 98,
            VK_DECIMAL => 99,
            _ => return None,
        };
        let mods = [MOD_CONTROL, MOD_SHIFT, MOD_ALT, MOD_WIN]
            .iter()
            .enumerate()
            .fold(0u8, |bits, (i, m)| {
                bits | (u8::from(chord.modifiers & m != 0) << i)
            });
        Some((mods, usage as u8))
    }

    pub fn steps(&self) -> Result<Vec<Step>, String> {
        if !self.events.is_empty() || self.sequence.trim().is_empty() {
            return Ok(self.events.clone());
        }
        self.sequence
            .split(',')
            .enumerate()
            .map(|(i, s)| {
                parse_step(s).map_err(|e| format!("Step {} in “{}”. {e}", i + 1, self.name))
            })
            .collect()
    }
    pub fn summary(&self) -> String {
        let legacy;
        let steps = if self.events.is_empty() {
            let Ok(decoded) = self.steps() else {
                return "Check saved sequence".into();
            };
            legacy = decoded;
            &legacy
        } else {
            &self.events
        };
        let count = steps.len();
        let ms = steps.iter().map(Step::millis).sum::<u128>();
        let mut text = format!(
            "{count} {}  ·  {:.2} s",
            if count == 1 { "event" } else { "events" },
            ms as f64 / 1000.
        );
        if self.repeat > 1 {
            text.push_str(&format!("  ·  {}×", self.repeat))
        }
        if let Some(binding) = self.binding {
            text.push_str("  ·  ");
            text.push_str(&binding.label());
        }
        text
    }
}

impl Step {
    pub fn millis(&self) -> u128 {
        match self {
            Self::Delay(d) => d.as_millis(),
            Self::Move(_, v) => v.iter().map(|p| u128::from(p.ms)).sum(),
            _ => 0,
        }
    }
    pub fn describe(&self) -> (String, String) {
        match self {
            Self::Delay(_) => ("Delay".into(), format!("{} ms", self.millis())),
            Self::Chord(c) => (c.text(), "Tap".into()),
            Self::Click(n) => (Button::Mouse(*n).label(), "Click".into()),
            Self::Press(key, down) => (key.label(), if *down { "Press" } else { "Release" }.into()),
            Self::Scroll(delta, horizontal) => (
                Button::Wheel {
                    horizontal: *horizontal,
                    positive: *delta > 0,
                }
                .label(),
                format!("{} units", delta.unsigned_abs()),
            ),
            Self::Move(mode, path) => (
                format!("Mouse path  ·  {}", mode.label()),
                format!("{} pts  ·  {} ms", path.len(), self.millis()),
            ),
        }
    }
}

pub(super) fn validate(
    name: &str,
    steps: &[Step],
    hotkeys: &HashMap<Chord, &str>,
) -> Result<(), String> {
    if steps.len() > MAX_EVENTS {
        return Err("Split recordings longer than 4,096 events.".into());
    }
    if steps.iter().all(|s| matches!(s, Step::Delay(_))) {
        return Err("Record or add an input first.".into());
    }
    let mut held = Vec::new();
    let mut points = 0;
    for (i, step) in steps.iter().enumerate() {
        let bad = || format!("Check event {} in “{name}”.", i + 1);
        let mut possible = None;
        match step {
            Step::Chord(c) => {
                if !key_valid(c.key)
                    || c.modifiers & !(MOD_CONTROL | MOD_SHIFT | MOD_ALT | MOD_WIN) != 0
                    || !held.is_empty()
                {
                    return Err(bad());
                }
                possible = Some(*c)
            }
            Step::Press(button, down) => {
                if !button.valid() || matches!(button, Button::Wheel { .. }) {
                    return Err(bad());
                }
                if *down {
                    if held.contains(button) {
                        return Err(format!(
                            "{} is already pressed at event {}.",
                            button.label(),
                            i + 1
                        ));
                    }
                    held.push(*button);
                    if let Button::Key(k) = button
                        && modifier(*k) == 0
                    {
                        let modifiers = held.iter().fold(0, |bits, b| bits | modifier(b.vk()));
                        possible = Some(Chord { key: *k, modifiers });
                    }
                } else {
                    let Some(pos) = held.iter().position(|b| b == button) else {
                        return Err(format!(
                            "Missing press for {} at event {}.",
                            button.label(),
                            i + 1
                        ));
                    };
                    held.remove(pos);
                }
            }
            Step::Click(n) if !(1..=5).contains(n) || held.contains(&Button::Mouse(*n)) => {
                return Err(bad());
            }
            Step::Move(mode, path) => {
                points += path.len();
                if path.is_empty()
                    || points > MAX_POINTS
                    || *mode == Motion::Off
                    || path.iter().any(|p| p.ms > 300_000)
                {
                    return Err(bad());
                }
            }
            Step::Scroll(0, _) => return Err(bad()),
            _ => {}
        }
        if let Some(trigger_name) = possible.and_then(|c| hotkeys.get(&c)) {
            return Err(format!(
                "Event {} in “{name}” matches the trigger for “{trigger_name}”.",
                i + 1
            ));
        }
    }
    if let Some(button) = held.first() {
        return Err(format!("{} needs a release event.", button.label()));
    }
    Ok(())
}

fn mouse_input(flags: u32, x: i32, y: i32, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                mouseData: data,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn send(input: INPUT) -> Result<(), String> {
    if send_inputs(&[input]) == 1 {
        Ok(())
    } else {
        Err("Windows rejected a macro input. Check the target app's permissions.".into())
    }
}
#[derive(Default)]
struct Held(Vec<Button>);
impl Held {
    fn set(&mut self, key: Button, down: bool) -> Result<(), String> {
        if down && key_is_down(key.vk()) {
            return Err(format!("Release {} before playback.", key.label()));
        }
        send(key.input(down))?;
        if down {
            self.0.push(key)
        } else {
            self.0.retain(|&k| k != key)
        }
        Ok(())
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        for key in self.0.drain(..).rev() {
            for _ in 0..3 {
                if send_inputs(&[key.input(false)]) == 1 {
                    break;
                }
            }
        }
    }
}

fn normalize(pixel: i32, origin: i32, span: i32) -> i32 {
    let size = i64::from(span.max(1));
    let p = (i64::from(pixel) - i64::from(origin)).clamp(0, size - 1);
    ((p * 65536 + 32768) / size).min(65535) as i32
}

impl PlayTarget<'_> {
    fn path(&self, mode: Motion, path: &[Point]) -> Result<(), String> {
        let mut cursor = POINT::default();
        if mode == Motion::Relative && unsafe { GetCursorPos(&mut cursor) } == 0 {
            return Err("Cursor position unavailable.".into());
        }
        if mode == Motion::Window && unsafe { ClientToScreen(self.window, &mut cursor) } == 0 {
            return Err("Window position unavailable.".into());
        }
        let (x, y, w, h) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        let start = Instant::now();
        let mut at = Duration::ZERO;
        for pt in path {
            at += Duration::from_millis(pt.ms.into());
            self.delay(at.saturating_sub(start.elapsed()))?;
            if mode == Motion::Raw {
                send(mouse_input(MOUSEEVENTF_MOVE, pt.x, pt.y, 0))?;
                continue;
            }
            let (px, py) = match mode {
                Motion::Window => (pt.x.saturating_add(cursor.x), pt.y.saturating_add(cursor.y)),
                Motion::Relative => {
                    cursor.x = cursor.x.saturating_add(pt.x);
                    cursor.y = cursor.y.saturating_add(pt.y);
                    (cursor.x, cursor.y)
                }
                _ => (pt.x, pt.y),
            };
            send(mouse_input(
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                normalize(px, x, w),
                normalize(py, y, h),
                0,
            ))?;
        }
        Ok(())
    }

    pub(super) fn play_events(&self, entry: &ValidatedMacro) -> Result<(), String> {
        let mut held = Held::default();
        let mut last_chord: Option<Instant> = None;
        for round in 0..entry.repeat {
            if round > 0 {
                self.delay(FOCUS_CHECK_INTERVAL)?;
            }
            for step in &entry.sequence {
                self.check()?;
                match step {
                    Step::Delay(delay) => self.delay(*delay)?,
                    Step::Chord(chord) => {
                        if let Some(sent_at) = last_chord {
                            self.delay(FOCUS_CHECK_INTERVAL.saturating_sub(sent_at.elapsed()))?;
                        }
                        if modifier_is_down() || key_is_down(chord.key) {
                            return Err(
                                "Release the output key and modifiers before playback.".into()
                            );
                        }
                        send_chord(*chord)?;
                        last_chord = Some(Instant::now());
                    }
                    Step::Press(button, down) => held.set(*button, *down)?,
                    Step::Click(n) => {
                        held.set(Button::Mouse(*n), true)?;
                        held.set(Button::Mouse(*n), false)?;
                    }
                    Step::Scroll(delta, horizontal) => send(mouse_input(
                        if *horizontal {
                            MOUSEEVENTF_HWHEEL
                        } else {
                            MOUSEEVENTF_WHEEL
                        },
                        0,
                        0,
                        *delta as u32,
                    ))?,
                    Step::Move(mode, path) => self.path(*mode, path)?,
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mouse_shortcut_converts_windows_flags_to_usb_usages() {
        for (trigger, expected) in [
            ("Ctrl+Alt+G", Some((5, 10))),
            ("Shift+F13", Some((2, 104))),
            ("Win+0", Some((8, 39))),
            ("F12", None),
            ("", None),
        ] {
            let entry = MacroDefinition {
                trigger: trigger.into(),
                ..Default::default()
            };
            assert_eq!(entry.mouse_shortcut(), expected);
        }
    }

    #[test]
    fn negative_monitor_normalization_clamps_to_virtual_desktop() {
        assert_eq!(normalize(-1920, -1920, 3840), 8);
        assert_eq!(normalize(0, -1920, 3840), 32776);
        assert_eq!(normalize(9999, -1920, 3840), 65527);
    }
    #[test]
    fn legacy_library_loads_and_new_events_round_trip() {
        let old: MacroDefinition =
            serde_json::from_str(r#"{"name":"Copy","trigger":"F1","sequence":"Ctrl+C, 35ms"}"#)
                .unwrap();
        assert_eq!(old.repeat, 1);
        let mut new = old.clone();
        new.events = old.steps().unwrap();
        new.sequence.clear();
        new.events.extend([
            Step::Click(4),
            Step::Move(Motion::Raw, vec![Point { x: 9, y: -8, ms: 5 }]),
        ]);
        let loaded: MacroDefinition =
            serde_json::from_slice(&serde_json::to_vec(&new).unwrap()).unwrap();
        assert_eq!(loaded.events, new.events);
        validate_definitions(&[loaded]).unwrap();
    }
    #[test]
    fn rejects_stray_releases_and_recorded_shortcut_recursion() {
        let k = |key, down| Step::Press(Button::Key(key), down);
        let mut d = MacroDefinition {
            name: "test".into(),
            trigger: "Ctrl+C".into(),
            ..Default::default()
        };
        for invalid in [
            vec![k(VK_A, false)],
            vec![k(VK_A, true)],
            vec![
                k(VK_LCONTROL, true),
                k(VK_C, true),
                k(VK_C, false),
                k(VK_LCONTROL, false),
            ],
        ] {
            d.events = invalid;
            assert!(validate_definitions(&[d.clone()]).is_err());
        }
    }
}

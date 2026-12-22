//! Basilisk V3 Pro onboard button assignments. No profile switching, mode
//! changes, or direct-layer writes. Protocol and physical slot references:
//! https://github.com/kev-landry/basilisk-configurator/blob/main/docs/protocol.md
//! https://github.com/geezmolycos/razerqdhid/blob/master/docs/cmd_button-en.md
//! https://github.com/gh123man/OpenSnek/blob/main/docs/protocol/USB_PROTOCOL.md

use super::{HidEndpoint, mouse::Session};
use crate::model::{Device, Kind};
use serde::{Deserialize, Serialize};

// 02:84 inventory and 02:8C observed with PID 00AB through Mouse Dock Pro.
// Physical slots and output codes are different for the wheel tilts.
pub const SCROLL_MODE: u8 = 0x6a;
pub const PROFILE: u8 = 0x0e;
pub const SLOTS: [u8; 13] = [1, 2, 3, 9, 10, 52, 53, SCROLL_MODE, 96, 4, 5, 15, PROFILE];

pub fn name(slot: u8) -> &'static str {
    match slot {
        1 => "Left button",
        2 => "Right button",
        3 => "Wheel click",
        4 => "Rear side button",
        5 => "Front side button",
        9 => "Wheel up",
        10 => "Wheel down",
        52 => "Tilt left",
        53 => "Tilt right",
        SCROLL_MODE => "Scroll mode button",
        96 => "DPI button",
        15 => "Clutch",
        PROFILE => "Profile button",
        _ => "Unknown button",
    }
}

pub fn default_action(slot: u8) -> Option<Action> {
    Some(match slot {
        1..=5 | 9 | 10 => Action::Mouse(slot),
        52 => Action::Mouse(0x68),
        53 => Action::Mouse(0x69),
        SCROLL_MODE => Action::ScrollMode,
        96 => Action::Dpi(6),
        15 => Action::Clutch(400),
        PROFILE => Action::CycleProfile,
        _ => return None,
    })
}

type Block = [u8; 7];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Default,
    Mouse(u8),
    DoubleClick,
    ScrollMode,
    Keyboard(u8, u8),
    Dpi(u8),
    Clutch(u16),
    CycleProfile,
    Hypershift,
    Media(u16),
    Disabled,
    Custom(Block),
}

const FIXED: [(Action, Block, &str); 25] = {
    use Action::*;
    const fn one(class: u8, id: u8) -> Block {
        [class, 1, id, 0, 0, 0, 0]
    }
    const fn media(id: u8) -> Block {
        [10, 2, 0, id, 0, 0, 0]
    }
    [
        (Mouse(1), one(1, 1), "Left click"),
        (Mouse(2), one(1, 2), "Right click"),
        (Mouse(3), one(1, 3), "Middle click"),
        (Mouse(4), one(1, 4), "Back"),
        (Mouse(5), one(1, 5), "Forward"),
        (DoubleClick, one(11, 1), "Double click"),
        (Mouse(9), one(1, 9), "Scroll up"),
        (Mouse(10), one(1, 10), "Scroll down"),
        (Mouse(104), [14, 3, 104, 0, 20, 0, 0], "Scroll left"),
        (Mouse(105), [14, 3, 105, 0, 20, 0, 0], "Scroll right"),
        (ScrollMode, one(18, 1), "Toggle scroll mode"),
        (Dpi(1), one(6, 1), "DPI stage up"),
        (Dpi(2), one(6, 2), "DPI stage down"),
        (Dpi(6), one(6, 6), "Cycle DPI stages"),
        (Dpi(7), one(6, 7), "Cycle DPI in reverse"),
        (CycleProfile, one(7, 4), "Cycle profiles"),
        (Hypershift, one(12, 1), "Razer Hypershift"),
        (Media(0xe2), media(0xe2), "Mute"),
        (Media(0xe9), media(0xe9), "Volume up"),
        (Media(0xea), media(0xea), "Volume down"),
        (Media(0xcd), media(0xcd), "Play / pause"),
        (Media(0xb5), media(0xb5), "Next track"),
        (Media(0xb6), media(0xb6), "Previous track"),
        (Media(0xb7), media(0xb7), "Stop playback"),
        (Disabled, [0; 7], "Disabled"),
    ]
};

fn usable(slot: u8, shift: bool, action: Action) -> bool {
    SLOTS.contains(&slot)
        && (shift || slot != 1)
        && !(action == Action::Hypershift && (shift || matches!(slot, 9 | 10)))
        && !(matches!(action, Action::Clutch(_)) && matches!(slot, 9 | 10))
}

pub fn actions(slot: u8, shift: bool) -> Vec<Action> {
    [Action::Default, Action::Clutch(400)]
        .into_iter()
        .chain(FIXED.iter().map(|f| f.0))
        .filter(|&a| usable(slot, shift, a))
        .collect()
}

impl Action {
    pub fn label(self) -> String {
        match self {
            Self::Default => "Restore default".into(),
            Self::Keyboard(mods, key) => chord(mods, key),
            Self::Clutch(dpi) => format!("Clutch · {dpi} DPI"),
            Self::Custom([3..=5 | 15, _, a, b, ..]) => {
                format!("Onboard macro {}", u16::from_be_bytes([a, b]))
            }
            Self::Custom([6, 1 | 5, 5, a, b, c, d]) => format!(
                "Clutch · {} × {} DPI",
                u16::from_be_bytes([a, b]),
                u16::from_be_bytes([c, d])
            ),
            Self::Custom([13, _, mods, key, ..]) => format!("Turbo · {}", chord(mods, key)),
            Self::Custom([14, _, btn, ..]) => format!("Turbo · {}", Self::Mouse(btn).label()),
            Self::Custom(_) => "Custom assignment".into(),
            _ => FIXED
                .iter()
                .find(|f| f.0 == self)
                .map_or("Unknown assignment", |f| f.2)
                .into(),
        }
    }

    fn encode(self) -> Option<Block> {
        match self {
            Self::Keyboard(mods, key) if (mods != 0 && key == 0) || (4..=0x73).contains(&key) => {
                Some([2, 2, mods, key, 0, 0, 0])
            }
            Self::Clutch(dpi @ 100..=30_000) => {
                let [h, l] = dpi.to_be_bytes();
                Some([6, 5, 5, h, l, h, l])
            }
            _ => FIXED.iter().find(|f| f.0 == self).map(|f| f.1),
        }
    }

    fn decode(raw: Block) -> Self {
        // This model also returns length 1 for the full clutch and tilt data.
        // Keep the original bytes for the guard regardless of the display form.
        let mut block = raw;
        match block {
            [6, 1, 5, ..] => block[1] = 5,
            [14, 1, 104 | 105, 0, 20, 0, 0] => block[1] = 3,
            _ => {}
        }
        let candidate = match block {
            [2, 2, mods, key, ..] => Self::Keyboard(mods, key),
            [6, 5, 5, h, l, ..] => Self::Clutch(u16::from_be_bytes([h, l])),
            _ => {
                return FIXED
                    .iter()
                    .find(|f| f.1 == block)
                    .map_or(Self::Custom(raw), |f| f.0);
            }
        };
        if candidate.encode() == Some(block) {
            candidate
        } else {
            Self::Custom(raw)
        }
    }
}

// USB keyboard usages identify physical keys. Names follow the US layout.
pub fn key_name(key: u8) -> String {
    match key {
        0 => String::new(),
        4..=29 => char::from(b'A' + key - 4).to_string(),
        30..=39 => ((key - 29) % 10).to_string(),
        40..=57 => [
            "Enter",
            "Esc",
            "Backspace",
            "Tab",
            "Space",
            "-",
            "=",
            "[",
            "]",
            "\\",
            "Non-US #",
            ";",
            "'",
            "`",
            ",",
            ".",
            "/",
            "Caps Lock",
        ][usize::from(key - 40)]
        .into(),
        58..=69 => format!("F{}", key - 57),
        70..=88 => [
            "Print Screen",
            "Scroll Lock",
            "Pause",
            "Insert",
            "Home",
            "Page Up",
            "Delete",
            "End",
            "Page Down",
            "Right",
            "Left",
            "Down",
            "Up",
            "Num Lock",
            "Num /",
            "Num *",
            "Num -",
            "Num +",
            "Num Enter",
        ][usize::from(key - 70)]
        .into(),
        89..=98 => format!("Num {}", (key - 88) % 10),
        99..=103 => ["Num .", "Non-US \\", "Menu", "Power", "Num ="][usize::from(key - 99)].into(),
        104..=115 => format!("F{}", key - 91),
        _ => format!("Key {key:02X}"),
    }
}

pub(crate) fn chord(mods: u8, key: u8) -> String {
    let mut parts: Vec<_> = [
        "Ctrl", "Shift", "Alt", "Win", "R Ctrl", "R Shift", "R Alt", "R Win",
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(bit, m)| (mods & (1 << bit) != 0).then_some(m))
    .collect();
    let name = key_name(key);
    if key != 0 {
        parts.push(&name);
    }
    parts.join(" + ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    pub profile: u8,
    pub slot: u8,
    pub shift: bool,
    pub action: Action,
    original: Block,
}

impl Edit {
    pub fn valid(&self) -> bool {
        (1..=5).contains(&self.profile)
            && usable(self.slot, self.shift, self.action)
            && self.action.encode().is_some()
            && !matches!(Action::decode(self.original), Action::Custom(_))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub profile: Option<u8>,
    pub note: String,
    bindings: Vec<Binding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding {
    slot: u8,
    shift: bool,
    original: Block,
    displayed: Action,
}

impl Buttons {
    fn binding(&self, slot: u8, shift: bool) -> Option<&Binding> {
        self.bindings
            .iter()
            .find(|b| (b.slot, b.shift) == (slot, shift))
    }

    pub fn get(&self, slot: u8, shift: bool) -> Option<Action> {
        self.binding(slot, shift).map(|b| b.displayed)
    }

    pub fn reason(&self, slot: u8, shift: bool) -> Option<&'static str> {
        if slot == 1 && !shift {
            return Some("Standard left click is protected.");
        }
        let Some(binding) = self.binding(slot, shift) else {
            return Some("Wake the mouse to read this assignment.");
        };
        match Action::decode(binding.original) {
            Action::Custom(_) => Some("This custom assignment is protected. Edit it in Synapse."),
            Action::Mouse(1) if !shift && self.get(1, false) != Some(Action::Mouse(1)) => {
                Some("This button provides your primary click.")
            }
            _ => None,
        }
    }

    pub fn editable(&self, slot: u8, shift: bool) -> bool {
        self.profile.is_some() && self.reason(slot, shift).is_none()
    }

    pub fn edit(&self, slot: u8, shift: bool, action: Action) -> Option<Edit> {
        let action = if action == Action::Default {
            default_action(slot)?
        } else {
            action
        };
        if !self.editable(slot, shift) || !usable(slot, shift, action) {
            return None;
        }
        action.encode()?;
        Some(Edit {
            profile: self.profile?,
            slot,
            shift,
            action,
            original: self.binding(slot, shift)?.original,
        })
    }

    pub fn preview(&mut self, edit: &Edit) {
        if self.edit(edit.slot, edit.shift, edit.action) == Some(*edit)
            && let Some(b) = self
                .bindings
                .iter_mut()
                .find(|b| (b.slot, b.shift) == (edit.slot, edit.shift))
        {
            b.displayed = edit.action;
        }
    }

    pub fn confirmed(&self, edit: &Edit) -> bool {
        self.profile == Some(edit.profile)
            && self
                .binding(edit.slot, edit.shift)
                .is_some_and(|b| Action::decode(b.original) == edit.action)
    }
}

fn args(profile: u8, slot: u8, shift: bool, block: Block) -> [u8; 10] {
    let mut args = [0; 10];
    args[..3].copy_from_slice(&[profile, slot, shift as u8]);
    args[3..].copy_from_slice(&block);
    args
}

fn unpack(r: &[u8; 90], profile: u8, slot: u8) -> Result<Block, String> {
    // Byte 10 is NOT a layer echo. Both layers of slot 60 return 0 but
    // different blocks, and both layers of slot 04 can return 1. Consecutive
    // getters always change slot or profile to detect a stale layer reply.
    if r[5] != 10 || r[8] != profile || r[9] != slot || r[10] > 1 {
        return Err("The mouse returned a different or incomplete button assignment.".into());
    }
    Ok(r[11..18].try_into().unwrap())
}

fn get(s: &Session, profile: u8, slot: u8, shift: bool) -> Result<Block, String> {
    let r = s.send(2, 0x8c, &args(profile, slot, shift, [0; 7]))?;
    unpack(&r, profile, slot)
}

fn check_profile(current: u8, expected: u8) -> Result<(), String> {
    if !(1..=5).contains(&expected) || current != expected {
        return Err("The active mouse profile changed. Wait for the assignments to update.".into());
    }
    Ok(())
}

fn snapshot(s: &Session) -> Result<Buttons, String> {
    let profile = s.active_profile()?;
    let mut buttons = Buttons {
        profile: Some(profile),
        ..Buttons::default()
    };
    let mut failed = 0;
    // Occasional unavailable controls don't prevent editing the others.
    'scan: for shift in [false, true] {
        for slot in SLOTS {
            match get(s, profile, slot, shift) {
                Ok(original) => buttons.bindings.push(Binding {
                    slot,
                    shift,
                    original,
                    displayed: Action::decode(original),
                }),
                Err(_) => {
                    failed += 1;
                    buttons.note =
                        "Some assignments could not be read. Move the mouse to wake it.".into();
                    if failed == 4 {
                        break 'scan;
                    }
                }
            }
        }
    }
    check_profile(s.active_profile()?, profile)?;
    Ok(buttons)
}

/// Run while Customize is visible. Avoid querying the 26
/// mappings with every battery poll or synchronous discovery.
pub(super) fn read(device: &Device, endpoints: &[HidEndpoint]) -> Buttons {
    if device.kind != Kind::Mouse || !matches!(device.pid, 0xaa | 0xab) {
        return Buttons::default();
    }
    Session::open(device, endpoints)
        .and_then(|s| snapshot(&s))
        .unwrap_or_else(|note| Buttons {
            note,
            ..Buttons::default()
        })
}

pub(super) fn apply(s: &Session, edit: &Edit) -> Result<(), String> {
    apply_when_idle(
        edit,
        || s.active_profile(),
        |p, slot, shift| get(s, p, slot, shift),
        |args| s.send(2, 0x0c, args).map(|_| ()),
        key_down,
        || std::thread::sleep(std::time::Duration::from_millis(10)),
    )
}

fn key_down(vk: u16) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    // SAFETY: Only query the current down bit of the outgoing assignment.
    unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
}

impl Edit {
    fn outgoing_keyboard(&self) -> Option<(u8, u8)> {
        let old = Action::decode(self.original);
        match old {
            Action::Keyboard(mods, key) if old != self.action => Some((mods, key)),
            _ => None,
        }
    }

    // A successful device readback establishes what the next scroll will
    // do, not whether Windows received the last key-up. Never synthesize a
    // release based on shared keyboard state.
    pub(crate) fn output_down(&self) -> bool {
        self.outgoing_keyboard()
            .is_some_and(|(mods, key)| crate::keyboard::usage::chord_down(mods, key, key_down))
    }

    pub(crate) fn output_warning(&self) -> Option<String> {
        let (mods, key) = self.outgoing_keyboard()?;
        Some(format!(
            "Key still held · Windows still reports {} down. Release the key. If it keeps repeating, reconnect the mouse or its receiver.",
            chord(mods, key)
        ))
    }
}

// The mouse generates the keyboard reports itself. Changing the assignment
// between make and break risks losing the release. A mouse wheel can produce
// several short presses in a row. Wait off the UI thread, before the final
// profile and layer checks, and sample once more immediately before SET.
fn apply_when_idle(
    edit: &Edit,
    profile: impl Fn() -> Result<u8, String>,
    read: impl Fn(u8, u8, bool) -> Result<Block, String>,
    write: impl FnOnce(&[u8; 10]) -> Result<(), String>,
    held: impl Fn(u16) -> bool,
    pause: impl Fn(),
) -> Result<(), String> {
    let Some((mods, key)) = edit.outgoing_keyboard() else {
        return apply_checked(edit, profile, read, write);
    };
    let down = || crate::keyboard::usage::chord_down(mods, key, &held);
    let mut quiet = 0;
    for _ in 0..60 {
        quiet = if down() { 0 } else { quiet + 1 };
        if quiet >= 11 {
            break;
        }
        pause();
    }
    apply_checked(edit, profile, read, |args| {
        // No synthetic key-up. The same key may be physically held on a
        // different keyboard. An already-applied change skips this closure.
        if quiet < 11 || down() {
            let control = if matches!(edit.slot, 9 | 10) {
                "Stop scrolling"
            } else {
                "Release the mouse button"
            };
            return Err(format!(
                "{control} and release {} before applying again. The assignment was left unchanged.",
                chord(mods, key)
            ));
        }
        write(args)
    })
}

fn apply_checked(
    edit: &Edit,
    profile: impl Fn() -> Result<u8, String>,
    read: impl Fn(u8, u8, bool) -> Result<Block, String>,
    write: impl FnOnce(&[u8; 10]) -> Result<(), String>,
) -> Result<(), String> {
    let Edit {
        profile: p,
        slot,
        shift,
        original,
        action,
    } = *edit;
    if !edit.valid() {
        return Err("This button assignment is unsupported or protected.".into());
    }
    let desired = action.encode().ok_or("Unsupported mouse action.")?;
    check_profile(profile()?, p)?;
    if !shift
        && Action::decode(original) == Action::Mouse(1)
        && (Action::decode(read(p, 1, false)?) != Action::Mouse(1)
            || Action::decode(read(0, 1, false)?) != Action::Mouse(1))
    {
        return Err("This button provides your primary click.".into());
    }
    let other = read(p, slot, !shift)?;
    let live = read(0, slot, shift)?;
    let stored = read(p, slot, shift)?;
    check_profile(profile()?, p)?;
    if stored != live {
        return Err("Live and onboard assignments differ. Close Synapse and wait for the updated assignments.".into());
    }
    // Retrying an already applied edit must never flash the mouse again.
    if Action::decode(stored) == action {
        return Ok(());
    }
    if stored != original {
        return Err(
            "The assignment changed since it was read. Wait for the assignments to update.".into(),
        );
    }
    write(&args(p, slot, shift, desired))?;
    let stored = read(p, slot, shift)?;
    let live = read(0, slot, shift)?;
    let unchanged = read(p, slot, !shift)? == other;
    check_profile(profile()?, p)?;
    if !unchanged {
        return Err("The other button layer changed during Apply. Check both assignments before trying again.".into());
    }
    if Action::decode(stored) != action || Action::decode(live) != action {
        return Err("The mouse did not confirm the live and saved assignment. Check the current assignment before trying again.".into());
    }
    Ok(())
}

#[cfg(any(test, feature = "visual-fixtures"))]
pub(crate) fn captured_buttons() -> Buttons {
    let mut b = Buttons {
        profile: Some(1),
        ..Buttons::default()
    };
    for shift in [false, true] {
        for slot in SLOTS {
            // Saved and effective blocks from a dock-connected 00AB.
            let raw = match (slot, shift) {
                (15, _) => [6, 1, 5, 1, 144, 1, 144],
                (52, _) => [14, 1, 104, 0, 20, 0, 0],
                (53, _) => [14, 1, 105, 0, 20, 0, 0],
                (106, false) => [2, 2, 0, 74, 0, 0, 0],
                (106, true) => [18, 1, 1, 0, 0, 0, 0],
                (96, false) => [2, 2, 0, 77, 0, 0, 0],
                (96, true) => [6, 1, 6, 0, 0, 0, 0],
                (14, _) => [7, 1, 4, 0, 0, 0, 0],
                _ => [1, 1, slot, 0, 0, 0, 0],
            };
            let mut r = [0; 90];
            r[5] = 10;
            r[8..18].copy_from_slice(&args(1, slot, slot == 4, raw));
            let original = unpack(&r, 1, slot).unwrap();
            b.bindings.push(Binding {
                slot,
                shift,
                original,
                displayed: Action::decode(original),
            });
            assert!(unpack(&r, 2, slot).is_err());
            assert!(unpack(&r, 1, slot + 1).is_err());
            r[5] = 9;
            assert!(unpack(&r, 1, slot).is_err());
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::captured_buttons as buttons;
    use super::*;
    use std::cell::Cell;

    fn wheel_restore(shift: bool, mods: u8) -> Edit {
        let mut b = buttons();
        let entry = b
            .bindings
            .iter_mut()
            .find(|b| b.slot == 10 && b.shift == shift)
            .unwrap();
        entry.displayed = Action::Keyboard(mods, 0x14); // Q
        entry.original = entry.displayed.encode().unwrap();
        b.edit(10, shift, Action::Default).unwrap()
    }

    #[test]
    fn restoring_scroll_down_waits_for_the_last_q_release_on_either_layer() {
        for shift in [false, true] {
            let e = wheel_restore(shift, 0);
            let tick = Cell::new(0);
            let sent = Cell::new(false);
            let original_other = [1, 1, 10, 0, 0, 0, 0];
            let result = apply_when_idle(
                &e,
                || Ok(1),
                |_, slot, layer| {
                    assert_eq!(slot, 10);
                    Ok(if layer != shift || sent.get() {
                        original_other
                    } else {
                        e.original
                    })
                },
                |raw| {
                    assert!(tick.get() >= 20);
                    assert_eq!(*raw, [1, 10, u8::from(shift), 1, 1, 10, 0, 0, 0, 0]);
                    assert!(!sent.replace(true));
                    Ok(())
                },
                |vk| {
                    assert_eq!(vk, 0x51);
                    matches!(tick.get(), 0..=3 | 9)
                },
                || tick.set(tick.get() + 1),
            );
            assert_eq!(result, Ok(()));
            assert!(sent.get());
        }
    }

    #[test]
    fn held_keys_and_a_new_press_during_profile_checks_block_the_setter() {
        for mode in 0..3 {
            let e = wheel_restore(false, if mode == 1 { 0x10 } else { 0 });
            let reading = Cell::new(false);
            let tick = Cell::new(0);
            let result = apply_when_idle(
                &e,
                || Ok(1),
                |_, _, _| {
                    reading.set(true);
                    Ok(e.original)
                },
                |_| panic!("must not change a held assignment"),
                |vk| match mode {
                    0 => vk == 0x51,
                    1 => vk == 0xa3,
                    _ => reading.get(),
                },
                || tick.set(tick.get() + 1),
            );
            assert!(result.unwrap_err().contains("Stop scrolling"));
            assert!(tick.get() <= 60);
        }
    }

    #[test]
    fn ordinary_scroll_edits_never_poll_the_keyboard() {
        let edit = buttons()
            .edit(10, false, Action::Keyboard(0, 0x14))
            .unwrap();
        let write = Cell::new(false);
        let outcome = apply_when_idle(
            &edit,
            || Ok(1),
            |_, _, shift| {
                Ok(if write.get() && !shift {
                    edit.action.encode().unwrap()
                } else {
                    edit.original
                })
            },
            |_| {
                write.set(true);
                Ok(())
            },
            |_| panic!("unrelated key poll"),
            || panic!("unrelated pause"),
        );
        assert_eq!(outcome, Ok(()));
        assert!(write.get());
    }

    #[test]
    fn held_key_does_not_rewrite_an_already_restored_profile() {
        let e = wheel_restore(false, 0);
        let result = apply_when_idle(
            &e,
            || Ok(1),
            |_, _, _| Ok(e.action.encode().unwrap()),
            |_| panic!("unexpected write"),
            |_| true,
            || {},
        );
        assert_eq!(result, Ok(()));
    }
    #[test]
    fn device_layers_keep_correct_offsets_and_control_names() {
        let b = buttons();
        assert_eq!(b.get(SCROLL_MODE, false).unwrap().label(), "Home");
        assert_eq!(b.get(96, false).unwrap().label(), "End");
        for slot in SLOTS {
            assert_eq!(b.get(slot, true), default_action(slot));
        }
        assert_eq!(b.get(PROFILE, false), Some(Action::CycleProfile));
        assert_eq!(b.get(15, false), Some(Action::Clutch(400)));
        assert_eq!(b.get(4, false), Some(Action::Mouse(4)));
    }

    #[test]
    fn choices_roundtrip_and_invalid_blocks_cannot_be_written() {
        let b = buttons();
        for shift in [false, true] {
            for slot in SLOTS {
                for a in actions(slot, shift) {
                    let e = b.edit(slot, shift, a).unwrap();
                    assert!(e.valid());
                    assert_eq!(Action::decode(e.action.encode().unwrap()), e.action);
                    let s = serde_json::to_string(&e).unwrap();
                    assert_eq!(serde_json::from_str::<Edit>(&s).unwrap(), e);
                }
            }
        }
        for a in [
            Action::Keyboard(0x05, 17),
            Action::Keyboard(0x80, 0),
            Action::Clutch(30000),
        ] {
            assert_eq!(Action::decode(a.encode().unwrap()), a);
        }
        for a in [
            Action::Mouse(52),
            Action::Keyboard(0, 0),
            Action::Keyboard(1, 2),
            Action::Clutch(99),
            Action::Clutch(30001),
        ] {
            assert!(b.edit(96, false, a).is_none());
        }
        for raw in [
            [3, 2, 15, 68, 0, 0, 0],
            [1, 1, 1, 2, 3, 0, 0],
            [6, 1, 5, 1, 144, 3, 32],
            [0xff; 7],
        ] {
            assert_eq!(Action::decode(raw), Action::Custom(raw));
            assert!(Action::decode(raw).encode().is_none());
            let mut e = b.edit(96, false, Action::Disabled).unwrap();
            e.original = raw;
            assert!(!e.valid());
        }
        assert!(b.edit(1, false, Action::Disabled).is_none());
        assert!(b.edit(1, true, Action::Keyboard(1, 6)).is_some());
    }

    #[test]
    fn staging_never_replaces_the_readback_or_another_layer() {
        let mut b = buttons();
        let one = b.edit(96, false, Action::Default).unwrap();
        b.preview(&one);
        let two = b.edit(96, false, Action::Media(0xcd)).unwrap();
        b.preview(&two);
        assert_eq!(b.get(96, false), Some(two.action));
        assert_eq!(b.get(96, true), Some(Action::Dpi(6)));
        assert_eq!(two.original, one.original);
        assert!(!b.confirmed(&two));
        let mut newer = buttons();
        newer.profile = Some(2);
        newer.preview(&two);
        assert_ne!(newer.get(96, false), Some(two.action));
    }

    #[test]
    fn unknown_stale_or_overridden_bindings_prepare_no_writes() {
        let e = buttons().edit(96, false, Action::DoubleClick).unwrap();
        let blocked = |_: &[u8; 10]| -> Result<(), String> { panic!("unexpected write") };
        for invalid in [
            Edit { slot: 1, ..e },
            Edit { profile: 0, ..e },
            Edit { profile: 2, ..e },
            Edit { slot: 0xff, ..e },
            Edit {
                original: [42; 7],
                ..e
            },
            Edit {
                action: Action::Custom([42; 7]),
                ..e
            },
        ] {
            assert!(apply_checked(&invalid, || Ok(1), |_, _, _| Ok(e.original), blocked).is_err());
        }
        assert!(apply_checked(&e, || Ok(1), |_, _, _| Ok([0; 7]), blocked).is_err());
        assert!(
            apply_checked(
                &e,
                || Ok(1),
                |p, _, _| Ok(if p == 0 { [0; 7] } else { e.original }),
                blocked
            )
            .is_err()
        );
        let profile = Cell::new(1);
        assert!(
            apply_checked(
                &e,
                || Ok(profile.replace(2)),
                |_, _, _| Ok(e.original),
                blocked
            )
            .is_err()
        );
        assert!(
            apply_checked(
                &e,
                || Ok(1),
                |_, _, _| Ok(e.action.encode().unwrap()),
                blocked
            )
            .is_ok()
        );
    }

    #[test]
    fn confirms_only_a_saved_and_live_edit_with_untouched_other_layer() {
        let b = buttons();
        let e = b.edit(106, true, Action::Keyboard(3, 0x17)).unwrap();
        for fail in 0..=3 {
            let sent = Cell::new(false);
            let read = |p, slot, shift| {
                let before = b.binding(slot, shift).unwrap().original;
                if !sent.get() || !shift && fail != 3 || fail == 1 && p == 0 || fail == 2 && p == 1
                {
                    Ok(before)
                } else {
                    Ok(e.action.encode().unwrap())
                }
            };
            let outcome = apply_checked(
                &e,
                || Ok(1),
                read,
                |raw| {
                    assert_eq!(*raw, [1, 106, 1, 2, 2, 3, 0x17, 0, 0, 0]);
                    sent.set(true);
                    Ok(())
                },
            );
            assert_eq!(outcome.is_ok(), fail == 0);
            assert!(sent.get());
        }
    }
}

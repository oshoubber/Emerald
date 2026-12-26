//! Session-only Windows software keyboard rules. A low-level hook has no device
//! ID: a supported keyboard's presence gates these rules, which affect the entire desktop.
pub fn supports_pid(pid: u16) -> bool {
    crate::hardware::keyboard_product(pid)
}

mod engine;
mod runtime;
mod turbo;
pub use turbo::{Pulse, Turbo};
#[cfg(test)]
mod tests;
pub(crate) mod usage;

pub use runtime::Runtime;
pub(crate) use runtime::source_key;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseAction {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
}

impl MouseAction {
    pub const ALL: [Self; 9] = [
        Self::Left,
        Self::Right,
        Self::Middle,
        Self::Back,
        Self::Forward,
        Self::ScrollUp,
        Self::ScrollDown,
        Self::ScrollLeft,
        Self::ScrollRight,
    ];

    fn button(self) -> Option<u16> {
        match self {
            Self::Left => Some(VK_LBUTTON),
            Self::Right => Some(VK_RBUTTON),
            Self::Middle => Some(VK_MBUTTON),
            Self::Back => Some(VK_XBUTTON1),
            Self::Forward => Some(VK_XBUTTON2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Assignment {
    Mouse(MouseAction),
    Turbo(Turbo),
    Macro(String),
    Profile(String),
    Effect(crate::model::Effect, [u8; 3]),
    // Keep numeric assignments (including zero for Disabled) in their
    // original on-disk format, also inside saved profiles.
    #[serde(untagged)]
    Key(u16),
}

impl Assignment {
    fn valid(&self) -> bool {
        match self {
            Self::Key(key) => *key == 0 || supported_key(*key),
            Self::Turbo(turbo) => turbo.valid(),
            Self::Macro(name) | Self::Profile(name) => !name.trim().is_empty(),
            _ => true,
        }
    }
}

pub const MAX_PAIRS: usize = 16;
pub const NUM_ENTER: u16 = 256;
pub const KEY_COLUMNS: usize = 22;

// The art uses the keyboard's LED indices, including gaps. These are Windows
// virtual keys for the controls at the same positions on the ANSI layout.
pub const KEY_ROWS: [[u16; KEY_COLUMNS]; 6] = [
    [
        0, 0x1B, 0, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x7B, 0x2C,
        0x91, 0x13, 0xB1, 0xB3, 0xB0, 0xAD,
    ],
    [
        0, 0xC0, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0xBD, 0xBB, 0x08,
        0x2D, 0x24, 0x21, 0x90, 0x6F, 0x6A, 0x6D,
    ],
    [
        0, 0x09, 0x51, 0x57, 0x45, 0x52, 0x54, 0x59, 0x55, 0x49, 0x4F, 0x50, 0xDB, 0xDD, 0xDC,
        0x2E, 0x23, 0x22, 0x67, 0x68, 0x69, 0x6B,
    ],
    [
        0, 0x14, 0x41, 0x53, 0x44, 0x46, 0x47, 0x48, 0x4A, 0x4B, 0x4C, 0xBA, 0xDE, 0, 0x0D, 0, 0,
        0, 0x64, 0x65, 0x66, 0,
    ],
    [
        0, 0xA0, 0, 0x5A, 0x58, 0x43, 0x56, 0x42, 0x4E, 0x4D, 0xBC, 0xBE, 0xBF, 0, 0xA1, 0, 0x26,
        0, 0x61, 0x62, 0x63, NUM_ENTER,
    ],
    [
        0, 0xA2, 0x5B, 0xA4, 0, 0, 0x20, 0, 0, 0, 0xA5, 0, 0, 0x5D, 0xA3, 0x25, 0x28, 0x27, 0,
        0x60, 0x6E, 0,
    ],
];
const COUNT: usize = NUM_ENTER as usize + 1;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamingMode {
    #[default]
    Off,
    Always,
    GameOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub remaps_enabled: bool,
    pub layer_key: u16,
    pub standard: BTreeMap<u16, Assignment>,
    pub hypershift: BTreeMap<u16, Assignment>,
    pub gaming: GamingMode,
    pub games: Vec<std::path::PathBuf>,
    pub block_alt_tab: bool,
    pub block_alt_f4: bool,
    pub snap_enabled: bool,
    pub snap_pairs: Vec<[u16; 2]>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            remaps_enabled: false,
            layer_key: VK_CAPITAL,
            standard: BTreeMap::new(),
            hypershift: BTreeMap::new(),
            gaming: GamingMode::Off,
            games: Vec::new(),
            block_alt_tab: false,
            block_alt_f4: false,
            snap_enabled: false,
            snap_pairs: vec![[VK_A, VK_D]],
        }
    }
}

// VKs with ordinary down/up events. Pause, Fn and device-specific HID reports
// cannot reliably act as held keys. Only destinations may use zero (disabled).
pub fn supported_key(key: u16) -> bool {
    matches!(key, VK_BACK | VK_TAB | VK_RETURN | VK_CAPITAL | VK_ESCAPE
        | VK_SPACE..=VK_DOWN | VK_SNAPSHOT..=VK_DELETE | VK_0..=VK_9
        | VK_A..=VK_APPS | VK_NUMPAD0..=VK_F24 | VK_NUMLOCK | VK_SCROLL
        | VK_LSHIFT..=VK_LAUNCH_APP2 | VK_OEM_1..=VK_OEM_3
        | VK_OEM_4..=VK_OEM_8 | VK_OEM_102 | NUM_ENTER)
}

pub fn snap_supported(key: u16) -> bool {
    supported_key(key)
        && !matches!(key, VK_CAPITAL | VK_NUMLOCK | VK_SCROLL | VK_LWIN..=VK_APPS
            | VK_LSHIFT..=VK_RMENU)
}

pub fn source_supported(key: u16) -> bool {
    // Windows toggles Num Lock before low-level hooks run.
    supported_key(key) && key != VK_NUMLOCK
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if !source_supported(self.layer_key) {
            return Err("Choose a supported Hypershift key.".into());
        }
        for layer in [&self.standard, &self.hypershift] {
            if !self.hypershift.is_empty() && layer.contains_key(&self.layer_key) {
                return Err("The Hypershift key cannot also have an assignment.".into());
            }
            if layer
                .iter()
                .any(|(&from, to)| !source_supported(from) || !to.valid())
            {
                return Err("One of the key assignments is unsupported.".into());
            }
        }
        if self.snap_pairs.len() > MAX_PAIRS {
            return Err(format!("Snap Tap supports up to {MAX_PAIRS} pairs."));
        }
        let mut seen = [false; COUNT];
        for &key in self.snap_pairs.iter().flatten() {
            if !snap_supported(key) {
                return Err("Choose a supported Snap Tap key.".into());
            }
            if std::mem::replace(&mut seen[usize::from(key)], true) {
                return Err("Each Snap Tap key must appear only once.".into());
            }
        }
        Ok(())
    }

    pub(crate) fn has_rules(&self) -> bool {
        self.gaming != GamingMode::Off
            || (self.remaps_enabled && (!self.standard.is_empty() || !self.hypershift.is_empty()))
            || (self.snap_enabled && !self.snap_pairs.is_empty())
    }
}

//! One foreground key press, forwarded by Emerald's existing window subclass.
//! We need the Windows key code for the numpad and left/right modifiers.
use super::*;
pub(super) use crate::keyboard::usage::vk;
use crate::keyboard::{
    source_key, supported_key,
    usage::{MODS, usage},
};
use std::cell::Cell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static PRESS: Cell<Option<(u8,u16)>> = const { Cell::new(None) };
}

pub(crate) fn disarm() {
    ARMED.set(false);
    PRESS.set(None);
}

fn normalize(vk: u16, lp: isize) -> u16 {
    let extended = lp & (1 << 24) != 0;
    let scan = ((lp >> 16) & 255) as u32;
    match vk {
        16 => {
            if scan == 0x36 {
                0xa1
            } else {
                0xa0
            }
        }
        17 => {
            if extended {
                0xa3
            } else {
                0xa2
            }
        }
        18 => {
            if extended {
                0xa5
            } else {
                0xa4
            }
        }
        _ => source_key(vk, extended, scan),
    }
}
pub(crate) fn window_key(key: u16, lp: isize) {
    // Escape closes, Tab moves focus. Both are selectable on the board.
    if !ARMED.get() || lp & (1 << 30) != 0 || matches!(key, 9 | 27) {
        return;
    }
    let key = normalize(key, lp);
    let mut mods = 0;
    for (i, m) in MODS.iter().enumerate() {
        // SAFETY: GetKeyState reads only the current thread's message state.
        if *m == key || unsafe { GetKeyState(*m as i32) } < 0 {
            mods |= 1 << i;
        }
    }
    PRESS.set(Some((mods, key)));
}

impl Editor {
    pub(super) fn arm(&self, focused: bool) {
        if focused && self.listening && self.category == Category::Keyboard {
            ARMED.set(true)
        } else {
            disarm()
        }
    }
    pub(in crate::app) fn capture(&mut self, input: &mut RawInput, blocked: bool) {
        if !input.focused || blocked || !ARMED.get() {
            if !input.focused || blocked {
                self.listening = false;
            }
            disarm();
            return;
        }
        if let Some((mods, key)) = PRESS.take() {
            self.press(mods, key);
        }
        // Don't let shortcuts activate controls, paste text or zoom the app.
        input.events.retain(|e| match e {
            Event::Key {
                key, pressed: true, ..
            } => matches!(key, Key::Escape | Key::Tab),
            Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::Zoom(_) => false,
            _ => true,
        });
        if input.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Tab,
                    pressed: true,
                    ..
                }
            )
        }) {
            self.listening = false;
            disarm();
        }
    }
    fn press(&mut self, mods: u8, key: u16) {
        let id = usage(key);
        self.error = None;
        self.choice = if self.mouse() {
            id.map(|id| Value::Mouse(Action::Keyboard(mods, if id >= 224 { 0 } else { id })))
        } else if supported_key(key)
            && (mods == 0 || (mods.count_ones() == 1 && MODS.contains(&key)))
        {
            Some(Value::Key(Some(Assignment::Key(key))))
        } else {
            None
        };
        if self.choice.is_none() {
            self.error = Some(if self.mouse() {
                "Choose a supported key below."
            } else {
                "Choose a single key, or use a macro for shortcuts."
            });
        }
        if let Some(id) = id
            && id < 224
        {
            self.extended = !MAIN.iter().any(|r| r.contains(&id));
        }
    }
    pub(super) fn selected(&self, id: u8) -> bool {
        match &self.choice {
            Some(Value::Mouse(Action::Keyboard(m, k))) => {
                if id >= 224 {
                    m & (1 << (id - 224)) != 0
                } else {
                    *k == id
                }
            }
            Some(Value::Key(Some(Assignment::Key(k)))) => *k == vk(id),
            _ => false,
        }
    }
    pub(super) fn pick(&mut self, id: u8) {
        self.error = None;
        self.listening = false;
        if self.mouse() {
            let (mut mods, mut key) = match self.choice {
                Some(Value::Mouse(Action::Keyboard(m, k))) => (m, k),
                _ => (0, 0),
            };
            if id >= 224 {
                mods ^= 1 << (id - 224)
            } else {
                key = if key == id { 0 } else { id };
            }
            self.choice =
                (mods != 0 || key != 0).then_some(Value::Mouse(Action::Keyboard(mods, key)));
        } else if supported_key(vk(id)) {
            self.choice = (!self.selected(id)).then_some(Value::Key(Some(Assignment::Key(vk(id)))));
        }
    }
}
pub(super) const MAIN: [&[u8]; 6] = [
    &[41, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 76],
    &[53, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 42],
    &[43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 49],
    &[57, 4, 22, 7, 9, 10, 11, 13, 14, 15, 51, 52, 40],
    &[225, 29, 27, 6, 25, 5, 17, 16, 54, 55, 56, 229, 82],
    &[224, 227, 226, 44, 230, 228, 80, 81, 79],
];
pub(super) const EXTENDED: [&[u8]; 11] = [
    &[104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115],
    &[70, 71, 72],
    &[83, 84, 85, 86],
    &[73, 74, 75],
    &[95, 96, 97, 87],
    &[76, 77, 78],
    &[92, 93, 94, 103],
    &[224, 225, 226, 227],
    &[89, 90, 91, 88],
    &[228, 229, 230, 231],
    &[98, 99, 100, 102, 50, 101],
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_mouse_usages_have_a_button_and_roundtrip() {
        for id in (4..=115).chain(224..=231) {
            assert!(
                MAIN.iter()
                    .chain(EXTENDED.iter())
                    .any(|row| row.contains(&id))
            );
            if vk(id) != 0 {
                assert_eq!(usage(vk(id)), Some(id));
            }
        }
        assert_eq!(usage(normalize(13, 1 << 24)), Some(88));
        assert_eq!(usage(normalize(17, 1 << 24)), Some(228));
        assert_eq!(usage(normalize(16, 0x36 << 16)), Some(229));
        assert_eq!(usage(normalize(0x25, 0x4b << 16)), Some(92));
    }
    #[test]
    fn captures_only_when_armed_and_foreground() {
        let mut e = super::super::test_editor();
        let mut input = RawInput {
            focused: true,
            ..Default::default()
        };
        window_key(65, 0);
        e.capture(&mut input, false);
        assert!(e.choice.is_none());
        e.arm(true);
        window_key(65, 0);
        window_key(66, 1 << 30);
        window_key(27, 0);
        e.capture(&mut input, false);
        assert!(e.selected(4));
        PRESS.set(Some((3, 80)));
        e.capture(&mut input, false);
        assert_eq!(e.choice, Some(Value::Mouse(Action::Keyboard(3, 19))));
        assert!(e.selected(224) && e.selected(225) && e.selected(19));
        window_key(66, 0);
        input.focused = false;
        e.capture(&mut input, false);
        assert!(e.selected(19) && !e.listening && !ARMED.get());
        e.pick(224);
        e.pick(225);
        e.pick(19);
        assert!(e.choice.is_none());
        e.pick(228);
        e.pick(41);
        assert_eq!(e.choice, Some(Value::Mouse(Action::Keyboard(16, 41))));
    }
}

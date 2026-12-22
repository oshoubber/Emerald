//! USB keyboard usages shared by the assignment editor and mouse write guard.
use super::NUM_ENTER;

pub(crate) const MODS: [u16; 8] = [0xa2, 0xa0, 0xa4, 0x5b, 0xa3, 0xa1, 0xa5, 0x5c];
// Windows virtual keys indexed by USB keyboard usage 04..73. Zero entries
// are available to the mouse through the on-screen keyboard only.
const VK: [u16; 112] = [
    65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88,
    89, 90, 49, 50, 51, 52, 53, 54, 55, 56, 57, 48, 13, 27, 8, 9, 32, 0xbd, 0xbb, 0xdb, 0xdd, 0xdc,
    0, 0xba, 0xde, 0xc0, 0xbc, 0xbe, 0xbf, 20, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121,
    122, 123, 44, 145, 19, 45, 36, 33, 46, 35, 34, 39, 37, 40, 38, 144, 111, 106, 109, 107,
    NUM_ENTER, 97, 98, 99, 100, 101, 102, 103, 104, 105, 96, 110, 0xe2, 0x5d, 0, 0, 124, 125, 126,
    127, 128, 129, 130, 131, 132, 133, 134, 135,
];
pub(crate) fn vk(id: u8) -> u16 {
    match id {
        224..=231 => MODS[(id - 224) as usize],
        4..=115 => VK[(id - 4) as usize],
        _ => 0,
    }
}
pub(crate) fn usage(key: u16) -> Option<u8> {
    if key == 0 {
        return None;
    }
    MODS.iter()
        .position(|&v| v == key)
        .map(|i| 224 + i as u8)
        .or_else(|| VK.iter().position(|&v| v == key).map(|i| 4 + i as u8))
}

pub(crate) fn chord_down(mods: u8, id: u8, held: impl Fn(u16) -> bool) -> bool {
    if MODS
        .iter()
        .enumerate()
        .any(|(i, &m)| mods & (1 << i) != 0 && held(m))
    {
        return true;
    }
    // Windows reports either Enter as VK_RETURN and may report the
    // navigation cluster for a numpad digit when Num Lock is off.
    let key = vk(id);
    match key {
        0 => false,
        NUM_ENTER => held(0x0d),
        0x60..=0x69 => {
            const NAV: [u16; 10] = [0x2d, 0x23, 0x28, 0x22, 0x25, 0x0c, 0x27, 0x24, 0x26, 0x21];
            held(key) || held(NAV[(key - 0x60) as usize])
        }
        0x6e => held(key) || held(0x2e),
        _ => held(key),
    }
}

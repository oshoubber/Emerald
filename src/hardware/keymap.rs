//! Studio's ANSI scene slots stay stable across transports. Only translate to
//! physical USB rows at the hardware boundary. Dimensions and transactions:
//! openrazer/driver/razerkbd_driver.c and daemon/.../hardware/keyboards.py.
//! ANSI offsets: OpenRGB Controllers/RazerController/RazerDevices.cpp.
use crate::keyboard::KEY_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Elite,
    V3,
    Shifted,
    ShiftedMedia,
    Cynosa,
    Plain,
    Pro,
    HuntsmanV2,
    DeathStalker,
    Tkl,
    PlainTkl,
    LowTkl,
    V4Tkl,
    Mini,
    Mini65,
    Macro,
    MacroX,
    Grid,
    Pad,
    Strip,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Board {
    shape: Shape,
    pub rows: usize,
    pub cols: usize,
}

pub(crate) fn board(pid: u16) -> Option<Board> {
    use Shape::*;
    // Only key rows on boards with extra edge / wrist-rest lighting.
    let (shape, rows, cols) = match pid {
        0x0228 => (Elite, 6, 22),
        0x0241 | 0x024e => (V3, 6, 22),
        0x021e | 0x0227 | 0x02a6 | 0x02cf => (Shifted, 6, 22),
        0x0226 | 0x025d | 0x025e | 0x0266 => (ShiftedMedia, 6, 22),
        0x022a | 0x022c => (Cynosa, 6, 22),
        0x025a | 0x025c => (Pro, 6, 22),
        0x026c => (HuntsmanV2, 6, 22),
        0x0290 | 0x0292 => (Plain, 6, 22),
        0x0295 => (DeathStalker, 6, 22),
        0x0243 | 0x0a24 => (Tkl, 6, 18),
        0x02a7 | 0x02ea => (Tkl, 6, 22),
        0x026b => (PlainTkl, 6, 18),
        0x0296 | 0x0298 => (LowTkl, 6, 17),
        0x02d2 | 0x02d4 | 0x02d5 | 0x02d7 => (V4Tkl, 6, 18),
        0x0257 | 0x0282 | 0x02b0 => (Mini, 5, 15),
        0x0258 | 0x0271 => (Mini65, 5, 16),
        0x0287 | 0x028d => (Macro, 6, 23),
        0x0293 => (MacroX, 6, 22),
        // Hardware zones, or matrices without a reliable ANSI legend.
        0x022b => (Pad, 4, 6),
        0x0244 => (Pad, 1, 21),
        0x028f | 0x02a1 => (Strip, 1, 10),
        0x02a3 => (Strip, 1, 8),
        0x0294 | 0x02a2 => (Strip, 1, 1),
        0x02a5 | 0x02cd => (Grid, 6, 16),
        0x02b9 | 0x02ba => (Grid, 5, 14),
        0x02e3 => (Grid, 5, 16),
        0x0269 => (Grid, 5, 15),
        _ => return None,
    };
    Some(Board { shape, rows, cols })
}

impl Board {
    pub fn named_keys(self) -> bool {
        !matches!(self.shape, Shape::Grid | Shape::Pad | Shape::Strip)
    }
    pub fn keypad(self) -> bool {
        self.shape == Shape::Pad
    }
    pub fn macro_column(self) -> bool {
        matches!(self.shape, Shape::Macro | Shape::MacroX)
    }
    pub fn len(self) -> usize {
        if self.named_keys() {
            132
        } else if self.keypad() {
            21
        } else {
            self.rows * self.cols
        }
    }
    pub fn display_size(self) -> (usize, usize) {
        if self.keypad() {
            (4, 6)
        } else {
            (self.rows, self.cols)
        }
    }
    pub fn display_cell(self, led: usize) -> (usize, usize) {
        if self.keypad() {
            ((led / 5).min(3), if led == 20 { 5 } else { led % 5 })
        } else {
            (led / self.cols, led % self.cols)
        }
    }

    // Return the physical cell only if the key is present. Scene positions
    // for the dedicated macro column occupy unused ANSI column-zero slots.
    pub fn cell(self, led: usize) -> Option<(usize, usize)> {
        use Shape::*;
        if led >= self.len() {
            return None;
        }
        if !self.named_keys() {
            return Some(if self.keypad() && self.rows == 4 {
                self.display_cell(led)
            } else {
                (led / self.cols, led % self.cols)
            });
        }
        let (r, c) = (led / 22, led % 22);
        if c == 0 && self.macro_column() {
            return Some((r, usize::from(self.shape == Macro)));
        }
        if KEY_ROWS[r][c] == 0 && !matches!(led, 121 | 122) {
            return None;
        }
        let media = matches!(led, 18..=21);
        let pad = r > 0 && c >= 18;
        // The original Elite shifts Space and Alt left to fit the logo.
        let base = match led {
            116 => 6,
            120 => 10,
            _ => c - 1,
        };
        let cell = match self.shape {
            Elite => (r, c),
            V3 if !media => (r, c),
            Pro if led == 121 => (3, 14),
            Pro if media => (r, c),
            Cynosa if led == 121 => (0, 20),
            Macro if led != 121 => (r, base + 2),
            ShiftedMedia if led != 121 => (r, base + 1),
            Shifted | Cynosa | MacroX if !media && led != 121 => (r, base + 1),
            Tkl if !media && !pad && led != 121 => (r, base + 1),
            PlainTkl | LowTkl | V4Tkl if !media && !pad && led != 121 => {
                if self.shape == LowTkl && (15..=17).contains(&led) {
                    return None;
                }
                let gap = self.shape == V4Tkl
                    && matches!((r, base), (0, 10..) | (1 | 2 | 4, 14..) | (5, 5..));
                (r, base + usize::from(gap))
            }
            DeathStalker if r == 1 && base >= 13 => (r, base + 1),
            HuntsmanV2 if led != 121 => (r, base),
            Plain | DeathStalker | Pro if !media && led != 121 => (r, base),
            Mini | Mini65 if led == 1 => (0, usize::from(self.shape == Mini)),
            Mini if r > 0 && (1..=14).contains(&c) && !matches!(led, 23 | 121) => (r - 1, base + 1),
            Mini65 => match led {
                36 => (0, 14),
                59 => (0, 15),
                39 => (1, 15),
                61 => (2, 15),
                37 => (3, 14),
                104 => (3, 15),
                121 => (4, 7),
                124..=127 => (4, led - 112),
                _ if r > 0 && c <= 14 && !matches!(led, 23 | 123) => (r - 1, base),
                _ => return None,
            },
            _ => return None,
        };
        (cell.0 < self.rows && cell.1 < self.cols).then_some(cell)
    }
}

pub(crate) fn has_matrix_slot(pid: u16, led: usize) -> bool {
    board(pid).is_none_or(|b| b.cell(led).is_some())
}
pub(crate) fn keyboard_matrix(pid: u16) -> bool {
    board(pid).is_some()
}

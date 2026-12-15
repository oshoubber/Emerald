//! Controller landmarks shared by the machined parts and their button map.
//! Physical coordinates only. These slot numbers never go to a device.
use super::products::Wolverine;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Control {
    A = 1,
    B,
    X,
    Y,
    Left,
    Right,
    Pad,
    Guide,
    View,
    Menu,
    Share,
    Function,
    Lb,
    Rb,
    Lt,
    Rt,
    M1,
    M2,
    M3,
    M4,
    M5,
    M6,
}
use Control::*;
const FRONT: [Control; 12] = [
    A, B, X, Y, Left, Right, Pad, Guide, View, Menu, Share, Function,
];
const REAR: [Control; 10] = [Rb, Lb, Rt, Lt, M2, M1, M4, M3, M6, M5];

impl Wolverine {
    pub fn controls(self, back: bool) -> &'static [Control] {
        if back {
            &REAR[..6 + self.paddles()]
        } else if matches!(self, Self::Ultimate | Self::Tournament) {
            &FRONT[..10]
        } else {
            &FRONT
        }
    }
}
impl Control {
    pub fn legend(self) -> &'static str {
        match self {
            Lb => "LB",
            Rb => "RB",
            Lt => "LT",
            Rt => "RT",
            _ => self.label(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            A => "A",
            B => "B",
            X => "X",
            Y => "Y",
            Left => "Left stick",
            Right => "Right stick",
            Pad => "D-pad",
            Guide => "Home",
            View => "View",
            Menu => "Menu",
            Share => "Share",
            Function => "Function",
            Lb => "Left bumper",
            Rb => "Right bumper",
            Lt => "Left trigger",
            Rt => "Right trigger",
            M1 => "M1",
            M2 => "M2",
            M3 => "M3",
            M4 => "M4",
            M5 => "M5",
            M6 => "M6",
        }
    }
    // Centre of each exposed contact surface in the unrotated model.
    pub fn anchor(self, variant: Wolverine) -> [f32; 3] {
        match self {
            A => [42., -1., 18.5],
            B => [55., -14., 18.5],
            X => [29., -14., 18.5],
            Y => [42., -27., 18.5],
            Left => [-44., -16., 30.],
            Right => [21., 6., 30.],
            Pad => [-21., 6., 20.],
            Guide => [0., -30., 18.],
            View => [-16., -18., 18.],
            Menu => [16., -18., 18.],
            Share => [0., -7., 18.],
            Function => [0., 9., 18.],
            Lb | Rb => [if self == Lb { -44. } else { 44. }, -44., -3.],
            Lt | Rt => [if self == Lt { -46. } else { 46. }, -30., -24.],
            M1 | M2 => [if self == M1 { -26. } else { 26. }, -43., -3.],
            M3 | M4 | M5 | M6 => {
                let sign = if matches!(self, M3 | M5) { -1. } else { 1. };
                let offset = if variant.modern() { 38. } else { 20. };
                if matches!(self, M3 | M4) {
                    [offset * sign, -13., -20.]
                } else {
                    [(offset + 5.) * sign, 5., -20.]
                }
            }
        }
    }
    pub fn radius(self) -> f32 {
        match self {
            Left | Right | Pad | Lt | Rt => 11.,
            Lb | Rb => 9.,
            A | B | X | Y | Guide => 6.,
            View | Menu | Share | Function => 5.,
            _ => 7.,
        }
    }
}

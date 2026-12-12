//! Only present a spatial preview when the physical model is known.
use crate::model::{Device, Kind};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Product {
    Basilisk,
    Keyboard,
    Dock,
    Stand,
    Mic,
    Firefly,
    Extended,
}

impl Product {
    pub fn identify(d: &Device) -> Option<Self> {
        Some(match (d.kind, d.pid) {
            _ if d.basilisk() => Self::Basilisk,
            _ if d.blackwidow() => Self::Keyboard,
            _ if d.seiren() => Self::Mic,
            (Kind::Dock, 0x00a4) => Self::Dock,
            (Kind::Dock, 0x0f08) => Self::Stand,
            (Kind::Mat, 0x0c04) => Self::Firefly,
            (Kind::Mat, 0x0c02) => Self::Extended,
            _ => return None,
        })
    }
}
#[test]
fn unknown_hardware_keeps_its_generic_icon() {
    let keyboard = |pid| Device {
        kind: Kind::Keyboard,
        pid,
        ..Device::default()
    };
    assert_eq!(
        Product::identify(&keyboard(0x0228)),
        Some(Product::Keyboard)
    );
    assert_eq!(Product::identify(&keyboard(0x028d)), None);
}

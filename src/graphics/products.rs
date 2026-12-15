//! Visual identity only. A shared shell must never grant another device's HID routes.
use crate::model::{Device, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Board {
    Full,
    Elite,
    Macro,
    MacroPro,
    Tkl,
    Compact75,
    Compact65,
    Mini,
}

impl Board {
    pub fn width(self) -> f32 {
        match self {
            Self::Full | Self::Elite => 456.,
            Self::Macro | Self::MacroPro => 480.,
            Self::Tkl => 376.,
            Self::Compact75 | Self::Compact65 => 324.,
            Self::Mini => 300.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mouse {
    Basilisk,
    Standard,
    Symmetric,
    Ergonomic,
    Compact,
    Mmo,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Headset {
    Round,
    Kitty,
    Aviator,
    Oval,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Wolverine {
    Ultimate,
    Tournament,
    V2,
    Chroma,
    V3,
    V3Tournament,
}

impl Wolverine {
    pub fn paddles(self) -> usize {
        match self {
            Self::V2 => 0,
            Self::Tournament => 2,
            _ => 4,
        }
    }

    pub fn modern(self) -> bool {
        matches!(self, Self::V3 | Self::V3Tournament)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Product {
    Controller(Wolverine),
    Mouse(Mouse),
    Keyboard(Board),
    Laptop,
    Keypad,
    Dock,
    Cradle,
    Stand,
    RoundStand,
    LaptopStand,
    Hub,
    Mic,
    DesktopMic { mini: bool },
    Headset(Headset),
    Speakers,
    Soundbar,
    Earbuds,
    Firefly,
    Extended,
    Pad,
    Bungee,
    Monitor,
    Tower,
    Module,
}

fn contains(label: &str, part: &str) -> bool {
    label
        .as_bytes()
        .windows(part.len())
        .any(|s| s.eq_ignore_ascii_case(part.as_bytes()))
}

impl Product {
    #[cfg(test)]
    pub fn samples() -> Vec<Self> {
        let mut models = vec![Self::Mic];
        for d in (0..=u16::MAX).filter_map(crate::hardware::preview_device) {
            let product = Self::identify(&d);
            if !models.contains(&product) {
                models.push(product);
            }
        }
        for name in [
            "Seiren Mini",
            "Seiren X",
            "BlackShark",
            "Barracuda",
            "Hammerhead",
            "Leviathan",
        ] {
            models.push(Self::from_label(name, Kind::Other));
        }
        models
    }

    pub const BASILISK: Self = Self::Mouse(Mouse::Basilisk);
    pub fn identify(d: &Device) -> Self {
        use Kind::*;
        let name = d.name.strip_prefix("Razer ").unwrap_or(&d.name);
        match (d.kind, d.pid) {
            (Mouse, 0x00b3) => Self::Module,
            (Mouse, _) => Self::mouse(name, d.basilisk()),
            (Keyboard, _) => Self::keyboard(name, d.blackwidow()),
            (Mat, 0x0c02 | 0x0c05 | 0x0c06) => Self::Extended,
            (Mat, _) if name.contains("Extended") || name.contains("3XL") => Self::Extended,
            (Mat, _) => Self::Firefly,
            (Dock, 0x007e) => Self::Cradle,
            (Dock, 0x0f08) => Self::Stand,
            (Dock, 0x0f20) => Self::RoundStand,
            (Dock, 0x0f0d | 0x0f2b) => Self::LaptopStand,
            (Dock, 0x0f21) => Self::Hub,
            (Dock, _) => Self::Dock,
            (Audio, 0x056f) => Self::Mic,
            (Audio, 0x0517 | 0x0518) => Self::Speakers,
            (Audio, 0x0560 | 0x0f19) => Self::Headset(Headset::Kitty),
            (Other, 0x0f26 | 0x0f07) => Self::Pad,
            (Other, 0x0f12 | 0x0f28) => Self::Monitor,
            (Other, 0x0f1d) => Self::Bungee,
            (Other, 0x0215 | 0x0f13 | 0x0f17 | 0x0f1a) => Self::Tower,
            (Other, 0x0f09 | 0x0f1f) => Self::Module,
            (Other | Audio, _) => Self::from_label(name, d.kind),
        }
    }

    fn keyboard(name: &str, elite: bool) -> Self {
        let has = |part| contains(name, part);
        let layout = if elite {
            Board::Elite
        } else if has("Blade") || has("Book ") {
            return Self::Laptop;
        } else if has("Tartarus") || has("Orbweaver") || has("Nostromo") {
            return Self::Keypad;
        } else if has("TKL")
            || has("Tenkeyless")
            || has("Tournament Edition")
            || has("BlackWidow Lite")
        {
            Board::Tkl
        } else if has("75%") || has("Joro") {
            Board::Compact75
        } else if has("65%") || (has("Mini") && has("BlackWidow")) {
            Board::Compact65
        } else if has("Mini") || has("60%") {
            Board::Mini
        } else if has("BlackWidow V4 Pro") {
            Board::MacroPro
        } else if has("BlackWidow V4") {
            Board::Macro
        } else if has("BlackWidow V3 Pro") || has("Huntsman Elite") {
            Board::Elite
        } else {
            Board::Full
        };
        Self::Keyboard(layout)
    }

    fn mouse(name: &str, basilisk: bool) -> Self {
        let has = |part| contains(name, part);
        if basilisk || has("Basilisk") {
            return Self::BASILISK;
        }
        Self::Mouse(if has("Vertical") {
            Mouse::Vertical
        } else if has("Naga") {
            Mouse::Mmo
        } else if has("Mini") || has("Orochi") || has("Atheris") {
            Mouse::Compact
        } else if has("Viper") || has("Cobra") || has("Lancehead") {
            Mouse::Symmetric
        } else if has("DeathAdder") || has("Mamba") || has("Pro Click") {
            Mouse::Ergonomic
        } else {
            Mouse::Standard
        })
    }

    // Some USB collections supply a product string before we have a catalog entry.
    // Match only the illustration. Unclassified electronics use a neutral module.
    fn from_label(name: &str, kind: Kind) -> Self {
        let has = |part| contains(name, part);
        if has("wolverine") && !has("v2 pro") && !has("ps5") && !has("playstation") {
            let tournament = has("tournament") || has(" TE");
            // V4 has the same six auxiliary button positions as the V3 family.
            let modern = has("V3") || has("V4");
            Self::Controller(if modern && tournament {
                Wolverine::V3Tournament
            } else if modern {
                Wolverine::V3
            } else if has("V2") && has("Chroma") {
                Wolverine::Chroma
            } else if has("V2") {
                Wolverine::V2
            } else if tournament {
                Wolverine::Tournament
            } else if has("Ultimate") {
                Wolverine::Ultimate
            } else {
                return Self::Module;
            })
        } else if has("hammerhead") || has("earbud") {
            Self::Earbuds
        } else if has("kitty") {
            Self::Headset(Headset::Kitty)
        } else if has("kraken") {
            Self::Headset(Headset::Round)
        } else if has("blackshark") {
            Self::Headset(Headset::Aviator)
        } else if has("barracuda")
            || has("kaira")
            || has("headset")
            || has("headphone")
            || has("nari")
            || has("thresher")
            || has("opus")
        {
            Self::Headset(Headset::Oval)
        } else if has("seiren") || has("siren") || has("microphone") {
            Self::DesktopMic {
                mini: has("mini") || has("bt"),
            }
        } else if has("nommo") || has("speaker") {
            Self::Speakers
        } else if has("leviathan") || has("soundbar") {
            Self::Soundbar
        } else if kind == Kind::Audio {
            Self::Headset(Headset::Round)
        } else if has("laptop stand") {
            Self::LaptopStand
        } else if has("base station") {
            Self::RoundStand
        } else if has("mouse dock") {
            Self::Dock
        } else if has("goliathus") || has("strider") || has("firefly") || has("mouse mat") {
            if has("extended") || has("strider") || has("3xl") {
                Self::Extended
            } else {
                Self::Firefly
            }
        } else if has("blade ")
            || has("tartarus")
            || has("orbweaver")
            || has("nostromo")
            || has("keyboard")
            || has("blackwidow")
            || has("huntsman")
            || has("deathstalker")
            || has("ornata")
        {
            Self::keyboard(name, false)
        } else if has("bungee") {
            Self::Bungee
        } else if has("mouse")
            || has("orochi")
            || has("mamba")
            || has("pro click")
            || has("viper")
            || has("deathadder")
            || has("basilisk")
            || has("naga")
            || has("cobra")
        {
            Self::mouse(name, false)
        } else {
            Self::Module
        }
    }
    pub fn wide(self) -> bool {
        matches!(
            self,
            Self::Keyboard(_)
                | Self::Controller(_)
                | Self::Extended
                | Self::Firefly
                | Self::Laptop
                | Self::Monitor
                | Self::LaptopStand
                | Self::Soundbar
                | Self::Hub
        )
    }
    pub fn upright(self) -> bool {
        matches!(
            self,
            Self::Mic
                | Self::DesktopMic { .. }
                | Self::Headset(_)
                | Self::Speakers
                | Self::Stand
                | Self::RoundStand
                | Self::Tower
                | Self::Monitor
                | Self::Bungee
                | Self::Soundbar
                | Self::Laptop
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::preview_device;

    #[test]
    fn catalog_coverage_and_transport_parity() {
        let mut names = std::collections::BTreeMap::new();
        let mut count = 0;
        for d in (0..=u16::MAX).filter_map(preview_device) {
            let model = Product::identify(&d);
            assert_eq!(
                model == Product::Module,
                matches!(d.pid, 0x00b3 | 0x0f09 | 0x0f1f),
                "{}",
                d.name
            );
            if let Some(previous) = names.insert(d.name.clone(), model) {
                assert_eq!(previous, model, "{}", d.name);
            }
            count += 1;
        }
        println!(
            "{count} catalog IDs, {} names, {} total preview variants",
            names.len(),
            Product::samples().len()
        );
        assert!(count >= 294);
    }

    #[test]
    fn matching_a_shell_does_not_enable_customization() {
        let v4 = preview_device(0x028d).unwrap();
        assert_eq!(Product::identify(&v4), Product::Keyboard(Board::MacroPro));
        assert!(!v4.blackwidow());
        let other = preview_device(0x00cc).unwrap();
        assert_eq!(Product::identify(&other), Product::BASILISK);
        assert!(!other.basilisk());
        for (pid, visual) in [
            (0x00c0, Product::Mouse(Mouse::Symmetric)),
            (0x00a7, Product::Mouse(Mouse::Mmo)),
            (0x0244, Product::Keypad),
            (0x0258, Product::Keyboard(Board::Compact65)),
            (0x02a5, Product::Keyboard(Board::Compact75)),
            (0x0560, Product::Headset(Headset::Kitty)),
            (0x0504, Product::Headset(Headset::Round)),
            (0x0518, Product::Speakers),
        ] {
            assert_eq!(Product::identify(&preview_device(pid).unwrap()), visual);
        }
    }

    #[test]
    fn usb_labels_refine_generic_illustrations() {
        for (name, visual) in [
            ("Wolverine V2 Pro", Product::Module),
            (
                "Razer Wolverine V4 Tournament Edition",
                Product::Controller(Wolverine::V3Tournament),
            ),
            ("Wolverine V4 Pro", Product::Controller(Wolverine::V3)),
            (
                "RAZER WOLVERINE V3 PRO FOR XBOX",
                Product::Controller(Wolverine::V3),
            ),
            ("Razer Chroma Addressable RGB Controller", Product::Module),
            ("RAZER SEIREN V3 MINI", Product::DesktopMic { mini: true }),
            ("Razer Seiren X", Product::DesktopMic { mini: false }),
            ("Seiren V3 Chroma", Product::DesktopMic { mini: false }),
            ("Razer BlackShark V2", Product::Headset(Headset::Aviator)),
            ("RAZER HUNTSMAN MINI", Product::Keyboard(Board::Mini)),
            ("Razer USB device 1234", Product::Module),
        ] {
            let d = Device {
                name: name.into(),
                ..Device::default()
            };
            assert_eq!(Product::identify(&d), visual);
            assert!(!d.seiren());
        }
    }
}

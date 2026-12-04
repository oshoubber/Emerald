use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Effect {
    #[default]
    Static,
    Spectrum,
    Breathing,
    Wave,
    Off,
    AudioMeter,
    Fire,
    Reactive,
    Starlight,
    Tidal,
    Ripple,
    Wheel,
    Ambient,
    Radiate,
}
impl Effect {
    pub const EXTRA: [Self; 9] = [
        Self::AudioMeter,
        Self::Fire,
        Self::Reactive,
        Self::Ripple,
        Self::Starlight,
        Self::Tidal,
        Self::Wheel,
        Self::Radiate,
        Self::Ambient,
    ];
    pub fn colored(self) -> bool {
        matches!(
            self,
            Self::Static
                | Self::Breathing
                | Self::Reactive
                | Self::Starlight
                | Self::Ripple
                | Self::Radiate
        )
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    Keyboard,
    Mouse,
    Mat,
    Dock,
    Audio,
    #[default]
    Other,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// Display-only record. Never backed by a HID route.
    pub waiting: bool,
    /// Positive identification in the dock's current radio slot.
    pub paired_mouse: Option<u16>,
    pub key: String,
    pub pid: u16,
    pub name: String,
    pub kind: Kind,
    pub connection: String,
    pub note: String,
    pub effects: Vec<Effect>,
    pub brightness: bool,
    pub dpi_max: Option<u16>,
    pub rates: Vec<u16>,
    pub idle: bool,
}
impl Device {
    pub fn basilisk(&self) -> bool {
        self.kind == Kind::Mouse && matches!(self.pid, 0x00aa | 0x00ab)
    }
    pub fn blackwidow(&self) -> bool {
        self.kind == Kind::Keyboard && self.pid == 0x0228
    }
    pub fn seiren(&self) -> bool {
        self.pid == 0x056f && self.kind == Kind::Audio
    }

    pub fn wave_speed(&self) -> bool {
        self.pid != 0x056f && self.effects.contains(&Effect::Wave)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScrollMode {
    Tactile,
    FreeSpin,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Reading {
    pub low_power_threshold: Option<u8>,
    pub scroll_mode: Option<ScrollMode>,
    pub smart_reel: Option<bool>,
    pub scroll_acceleration: Option<bool>,
    pub buttons: crate::hardware::mouse_bindings::Buttons,
    pub keyboard: crate::keyboard::Config,
    pub mic: crate::hardware::seiren::MicState,
    pub audio: crate::hardware::audio::SeirenAudioState,
    pub light: Option<(Effect, [u8; 3])>,
    pub wave_delay: Option<u8>,
    /// Emerald's active frame clock. Never inferred from firmware delay.
    pub timed_wave: Option<u8>,
    pub wave_fixed: bool,
    pub brightness: Option<u8>, // Raw 0..255
    pub dpi: Option<(u16, u16)>,
    pub rate: Option<u16>,   // Hertz
    pub idle: Option<u16>,   // seconds
    pub battery: Option<u8>, // percent
    pub charging: Option<bool>,
    pub note: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    LowPowerThreshold(u8),
    ScrollMode(ScrollMode),
    SmartReel(bool),
    ScrollAcceleration(bool),
    MouseButton(crate::hardware::mouse_bindings::Edit),
    Keyboard(crate::keyboard::Config),
    Mic(crate::hardware::seiren::MicSetting),
    Audio(crate::hardware::audio::SeirenAudioSetting),
    Keys(Vec<[u8; 3]>),
    Brightness(u8),
    Light(Effect, [u8; 3]),
    /// Relative to the legacy Wave timing. Keep Light(Wave, ...) readable in old profiles.
    RainbowWave(u8),
    /// Two seconds per cycle at 50%, streamed only while Emerald runs.
    TimedWave(u8),
    Dpi(u16, u16),
    Rate(u16),
    Idle(u16),
}

impl Change {
    pub fn streamed(&self, d: &Device) -> bool {
        match self {
            Self::TimedWave(_) => true,
            Self::Light(Effect::Reactive, _) if d.blackwidow() => false,
            Self::Light(e, _) => Effect::EXTRA.contains(e),
            _ => false,
        }
    }
    pub fn customization(&self) -> bool {
        matches!(
            self,
            Self::Keyboard(_)
                | Self::MouseButton(_)
                | Self::ScrollMode(_)
                | Self::SmartReel(_)
                | Self::ScrollAcceleration(_)
        )
    }
}

pub const WAVE_BASE: u8 = 40;
pub const WAVE_DEFAULT: u8 = 50;
pub const WAVE_MIN: u8 = 20;
pub fn wave_delay(percent: u8) -> u8 {
    let percent = u16::from(percent.clamp(WAVE_MIN, 100));
    ((100 * u16::from(WAVE_BASE) + percent / 2) / percent) as u8
}
pub fn wave_percent(delay: u8) -> u16 {
    let d = u16::from(delay.max(1));
    let rate = (100 * u16::from(WAVE_BASE) + d / 2) / d;
    let step = ((rate + 2) / 5 * 5).clamp(u16::from(WAVE_MIN), 100);
    if wave_delay(step as u8) == delay {
        step
    } else {
        rate
    }
}

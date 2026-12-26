use serde::{Deserialize, Serialize};
use std::sync::Arc;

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
    pub fn default_speed(self) -> u8 {
        if self == Self::Wave { WAVE_DEFAULT } else { 50 }
    }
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

/// One Studio assignment. LED indices are in the device's physical report order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brush {
    pub effect: Effect,
    pub color: [u8; 3],
    pub gradient: Option<[[u8; 3]; 3]>,
    pub speed: u8,
    pub angle: u16,
    pub width: u8,
    pub intensity: u8,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            effect: Effect::Static,
            color: [36, 245, 175],
            gradient: None,
            speed: 50,
            angle: 0,
            width: 50,
            intensity: 100,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    Normal,
    Screen,
    Add,
    Multiply,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectLayer {
    pub brush: Brush,
    pub zones: Vec<bool>,
    pub blend: Blend,
    pub opacity: u8,
    pub hidden: bool,
}

impl EffectLayer {
    pub fn covers(&self, led: usize) -> bool {
        !self.hidden && self.opacity > 0 && self.zones.get(led) == Some(&true)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub leds: Vec<Brush>,
    // Older scenes are the base layer. Overlays are saved bottom to top.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<EffectLayer>,
}
impl Scene {
    pub fn valid(&self, d: &Device) -> bool {
        let count = if crate::hardware::wave::single_zone(d)
            && !d.waiting
            && crate::hardware::wave::adjustable(d, Effect::Spectrum)
        {
            1
        } else {
            d.led_count()
        };
        let valid = |b: &Brush| {
            (20..=100).contains(&b.speed)
                && (10..=100).contains(&b.width)
                && b.angle <= 360
                && b.intensity <= 100
        };
        count > 0
            && self.leds.len() == count
            && self.leds.iter().all(valid)
            && self.layers.iter().all(|l| {
                valid(&l.brush)
                    && l.opacity <= 100
                    && l.zones.len() == count
                    && l.zones.contains(&true)
            })
    }

    // Start at the highest opaque replacement so hidden sources are never
    // sampled, including desktop and audio inputs. No per-frame allocation.
    pub fn stack(&self, led: usize) -> impl Iterator<Item = (&Brush, Blend, u8)> {
        let first = self
            .layers
            .iter()
            .rposition(|l| l.covers(led) && l.blend == Blend::Normal && l.opacity == 100);
        self.leds
            .get(led)
            .filter(move |_| first.is_none())
            .map(|b| (b, Blend::Normal, 100))
            .into_iter()
            .chain(
                self.layers[first.unwrap_or(0)..]
                    .iter()
                    .filter(move |l| l.covers(led))
                    .map(|l| (&l.brush, l.blend, l.opacity)),
            )
    }

    pub fn top(&self, led: usize) -> &Brush {
        self.layers
            .iter()
            .rev()
            .find(|l| l.covers(led))
            .map_or(&self.leds[led], |layer| &layer.brush)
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
    pub fn software_keyboard(&self) -> bool {
        !self.waiting && self.kind == Kind::Keyboard && crate::keyboard::supports_pid(self.pid)
    }

    // The Elite's lighting matrix is model-specific, unlike Windows key assignments.
    pub fn matrix_keyboard(&self) -> bool {
        self.kind == Kind::Keyboard
            && crate::hardware::keymap::board(self.pid).is_some_and(|b| b.named_keys())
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackingDistance {
    Low,
    Medium,
    High,
}

impl TrackingDistance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Reading {
    pub tracking_distance: Option<TrackingDistance>,
    pub low_power_threshold: Option<u8>,
    pub scroll_mode: Option<ScrollMode>,
    pub smart_reel: Option<bool>,
    pub scroll_acceleration: Option<bool>,
    pub buttons: crate::hardware::mouse_bindings::Buttons,
    pub keyboard: crate::keyboard::Config,
    pub mic: crate::hardware::seiren::MicState,
    pub audio: crate::hardware::audio::SeirenAudioState,
    pub light: Option<(Effect, [u8; 3])>,
    pub studio: Option<Arc<Scene>>,
    pub wave_delay: Option<u8>,
    /// Emerald's active frame clock. Never inferred from firmware delay.
    pub effect_speed: Option<u8>,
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
    TrackingDistance(TrackingDistance),
    ScrollMode(ScrollMode),
    SmartReel(bool),
    ScrollAcceleration(bool),
    MouseButton(crate::hardware::mouse_bindings::Edit),
    Keyboard(crate::keyboard::Config),
    Mic(crate::hardware::seiren::MicSetting),
    Audio(crate::hardware::audio::SeirenAudioSetting),
    Keys(Vec<[u8; 3]>),
    Studio(Arc<Scene>),
    Brightness(u8),
    Light(Effect, [u8; 3]),
    /// Relative to the legacy Wave timing. Keep Light(Wave, ...) readable in old profiles.
    RainbowWave(u8),
    /// Two seconds per cycle at 50%, streamed only while Emerald runs.
    TimedWave(u8),
    PacedEffect(Effect, [u8; 3], u8),
    Dpi(u16, u16),
    Rate(u16),
    Idle(u16),
}

impl Change {
    pub fn streamed(&self, d: &Device) -> bool {
        match self {
            Self::TimedWave(_) | Self::PacedEffect(..) | Self::Studio(_) => true,
            Self::Light(Effect::Reactive, _) if d.blackwidow() => false,
            Self::Light(Effect::Spectrum, _) => {
                d.kind == Kind::Mat && crate::hardware::wave::single_zone(d)
            }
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
pub const WAVE_DEFAULT: u8 = 75;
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

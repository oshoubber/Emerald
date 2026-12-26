//! Color samples use physical layout coordinates or distance along an LED
//! strip. Animation time is independent of USB throughput.
use super::{ambient, audio::PlaybackMeter, rings, wave::rainbow};
use crate::model::{Effect, Scene};
use std::sync::Arc;
#[path = "studio.rs"]
mod studio;
type Rgb = [u8; 3];

#[derive(Clone, Default)]
pub struct Frame {
    scene: Option<Arc<Scene>>,
    still_scene: bool,
    single_meter: bool,
    effect: Effect,
    color: Rgb,
    time: f32,
    level: f32,
    pid: u16,
    rings: rings::Rings,
    ambient: ambient::Grid,
}

#[cfg(test)]
impl Frame {
    pub(super) fn test_wave(pid: u16, phase: f32) -> Self {
        Self {
            pid,
            effect: Effect::Wave,
            color: [0; 3],
            time: phase,
            level: 0.,
            ..Default::default()
        }
    }
}

pub struct Animator {
    frame: Frame,
    meter: Option<PlaybackMeter>,
    keys: Option<rings::Keys>,
    display: Option<ambient::Display>,
    buttons: u8,
    press_life: Option<f32>,
    previous: f64,
    paused: bool,
}

impl Animator {
    pub fn new(
        effect: Effect,
        color: Rgb,
        pid: u16,
        scene: Option<Arc<Scene>>,
    ) -> Result<Self, String> {
        let inputs = studio::Inputs::new(pid, effect, scene.as_deref());
        Ok(Self {
            frame: Frame {
                scene,
                still_scene: inputs.still,
                single_meter: inputs.meters == 1,
                effect,
                color,
                time: 0.,
                level: 0.,
                pid,
                ..Default::default()
            },
            meter: (inputs.meters > 0).then(PlaybackMeter::open).transpose()?,
            press_life: inputs.press_life,
            keys: inputs
                .press_life
                .filter(|_| super::keyboard_matrix(pid))
                .map(rings::Keys::start)
                .transpose()?,
            display: inputs.display.then(ambient::Display::new).transpose()?,
            buttons: 0,
            previous: 0.,
            paused: false,
        })
    }

    pub fn still(&self) -> bool {
        self.frame.still()
    }

    pub fn pause(&mut self) {
        self.keys = None;
        self.display = None;
        self.meter = None;
        self.frame.rings = Default::default();
        self.frame.ambient = Default::default();
        self.paused = true;
    }

    pub fn sample(&mut self, seconds: f64, wave: f32) -> Result<Frame, String> {
        if self.paused {
            let f = &self.frame;
            *self = Self::new(f.effect, f.color, f.pid, f.scene.clone())?;
        }
        let dt = (seconds - self.previous).max(0.) as f32;
        self.previous = seconds;
        let f = &mut self.frame;
        f.time = if f.effect == Effect::Wave {
            wave
        } else {
            (seconds % 3600.) as f32
        };
        if let Some(m) = &mut self.meter {
            let peak = m.peak()?;
            let level = (1. + peak.max(0.001).log10() / 2.5).clamp(0., 1.);
            f.level = level.max(f.level - 1.65 * dt);
        }
        if let Some(d) = &self.display {
            f.ambient = d.sample()?;
        }
        if let Some(k) = &self.keys {
            f.rings = k.snapshot()?;
        } else if let Some(life) = self.press_life {
            // On non-keyboard devices, clicks trigger Reactive and Ripple.
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
            let mut held = 0;
            for button in [1, 2, 4, 5, 6] {
                if unsafe { GetAsyncKeyState(button) } < 0 {
                    held |= 1 << button;
                }
            }
            let pressed = held & !self.buttons;
            if f.scene.is_some() || f.effect == Effect::Ripple {
                f.rings.advance_until(dt, life);
                if pressed != 0 {
                    let origin = match f.pid {
                        super::BASILISK_WIRED | super::BASILISK_WIRELESS => [
                            if pressed & 2 != 0 {
                                -1.
                            } else if pressed & 4 != 0 {
                                1.
                            } else {
                                0.
                            },
                            -4.,
                        ],
                        super::FIREFLY => [0., -6.],
                        super::BASE_STATION => [0., 4.],
                        super::DOCK => [0., -4.],
                        _ => [0., -2.],
                    };
                    f.rings.push(origin);
                }
            }
            if f.scene.is_none() {
                f.level = if pressed != 0 {
                    1.
                } else {
                    (f.level - dt).max(0.)
                };
            }
            self.buttons = held;
        }
        Ok(f.clone())
    }
}

fn tint(color: Rgb, level: f32) -> Rgb {
    color.map(|channel| (f32::from(channel) * level.clamp(0., 1.)).round() as u8)
}
fn random(mut n: u32) -> f32 {
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn flicker(seed: u32, t: f32) -> f32 {
    let i = seed + t as u32;
    let a = random(i);
    let u = t.fract();
    a + (random(i + 1) - a) * u * u * (3. - 2. * u)
}

fn starlight(seed: u32, t: f32) -> f32 {
    let cycle = t / 3. + random(seed);
    let offset = 0.48 * random(seed + 1 + cycle as u32);
    let pulse = ((cycle.fract() - offset) / 0.50).clamp(0., 1.);
    (pulse * std::f32::consts::PI).sin().powi(2)
}

fn heat(seed: u32, t: f32, x: usize, y: f32) -> f32 {
    // Heat travels from the bottom row toward the function keys.
    let flame = flicker(1571 * (1 + x as u32), t * 2.5 + y * 1.25);
    (0.04 + 0.36 * y + 0.49 * flame + 0.21 * flicker(seed, t * 4.)).min(1.)
}

fn flame(heat: f32) -> Rgb {
    [
        (heat * 520.) as u8,
        (heat.powi(3) * 224.) as u8,
        (heat.powi(8) * 45.) as u8,
    ]
}

impl Frame {
    pub fn still(&self) -> bool {
        self.still_scene || (self.scene.is_none() && self.effect == Effect::Static)
    }
    #[cfg(test)]
    pub(super) fn test_ripple(pid: u16, origin: rings::Point, age: f32) -> Self {
        let mut f = Self {
            effect: Effect::Ripple,
            color: [36, 245, 175],
            pid,
            ..Default::default()
        };
        f.rings.push(origin);
        f.rings.advance(age);
        f
    }
    pub fn rgb(&self, x: usize, width: usize, y: f32, led: usize) -> Rgb {
        let t = self.time;
        let u = x as f32 / (width - 1).max(1) as f32;
        let seed = (led as u32 + 17) * 7919;
        if let Some(s) = &self.scene {
            return self.compose(s, led, rings::point(self.pid, led, u), false);
        }
        match self.effect {
            Effect::Static => self.color, // Also the blank frame during display-off/idle.
            Effect::Spectrum => rainbow(t / 8.),
            Effect::Wave => {
                let phase = super::wave::perimeter_phase(self.pid, led)
                    .unwrap_or_else(|| x as f32 / width as f32);
                rainbow(phase - t)
            }
            Effect::Ripple => tint(self.color, self.rings.level(rings::point(self.pid, led, u))),
            Effect::Radiate => tint(
                self.color,
                rings::ring(rings::point(self.pid, led, u), [0.; 2], (t % 2.) * 0.62),
            ),
            Effect::Wheel => {
                let [dx, dy] = rings::point(self.pid, led, u);
                rainbow(dy.atan2(dx) / std::f32::consts::TAU - t / 6.)
            }
            Effect::Ambient => {
                let [dx, dy] = rings::point(self.pid, led, u);
                let horizontal = if super::keyboard_matrix(self.pid) {
                    (dx + 11.43) / 22.86
                } else {
                    u
                };
                let half_height = match self.pid {
                    _ if super::keyboard_matrix(self.pid) => 2.5,
                    super::SEIREN => 2.,
                    super::DOCK | super::BASE_STATION => 4.,
                    _ => 6.,
                };
                let row = ((1. + dy / half_height) * 2.5).round().clamp(0., 5.) as usize;
                let col = (horizontal * 21.).round().clamp(0., 21.) as usize;
                self.ambient[row][col]
            }
            Effect::Tidal => {
                // Two mirrored fronts expand out from the middle and recede.
                let sweep = (t * std::f32::consts::TAU / 8.).cos();
                rainbow((2. * u - 1.).abs() * 0.82 + sweep * 0.62)
            }
            Effect::AudioMeter => tint(
                rainbow((1. - u) * 0.34),
                self.level * width as f32 - x as f32,
            ),
            Effect::Reactive => tint(self.color, self.level * self.level),
            Effect::Starlight => tint(self.color, starlight(seed, t)),
            Effect::Fire => flame(heat(seed, t, x, y)),
            _ => unreachable!("onboard effects never use the animator"),
        }
    }
}

#[test]
fn patterns_respond_to_time_input_and_layout() {
    let mut f = Frame {
        effect: Effect::AudioMeter,
        color: [25, 200, 150],
        time: 0.,
        level: 0.,
        ..Default::default()
    };
    assert_eq!(f.rgb(0, 7, 0., 0), [0; 3]);
    f.level = 0.5;
    assert_ne!(f.rgb(0, 7, 0., 0), [0; 3]);
    assert_eq!(f.rgb(6, 7, 0., 6), [0; 3]);
    f.effect = Effect::Reactive;
    f.level = 1.;
    assert_eq!(f.rgb(0, 7, 0., 0), f.color);
    f.effect = Effect::Tidal;
    assert_eq!(f.rgb(0, 7, 0., 0), f.rgb(6, 7, 0., 6));
    for effect in [
        Effect::Tidal,
        Effect::Starlight,
        Effect::Fire,
        Effect::Wheel,
        Effect::Radiate,
    ] {
        f.effect = effect;
        let first = f.rgb(2, 7, 0.5, 6);
        assert!((1..100).any(|i| {
            Frame {
                time: i as f32 * 0.04,
                ..f.clone()
            }
            .rgb(2, 7, 0.5, 6)
                != first
        }));
    }
}

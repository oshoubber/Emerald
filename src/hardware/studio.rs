//! Studio resolves one assignment per physical LED. A single set of input
//! samples drives every assignment on a device at the shared frame time.
use super::*;
use crate::{
    hardware::{BASE_STATION, DOCK, FIREFLY, KEYBOARD, SEIREN},
    model::{Brush, Device},
};
use std::f32::consts::TAU;

pub(super) struct Inputs {
    pub still: bool,
    pub meters: usize,
    pub press_life: Option<f32>,
    pub display: bool,
}

// BlackWidow reports include empty cells. Hidden assignments must never
// keep a screen or audio sampler active after all visible keys were changed.
fn physical_key(led: usize) -> bool {
    use crate::keyboard::{KEY_COLUMNS, KEY_ROWS};
    matches!(led, 121 | 122) // Logo and Fn have no Windows virtual key.
        || KEY_ROWS.get(led / KEY_COLUMNS).is_some_and(|row| row[led % KEY_COLUMNS] != 0)
}

impl Inputs {
    pub fn new(effect: Effect, scene: Option<&Scene>) -> Self {
        let mut inputs = Self {
            still: true,
            meters: 0,
            press_life: None,
            display: false,
        };
        let fallback = Brush {
            effect,
            ..Brush::default()
        };
        let brushes = scene.map_or(std::slice::from_ref(&fallback), |s| &s.leds);
        for (i, b) in brushes.iter().enumerate() {
            if b.intensity == 0 || (brushes.len() == 132 && !physical_key(i)) {
                continue;
            }
            inputs.still &= matches!(b.effect, Effect::Static | Effect::Off);
            match b.effect {
                Effect::AudioMeter => inputs.meters += 1,
                Effect::Ambient => inputs.display = true,
                Effect::Reactive | Effect::Ripple => {
                    let life = 100. / f32::from(b.speed.max(20));
                    inputs.press_life = Some(inputs.press_life.unwrap_or(0.).max(life));
                }
                _ => {}
            }
        }
        inputs
    }
}

fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| ((1. - t) * f32::from(a[i]) + t * f32::from(b[i])).round() as u8)
}

impl Brush {
    // Gradients wrap only for effects whose hue travels continuously.
    fn cycle(&self, phase: f32) -> Rgb {
        let Some(stops) = self.gradient else {
            return rainbow(phase);
        };
        let x = phase.rem_euclid(1.) * 3.;
        let i = x as usize % 3;
        blend(stops[i], stops[(i + 1) % 3], x.fract())
    }

    fn ramp(&self, level: f32, fallback: Rgb) -> Rgb {
        let Some(stops) = self.gradient else {
            return fallback;
        };
        let x = level.clamp(0., 1.) * 2.;
        let i = (x as usize).min(1);
        blend(stops[i], stops[i + 1], x - i as f32)
    }

    fn pulse(&self, level: f32) -> Rgb {
        tint(self.ramp(level, self.color), level)
    }
}

// Rotate in physical layout space, then fit the projected extent to [0,1].
fn projection(pid: u16, [x, y]: rings::Point, angle: u16) -> (f32, f32) {
    let (w, h) = match pid {
        KEYBOARD => (11.43, 2.75),
        FIREFLY => (8., 6.),
        BASE_STATION => (5., 4.),
        SEIREN => (5., 2.),
        DOCK => (4., 4.),
        _ => (4., 6.),
    };
    let (s, c) = f32::from(angle).to_radians().sin_cos();
    let u = (x * c + y * s) / (w * c.abs() + h * s.abs());
    let v = (-x * s + y * c) / (w * s.abs() + h * c.abs());
    ((0.5 + u * 0.5).clamp(0., 1.), (0.5 + v * 0.5).clamp(0., 1.))
}

impl Frame {
    pub(super) fn paint(&self, b: &Brush, led: usize, p: rings::Point, demo: bool) -> Rgb {
        if b.intensity == 0 || (self.pid == KEYBOARD && !physical_key(led)) {
            return [0; 3];
        }
        let speed = f32::from(b.speed) / 50.;
        let width = f32::from(b.width.max(10)) / 50.;
        let t = self.time * speed;
        let pos = || projection(self.pid, p, b.angle);
        let seed = (led as u32 + 17) * 7919;
        let rgb = match b.effect {
            Effect::Off => [0; 3],
            Effect::Static => b.color,
            Effect::Spectrum => b.cycle(t / 8.),
            Effect::Breathing => b.pulse(0.5 + 0.5 * (t * TAU / 3.).cos()),
            Effect::Wave => {
                // On a strip the angle rotates the starting hue. The default
                // width spans one complete rainbow, just like Quick effect.
                let phase = crate::hardware::wave::perimeter_phase(self.pid, led).map_or_else(
                    || pos().0 / width,
                    |u| u / width - f32::from(b.angle) / 360.,
                );
                b.cycle(phase - t / 2.)
            }
            Effect::Tidal => {
                b.cycle((2. * pos().0 - 1.).abs() * 0.82 / width + (t * TAU / 8.).cos() * 0.62)
            }
            Effect::Wheel => b.cycle(p[1].atan2(p[0]) / TAU - t / 6. - f32::from(b.angle) / 360.),
            Effect::Radiate => b.pulse(rings::band(p, [0.; 2], (t % 2.) * 0.62, width)),
            Effect::Ripple => b.pulse(self.rings.ripple(p, speed, width)),
            Effect::Reactive => {
                // Windows reports a single VK_RETURN for both Enter keys.
                let key = (self.pid == KEYBOARD && !matches!(led, 121 | 122)).then_some(
                    if !demo && led == 4 * 22 + 21 {
                        rings::key_center(3 * 22 + 14)
                    } else {
                        p
                    },
                );
                b.pulse(self.rings.reactive(key, speed))
            }
            Effect::Starlight => b.pulse(starlight(seed, t)),
            Effect::Fire => {
                let (u, v) = pos();
                let value = heat(seed, t, (u * 21.).round() as usize, v);
                b.ramp(value, flame(value))
            }
            Effect::AudioMeter => {
                // A single LED shows the full range regardless of its position.
                // Multiple LEDs form a bar along the selected axis.
                let level = (self.level * speed).clamp(0., 1.);
                let (hue, strength) = if self.single_meter {
                    (level, level)
                } else {
                    let u = pos().0;
                    (u, (level - u * 0.84) / 0.16)
                };
                tint(b.ramp(hue, rainbow((1. - hue) * 0.34)), strength)
            }
            Effect::Ambient => {
                let (u, v) = pos();
                if demo {
                    rainbow(u * 0.36 + v * 0.24 + self.time / 8.)
                } else {
                    self.ambient[(v * 5.).round() as usize][(u * 21.).round() as usize]
                }
            }
        };
        tint(rgb, f32::from(b.intensity) / 100.)
    }
}

impl Scene {
    /// No audio, input hooks, screen capture or device access in the editor.
    pub fn preview(&self, d: &Device, seconds: f64) -> Vec<Rgb> {
        let time = seconds.rem_euclid(3600.) as f32;
        let inputs = Inputs::new(Effect::Off, Some(self));
        let mut frame = Frame {
            pid: d.pid,
            time,
            level: 0.52 + 0.32 * (time * 5.).sin() + 0.16 * (time * 13.).sin(),
            single_meter: inputs.meters == 1,
            ..Frame::default()
        };
        if let Some(life) = inputs.press_life {
            let reactive = || {
                self.leds.iter().enumerate().filter_map(|(i, b)| {
                    (b.effect == Effect::Reactive
                        && b.intensity > 0
                        && physical_key(i)
                        && !matches!(i, 121 | 122))
                    .then_some(i)
                })
            };
            let n = if d.blackwidow() {
                reactive().count()
            } else {
                0
            };
            let interval = if n > 1 { 0.3 } else { 1.6 };
            let last = (time / interval).floor() as i32;
            for back in (0..=(life / interval).ceil() as i32).rev() {
                let origin = if n > 0 {
                    let index = (last - back).rem_euclid(n as i32) as usize;
                    d.led_point(reactive().nth(index).unwrap())
                } else if d.blackwidow() {
                    d.led_point(68)
                } else {
                    match d.pid {
                        FIREFLY => [0., -6.],
                        BASE_STATION => [0., 4.],
                        SEIREN => [0., -2.],
                        _ => [0., -4.],
                    }
                };
                frame.rings.advance_until(interval, life);
                frame.rings.push(origin);
            }
            frame
                .rings
                .advance_until((time - last as f32 * interval).max(0.), life);
        }
        self.leds
            .iter()
            .enumerate()
            .map(|(led, b)| frame.paint(b, led, d.led_point(led), true))
            .collect()
    }
}

#[cfg(test)]
impl Frame {
    pub(in crate::hardware) fn test_studio(
        pid: u16,
        leds: Vec<Brush>,
        level: f32,
        time: f32,
    ) -> Self {
        let scene = Scene {
            name: "Demo".into(),
            leds,
        };
        let inputs = Inputs::new(Effect::Static, Some(&scene));
        let mut f = Self {
            scene: Some(Arc::new(scene)),
            single_meter: inputs.meters == 1,
            pid,
            level,
            time,
            ..Self::default()
        };
        f.rings.push(if pid == KEYBOARD {
            rings::key_center(69)
        } else {
            [0., -4.]
        });
        f.rings.advance_until(time, inputs.press_life.unwrap_or(2.));
        f.ambient = [[[123, 45, 67]; 22]; 6];
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Change, Kind, Reading},
        service,
    };

    #[test]
    fn studio_profiles_round_trip_and_validate_against_exact_layout() {
        let d = Device {
            kind: Kind::Keyboard,
            pid: KEYBOARD,
            effects: vec![Effect::Wave],
            ..Default::default()
        };
        let mut scene = Scene {
            name: "Desk".into(),
            leds: vec![Brush::default(); 132],
        };
        scene.leds[68].effect = Effect::AudioMeter;
        let op = Change::Studio(scene.clone().into());
        assert!(service::valid(&d, &op));
        assert!(op.streamed(&d));
        let encoded = serde_json::to_string(&op).unwrap();
        assert_eq!(serde_json::from_str::<Change>(&encoded).unwrap(), op);
        assert!(!service::valid(
            &Device {
                pid: 0x024e,
                ..d.clone()
            },
            &op
        ));
        assert!(!service::valid(
            &Device {
                waiting: true,
                ..d.clone()
            },
            &op
        ));
        let r = Reading {
            studio: Some(scene.clone().into()),
            ..Default::default()
        };
        assert_eq!(service::matches_value(&r, &op), Some(true));
        assert_eq!(
            service::matches_value(&Reading::default(), &op),
            Some(false)
        );
        let mut list = vec![Change::Brightness(90), Change::TimedWave(50)];
        service::set(&mut list, op.clone());
        assert_eq!(list, [Change::Brightness(90), op]);
        scene.leds[68].angle = 361;
        assert!(!scene.valid(&d));
        scene.leds[68].angle = 0;
        scene.leds.pop();
        assert!(!scene.valid(&d));
    }

    #[test]
    fn studio_opens_only_required_sources_including_mixed_ones() {
        let mut scene = Scene {
            name: String::new(),
            leds: vec![Brush::default(); 8],
        };
        scene.leds[0].effect = Effect::Ambient;
        scene.leds[0].intensity = 0;
        let inputs = Inputs::new(Effect::Static, Some(&scene));
        assert!(inputs.still);
        assert!(!inputs.display);
        assert!(inputs.press_life.is_none());
        assert_eq!(inputs.meters, 0);
        scene.leds[0].intensity = 100;
        scene.leds[1].effect = Effect::AudioMeter;
        scene.leds[2].effect = Effect::Reactive;
        scene.leds[3].effect = Effect::Ripple;
        scene.leds[3].speed = 20;
        let inputs = Inputs::new(Effect::Static, Some(&scene));
        assert!(!inputs.still);
        assert!(inputs.display);
        assert_eq!(inputs.meters, 1);
        assert_eq!(inputs.press_life, Some(5.));
    }

    #[test]
    fn studio_hidden_cells_cannot_trigger_capture() {
        let mut s = Scene {
            name: String::new(),
            leds: vec![Brush::default(); 132],
        };
        for (i, b) in s.leds.iter_mut().enumerate() {
            assert_eq!(
                physical_key(i),
                crate::graphics::art::tiles()
                    .iter()
                    .any(|tile| tile.index == i),
                "Cell {i}"
            );
            if !physical_key(i) {
                b.effect = Effect::Ambient;
            }
        }
        let inputs = Inputs::new(Effect::Off, Some(&s));
        assert!(inputs.still && !inputs.display);
    }

    #[test]
    fn perimeter_rainbow_matches_quick_effect_preview_and_studio_output() {
        use crate::hardware::{BASILISK_WIRED, BASILISK_WIRELESS};
        for (pid, kind, start, count) in [
            (BASE_STATION, Kind::Dock, 0, 15),
            (FIREFLY, Kind::Mat, 0, 19),
            (DOCK, Kind::Dock, 0, 8),
            (BASILISK_WIRED, Kind::Mouse, 2, 11),
            (BASILISK_WIRELESS, Kind::Mouse, 2, 11),
        ] {
            let d = Device {
                pid,
                kind,
                effects: vec![Effect::Wave],
                ..Default::default()
            };
            let brush = Brush {
                effect: Effect::Wave,
                speed: 75,
                ..Default::default()
            };
            assert_eq!(d.led_count(), start + count);
            let scene = Scene {
                name: String::new(),
                leds: vec![brush; d.led_count()],
            };
            for seconds in [0., 0.37, 0.8, 1.5] {
                let preview = scene.preview(&d, seconds);
                let phase = seconds as f32 * 0.75;
                let quick = Frame::test_wave(pid, phase);
                let studio = Frame::test_studio(pid, scene.leds.clone(), 0., seconds as f32);
                let colors: std::collections::BTreeSet<_> = preview[start..].iter().collect();
                assert_eq!(colors.len(), count, "repeated perimeter hue on {pid:04x}");
                for (i, &color) in preview.iter().enumerate().skip(start) {
                    // Use a single column for every LED to catch projection regressions.
                    assert_eq!(color, quick.rgb(0, 7, 0.6, i));
                    assert_eq!(color, studio.rgb(0, 7, 0.6, i));
                }
            }
        }
    }

    #[test]
    fn studio_preview_and_stream_sample_same_wave_and_controls() {
        let d = Device {
            kind: Kind::Dock,
            pid: DOCK,
            effects: vec![Effect::Wave],
            ..Default::default()
        };
        let b = Brush {
            effect: Effect::Wave,
            ..Default::default()
        };
        let sample = |b: Brush| {
            let scene = Scene {
                name: String::new(),
                leds: vec![b; d.led_count()],
            };
            let preview = scene.preview(&d, 0.4);
            let frame = Frame::test_studio(d.pid, scene.leds, 0., 0.4);
            assert_eq!(preview[1], frame.rgb(1, 3, 0.6, 1));
            preview[1]
        };
        let normal = sample(b);
        for variant in [
            Brush { angle: 90, ..b },
            Brush { width: 80, ..b },
            Brush { speed: 70, ..b },
            Brush { intensity: 25, ..b },
            Brush {
                gradient: Some([[0, 0, 255]; 3]),
                ..b
            },
        ] {
            assert_ne!(normal, sample(variant));
        }
    }
}

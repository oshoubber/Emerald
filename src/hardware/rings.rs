//! Distances are in key pitches. Keep only live light sources, never typed text.
use crate::keyboard::{KEY_COLUMNS, KEY_ROWS, NUM_ENTER};
use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

pub type Point = [f32; 2];

// ANSI key centers, including wide keys, row offsets and the island gaps.
pub fn key_center(led: usize) -> Point {
    let (r, c) = (led / KEY_COLUMNS, led % KEY_COLUMNS);
    let col = c as f32;
    let x = match (r, c) {
        (0, 1) => 0.5,
        (0, 3..=6) => col - 0.64,
        (0, 7..=10) => col - 0.18,
        (0, 11..=14) => col + 0.25,
        (5, 19) => 19.86,
        (_, 18..=21) => col + 1.36,
        (_, 15..=17) => col + 0.92,
        (1, 14) => 14.,
        (1, _) => col - 0.5,
        (2, 1) => 0.75,
        (2, 14) => 14.25,
        (3, 1) => 0.875,
        (3, 14) => 13.875,
        (3, _) => col + 0.25,
        (4, 1) => 1.125,
        (4, 14) => 13.625,
        (4, _) => col - 0.25,
        (5, 1..=3) => (col - 0.5) * 1.25,
        (5, 6) => 6.875,
        (5, 10) => 10.625,
        (5, 12..=14) => 11.875 + (col - 12.) * 1.25,
        _ => col,
    };
    let y = match (r, c) {
        (0, _) => -0.25,
        (2 | 4, 21) => r as f32 + 0.5,
        _ => r as f32,
    };
    [x - 11.43, y - 2.5]
}

// Repeated columns along a vertical edge must have distinct heights.
pub fn point(pid: u16, led: usize, u: f32) -> Point {
    let x = 2. * u - 1.;
    if let Some(b) = super::keymap::board(pid) {
        if b.named_keys() {
            return key_center(led);
        }
        let (r, c) = b.display_cell(led);
        let (h, w) = b.display_size();
        let scale = |i: usize, n: usize| {
            if n == 1 {
                0.
            } else {
                2. * i as f32 / (n - 1) as f32 - 1.
            }
        };
        return [11.43 * scale(c, w), 2.5 * scale(r, h)];
    }
    match pid {
        super::FIREFLY => [
            8. * x,
            match led {
                2..=6 => -6. + 3. * (led - 2) as f32,
                7..=11 => 6.,
                12..=16 => 6. - 3. * (led - 12) as f32,
                _ => -6.,
            },
        ],
        super::BASE_STATION => [
            5. * x,
            match led {
                0..=4 => -4. + 2. * led as f32,
                10..=14 => 4. - 2. * (led - 10) as f32,
                _ => 4.,
            },
        ],
        super::SEIREN => [5. * x, if led < 6 { -2. } else { 2. }],
        super::MOUSE_DOCK => [0.; 2],
        super::DOCK | super::DOCK_V2 => [4. * x, [-4., -4., -4., 0., 4., 4., 4., 0.][led]],
        _ => [
            4. * x,
            match led {
                0 => -4.,
                1 => 2.,
                2..=6 => -5. + 2.5 * (led - 2) as f32,
                7 => 6.,
                _ => 5. - 2.5 * (led as f32 - 8.),
            },
        ],
    }
}

#[derive(Default, Clone, Copy)]
pub struct Rings {
    origins: [Point; 24],
    ages: [f32; 24],
    len: usize,
}
impl Rings {
    pub fn push(&mut self, p: Point) {
        self.len = (self.len + 1).min(self.origins.len());
        self.origins[..self.len].rotate_right(1);
        self.ages[..self.len].rotate_right(1);
        self.origins[0] = p;
        self.ages[0] = 0.;
    }
    #[cfg(test)]
    pub fn advance(&mut self, dt: f32) {
        self.advance_until(dt, 2.);
    }
    pub fn advance_until(&mut self, dt: f32, life: f32) {
        for age in &mut self.ages[..self.len] {
            *age += dt;
        }
        while self.len > 0 && self.ages[self.len - 1] >= life {
            self.len -= 1;
            self.origins[self.len] = [0.; 2];
            self.ages[self.len] = 0.;
        }
    }
    pub fn level(&self, p: Point) -> f32 {
        self.ripple(p, 1., 1.)
    }
    pub fn ripple(&self, p: Point, speed: f32, width: f32) -> f32 {
        (0..self.len)
            .map(|i| band(p, self.origins[i], self.ages[i] * speed, width))
            .fold(0., f32::max)
    }
    pub fn reactive(&self, key: Option<Point>, speed: f32) -> f32 {
        (0..self.len)
            .find(|&i| key.is_none_or(|p| p == self.origins[i]))
            .map_or(0., |i| (1. - self.ages[i] * speed).max(0.).powi(2))
    }
}
pub fn ring(p: Point, origin: Point, age: f32) -> f32 {
    band(p, origin, age, 1.)
}
pub fn band(p: Point, origin: Point, age: f32, width: f32) -> f32 {
    let distance = ((p[0] - origin[0]).powi(2) + (p[1] - origin[1]).powi(2)).sqrt();
    let radius = (age - 0.05).max(0.) * 13.;
    let delta = distance - radius;
    let strength = (1. - delta.abs() / (width * if delta < 0. { 2.6 } else { 1.15 })).clamp(0., 1.);
    strength * strength * (3. - 2. * strength) * (1. - 0.32 * age).max(0.)
}

// Sampling is independent of the six-row HID transfer. No callbacks intercept
// system input. Only active keyboard Ripple or Studio Reactive uses a worker.
pub struct Keys {
    rings: Arc<Mutex<Rings>>,
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Keys {
    pub fn start(life: f32) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let rings = Arc::new(Mutex::new(Rings::default()));
        let output = rings.clone();
        let worker = thread::Builder::new()
            .name("Ripple".into())
            .spawn(move || {
                let mut previous = [false; 132];
                let mut active = Rings::default();
                let mut time = Instant::now();
                loop {
                    let now = Instant::now();
                    active.advance_until(now.duration_since(time).as_secs_f32(), life);
                    time = now;
                    update_keys(&mut previous, &mut active, |vk| unsafe {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(
                            i32::from(vk),
                        ) < 0
                    });
                    if let Ok(mut out) = output.lock() {
                        *out = active;
                    }
                    if !matches!(
                        rx.recv_timeout(Duration::from_millis(12)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            rings,
            stop: tx,
            worker: Some(worker),
        })
    }
    pub fn snapshot(&self) -> Result<Rings, String> {
        self.rings
            .lock()
            .map(|r| *r)
            .map_err(|_| "Ripple input unavailable.".into())
    }
}
impl Drop for Keys {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
fn update_keys(previous: &mut [bool; 132], rings: &mut Rings, down: impl Fn(u16) -> bool) {
    for (led, &vk) in KEY_ROWS.iter().flatten().enumerate() {
        if vk == 0 || vk == NUM_ENTER {
            continue;
        }
        let held = down(vk);
        if held && !previous[led] {
            rings.push(key_center(led));
        }
        previous[led] = held;
    }
}

#[test]
fn press_expands_in_every_direction_overlaps_and_expires() {
    let mut prev = [false; 132];
    let mut rings = Rings::default();
    let g = key_center(3 * 22 + 6);
    for _ in 0..2 {
        update_keys(&mut prev, &mut rings, |vk| vk == 0x47);
    }
    assert_eq!(rings.len, 1);
    assert_eq!(rings.level(g), 1.);
    rings.advance(0.05 + 3. / 13.);
    assert_eq!(rings.level(g), 0.);
    for [dx, dy] in [[3., 0.], [-3., 0.], [0., 3.], [0., -3.], [1.8, 2.4]] {
        assert!(rings.level([g[0] + dx, g[1] + dy]) > 0.8);
    }
    update_keys(&mut prev, &mut rings, |vk| vk == 0x41);
    assert_eq!(rings.len, 2);
    assert_eq!(rings.level(key_center(68)), 1.);
    rings.advance(2.);
    assert_eq!(rings.len, 0);
    assert_eq!(rings.origins, [[0.; 2]; 24]);
}

//! One editor per device. Only explicit Apply and profile-switch actions can
//! write. Offline demos have their own four memory slots and never open HID.
use super::*;
use crate::graphics::controller::Control;
pub(super) use crate::hardware::wolverine::{self as pad, Binding, Led, PID, Request, Settings};
use pad::{Profile, Response as ResultData};
use std::time::Instant;

pub(super) const SOURCES: [Control; 6] = [
    Control::M1,
    Control::M2,
    Control::M3,
    Control::M4,
    Control::M5,
    Control::M6,
];

#[derive(Clone, Copy)]
pub(super) enum Menu {
    Profiles,
    Polling,
    Assignment(usize, bool),
    Effects,
}
impl Menu {
    pub fn count(self) -> usize {
        match self {
            Self::Profiles => 4,
            Self::Polling => 2,
            Self::Assignment(_, false) => 2 + pad::TARGETS.len(),
            Self::Assignment(_, true) => KEYS.len(),
            Self::Effects => pad::EFFECTS.len(),
        }
    }
}
// HID usages. Keep keyboard and controller functions distinct even for A/B/X/Y.
const KEYS: &[u8] = &[
    4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28,
    29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 51, 52, 53,
    54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 73, 74, 75, 76, 77, 78, 79, 80,
    81, 82, 224, 225, 226,
];
fn binding(i: usize, keyboard: bool) -> Binding {
    if keyboard {
        return Binding::Key(0, KEYS[i]);
    }
    match i {
        0 => Binding::Default,
        1 => Binding::Disabled,
        _ => Binding::Pad(pad::TARGETS[i - 2].0),
    }
}
pub fn assignment_text(b: Binding) -> String {
    match b {
        Binding::Key(0, 224) => "Key · Ctrl".into(),
        Binding::Key(0, 225) => "Key · Shift".into(),
        Binding::Key(0, 226) => "Key · Alt".into(),
        Binding::Key(..) => format!("Key · {}", b.label()),
        _ => b.label(),
    }
}

#[derive(Clone, Copy)]
pub(super) enum Link {
    Closed,
    Low,
    High([Option<u8>; 4]),
}

struct Work {
    req: Request,
    rx: Receiver<Result<ResultData, String>>,
}
pub(super) struct Editor {
    pub profile: Option<Profile>,
    pub edit: Settings,
    pub desired: u8,
    pub selected: Option<Control>,
    pub hover: Option<Control>,
    pub row_hover: Option<Control>,
    pub show_back: bool,
    pub triggers: bool,
    pub open_row: Option<usize>,
    pub target: Option<Tab>,
    pub error: Option<String>,
    pub confirmed: Option<Instant>,
    pub pulse_start: Option<Instant>,
    pub strength: u8,
    pub link: Link,
    pub reload_needed: bool,
    channels: u8,
    demo: Option<[Settings; 4]>,
    work: Option<Work>,
}
impl Editor {
    pub fn new(simulated: bool, channels: u8) -> Self {
        let demo = simulated.then(|| {
            std::array::from_fn(|i| Settings {
                sticks: [Some(40), Some(40)],
                ranges: [Some([0, 100]); 2],
                interval: Some(1),
                interval_scope: 0,
                four_way: Some(false),
                buttons: [0x22, 0x23, 0x20, 0x21, 0x26, 0x27].map(|b| Some(Binding::Pad(b))),
                led: Some(Led {
                    mode: 13,
                    color: INKS[i],
                }),
                brightness: Some(204),
                vibration: Some(67),
            })
        });
        let profile = demo.map(|slots| Profile {
            slot: 1,
            battery: None,
            names: pad::default_names(),
            values: slots[0],
        });
        Self {
            edit: {
                let mut edit = profile
                    .as_ref()
                    .map_or_else(Settings::default, |p| p.values);
                if cfg!(feature = "visual-fixtures")
                    && simulated
                    && std::env::args().any(|a| a == "--controller-edited")
                {
                    edit.buttons[2] = Some(Binding::Key(0, 44));
                }
                edit
            },
            profile,
            desired: 1,
            selected: None,
            hover: None,
            row_hover: None,
            show_back: false,
            triggers: cfg!(feature = "visual-fixtures")
                && simulated
                && std::env::args().any(|a| a == "--controller-triggers"),
            open_row: if cfg!(feature = "visual-fixtures") && simulated {
                std::env::args().find_map(|arg| {
                    if arg == "--controller-menu" {
                        return Some(2);
                    }
                    arg.strip_prefix("--controller-menu=")?
                        .parse::<usize>()
                        .ok()?
                        .checked_sub(1)
                        .filter(|i| *i < SOURCES.len())
                })
            } else {
                None
            },
            target: None,
            error: None,
            confirmed: None,
            pulse_start: None,
            strength: 50,
            link: if cfg!(feature = "visual-fixtures")
                && simulated
                && std::env::args().any(|a| a == "--controller-link")
            {
                Link::Low
            } else {
                Link::Closed
            },
            reload_needed: false,
            channels: if simulated { 15 } else { channels & 15 },
            demo,
            work: None,
        }
    }
    pub fn simulated(&self) -> bool {
        self.demo.is_some()
    }
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }
    pub fn dirty(&self) -> bool {
        self.profile.as_ref().is_some_and(|p| p.values != self.edit)
    }
    pub fn color(&mut self, color: [u8; 3]) {
        if let Some(led) = &mut self.edit.led
            && led.mode == 13
        {
            led.color = color;
        }
    }
    pub fn indicator(&self, phase: f32) -> Option<[u8; 3]> {
        let led = self.edit.led?;
        let base = match led.mode {
            2 => C::BLACK,
            13 => rgb(led.color),
            8 => ACC.gamma_multiply(0.6 + 0.4 * (phase * 2.7).sin()),
            11 => ICE.gamma_multiply(0.4 + 0.6 * (phase * 3.).sin().max(0.).powi(5)),
            _ => C::from(egui::ecolor::Hsva::new(
                (phase * 0.11).rem_euclid(1.),
                0.8,
                1.,
                1.,
            )),
        };
        let color = base.gamma_multiply(self.edit.brightness.unwrap_or(255) as f32 / 255.);
        Some([color.r(), color.g(), color.b()])
    }
    pub fn pick(&mut self, key: Control, tab: Tab) {
        if self.busy()
            || self.reload_needed
            || !matches!(self.link, Link::Closed)
            || self.profile.as_ref().is_none_or(|p| p.slot != self.desired)
        {
            return;
        }
        if let Some(i) = SOURCES.iter().position(|k| *k == key) {
            self.triggers = false;
            self.selected = Some(key);
            self.target = Some(Tab::Customize);
            self.open_row = Some(i);
            return;
        }
        if matches!(key, Control::Lt | Control::Rt) && self.edit.ranges.iter().any(Option::is_some)
        {
            self.target = Some(Tab::Mouse);
            self.triggers = true;
            self.show_back = true;
            return;
        }
        if let Some(i) = SOURCES.iter().position(|k| Some(*k) == self.selected)
            && tab == Tab::Customize
            && self.edit.buttons[i].is_some()
            && let Some(code) = match key {
                Control::A => Some(32),
                Control::B => Some(33),
                Control::X => Some(34),
                Control::Y => Some(35),
                Control::Left => Some(40),
                Control::Right => Some(41),
                Control::View => Some(53),
                Control::Menu => Some(52),
                _ => None,
            }
        {
            self.edit.buttons[i] = Some(Binding::Pad(code));
            self.show_back = true;
        } else if matches!(key, Control::Left | Control::Right | Control::Pad) {
            self.triggers = false;
            self.target = Some(Tab::Mouse);
        }
    }
    pub fn start(&mut self, d: &Device, ctx: &Context, req: Request) {
        if self.busy() {
            return;
        }
        self.error = None;
        self.confirmed = None;
        if let Request::Pulse(_) = req {
            self.pulse_start = Some(Instant::now());
        }
        if let Some(slots) = &mut self.demo {
            let slot = match req {
                Request::Switch(_, to) => to,
                Request::Apply { slot, after, .. } => {
                    slots[slot as usize - 1] = after;
                    for values in slots.iter_mut() {
                        values.interval = after.interval;
                    }
                    slot
                }
                Request::Pulse(_) => {
                    ctx.request_repaint();
                    return;
                }
                _ => self.desired,
            };
            self.edit = slots[slot as usize - 1];
            self.profile = Some(Profile {
                slot,
                battery: None,
                names: pad::default_names(),
                values: self.edit,
            });
            self.desired = slot;
            self.confirmed = Some(Instant::now());
            ctx.request_repaint();
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let d = d.clone();
        let channels = self.channels;
        let wake = ctx.clone();
        match std::thread::Builder::new()
            .name("Wolverine settings".into())
            .spawn(move || {
                let _ = tx.send(pad::run(&d, req, channels));
                wake.request_repaint();
            }) {
            Ok(_) => self.work = Some(Work { req, rx }),
            Err(e) => self.error = Some(e.to_string()),
        }
        ctx.request_repaint();
    }
    pub fn poll(&mut self, app: &mut App, d: &Device, ctx: &Context) {
        if self.profile.is_none() && self.error.is_none() && !self.busy() {
            self.start(d, ctx, Request::Load);
        }
        let Some(work) = &self.work else { return };
        let req = work.req;
        let result = match work.rx.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(_) => Err("The controller disconnected.".into()),
        };
        self.work = None;
        match result {
            Ok(ResultData::Pulse) => (),
            Ok(ResultData::Sample(levels)) => match self.link {
                Link::Low if levels.contains(&Some(0)) => self.link = Link::High(levels),
                Link::Low => self.error = Some(
                    "No zero level found. Check vibration is off in the same controller profile."
                        .into(),
                ),
                Link::High(low) => match pad::linked_channels(low, levels) {
                    Ok(mask) => {
                        self.channels = mask;
                        self.link = Link::Closed;
                        let mut prefs = app.prefs.clone();
                        prefs.controller_motors.insert(d.key.clone(), mask);
                        if !app.save(prefs) {
                            app.alert = Some((
                                "Vibration link".into(),
                                "Linked for this session only.".into(),
                            ))
                        }
                        self.start(d, ctx, Request::Load);
                    }
                    Err(e) => self.error = Some(e),
                },
                Link::Closed => (),
            },
            Ok(ResultData::Loaded(profile)) => {
                self.triggers = false;
                self.desired = profile.slot;
                self.edit = profile.values;
                self.profile = Some(profile);
                self.reload_needed = false;
                if !matches!(req, Request::Load) {
                    self.confirmed = Some(Instant::now())
                }
            }
            Err(e) => {
                self.reload_needed = matches!(
                    req,
                    Request::Apply { .. } | Request::Switch(..) | Request::Load
                );
                self.error = Some(e)
            }
        }
        ctx.request_repaint();
    }

    pub fn assignment_index(&self, menu: Menu) -> Option<usize> {
        let Menu::Assignment(n, keyboard) = menu else {
            return None;
        };
        let selected = self.edit.buttons[n]?;
        (0..menu.count()).find(|i| binding(*i, keyboard) == selected)
    }

    pub fn choices(&mut self, u: &Ui, r: Rect, menu: Menu, height: f32, closing: &mut bool) {
        for i in 0..menu.count() {
            let rect = at(
                r.left() + 7.,
                r.top() + i as f32 * height,
                r.width() - 14.,
                height - 2.,
            );
            if !u.is_rect_visible(rect) {
                continue;
            }
            let p = &panels::choice_painter(u, rect);
            if p.opacity() == 0. {
                continue;
            }
            let (name, selected) = match menu {
                Menu::Assignment(n, keyboard) => (
                    assignment_text(binding(i, keyboard)),
                    self.edit.buttons[n] == Some(binding(i, keyboard)),
                ),
                Menu::Profiles => {
                    let Some(profile) = &self.profile else { return };
                    let name = &profile.names[i];
                    let text = if name == &format!("Profile {}", i + 1) {
                        name.clone()
                    } else {
                        format!("{}  ·  {name}", i + 1)
                    };
                    (text, self.desired == i as u8 + 1)
                }
                Menu::Polling => (
                    ["250 Hz", "1,000 Hz"][i].into(),
                    self.edit.interval == Some([4, 1][i]),
                ),
                Menu::Effects => (
                    pad::EFFECTS[i].1.into(),
                    self.edit.led.is_some_and(|l| l.mode == pad::EFFECTS[i].0),
                ),
            };
            let (a, h, press) = hit(u, rect, i, &name);
            if h > 0.001 || selected {
                let mut q = p.clone();
                q.multiply_opacity(if selected { 1. } else { h });
                glass(
                    &q,
                    rect.shrink(press),
                    10.,
                    if selected { 0.75 } else { 0.15 },
                    h,
                    c(0x24323b),
                );
            }
            let text = shortened(p, &name, rect.width() - 50., bold(14.));
            title(
                p,
                rect.left() + 12.,
                rect.center().y,
                &text,
                14.,
                if selected { MINT } else { WHITE },
            );
            if selected {
                glyph(p, rect.right_center() - vec2(18., 0.), 0xe73e, 13., ACC);
            }
            if a.clicked() && !*closing && !self.busy() {
                match menu {
                    Menu::Profiles if !self.dirty() => self.desired = i as u8 + 1,
                    Menu::Profiles => (),
                    Menu::Polling => self.edit.interval = Some([4, 1][i]),
                    Menu::Assignment(n, keyboard) => {
                        self.edit.buttons[n] = Some(binding(i, keyboard));
                        self.selected = Some(SOURCES[n]);
                        self.show_back = true;
                    }
                    Menu::Effects => {
                        if let Some(led) = &mut self.edit.led {
                            led.mode = pad::EFFECTS[i].0;
                        }
                    }
                }
                *closing = true;
            }
        }
    }
}

#[test]
fn demo_slots_preserve_changes_and_never_start_workers() {
    let ctx = Context::default();
    let d = Device::default();
    let mut e = Editor::new(true, 0);
    e.pick(Control::M4, Tab::Mouse);
    e.pick(Control::Y, Tab::Customize);
    e.edit.sticks[1] = Some(25);
    e.edit.interval = Some(4);
    e.edit.vibration = Some(25);
    e.color([55, 99, 222]);
    assert!(e.dirty());
    let after = e.edit;
    e.start(
        &d,
        &ctx,
        Request::Apply {
            slot: 1,
            before: e.profile.as_ref().unwrap().values,
            after,
        },
    );
    e.start(&d, &ctx, Request::Switch(1, 2));
    assert_ne!(e.edit, after);
    assert_eq!(e.edit.interval, Some(4));
    e.start(&d, &ctx, Request::Switch(2, 1));
    assert_eq!(e.edit, after);
    assert_eq!(e.edit.buttons[3], Some(Binding::Pad(35)));
    assert!(!e.dirty() && !e.busy());
}

//! Single-window macro recording and opt-in device shortcuts. Windows routes each
//! raw-input usage to one window per process, so restore winit's registrations.
use super::{events::*, *};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::POINT,
    Graphics::Gdi::ScreenToClient,
    UI::{Input::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Timing {
    #[default]
    Recorded,
    Fixed(u32),
    Instant,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    // None means keyboard only. Motion::Off keeps clicks and scrolling.
    Record(Option<Motion>, Timing),
    Insert,
    Shortcut,
    Device,
}
pub enum ResultData {
    Events(Vec<Step>),
    Shortcut(String),
    Device(Binding),
    Cancel,
    Error(String),
}

pub const COUNTDOWN: Duration = Duration::from_secs(3);
const LIMIT: Duration = Duration::from_secs(300);
const SAMPLE_MS: u32 = 8;

#[derive(Default)]
struct Tape {
    events: Vec<Step>,
    held: Vec<Button>,
    last: Option<u32>,
    points: usize,
    position: (i32, i32),
}
impl Tape {
    fn gap(&self, time: u32, timing: Timing) -> u32 {
        self.last.map_or(0, |last| match timing {
            Timing::Recorded => time.saturating_sub(last),
            Timing::Fixed(ms) => ms,
            Timing::Instant => 0,
        })
    }

    fn push(&mut self, step: Step, time: u32, timing: Timing) {
        let ms = self.gap(time, timing);
        if ms > 0 {
            self.events
                .push(Step::Delay(Duration::from_millis(ms.into())))
        }
        self.events.push(step);
        self.last = Some(time);
    }

    fn press(&mut self, button: Button, down: bool, time: u32, timing: Timing) {
        if down {
            if self.held.contains(&button) {
                return;
            }
            self.held.push(button);
        } else if let Some(i) = self.held.iter().position(|b| *b == button) {
            self.held.remove(i);
        } else {
            return;
        }
        self.push(Step::Press(button, down), time, timing)
    }

    fn movement(&mut self, mode: Motion, timing: Timing, xy: (i32, i32), time: u32) {
        if mode == Motion::Off || (matches!(mode, Motion::Raw | Motion::Relative) && xy == (0, 0)) {
            return;
        }
        let dt = time.saturating_sub(self.last.unwrap_or(time));
        if let Some(Step::Move(previous, path)) = self.events.last_mut()
            && *previous == mode
            && dt < 160
        {
            if dt < SAMPLE_MS
                && let Some(point) = path.last_mut()
            {
                if matches!(mode, Motion::Raw | Motion::Relative) {
                    point.x = point.x.saturating_add(xy.0);
                    point.y = point.y.saturating_add(xy.1);
                } else {
                    point.x = xy.0;
                    point.y = xy.1;
                }
                return;
            }
            path.push(Point {
                x: xy.0,
                y: xy.1,
                ms: if timing == Timing::Instant { 0 } else { dt },
            });
            self.last = Some(time);
        } else {
            self.push(
                Step::Move(
                    mode,
                    vec![Point {
                        x: xy.0,
                        y: xy.1,
                        ms: 0,
                    }],
                ),
                time,
                timing,
            );
        }
        self.points += 1;
    }
    fn finish(&mut self, time: u32, timing: Timing) -> Vec<Step> {
        // Stopping mid-drag must never leave a key or button held in playback.
        while let Some(key) = self.held.pop() {
            self.push(Step::Press(key, false), time, timing);
        }
        std::mem::take(&mut self.events)
    }
}

struct Capture {
    purpose: Purpose,
    // A take belongs to the window in front at the end of the countdown.
    // Learning a shortcut or an individual input never leaves Emerald.
    target: Option<usize>,
    start: Instant,
    tape: Tape,
    stop: [i32; 4],
    result: Option<ResultData>,
    origin: Option<u32>,
    modifiers: Vec<u16>,
}
impl Capture {
    fn in_countdown(&self) -> bool {
        matches!(self.purpose, Purpose::Record(..)) && self.start.elapsed() < COUNTDOWN
    }

    fn sync_window(&mut self, editor: usize, foreground: usize) {
        if self.result.is_some() || self.in_countdown() {
            return;
        }
        if !matches!(self.purpose, Purpose::Record(..)) {
            if foreground != editor {
                self.stop();
            }
            return;
        }
        if foreground == 0 || self.target.is_some_and(|w| w != foreground) {
            self.finish_switch();
        } else if self.target.is_none() {
            self.target = Some(foreground);
        }
    }

    fn stop(&mut self) {
        if self.result.is_some() {
            return;
        }
        let result = if let Purpose::Record(_, timing) = self.purpose {
            let time = self.origin.map_or(0, |first| {
                let now = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() };
                now.wrapping_sub(first).min(300_000)
            });
            ResultData::Events(self.tape.finish(time, timing))
        } else {
            ResultData::Cancel
        };
        self.result = Some(result);
    }

    fn input(&mut self, device: usize, button: Button, down: bool, time: u32) {
        if self.result.is_some() {
            return;
        }
        if (button == Button::Key(VK_F12) && !matches!(self.purpose, Purpose::Record(..)))
            || (button == Button::Key(VK_ESCAPE)
                && self
                    .target
                    .is_none_or(|w| w == crate::windows::shell::window() as usize))
        {
            if down {
                self.stop()
            }
            return;
        }
        if let Purpose::Record(_, timing) = self.purpose {
            if down && button == Button::Key(VK_TAB) && self.tape.held.iter().any(is_alt) {
                self.finish_switch();
                return;
            }
            self.tape.press(button, down, time, timing);
            return;
        }
        if self.purpose == Purpose::Device {
            if down {
                self.result = Some(match identity(device) {
                    Some((vid, pid)) => ResultData::Device(Binding { vid, pid, button }),
                    None => ResultData::Error(
                        "Windows did not identify this input device. Try a shortcut.".into(),
                    ),
                });
            }
            return;
        }
        if let Button::Key(key) = button
            && modifier(key) != 0
        {
            if !down {
                self.modifiers.retain(|&k| k != key)
            } else if !self.modifiers.contains(&key) {
                self.modifiers.push(key)
            }
            return;
        }
        if !down {
            return;
        }
        let step = match button {
            Button::Key(key) => {
                let chord = Chord {
                    key,
                    modifiers: self.modifiers.iter().fold(0, |m, k| m | modifier(*k)),
                };
                if self.purpose == Purpose::Shortcut {
                    self.result = Some(ResultData::Shortcut(chord.text()));
                    return;
                }
                Step::Chord(chord)
            }
            Button::Mouse(n) if self.purpose == Purpose::Insert => Step::Click(n),
            _ => return,
        };
        self.result = Some(ResultData::Events(vec![step]));
    }

    fn finish_switch(&mut self) {
        // A trailing Alt-down came from switching windows. Keep intentional
        // Alt combinations and release their held inputs normally.
        if let Some(Step::Press(key, true)) = self.tape.events.last()
            && is_alt(key)
        {
            let key = *key;
            self.tape.held.retain(|b| *b != key);
            self.tape.events.pop();
            if matches!(self.tape.events.last(), Some(Step::Delay(_))) {
                self.tape.events.pop();
            }
        }
        self.stop();
    }

    fn raw(&mut self, hwnd: HWND, packet: &RAWINPUT) {
        if self.result.is_some() {
            return;
        }
        let foreground = unsafe { GetForegroundWindow() };
        self.sync_window(hwnd as usize, foreground as usize);
        if self.result.is_some() {
            return;
        }
        let elapsed = self.start.elapsed();
        if elapsed > LIMIT
            || self.tape.events.len() + 2 * self.tape.held.len() + 32 >= MAX_EVENTS
            || self.tape.points >= MAX_POINTS
        {
            self.stop();
            return;
        }
        let device = packet.header.hDevice as usize;
        if device == 0 {
            return;
        }
        let msg_time = unsafe { GetMessageTime() } as u32;
        let time = msg_time
            .wrapping_sub(*self.origin.get_or_insert(msg_time))
            .min(300_000);
        let counting = matches!(self.purpose, Purpose::Record(..)) && self.target.is_none();
        if packet.header.dwType == RIM_TYPEKEYBOARD {
            if let Some((k, down)) = raw_key(packet)
                && (!counting || (foreground == hwnd && k == VK_ESCAPE))
            {
                self.input(device, Button::Key(k), down, time);
            }
            return;
        }
        if packet.header.dwType != RIM_TYPEMOUSE {
            return;
        }
        let m = unsafe { packet.data.mouse };
        let b = unsafe { m.Anonymous.Anonymous };
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            return;
        }
        let pos = (cursor.x, cursor.y);
        let prev = std::mem::replace(&mut self.tape.position, pos);
        if (foreground == hwnd || matches!(self.purpose, Purpose::Record(Some(Motion::Window), _)))
            && unsafe { ScreenToClient(foreground, &mut cursor) } == 0
        {
            return;
        }
        let [l, t, r, bottom] = self.stop;
        if foreground == hwnd
            && b.usButtonFlags & 1 != 0
            && (l..r).contains(&cursor.x)
            && (t..bottom).contains(&cursor.y)
        {
            self.stop();
            return;
        }
        if counting || matches!(self.purpose, Purpose::Record(None, _)) {
            return;
        }
        if let Purpose::Record(Some(mode), timing) = self.purpose {
            let moved = m.lLastX != 0 || m.lLastY != 0;
            let first_click = matches!(mode, Motion::Window | Motion::Screen)
                && b.usButtonFlags != 0
                && self.tape.points == 0;
            if moved || first_click {
                let xy = match mode {
                    Motion::Window => (cursor.x, cursor.y),
                    Motion::Screen => pos,
                    Motion::Relative => (pos.0 - prev.0, pos.1 - prev.1),
                    Motion::Raw if m.usFlags & MOUSE_MOVE_ABSOLUTE == 0 => (m.lLastX, m.lLastY),
                    _ => (0, 0),
                };
                self.tape.movement(mode, timing, xy, time);
            }
        }
        for (button, down) in mouse_buttons(b.usButtonFlags) {
            self.input(device, button, down, time);
        }
        if let Some((delta, horizontal)) = wheel(b) {
            match self.purpose {
                Purpose::Record(_, timing) => {
                    self.tape
                        .push(Step::Scroll(delta, horizontal), time, timing)
                }
                Purpose::Insert => {
                    self.result = Some(ResultData::Events(vec![Step::Scroll(delta, horizontal)]))
                }
                Purpose::Device => self.input(
                    device,
                    Button::Wheel {
                        horizontal,
                        positive: delta > 0,
                    },
                    true,
                    time,
                ),
                _ => {}
            }
        }
    }
}

fn is_alt(key: &Button) -> bool {
    matches!(key, Button::Key(VK_LMENU | VK_RMENU | VK_MENU))
}
fn mouse_buttons(flags: u16) -> impl Iterator<Item = (Button, bool)> {
    (0..10)
        .filter(move |i| flags & (1 << i) != 0)
        .map(|i| (Button::Mouse(1 + i / 2), i % 2 == 0))
}
fn wheel(b: RAWMOUSE_0_0) -> Option<(i16, bool)> {
    let flags = u32::from(b.usButtonFlags);
    (flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 && b.usButtonData != 0)
        .then_some((b.usButtonData as i16, flags & RI_MOUSE_HWHEEL != 0))
}
fn raw_key(packet: &RAWINPUT) -> Option<(u16, bool)> {
    let k = unsafe { packet.data.keyboard };
    let ext = u32::from(k.Flags) & RI_KEY_E0 != 0;
    let key = match k.VKey {
        VK_SHIFT if k.MakeCode == 0x36 => VK_RSHIFT,
        VK_SHIFT => VK_LSHIFT,
        VK_CONTROL if ext => VK_RCONTROL,
        VK_CONTROL => VK_LCONTROL,
        VK_MENU if ext => VK_RMENU,
        VK_MENU => VK_LMENU,
        VK_RETURN if ext => NUM_ENTER,
        v => v,
    };
    key_valid(key).then_some((key, u32::from(k.Flags) & RI_KEY_BREAK == 0))
}
fn ids(path: &str) -> Option<(u16, u16)> {
    let path = path.to_ascii_lowercase();
    let id = |prefix: &str| u16::from_str_radix(path.split_once(prefix)?.1.get(..4)?, 16).ok();
    Some((id("vid_")?, id("pid_")?))
}
fn identity(device: usize) -> Option<(u16, u16)> {
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    let len = unsafe {
        GetRawInputDeviceInfoW(
            device as _,
            RIDI_DEVICENAME,
            path.as_mut_ptr().cast(),
            &mut n,
        )
    };
    ids(&String::from_utf16_lossy(path.get(..len as usize)?))
}

struct Routes {
    map: HashMap<Binding, usize>,
    pressed: HashMap<(usize, Button), usize>,
    pending: Option<(usize, usize, Instant)>,
    ctx: egui::Context,
}
impl Routes {
    fn check(&mut self, hwnd: HWND, device: usize, button: Button, down: bool) {
        // Only assigned buttons are matched. No background input history.
        if !self.map.keys().any(|b| b.button == button) {
            return;
        }
        let window = unsafe { GetForegroundWindow() } as usize;
        let source = (device, button);
        if window == 0 || window == hwnd as usize {
            self.pressed.remove(&source);
            return;
        }
        if !matches!(button, Button::Wheel { .. }) {
            if down {
                self.pressed.entry(source).or_insert(window);
                return;
            }
            if self.pressed.remove(&source) != Some(window) {
                return;
            }
        }
        let Some((vid, pid)) = identity(device) else {
            return;
        };
        if let Some(&index) = self.map.get(&Binding { vid, pid, button }) {
            self.pending = Some((index, window, Instant::now()));
            self.ctx.request_repaint();
        }
    }
    fn raw(&mut self, hwnd: HWND, p: &RAWINPUT) {
        let device = p.header.hDevice as usize;
        // SendInput has no physical device. Never route synthesized output back into a macro.
        if device == 0 {
            return;
        }
        match p.header.dwType {
            RIM_TYPEKEYBOARD => {
                if let Some((key, down)) = raw_key(p) {
                    self.check(hwnd, device, Button::Key(key), down)
                }
            }
            RIM_TYPEMOUSE => {
                let b = unsafe { p.data.mouse.Anonymous.Anonymous };
                if b.usButtonFlags == 0 {
                    return;
                }
                for (button, down) in mouse_buttons(b.usButtonFlags) {
                    self.check(hwnd, device, button, down);
                }
                if let Some((delta, horizontal)) = wheel(b) {
                    self.check(
                        hwnd,
                        device,
                        Button::Wheel {
                            horizontal,
                            positive: delta > 0,
                        },
                        true,
                    );
                }
            }
            _ => {}
        }
    }
}

enum Source {
    Capture(Capture),
    Routes(Routes),
}
thread_local! {static SOURCE:RefCell<Option<Source>>=const{RefCell::new(None)};}

pub(crate) fn on_input(hwnd: HWND, lparam: isize) {
    SOURCE.with(|s| {
        let Ok(mut value) = s.try_borrow_mut() else {
            return;
        };
        let Some(source) = value.as_mut() else { return };
        let mut p = RAWINPUT::default();
        let mut n = size_of::<RAWINPUT>() as u32;
        let received = unsafe {
            GetRawInputData(
                lparam as _,
                RID_INPUT,
                (&mut p as *mut RAWINPUT).cast(),
                &mut n,
                size_of::<RAWINPUTHEADER>() as u32,
            )
        };
        if received == u32::MAX || received < size_of::<RAWINPUTHEADER>() as u32 {
            return;
        }
        match source {
            Source::Capture(rec) => rec.raw(hwnd, &p),
            Source::Routes(routes) => routes.raw(hwnd, &p),
        }
    })
}
pub(crate) fn lost_focus() {
    SOURCE.with(|s| {
        if let Ok(mut guard) = s.try_borrow_mut()
            && let Some(Source::Capture(c)) = guard.as_mut()
            && (!matches!(c.purpose, Purpose::Record(..))
                || c.target == Some(crate::windows::shell::window() as usize))
        {
            c.finish_switch()
        }
    });
}

struct Registration(Vec<RAWINPUTDEVICE>);
impl Registration {
    fn start(
        source: Source,
        mouse: bool,
        keyboard: bool,
        background: bool,
    ) -> Result<Self, String> {
        Self::for_window(
            crate::windows::shell::window(),
            source,
            mouse,
            keyboard,
            background,
        )
    }
    fn for_window(
        hwnd: HWND,
        source: Source,
        mouse: bool,
        keyboard: bool,
        background: bool,
    ) -> Result<Self, String> {
        if hwnd.is_null() || SOURCE.with(|s| s.borrow().is_some()) {
            return Err("Close the other input session first.".into());
        }
        let size = size_of::<RAWINPUTDEVICE>() as u32;
        let mut previous = [RAWINPUTDEVICE::default(); 32];
        let mut count = previous.len() as u32;
        let found =
            unsafe { GetRegisteredRawInputDevices(previous.as_mut_ptr(), &mut count, size) };
        let Some(old) = previous.get(..found as usize) else {
            return Err(windows_error("Could not read the input configuration"));
        };
        let mut restore = Vec::new();
        let mut register = Vec::new();
        for (usage, needed) in [(2, mouse), (6, keyboard)] {
            if !needed {
                continue;
            }
            let mut dev = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: usage,
                dwFlags: RIDEV_REMOVE,
                hwndTarget: null_mut(),
            };
            restore.push(
                old.iter()
                    .find(|d| d.usUsagePage == 1 && d.usUsage == usage)
                    .copied()
                    .unwrap_or(dev),
            );
            dev.dwFlags = if background { RIDEV_INPUTSINK } else { 0 };
            dev.hwndTarget = hwnd;
            register.push(dev);
        }
        if unsafe { RegisterRawInputDevices(register.as_ptr(), register.len() as u32, size) } == 0 {
            return Err(windows_error(
                "Could not start reading the requested devices",
            ));
        }
        SOURCE.with(|s| *s.borrow_mut() = Some(source));
        Ok(Self(restore))
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        let _ = SOURCE.try_with(|s| *s.borrow_mut() = None);
        unsafe {
            RegisterRawInputDevices(
                self.0.as_ptr(),
                self.0.len() as u32,
                size_of::<RAWINPUTDEVICE>() as u32,
            );
        }
    }
}

pub struct Recorder {
    _registration: Registration,
    pub purpose: Purpose,
    pub start: Instant,
}
impl Recorder {
    pub fn start(purpose: Purpose, stop: [i32; 4]) -> Result<Self, String> {
        let start = Instant::now();
        let mut cursor = POINT::default();
        unsafe {
            GetCursorPos(&mut cursor);
        }
        let capture = Capture {
            purpose,
            target: None,
            start,
            stop,
            tape: Tape {
                position: (cursor.x, cursor.y),
                ..Default::default()
            },
            origin: None,
            result: None,
            modifiers: vec![],
        };
        Ok(Self {
            _registration: Registration::start(
                Source::Capture(capture),
                true,
                true,
                matches!(purpose, Purpose::Record(..)),
            )?,
            purpose,
            start,
        })
    }
    pub fn poll(&self, stop: [i32; 4], closing: bool) -> (usize, Option<ResultData>) {
        SOURCE.with(|s| {
            let mut value = s.borrow_mut();
            let Some(Source::Capture(c)) = value.as_mut() else {
                return (0, Some(ResultData::Cancel));
            };
            c.stop = stop;
            c.sync_window(
                crate::windows::shell::window() as usize,
                unsafe { GetForegroundWindow() } as usize,
            );
            if closing || self.start.elapsed() >= LIMIT {
                c.stop()
            }
            (c.tape.events.len(), c.result.take())
        })
    }
}

pub struct Shortcuts {
    global: Option<MacroRuntime>,
    routes: Option<Registration>,
    playing: Option<MacroRuntime>,
}
impl Shortcuts {
    pub fn start(entries: &[MacroDefinition], ctx: &egui::Context) -> Result<Self, String> {
        validate_definitions(entries)?;
        let global = entries
            .iter()
            .any(|m| !m.trigger.is_empty())
            .then(|| MacroRuntime::start(entries))
            .transpose()?;
        let map = entries
            .iter()
            .enumerate()
            .filter_map(|(i, m)| m.binding.map(|b| (b, i)))
            .collect::<HashMap<_, _>>();
        let routes = if map.is_empty() {
            None
        } else {
            let mouse = map.keys().any(|b| !matches!(b.button, Button::Key(_)));
            let keys = map.keys().any(|b| matches!(b.button, Button::Key(_)));
            Some(Registration::start(
                Source::Routes(Routes {
                    map,
                    pressed: HashMap::new(),
                    pending: None,
                    ctx: ctx.clone(),
                }),
                mouse,
                keys,
                true,
            )?)
        };
        Ok(Self {
            global,
            routes,
            playing: None,
        })
    }
    pub fn is_running(&self) -> bool {
        self.global.as_ref().is_none_or(MacroRuntime::is_running)
    }
    pub fn poll(&mut self, entries: &[MacroDefinition]) -> Option<String> {
        let error = self
            .playing
            .as_ref()
            .and_then(MacroRuntime::poll_error)
            .or_else(|| self.global.as_ref().and_then(MacroRuntime::poll_error));
        if self.playing.as_ref().is_some_and(|p| !p.is_running()) {
            self.playing = None;
        }
        if self.routes.is_some()
            && let Some((index, window, at)) = SOURCE.with(|s| match s.borrow_mut().as_mut() {
                Some(Source::Routes(r)) => r.pending.take(),
                _ => None,
            })
            && at.elapsed() < Duration::from_millis(350)
            && self.playing.is_none()
        {
            match MacroRuntime::assigned(entries, index, window, Arc::new(AtomicBool::new(false))) {
                Ok(player) => self.playing = Some(player),
                Err(e) => return Some(e),
            }
        }
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn capture(purpose: Purpose) -> Capture {
        Capture {
            purpose,
            target: None,
            start: Instant::now(),
            tape: Tape::default(),
            stop: [0; 4],
            result: None,
            origin: None,
            modifiers: vec![],
        }
    }
    #[test]
    fn shortcut_learning_is_foreground_only_and_restores_windows_routes() {
        // Message-only windows cannot become foreground or receive live input here.
        let window = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!window.is_null());
        let devices = || {
            let mut a = [RAWINPUTDEVICE::default(); 32];
            let mut count = a.len() as u32;
            let n = unsafe {
                GetRegisteredRawInputDevices(
                    a.as_mut_ptr(),
                    &mut count,
                    size_of::<RAWINPUTDEVICE>() as u32,
                )
            };
            let mut routes: Vec<_> = a[..n as usize]
                .iter()
                .filter(|d| d.usUsagePage == 1 && matches!(d.usUsage, 2 | 6))
                .map(|d| (d.usUsage, d.dwFlags, d.hwndTarget))
                .collect();
            routes.sort_unstable();
            routes
        };
        let before = devices();
        let source = Source::Capture(capture(Purpose::Shortcut));
        let registration = Registration::for_window(window, source, true, true, false).unwrap();
        assert_eq!(devices(), [(2, 0, window), (6, 0, window)]);
        lost_focus();
        SOURCE.with(|s| {
            assert!(matches!(
                &*s.borrow(),
                Some(Source::Capture(Capture {
                    result: Some(ResultData::Cancel),
                    ..
                }))
            ))
        });
        drop(registration);
        assert_eq!(devices(), before);
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn countdown_allows_alt_tab_then_locks_one_window_and_excludes_switch_keys() {
        let mut take = capture(Purpose::Record(Some(Motion::Raw), Timing::Instant));
        take.sync_window(10, 10);
        take.sync_window(10, 20);
        assert!(take.target.is_none() && take.result.is_none());
        take.start -= COUNTDOWN;
        take.sync_window(10, 20);
        assert_eq!(take.target, Some(20));
        take.input(1, Button::Mouse(1), true, 0);
        take.tape
            .movement(Motion::Raw, Timing::Instant, (17, -5), 10);
        take.input(1, Button::Mouse(1), false, 20);
        take.input(1, Button::Key(VK_LMENU), true, 30);
        take.input(1, Button::Key(VK_TAB), true, 40);
        take.sync_window(10, 10);
        take.input(1, Button::Key(VK_X), true, 50);
        let Some(ResultData::Events(events)) = take.result else {
            panic!()
        };
        assert_eq!(
            events,
            vec![
                Step::Press(Button::Mouse(1), true),
                Step::Move(
                    Motion::Raw,
                    vec![Point {
                        x: 17,
                        y: -5,
                        ms: 0
                    }]
                ),
                Step::Press(Button::Mouse(1), false),
            ]
        );
    }
    #[test]
    fn switching_away_finishes_held_keys_and_keeps_shortcut_learning_local() {
        for purpose in [Purpose::Insert, Purpose::Shortcut, Purpose::Device] {
            let mut learn = capture(purpose);
            learn.sync_window(10, 20);
            assert!(matches!(learn.result, Some(ResultData::Cancel)));
        }
        for next in [0, 10, 30] {
            let mut take = capture(Purpose::Record(None, Timing::Instant));
            take.start -= COUNTDOWN;
            take.sync_window(10, 20);
            take.input(1, Button::Key(VK_W), true, 0);
            take.sync_window(10, next);
            take.input(1, Button::Key(VK_S), true, 1);
            let Some(ResultData::Events(events)) = take.result else {
                panic!()
            };
            assert_eq!(
                events,
                vec![
                    Step::Press(Button::Key(VK_W), true),
                    Step::Press(Button::Key(VK_W), false)
                ]
            );
        }
    }

    #[test]
    fn shortcut_learning_and_stopping_never_record_the_stop_key() {
        let mut session = capture(Purpose::Shortcut);
        session.input(1, Button::Key(VK_LCONTROL), true, 0);
        session.input(1, Button::Key(VK_RMENU), true, 5);
        session.input(1, Button::Key(VK_G), true, 10);
        assert!(matches!(session.result, Some(ResultData::Shortcut(ref x)) if x == "Ctrl+Alt+G"));
        {
            let mut session = capture(Purpose::Record(Some(Motion::Off), Timing::Instant));
            session.input(1, Button::Mouse(4), true, 0);
            session.input(1, Button::Key(VK_ESCAPE), true, 10);
            session.input(1, Button::Key(VK_A), true, 15);
            let Some(ResultData::Events(events)) = session.result else {
                panic!()
            };
            assert_eq!(
                events,
                [
                    Step::Press(Button::Mouse(4), true),
                    Step::Press(Button::Mouse(4), false)
                ]
            );
        }
    }

    #[test]
    fn game_recording_does_not_reserve_f12_or_escape() {
        let mut take = capture(Purpose::Record(None, Timing::Instant));
        take.start -= COUNTDOWN;
        take.sync_window(10, 20);
        for k in [VK_F12, VK_ESCAPE] {
            take.input(1, Button::Key(k), true, 10);
            take.input(1, Button::Key(k), false, 20);
        }
        assert!(take.result.is_none());
        assert_eq!(take.tape.events.len(), 4);
    }

    #[test]
    fn preserves_holds_and_filters_repeat_and_orphan_releases() {
        let mut t = Tape::default();
        let key = Button::Key(VK_A);
        for (ms, down) in [(0, false), (12, true), (35, true), (75, false)] {
            t.press(key, down, ms, Timing::Recorded)
        }
        t.press(Button::Mouse(4), true, 85, Timing::Recorded);
        assert_eq!(
            t.finish(119, Timing::Recorded),
            vec![
                Step::Press(key, true),
                Step::Delay(Duration::from_millis(63)),
                Step::Press(key, false),
                Step::Delay(Duration::from_millis(10)),
                Step::Press(Button::Mouse(4), true),
                Step::Delay(Duration::from_millis(34)),
                Step::Press(Button::Mouse(4), false)
            ]
        );
    }
    #[test]
    fn coalesces_fast_deltas_and_keeps_absolute_endpoints() {
        for mode in [
            Motion::Relative,
            Motion::Raw,
            Motion::Screen,
            Motion::Window,
        ] {
            let mut tape = Tape::default();
            for time in 0..16 {
                tape.movement(mode, Timing::Recorded, (3, -1), time);
            }
            let Step::Move(_, path) = &tape.events[0] else {
                panic!()
            };
            assert_eq!(path.len(), 2);
            assert_eq!(path[1].ms, 8);
            assert_eq!(
                path[1].x,
                if matches!(mode, Motion::Relative | Motion::Raw) {
                    24
                } else {
                    3
                }
            );
        }
    }
    #[test]
    fn device_id_is_model_only_and_distinguishes_keypad() {
        let (vid, pid) = ids("HID#VID_1532&PID_022B&MI_00#instance").unwrap();
        let binding = Binding {
            vid,
            pid,
            button: Button::Key(VK_A),
        };
        assert!(binding.label().contains("Tartarus V2"));
        assert_ne!(
            binding,
            Binding {
                pid: 0x0228,
                ..binding
            }
        );
        assert_eq!(ids("Unknown"), None);
    }
    #[test]
    fn mouse_and_timing_modes() {
        assert_eq!(
            mouse_buttons(0x141).collect::<Vec<_>>(),
            [
                (Button::Mouse(1), true),
                (Button::Mouse(4), true),
                (Button::Mouse(5), true)
            ]
        );
        let mut t = Tape::default();
        t.push(Step::Click(2), 5, Timing::Instant);
        t.push(Step::Click(1), 41, Timing::Instant);
        t.push(Step::Click(3), 200, Timing::Fixed(50));
        assert_eq!(t.events.len(), 4);
        assert_eq!(t.events[2], Step::Delay(Duration::from_millis(50)));
    }
}

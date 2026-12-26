use super::{
    engine::{Action, Engine},
    *,
};
use std::{
    cell::RefCell,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WAIT_FAILED, WAIT_OBJECT_0, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{CreateEventW, SetEvent},
    },
    UI::{
        Input::{
            GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICENAME,
            RIM_TYPEKEYBOARD,
        },
        Shell::{
            QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
        },
        WindowsAndMessaging::*,
    },
};

const OFF: u8 = 0;
const EMPTY: u8 = 1;
const WAITING: u8 = 2;
const RELEASE: u8 = 3;
const ACTIVE: u8 = 4;
const LOCKED: u8 = 5;
const FAULT: u8 = 6;
const EMERGENCY: u8 = 7;
const SEND_FAILED: u8 = 8;
const INVALID: u8 = 9;

#[derive(Default)]
pub struct Runtime {
    ui_window: usize,
    worker: Option<Worker>,
    idle: u8,
}

struct Request {
    source: u16,
    shifted: bool,
    window: usize,
    time: Instant,
    cancelled: Arc<AtomicBool>,
}

const QUEUE_SIZE: usize = 16;

impl Request {
    fn binding<'a>(&self, cfg: &'a Config) -> Option<&'a Assignment> {
        let layer = if self.shifted {
            &cfg.hypershift
        } else {
            &cfg.standard
        };
        layer.get(&self.source)
    }
}

fn next_ready(
    queue: &mut Vec<Request>,
    cfg: &Config,
    busy: bool,
) -> Option<(Assignment, usize, Arc<AtomicBool>)> {
    // Macros need no HID access. A background device scan must not
    // delay a foreground shortcut or cause it to be played much later.
    queue.retain(|r| !r.cancelled.load(Relaxed) && r.time.elapsed() < Duration::from_secs(2));
    let index = queue.iter().position(|r| {
        r.binding(cfg)
            .is_some_and(|b| !busy || matches!(b, Assignment::Macro(_)))
    })?;
    let request = queue.remove(index);
    Some((
        request.binding(cfg)?.clone(),
        request.window,
        request.cancelled,
    ))
}

impl Runtime {
    pub fn with_window(window: &impl raw_window_handle::HasWindowHandle) -> Self {
        let handle = window.window_handle().ok().map(|w| w.as_raw());
        let ui_window = match handle {
            Some(raw_window_handle::RawWindowHandle::Win32(w)) => w.hwnd.get() as usize,
            _ => 0,
        };
        Self {
            ui_window,
            ..Default::default()
        }
    }

    /// The hook queues only a source and context. The UI resolves the
    /// applied binding and performs library access and device writes.
    pub fn next_assignment(&mut self, busy: bool) -> Option<(Assignment, usize, Arc<AtomicBool>)> {
        if !self.active() {
            return None;
        }
        let worker = self.worker.as_mut()?;
        for r in worker.requests.try_iter().take(QUEUE_SIZE) {
            if worker.queue.len() == QUEUE_SIZE {
                worker.queue.remove(0);
            }
            worker.queue.push(r);
        }
        next_ready(&mut worker.queue, &worker.config, busy)
    }
    /// An emergency or a Windows failure disarms the applied configuration.
    /// Callers must only re-arm it after an explicit user action.
    pub fn update(&mut self, config: &mut Config, connected: bool) {
        if let Some(worker) = &self.worker {
            let shared = worker.shared.clone();
            if connected
                && worker.config == *config
                && shared.state.load(Relaxed) < FAULT
                && !worker.thread.as_ref().is_some_and(JoinHandle::is_finished)
            {
                return;
            }
            // Join the old hook and release its outputs before starting another.
            self.worker = None;
            self.idle = shared.state.load(Relaxed);
            if self.idle >= FAULT {
                config.enabled = false;
            }
        }
        if !config.enabled {
            if self.idle < FAULT {
                self.idle = OFF;
            }
        } else if !connected {
            self.idle = WAITING;
        } else if !config.has_rules() {
            self.idle = EMPTY;
        } else if config.validate().is_err() {
            self.idle = INVALID;
            config.enabled = false;
        } else if let Some(worker) = Worker::start(config, self.ui_window) {
            self.worker = Some(worker);
        } else {
            self.idle = FAULT;
            config.enabled = false;
        }
    }

    fn state(&self) -> u8 {
        self.worker
            .as_ref()
            .map_or(self.idle, |w| w.shared.state.load(Relaxed))
    }

    pub fn active(&self) -> bool {
        self.state() == ACTIVE
    }

    pub fn status(&self) -> &'static str {
        match self.state() {
            OFF => "Keyboard controls are off",
            EMPTY => "No keyboard rules enabled",
            WAITING => "Waiting for a supported keyboard",
            RELEASE => "Release held keys to start",
            ACTIVE => {
                if let Some(w) = &self.worker
                    && w.config.gaming == GamingMode::GameOnly
                {
                    if w.shared.gaming.load(Relaxed) {
                        "Active on all keyboards · Gaming Mode on"
                    } else {
                        "Active on all keyboards · Gaming Mode on standby"
                    }
                } else {
                    "Active on all keyboards"
                }
            }
            LOCKED => "Paused while Windows is locked or idle",
            EMERGENCY => "Stopped with Ctrl+Shift+Esc",
            SEND_FAILED => "Windows rejected a key event. Controls stopped.",
            INVALID => "Check the key assignments and Snap Tap pairs",
            _ => "Windows keyboard controls could not run",
        }
    }
}

struct Shared {
    ui_window: usize,
    requests: SyncSender<Request>,
    state: AtomicU8,
    gaming: AtomicBool,
    stop: AtomicBool,
    wake: OwnedHandle,
}

struct Worker {
    queue: Vec<Request>,
    requests: Receiver<Request>,
    shared: Arc<Shared>,
    config: Config,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn start(config: &Config, ui_window: usize) -> Option<Self> {
        let wake = unsafe { CreateEventW(null(), 0, 0, null()) };
        if wake.is_null() {
            return None;
        }
        let (tx, requests) = sync_channel(QUEUE_SIZE);
        let shared = Arc::new(Shared {
            ui_window,
            requests: tx,
            state: AtomicU8::new(WAITING),
            gaming: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            wake: unsafe { OwnedHandle::from_raw_handle(wake) },
        });
        let state = shared.clone();
        let rules = config.clone();
        let thread = thread::Builder::new()
            .name("Keyboard monitor".into())
            .spawn(move || monitor(&rules, &state))
            .ok()?;
        Some(Self {
            queue: Vec::new(),
            requests,
            shared,
            config: config.clone(),
            thread: Some(thread),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            if thread.join().is_err() {
                self.shared.state.store(FAULT, Relaxed);
            }
        }
    }
}

// Device enumeration and Shell queries never run on the hook thread. Poll
// independently of the UI so unplugging also pauses controls in the tray.
fn monitor(config: &Config, shared: &Arc<Shared>) {
    let mut hook = None;
    let mut next_scan = Instant::now();
    let mut present = false;
    while !shared.stop.load(Relaxed) && shared.state.load(Relaxed) < FAULT {
        if Instant::now() >= next_scan {
            present = supported_keyboard_present();
            next_scan = Instant::now() + Duration::from_secs(2);
        }
        let mut shell = 0;
        if present && unsafe { SHQueryUserNotificationState(&mut shell) } < 0 {
            shell = 0;
        }
        let gaming = present
            && gaming_active(config, shell, || {
                crate::windows::games::foreground_matches(&config.games)
            });
        shared.gaming.store(gaming, Relaxed);
        if !present || shell == QUNS_NOT_PRESENT {
            hook = None;
            if shared.state.load(Relaxed) >= FAULT {
                break;
            }
            shared
                .state
                .store(if present { LOCKED } else { WAITING }, Relaxed);
        } else if hook.is_none() {
            let engine = Engine::new(config);
            // Never take over a key already held when rules change. Probe
            // only the keys in the rules and emergency shortcut, before arming.
            if keys_held(&engine) {
                shared.state.store(RELEASE, Relaxed);
            } else {
                let state = shared.clone();
                match thread::Builder::new()
                    .name("Keyboard controls".into())
                    .spawn(move || listen(engine, state))
                {
                    Ok(thread) => hook = Some(HookThread(shared.clone(), Some(thread))),
                    Err(_) => {
                        shared.state.store(FAULT, Relaxed);
                        break;
                    }
                }
            }
        } else if hook
            .as_ref()
            .is_some_and(|h| h.1.as_ref().is_some_and(JoinHandle::is_finished))
        {
            break;
        }
        thread::park_timeout(Duration::from_millis(250));
    }
}

fn gaming_active(config: &Config, shell: i32, selected_game: impl FnOnce() -> bool) -> bool {
    match config.gaming {
        GamingMode::Off => false,
        GamingMode::Always => true,
        GamingMode::GameOnly if !config.games.is_empty() => selected_game(),
        GamingMode::GameOnly => matches!(shell, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN),
    }
}

struct HookThread(Arc<Shared>, Option<JoinHandle<()>>);

impl Drop for HookThread {
    fn drop(&mut self) {
        if let Some(thread) = self.1.take() {
            unsafe { SetEvent(self.0.wake.as_raw_handle()) };
            if thread.join().is_err() {
                self.0.state.store(FAULT, Relaxed);
            }
        }
    }
}

fn supported_keyboard_path(path: &str) -> bool {
    let Some(fields) = path.split('#').nth(1) else {
        return false;
    };
    // Only match the hardware ID, never a serial number or a mouse's keyboard collection.
    let id = fields.to_ascii_lowercase();
    let Some(pid) = id
        .strip_prefix("vid_1532&pid_")
        .or_else(|| id.split_once("vid&00021532_pid&").map(|(_, pid)| pid))
        .and_then(|rest| rest.split(['&', '_']).next())
    else {
        return false;
    };
    pid.len() == 4
        && pid.bytes().all(|v| v.is_ascii_hexdigit())
        && u16::from_str_radix(pid, 16).is_ok_and(supports_pid)
}

fn supported_keyboard_present() -> bool {
    let mut count = 0;
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    if unsafe { GetRawInputDeviceList(null_mut(), &mut count, size) } != 0 || count > 4096 {
        return false;
    }
    let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize];
    let found = unsafe { GetRawInputDeviceList(devices.as_mut_ptr(), &mut count, size) };
    let Some(devices) = devices.get(..found as usize) else {
        return false;
    };
    devices
        .iter()
        .filter(|dev| dev.dwType == RIM_TYPEKEYBOARD)
        .any(|dev| {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            let result = unsafe {
                GetRawInputDeviceInfoW(
                    dev.hDevice,
                    RIDI_DEVICENAME,
                    name.as_mut_ptr().cast(),
                    &mut len,
                )
            };
            result != u32::MAX && supported_keyboard_path(&String::from_utf16_lossy(&name))
        })
}

struct Session {
    repeats: turbo::Repeats,
    power_epoch: usize,
    cancelled: Arc<AtomicBool>,
    shared: Arc<Shared>,
    engine: Engine,
    codes: Codes,
    // Keep key-up paired with key-down across layout/Num Lock changes.
    // Only scan codes for currently held, watched keys have entries.
    source: [u16; 512],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Code {
    vk: u16,
    scan: u16,
}

struct Codes {
    // While a key is held, its native VK/scan can differ from its configured
    // identity (e.g. keypad 4 sends Left with Num Lock off). Use the original
    // for all repeats, Snap Tap transitions and releases from any owner.
    mapped: [Code; COUNT],
    native: [Option<Code>; COUNT],
}

impl Codes {
    fn code(&self, key: usize) -> Code {
        self.native[key].unwrap_or(self.mapped[key])
    }

    fn route(
        &mut self,
        engine: &mut Engine,
        key: usize,
        down: bool,
        code: Code,
        gaming: bool,
        alt: bool,
    ) -> Action {
        if !engine.watched[key] {
            return Action::Pass;
        }
        let held = engine.owned(key);
        let action = engine.event(key, down, gaming, alt);
        if down && !held && engine.owned(key) {
            self.native[key] = Some(code);
        }
        if action == Action::Pass && held && self.code(key) != code {
            if down {
                return Action::Send { up: 0, down: key };
            }
            if !engine.owned(key) {
                engine.release_due[key] = true;
                return Action::Send { up: key, down: 0 };
            }
        }
        action
    }

    fn retire(&mut self, engine: &Engine, key: usize) {
        if !engine.owned(key) && !engine.release_due[key] {
            self.native[key] = None;
        }
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn vk(key: usize) -> u16 {
    if key == NUM_ENTER as usize {
        VK_RETURN
    } else {
        key as u16
    }
}

fn input(code: Code, up: bool) -> INPUT {
    let button = match code.vk {
        VK_LBUTTON => Some((MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0)),
        VK_RBUTTON => Some((MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0)),
        VK_MBUTTON => Some((MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0)),
        VK_XBUTTON1 => Some((MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1)),
        VK_XBUTTON2 => Some((MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2)),
        _ => None,
    };
    if let Some((press, release, data)) = button {
        return mouse_input(if up { release } else { press }, data);
    }
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if code.scan >> 8 == 0xe0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code.vk,
                wScan: code.scan & 0xff,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn mouse_input(flags: u32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                ..Default::default()
            },
        },
    }
}

fn wheel_input(action: MouseAction) -> INPUT {
    use MouseAction::*;
    let horizontal = matches!(action, ScrollLeft | ScrollRight);
    let delta = if matches!(action, ScrollLeft | ScrollDown) {
        -120
    } else {
        120
    };
    mouse_input(
        if horizontal {
            MOUSEEVENTF_HWHEEL
        } else {
            MOUSEEVENTF_WHEEL
        },
        delta,
    )
}

fn keys_held(engine: &Engine) -> bool {
    const NUMPAD_NAV: [u16; 10] = [
        VK_INSERT, VK_END, VK_DOWN, VK_NEXT, VK_LEFT, VK_CLEAR, VK_RIGHT, VK_HOME, VK_UP, VK_PRIOR,
    ];
    let held = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) < 0 };
    (1..COUNT).any(|key| {
        engine.watched[key]
            && (held(vk(key))
                || match key as u16 {
                    VK_NUMPAD0..=VK_NUMPAD9 => held(NUMPAD_NAV[key - VK_NUMPAD0 as usize]),
                    VK_DECIMAL => held(VK_DELETE),
                    _ => false,
                })
    })
}

fn send(batch: &[INPUT]) -> usize {
    unsafe {
        SendInput(
            batch.len() as u32,
            batch.as_ptr(),
            size_of::<INPUT>() as i32,
        ) as usize
    }
}

pub(crate) fn source_key(vk: u16, extended: bool, scan: u32) -> u16 {
    if extended && vk == VK_RETURN {
        return NUM_ENTER;
    }
    // Num Lock off: keypad navigation shares VKs with the arrow cluster.
    if !extended && matches!(vk, VK_INSERT | VK_DELETE | VK_CLEAR | VK_PRIOR..=VK_DOWN) {
        return match scan {
            0x47..=0x49 => VK_NUMPAD7 + (scan - 0x47) as u16,
            0x4b..=0x4d => VK_NUMPAD4 + (scan - 0x4b) as u16,
            0x4f..=0x51 => VK_NUMPAD1 + (scan - 0x4f) as u16,
            0x52 => VK_NUMPAD0,
            0x53 => VK_DECIMAL,
            _ => vk,
        };
    }
    vk
}

impl Session {
    fn tick(&mut self) -> u32 {
        let now = Instant::now();
        let timeout = self.repeats.wait_ms(now);
        if timeout != 0 {
            return timeout;
        }
        let epoch = crate::windows::resume::power_epoch();
        if self.shared.stop.load(Relaxed)
            || self.shared.state.load(Relaxed) != ACTIVE
            || epoch != self.power_epoch
        {
            self.repeats.clear();
            return u32::MAX;
        }
        let window = unsafe { GetForegroundWindow() } as usize;
        let gaming = self.shared.gaming.load(Relaxed);
        let mut failed = false;
        self.repeats.tick(now, window, |pulse| {
            if failed || self.shared.stop.load(Relaxed) {
                return false;
            }
            if let Some(key) = pulse.button() {
                let alt = unsafe { GetAsyncKeyState(VK_MENU.into()) < 0 };
                // Never release another assignment's held output or a physical drag.
                if !self.engine.can_pulse(key, gaming, alt)
                    || unsafe { GetAsyncKeyState(vk(key).into()) < 0 }
                {
                    return false;
                }
            }
            failed = !send_pulse(&mut self.engine, &self.codes, pulse, send);
            !failed
        });
        if failed {
            self.stop(SEND_FAILED);
        }
        self.repeats.wait_ms(Instant::now())
    }

    fn stop(&self, reason: u8) -> bool {
        self.cancelled.store(true, Relaxed);
        self.shared.state.store(reason, Relaxed);
        unsafe { SetEvent(self.shared.wake.as_raw_handle()) };
        false
    }
    fn suppress(&mut self, event: &KBDLLHOOKSTRUCT) -> bool {
        if self.shared.state.load(Relaxed) != ACTIVE || self.shared.stop.load(Relaxed) {
            return false;
        }
        let down = event.flags & LLKHF_UP == 0;
        let extended = event.flags & LLKHF_EXTENDED != 0;
        let mut key = source_key(event.vkCode as u16, extended, event.scanCode);
        if (1..=255).contains(&event.scanCode) {
            let entry = &mut self.source[event.scanCode as usize + usize::from(extended) * 256];
            if *entry != 0 {
                key = *entry;
            }
            if self.engine.watched[key as usize] {
                *entry = if down { key } else { 0 };
            }
        }
        let key = key as usize;
        if !down {
            self.repeats.release(key);
        }
        let code = Code {
            vk: event.vkCode as u16,
            scan: (event.scanCode as u16 & 0xff) | if extended { 0xe000 } else { 0 },
        };
        let target = self.engine.target(key);
        let action = self.codes.route(
            &mut self.engine,
            key,
            down,
            code,
            self.shared.gaming.load(Relaxed),
            event.flags & LLKHF_ALTDOWN != 0,
        );
        if !down && !matches!(action, Action::Send { .. }) {
            self.codes.retire(&self.engine, target);
        }
        match action {
            Action::Pass => false,
            Action::Block => true,
            Action::Stop => self.stop(EMERGENCY),
            Action::Turbo(turbo) => {
                let epoch = crate::windows::resume::power_epoch();
                if epoch != self.power_epoch {
                    self.repeats.clear();
                    self.power_epoch = epoch;
                }
                self.repeats.start(
                    key,
                    unsafe { GetForegroundWindow() } as usize,
                    turbo,
                    Instant::now(),
                );
                self.tick();
                true
            }
            Action::Command { source, shifted } => {
                // Never wait for the UI or run a macro on the hook thread.
                let queued = self.shared.requests.try_send(Request {
                    source,
                    shifted,
                    window: unsafe { GetForegroundWindow() } as usize,
                    time: Instant::now(),
                    cancelled: self.cancelled.clone(),
                });
                if queued.is_ok() && self.shared.ui_window != 0 {
                    // Same pointer-free, asynchronous wake used by Emerald's
                    // eframe backend for minimized and hidden windows.
                    unsafe { PostMessageW(self.shared.ui_window as _, WM_PAINT, 0, 0) };
                }
                true
            }
            Action::Wheel(action) => send(&[wheel_input(action)]) == 1 || self.stop(SEND_FAILED),
            Action::Send { up, down } => {
                let batch = [
                    input(self.codes.code(up), true),
                    input(self.codes.code(down), false),
                ];
                let batch = &batch[usize::from(up == 0)..1 + usize::from(down != 0)];
                let sent = send(batch);
                self.engine.accepted(up, down, sent);
                self.codes.retire(&self.engine, up);
                if sent != batch.len() {
                    return self.stop(SEND_FAILED);
                }
                true
            }
        }
    }
}

fn send_pulse(
    engine: &mut Engine,
    codes: &Codes,
    pulse: Pulse,
    inject: impl FnOnce(&[INPUT]) -> usize,
) -> bool {
    if let Some(key) = pulse.button() {
        let code = codes.code(key);
        let sent = inject(&[input(code, false), input(code, true)]);
        // A partial batch accepted only the press. Session teardown owes an up.
        engine.release_due[key] = sent == 1;
        sent == 2
    } else if let Pulse::Mouse(wheel) = pulse {
        inject(&[wheel_input(wheel)]) == 1
    } else {
        false
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancelled.store(true, Relaxed);
        let batch: Vec<_> = (1..COUNT)
            .filter(|&key| self.engine.release_due[key])
            .map(|key| input(self.codes.code(key), true))
            .collect();
        if !batch.is_empty() {
            let sent = send(&batch);
            if sent < batch.len() && send(&batch[sent..]) != batch.len() - sent {
                self.shared.state.store(SEND_FAILED, Relaxed);
            }
        }
    }
}

unsafe extern "system" fn callback(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && l != 0 {
        // Windows owns this structure for the duration of HC_ACTION.
        let event = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        // SendInput may re-enter the hook. Ignore all software injections,
        // including Emerald macros, before accessing thread-local state.
        if physical(event)
            && CURRENT.with(|cell| {
                cell.try_borrow_mut()
                    .is_ok_and(|mut current| current.as_mut().is_some_and(|s| s.suppress(event)))
            })
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

fn physical(event: &KBDLLHOOKSTRUCT) -> bool {
    event.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) == 0
        && (1..=254).contains(&event.vkCode)
}

fn listen(engine: Engine, shared: Arc<Shared>) {
    let mapped = std::array::from_fn(|key| {
        let scan = if key == NUM_ENTER as usize {
            0xe01c
        } else if engine.watched[key] {
            unsafe { MapVirtualKeyW(vk(key) as u32, MAPVK_VK_TO_VSC_EX) as u16 }
        } else {
            0
        };
        Code { vk: vk(key), scan }
    });
    let mut msg = MSG::default();
    unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) };
    let hook =
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), GetModuleHandleW(null()), 0) };
    if hook.is_null() {
        shared.state.store(FAULT, Relaxed);
        return;
    }
    CURRENT.with(|cell| {
        *cell.borrow_mut() = Some(Session {
            repeats: turbo::Repeats::new(),
            power_epoch: crate::windows::resume::power_epoch(),
            cancelled: Arc::new(AtomicBool::new(false)),
            shared: shared.clone(),
            engine,
            codes: Codes {
                mapped,
                native: [None; COUNT],
            },
            source: [0; 512],
        })
    });
    shared.state.store(RELEASE, Relaxed);
    loop {
        let mut timeout = CURRENT.with(|c| c.borrow_mut().as_mut().map_or(u32::MAX, Session::tick));
        if shared.state.load(Relaxed) == RELEASE {
            // Cover the gap between the initial probe and hook installation.
            if CURRENT.with(|c| c.borrow().as_ref().is_some_and(|s| keys_held(&s.engine))) {
                timeout = 250;
            } else {
                shared.state.store(ACTIVE, Relaxed);
            }
        }
        let result = unsafe {
            MsgWaitForMultipleObjectsEx(
                1,
                &shared.wake.as_raw_handle(),
                timeout,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        if result == WAIT_OBJECT_0 {
            break;
        }
        if result == WAIT_FAILED {
            shared.state.store(FAULT, Relaxed);
            break;
        }
        // PeekMessage dispatches sent hook notifications even if no queued
        // message is returned. One at a time keeps cancellation responsive.
        if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0
            && msg.message == WM_QUIT
        {
            shared.state.store(FAULT, Relaxed);
            break;
        }
    }
    unsafe { UnhookWindowsHookEx(hook) };
    drop(CURRENT.with(|cell| cell.borrow_mut().take()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_device_writes_allow_macros_and_never_replay_a_stopped_hook() {
        let macro_action = Assignment::Macro("Paste".into());
        let profile = Assignment::Profile("Day".into());
        let cfg = Config {
            standard: [(VK_A, profile.clone())].into(),
            hypershift: [(VK_A, macro_action.clone())].into(),
            ..Config::default()
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let request = |shifted| Request {
            source: VK_A,
            shifted,
            time: Instant::now(),
            window: 5,
            cancelled: cancelled.clone(),
        };
        let mut queue = vec![request(false), request(true)];
        let (binding, window, guard) = next_ready(&mut queue, &cfg, true).unwrap();
        assert_eq!((binding, window), (macro_action, 5));
        assert!(next_ready(&mut queue, &cfg, true).is_none());
        assert_eq!(next_ready(&mut queue, &cfg, false).unwrap().0, profile);
        queue.push(Request {
            time: Instant::now() - Duration::from_secs(3),
            ..request(true)
        });
        assert!(next_ready(&mut queue, &cfg, false).is_none());
        queue.push(request(false));
        cancelled.store(true, Relaxed);
        assert!(guard.load(Relaxed));
        assert!(next_ready(&mut queue, &cfg, false).is_none());
    }

    #[test]
    fn mouse_packets_pair_button_flags_and_preserve_signed_wheel_delta() {
        let code = Code {
            vk: VK_XBUTTON2,
            scan: 0,
        };
        for (up, flag) in [(false, MOUSEEVENTF_XDOWN), (true, MOUSEEVENTF_XUP)] {
            let packet = input(code, up);
            assert_eq!(packet.r#type, INPUT_MOUSE);
            let data = unsafe { packet.Anonymous.mi };
            assert_eq!((data.dwFlags, data.mouseData), (flag, 2));
        }
        for (direction, flag, amount) in [
            (MouseAction::ScrollLeft, MOUSEEVENTF_HWHEEL, -120),
            (MouseAction::ScrollRight, MOUSEEVENTF_HWHEEL, 120),
            (MouseAction::ScrollDown, MOUSEEVENTF_WHEEL, -120),
            (MouseAction::ScrollUp, MOUSEEVENTF_WHEEL, 120),
        ] {
            let data = unsafe { wheel_input(direction).Anonymous.mi };
            assert_eq!((data.dwFlags, data.mouseData as i32), (flag, amount));
        }
    }

    #[test]
    fn chosen_games_override_fullscreen_detection() {
        let mut config = Config {
            gaming: GamingMode::GameOnly,
            ..Default::default()
        };
        assert!(gaming_active(&config, QUNS_BUSY, || unreachable!()));
        assert!(gaming_active(
            &config,
            QUNS_RUNNING_D3D_FULL_SCREEN,
            || unreachable!()
        ));
        assert!(!gaming_active(&config, 0, || unreachable!()));
        config.games.push(r"D:\Games\game.exe".into());
        assert!(!gaming_active(&config, QUNS_BUSY, || false));
        assert!(gaming_active(&config, 0, || true));
        config.gaming = GamingMode::Off;
        assert!(!gaming_active(&config, QUNS_BUSY, || unreachable!()));
    }

    #[test]
    fn turbo_click_is_an_atomic_pair_and_partial_input_is_released_on_teardown() {
        let codes = Codes {
            mapped: std::array::from_fn(|key| Code {
                vk: vk(key),
                scan: 0,
            }),
            native: [None; COUNT],
        };
        let mut e = Engine::new(&Config::default());
        let left = Pulse::Mouse(MouseAction::Left);
        assert!(send_pulse(&mut e, &codes, left, |batch| {
            assert_eq!(batch.len(), 2);
            assert_eq!(
                unsafe { batch[0].Anonymous.mi.dwFlags },
                MOUSEEVENTF_LEFTDOWN
            );
            assert_eq!(unsafe { batch[1].Anonymous.mi.dwFlags }, MOUSEEVENTF_LEFTUP);
            2
        }));
        assert!(!e.release_due[VK_LBUTTON as usize]);
        assert!(!send_pulse(&mut e, &codes, left, |_| 1));
        assert!(e.release_due[VK_LBUTTON as usize]);
        assert!(send_pulse(
            &mut e,
            &codes,
            Pulse::Mouse(MouseAction::ScrollUp),
            |batch| batch.len()
        ));
        assert!(send_pulse(&mut e, &codes, Pulse::Key(VK_Z), |batch| {
            assert_eq!(unsafe { batch[1].Anonymous.ki.dwFlags }, KEYEVENTF_KEYUP);
            batch.len()
        }));
    }

    #[test]
    fn input_filter_and_extended_keys() {
        let mut event = KBDLLHOOKSTRUCT {
            vkCode: u32::from(VK_A),
            ..Default::default()
        };
        assert!(physical(&event));
        for flag in [LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED] {
            event.flags = flag | LLKHF_UP;
            assert!(!physical(&event));
        }
        assert_eq!(source_key(VK_LEFT, false, 0x4b), VK_NUMPAD4);
        assert_eq!(source_key(VK_LEFT, true, 0x4b), VK_LEFT);
        assert_eq!(source_key(VK_RETURN, true, 0x1c), NUM_ENTER);
        assert_eq!(source_key(VK_RETURN, false, 0x1c), VK_RETURN);
        let up = unsafe {
            input(
                Code {
                    vk: VK_RETURN,
                    scan: 0xe01c,
                },
                true,
            )
            .Anonymous
            .ki
        };
        assert_eq!(up.wScan, 0x1c);
        assert_eq!(up.dwFlags, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP);
        assert!(supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_0228&MI_00#..."
        ));
        assert!(supported_keyboard_path(
            r"\\?\HID#vid_1532&pid_024e&MI_00#..."
        ));
        assert!(!supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_024E1&MI_00#..."
        ));
        assert!(!supported_keyboard_path(
            r"\\?\HID#VID_1234&PID_024E&MI_00#..."
        ));
        assert!(!supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_0229&MI_00#..."
        ));
        assert!(!supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_00AB&MI_00#..."
        ));
        assert!(supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_025C&MI_00#..."
        ));
        assert!(supported_keyboard_path(
            r"\\?\HID#VID_1532&PID_022B&MI_00#..."
        ));
        assert!(supported_keyboard_path(
            r"\\?\HID#{00001812}_VID&00021532_PID&0257_REV&0001#..."
        ));
    }

    #[test]
    fn keypad_releases_match_original_vk_even_if_num_lock_changes() {
        let mut e = Engine::new(&Config {
            snap_enabled: true,
            snap_pairs: vec![[VK_NUMPAD4, VK_D]],
            remaps_enabled: true,
            standard: [(VK_X, Assignment::Key(VK_NUMPAD4))].into(),
            ..Default::default()
        });
        let mut c = Codes {
            mapped: std::array::from_fn(|key| Code {
                vk: vk(key),
                scan: 0,
            }),
            native: [None; COUNT],
        };
        let (k, d, x) = (VK_NUMPAD4 as usize, VK_D as usize, VK_X as usize);
        let nav = Code {
            vk: VK_LEFT,
            scan: 0x4b,
        };
        let digit = c.mapped[k];
        assert_eq!(c.route(&mut e, k, true, nav, false, false), Action::Pass);
        assert_eq!(
            c.route(&mut e, d, true, c.mapped[d], false, false),
            Action::Send { up: k, down: d }
        );
        assert_eq!(c.code(k), nav);
        e.accepted(k, d, 2);
        c.retire(&e, k);
        assert_eq!(
            c.route(&mut e, d, false, c.mapped[d], false, false),
            Action::Send { up: d, down: k }
        );
        assert_eq!(c.code(k), nav);
        e.accepted(d, k, 2);
        assert_eq!(
            c.route(&mut e, k, false, digit, false, false),
            Action::Send { up: k, down: 0 }
        );
        assert_eq!(c.code(k), nav);
        e.accepted(k, 0, 1);
        c.retire(&e, k);

        assert_eq!(
            c.route(&mut e, x, true, c.mapped[x], false, false),
            Action::Send { up: 0, down: k }
        );
        e.accepted(0, k, 1);
        assert_eq!(c.route(&mut e, k, true, nav, false, false), Action::Block);
        assert_eq!(
            c.route(&mut e, x, false, c.mapped[x], false, false),
            Action::Block
        );
        assert_eq!(
            c.route(&mut e, k, false, nav, false, false),
            Action::Send { up: k, down: 0 }
        );
        assert_eq!(c.code(k), digit);
    }

    #[test]
    #[ignore = "Read-only device enumeration requires a connected Razer keyboard"]
    fn connected_keyboard_passes_presence_check() {
        assert!(supported_keyboard_present());
    }
}

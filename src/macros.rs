use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, SetLastError, WAIT_FAILED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW, QS_ALLINPUT, WM_HOTKEY,
    WM_QUIT,
};

mod events;
pub mod recorder;
#[cfg(feature = "visual-fixtures")]
pub use events::Binding;
pub use events::{Button, Motion, Point, Step};
pub use recorder::Shortcuts;

const RELEASE_TIMEOUT: Duration = Duration::from_secs(2);
const FOCUS_CHECK_INTERVAL: Duration = Duration::from_millis(20);
const MAX_HOTKEY_ID: usize = 0xBFFF;
const STOPPED: &str = "Shortcuts were disabled.";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct MacroDefinition {
    pub name: String,
    pub trigger: String,
    // Legacy comma-delimited macros are decoded when opened or played.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sequence: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Step>,
    pub repeat: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binding: Option<events::Binding>,
}

impl Default for MacroDefinition {
    fn default() -> Self {
        Self {
            name: String::new(),
            trigger: String::new(),
            sequence: String::new(),
            events: vec![],
            repeat: 1,
            binding: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct Chord {
    modifiers: HOT_KEY_MODIFIERS,
    key: VIRTUAL_KEY,
}

impl Chord {
    fn matches_message(self, message: &MSG) -> bool {
        let modifiers = (message.lParam as u32) & 0xffff;
        let key = ((message.lParam as u32) >> 16) as VIRTUAL_KEY;
        key == self.key && modifiers & !MOD_NOREPEAT == self.modifiers
    }

    fn keys(self) -> Vec<VIRTUAL_KEY> {
        let mut keys = Vec::with_capacity(5);
        for (modifier, key) in [
            (MOD_CONTROL, VK_LCONTROL),
            (MOD_SHIFT, VK_LSHIFT),
            (MOD_ALT, VK_LMENU),
            (MOD_WIN, VK_LWIN),
        ] {
            if self.modifiers & modifier != 0 {
                keys.push(key);
            }
        }
        keys.push(self.key);
        keys
    }
}

struct ValidatedMacro {
    name: String,
    trigger_text: String,
    trigger: Option<Chord>,
    sequence: Vec<Step>,
    repeat: u8,
}

pub fn validate_definitions(definitions: &[MacroDefinition]) -> Result<(), String> {
    parse_definitions(definitions).map(|_| ())
}

fn parse_definitions(definitions: &[MacroDefinition]) -> Result<Vec<ValidatedMacro>, String> {
    if definitions.len() > MAX_HOTKEY_ID {
        return Err(format!(
            "Windows supports up to {MAX_HOTKEY_ID} Emerald hotkeys."
        ));
    }

    let mut macros = Vec::with_capacity(definitions.len());
    let mut trigger_names = HashMap::new();
    let mut bindings = HashMap::new();
    for (index, definition) in definitions.iter().enumerate() {
        let name = definition.name.trim();
        if name.is_empty() {
            return Err(format!("Give macro {} a name.", index + 1));
        }
        let trigger = (!definition.trigger.trim().is_empty())
            .then(|| parse_chord(&definition.trigger))
            .transpose()
            .map_err(|error| format!("Trigger for “{name}”. {error}"))?;
        if trigger.is_some_and(|chord| chord.key == VK_F12) {
            return Err(format!(
                "Trigger for “{name}”. Windows reserves F12 for debugging."
            ));
        }
        if let Some(trigger) = trigger
            && let Some(previous_name) = trigger_names.insert(trigger, name)
        {
            return Err(format!(
                "“{name}” and “{previous_name}” have the same trigger."
            ));
        }
        if !(1..=100).contains(&definition.repeat) {
            return Err("Repeat must be between 1 and 100.".into());
        }
        if let Some(binding) = &definition.binding {
            if !binding.valid() {
                return Err("Choose a valid device button.".into());
            }
            if let Some(other) = bindings.insert(binding, name) {
                return Err(format!(
                    "“{name}” and “{other}” use the same device button."
                ));
            }
        }
        let sequence = definition.steps()?;
        macros.push(ValidatedMacro {
            name: name.to_owned(),
            trigger_text: definition.trigger.trim().to_owned(),
            trigger,
            sequence,
            repeat: definition.repeat,
        });
    }

    // An emitted chord can activate Windows hotkeys the same way a physical chord can.
    for entry in &macros {
        events::validate(&entry.name, &entry.sequence, &trigger_names)?;
    }
    Ok(macros)
}

fn global_shortcuts(definitions: &[MacroDefinition]) -> Result<Vec<ValidatedMacro>, String> {
    let mut entries = parse_definitions(definitions)?;
    entries.retain(|m| m.trigger.is_some());
    if entries.is_empty() {
        return Err("Give a macro a global shortcut first.".into());
    }
    Ok(entries)
}

fn parse_step(value: &str) -> Result<Step, String> {
    let normalized = value.trim().to_ascii_lowercase();
    let delay = normalized
        .strip_suffix("ms")
        .map(|number| (number, Duration::from_millis as fn(u64) -> Duration))
        .or_else(|| {
            normalized
                .strip_suffix('s')
                .map(|number| (number, Duration::from_secs as _))
        });
    if let Some((number, unit)) = delay
        && number.trim_start().starts_with(|character: char| {
            character.is_ascii_digit() || matches!(character, '+' | '-')
        })
    {
        let number = number.trim();
        let duration = number
            .parse::<u64>()
            .ok()
            .filter(|_| number.bytes().all(|byte| byte.is_ascii_digit()))
            .ok_or("Use a whole, nonnegative duration such as 150ms or 2s.")?;
        return Ok(Step::Delay(unit(duration)));
    }
    parse_chord(value).map(Step::Chord)
}

fn parse_chord(value: &str) -> Result<Chord, String> {
    if value.trim().is_empty() {
        return Err("Enter a key or chord, such as Ctrl+Alt+F1.".to_owned());
    }
    let mut modifiers = 0;
    let mut key = None;
    for part in value.split('+').map(str::trim) {
        let lower = part.to_ascii_lowercase();
        let modifier = match lower.as_str() {
            "ctrl" | "control" => MOD_CONTROL,
            "shift" => MOD_SHIFT,
            "alt" => MOD_ALT,
            "win" | "windows" => MOD_WIN,
            _ => {
                let parsed = parse_key(&lower).ok_or_else(|| {
                    if part.is_empty() {
                        "Add a key or modifier next to each +.".to_owned()
                    } else {
                        format!("Key “{part}” is unsupported.")
                    }
                })?;
                if key.replace(parsed).is_some() {
                    return Err("A chord can contain one key plus modifiers.".to_owned());
                }
                continue;
            }
        };
        if modifiers & modifier != 0 {
            return Err(format!("Modifier “{part}” appears twice."));
        }
        modifiers |= modifier;
    }
    let key = key.ok_or("Add a key next to the modifiers.")?;
    Ok(Chord { modifiers, key })
}

fn parse_key(key: &str) -> Option<VIRTUAL_KEY> {
    match key.as_bytes() {
        [byte] if byte.is_ascii_alphanumeric() => return Some(byte.to_ascii_uppercase().into()),
        _ => {}
    }
    if let Some(number) = key
        .strip_prefix('f')
        .and_then(|value| value.parse::<u16>().ok())
        && (1..=24).contains(&number)
    {
        return Some(VK_F1 + number - 1);
    }
    if let Some([digit]) = key.strip_prefix("numpad").map(str::as_bytes)
        && digit.is_ascii_digit()
    {
        return Some(VK_NUMPAD0 + u16::from(digit - b'0'));
    }
    if let Some(v) = key
        .strip_prefix("vk")
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|v| events::key_valid(*v))
    {
        return Some(v);
    }
    Some(match key {
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "down" | "arrowdown" => VK_DOWN,
        "end" => VK_END,
        "enter" | "return" => VK_RETURN,
        "esc" | "escape" => VK_ESCAPE,
        "home" => VK_HOME,
        "insert" | "ins" => VK_INSERT,
        "left" | "arrowleft" => VK_LEFT,
        "numpadadd" => VK_ADD,
        "numpaddecimal" => VK_DECIMAL,
        "numpaddivide" => VK_DIVIDE,
        "numpadmultiply" => VK_MULTIPLY,
        "numpadsubtract" => VK_SUBTRACT,
        "pagedown" | "pgdn" => VK_NEXT,
        "pageup" | "pgup" => VK_PRIOR,
        "right" | "arrowright" => VK_RIGHT,
        "space" | "spacebar" => VK_SPACE,
        "tab" => VK_TAB,
        "up" | "arrowup" => VK_UP,
        _ => return None,
    })
}

static PLAYING: Mutex<()> = Mutex::new(());
pub fn playing() -> bool {
    PLAYING.try_lock().is_err()
}

pub struct MacroRuntime {
    stop_event: Arc<OwnedHandle>,
    worker: Option<JoinHandle<()>>,
    errors: Receiver<String>,
}

impl MacroRuntime {
    /// Play a saved sequence without registering or synthesizing its trigger.
    /// Validate the entire library so a step cannot activate another shortcut.
    pub fn assigned(
        definitions: &[MacroDefinition],
        index: usize,
        window: usize,
        cancelled: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let entry = parse_definitions(definitions)?
            .into_iter()
            .nth(index)
            .ok_or("This macro is no longer available.")?;
        let stop_event = Arc::new(create_stop_event()?);
        let event = stop_event.clone();
        let (errors_tx, errors) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("Emerald assigned macro".into())
            .spawn(move || {
                let result = PlayTarget::current(&event).and_then(|mut target| {
                    if target.window as usize != window {
                        return Err(
                            "Playback stopped because the foreground window changed.".into()
                        );
                    }
                    target.cancelled = Some(&cancelled);
                    target.play(&entry)
                });
                if let Err(error) = result
                    && !cancelled.load(Relaxed)
                    && !stop_requested(&event)
                {
                    let _ = errors_tx.try_send(format!("“{}”. {error}", entry.name));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop_event,
            worker: Some(worker),
            errors,
        })
    }

    pub fn start(definitions: &[MacroDefinition]) -> Result<Self, String> {
        let macros = global_shortcuts(definitions)?;

        let stop_event = Arc::new(create_stop_event()?);
        let worker_event = Arc::clone(&stop_event);
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let (error_tx, errors) = mpsc::sync_channel(16);
        let worker = thread::Builder::new()
            .name("Emerald hotkeys".to_owned())
            .spawn(move || hotkey_worker(&macros, &worker_event, ready_tx, &error_tx))
            .map_err(|error| format!("Could not start the shortcut worker. {error}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_event,
                worker: Some(worker),
                errors,
            }),
            result => {
                let _ = worker.join();
                match result {
                    Ok(Err(error)) => Err(error),
                    _ => Err("The shortcut worker ended during startup.".to_owned()),
                }
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
    }

    pub fn poll_error(&self) -> Option<String> {
        self.errors.try_recv().ok()
    }

    pub fn stop(&mut self) {
        if let Some(worker) = self.worker.take() {
            unsafe { SetEvent(self.stop_event.as_raw_handle()) };
            let _ = worker.join();
        }
    }
}

impl Drop for MacroRuntime {
    fn drop(&mut self) {
        self.stop();
    }
}

fn create_stop_event() -> Result<OwnedHandle, String> {
    let handle = unsafe { CreateEventW(null(), 1, 0, null()) };
    if handle.is_null() {
        return Err(windows_error("Could not create the shortcut stop event"));
    }
    // CreateEventW returned a new, unnamed event and transfers ownership of its handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

#[derive(Default)]
struct RegisteredHotkeys(usize);

impl RegisteredHotkeys {
    fn register(macros: &[ValidatedMacro]) -> Result<Self, String> {
        let mut registered = Self::default();
        for entry in macros {
            let trigger = entry.trigger.ok_or("Missing global shortcut.")?;
            let success = unsafe {
                RegisterHotKey(
                    null_mut(),
                    (registered.0 + 1) as i32,
                    trigger.modifiers | MOD_NOREPEAT,
                    u32::from(trigger.key),
                )
            };
            if success == 0 {
                return Err(windows_error(&format!(
                    "Could not register {} for “{}”. Choose a different shortcut",
                    entry.trigger_text, entry.name
                )));
            }
            registered.0 += 1;
        }
        Ok(registered)
    }
}

impl Drop for RegisteredHotkeys {
    fn drop(&mut self) {
        for id in 1..=self.0 {
            unsafe { UnregisterHotKey(null_mut(), id as i32) };
        }
    }
}

fn hotkey_worker(
    macros: &[ValidatedMacro],
    stop_event: &OwnedHandle,
    ready: SyncSender<Result<(), String>>,
    errors: &SyncSender<String>,
) {
    // Create this thread's Windows message queue before its hotkeys are registered.
    unsafe { PeekMessageW(&mut MSG::default(), null_mut(), 0, 0, PM_NOREMOVE) };
    let _registered = match RegisteredHotkeys::register(macros) {
        Ok(registered) => registered,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }

    loop {
        match wait_for_messages(stop_event, INFINITE) {
            Ok(true) => break,
            Ok(false) => {}
            Err(error) => {
                let _ = errors.try_send(error);
                break;
            }
        }

        let Some(message) = take_message() else {
            continue;
        };
        if message.message == WM_QUIT {
            break;
        }
        if message.message != WM_HOTKEY {
            continue;
        }
        let Some(entry) = message
            .wParam
            .checked_sub(1)
            .and_then(|index| macros.get(index))
        else {
            continue;
        };
        if entry
            .trigger
            .is_some_and(|trigger| trigger.matches_message(&message))
        {
            let result = PlayTarget::current(stop_event).and_then(|target| target.play(entry));
            discard_messages(stop_event);
            if let Err(error) = result
                && !stop_requested(stop_event)
            {
                let _ = errors.try_send(format!("“{}”. {error}", entry.name));
            }
        }
    }
}

fn take_message() -> Option<MSG> {
    let mut message = MSG::default();
    let found = unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) };
    (found != 0).then_some(message)
}

fn discard_messages(stop_event: &OwnedHandle) {
    while !stop_requested(stop_event) {
        match take_message() {
            Some(message) if message.message == WM_QUIT => {
                unsafe { SetEvent(stop_event.as_raw_handle()) };
                return;
            }
            Some(_) => {}
            None => return,
        }
    }
}

fn wait_for_messages(stop_event: &OwnedHandle, timeout_ms: u32) -> Result<bool, String> {
    let result = unsafe {
        MsgWaitForMultipleObjectsEx(
            1,
            &stop_event.as_raw_handle(),
            timeout_ms,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        )
    };
    if result == WAIT_FAILED {
        return Err(windows_error(
            "Could not wait for messages on the shortcut worker",
        ));
    }
    Ok(result == WAIT_OBJECT_0)
}

fn stop_requested(stop_event: &OwnedHandle) -> bool {
    unsafe { WaitForSingleObject(stop_event.as_raw_handle(), 0) == WAIT_OBJECT_0 }
}

struct PlayTarget<'a> {
    cancelled: Option<&'a AtomicBool>,
    stop_event: &'a OwnedHandle,
    window: HWND,
    thread_id: u32,
}

impl<'a> PlayTarget<'a> {
    fn current(stop_event: &'a OwnedHandle) -> Result<Self, String> {
        let window = unsafe { GetForegroundWindow() };
        let thread_id = unsafe { GetWindowThreadProcessId(window, null_mut()) };
        if window.is_null() || thread_id == 0 {
            return Err("No foreground window was available for playback.".to_owned());
        }
        Ok(Self {
            cancelled: None,
            stop_event,
            window,
            thread_id,
        })
    }

    fn play(&self, entry: &ValidatedMacro) -> Result<(), String> {
        // Keyboard assignments and registered shortcuts use separate workers.
        // Never interleave their chords or enqueue delayed playback.
        let _playing = PLAYING
            .try_lock()
            .map_err(|_| "Another macro is playing.")?;
        let started = Instant::now();
        loop {
            self.check()?;
            if (self.cancelled.is_some() || entry.trigger.is_none_or(|k| !key_is_down(k.key)))
                && !modifier_is_down()
            {
                break;
            }
            if started.elapsed() >= RELEASE_TIMEOUT {
                return Err("Release the trigger keys before playing the macro.".to_owned());
            }
            self.wait_slice(FOCUS_CHECK_INTERVAL)?;
        }

        self.play_events(entry)
    }

    fn check(&self) -> Result<(), String> {
        discard_messages(self.stop_event);
        if key_is_down(VK_F12) {
            return Err("Playback stopped with F12.".into());
        }
        if stop_requested(self.stop_event) || self.cancelled.is_some_and(|flag| flag.load(Relaxed))
        {
            return Err(STOPPED.to_owned());
        }
        if unsafe { GetForegroundWindow() } != self.window
            || unsafe { GetWindowThreadProcessId(self.window, null_mut()) } != self.thread_id
        {
            return Err("Playback stopped because the foreground window changed.".to_owned());
        }
        Ok(())
    }

    fn delay(&self, duration: Duration) -> Result<(), String> {
        let started = Instant::now();
        loop {
            self.check()?;
            let remaining = duration.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Ok(());
            }
            self.wait_slice(remaining.min(FOCUS_CHECK_INTERVAL))?;
        }
    }

    fn wait_slice(&self, duration: Duration) -> Result<(), String> {
        if wait_for_messages(self.stop_event, duration.as_millis().max(1) as u32)? {
            return Err(STOPPED.to_owned());
        }
        Ok(())
    }
}

fn key_is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

fn modifier_is_down() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(key_is_down)
}

fn send_chord(chord: Chord) -> Result<(), String> {
    let keys = chord.keys();
    let mut inputs = [INPUT::default(); 10];
    let key_count = keys.len();
    let inputs = &mut inputs[..key_count * 2];
    for (index, key) in keys.into_iter().enumerate() {
        inputs[index] = keyboard_input(key, false);
        inputs[inputs.len() - 1 - index] = keyboard_input(key, true);
    }

    // Queue all downs and ups in one batch to keep user input from interleaving with the chord.
    unsafe { SetLastError(0) };
    let sent = send_inputs(inputs);
    if sent == inputs.len() {
        return Ok(());
    }
    let error = io::Error::last_os_error();

    // If Windows accepted a prefix, release only keys whose down events were accepted.
    let releases = unsent_releases(inputs, sent);
    let mut released = 0;
    for _ in 0..3 {
        if released == releases.len() {
            break;
        }
        released += send_inputs(&releases[released..]);
    }
    let details = if released != releases.len() {
        " Windows also rejected some key releases."
    } else {
        ""
    };
    if error.raw_os_error() == Some(0) {
        return Err(format!(
            "Windows accepted {sent} of {} key events. Check whether the foreground app is running as administrator.{details}",
            inputs.len(),
        ));
    }
    Err(format!(
        "Windows accepted {sent} of {} key events. {error}.{details}",
        inputs.len(),
    ))
}

fn unsent_releases(inputs: &[INPUT], sent: usize) -> &[INPUT] {
    // Releases are in reverse order. When only downs went through, skip the releases
    // corresponding to unsent downs at the start of the second half of the batch.
    let start = if sent < inputs.len() / 2 {
        inputs.len() - sent
    } else {
        sent
    };
    &inputs[start..]
}

fn keyboard_input(key: VIRTUAL_KEY, release: bool) -> INPUT {
    let mut flags = if release { KEYEVENTF_KEYUP } else { 0 };
    if matches!(
        key,
        events::NUM_ENTER
            | VK_DELETE
            | VK_DIVIDE
            | VK_DOWN
            | VK_END
            | VK_HOME
            | VK_INSERT
            | VK_LEFT
            | VK_LWIN
            | VK_RWIN
            | VK_RCONTROL
            | VK_RMENU
            | VK_APPS
            | VK_NUMLOCK
            | VK_SNAPSHOT
            | VK_NEXT
            | VK_PRIOR
            | VK_RIGHT
            | VK_UP
    ) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: if key == events::NUM_ENTER {
                    VK_RETURN
                } else {
                    key
                },
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send_inputs(inputs: &[INPUT]) -> usize {
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        ) as usize
    }
}

fn windows_error(message: &str) -> String {
    let error = io::Error::last_os_error();
    format!("{message}. {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(name: &str, trigger: &str, sequence: &str) -> MacroDefinition {
        MacroDefinition {
            name: name.to_owned(),
            trigger: trigger.to_owned(),
            sequence: sequence.to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn parses_chords_and_delays_in_order() {
        let macros = parse_definitions(&[definition(
            "Copy then paste",
            " alt + CTRL + f1 ",
            "Ctrl+C, 150 MS, ctrl+V, 2s, F24, Numpad7",
        )])
        .unwrap();
        assert_eq!(
            macros[0].trigger.unwrap(),
            Chord {
                modifiers: MOD_CONTROL | MOD_ALT,
                key: VK_F1
            }
        );
        assert_eq!(
            macros[0].sequence,
            [
                Step::Chord(Chord {
                    modifiers: MOD_CONTROL,
                    key: VK_C
                }),
                Step::Delay(Duration::from_millis(150)),
                Step::Chord(Chord {
                    modifiers: MOD_CONTROL,
                    key: VK_V
                }),
                Step::Delay(Duration::from_secs(2)),
                Step::Chord(Chord {
                    modifiers: 0,
                    key: VK_F24
                }),
                Step::Chord(Chord {
                    modifiers: 0,
                    key: VK_NUMPAD7
                }),
            ]
        );
    }

    #[test]
    fn validates_chords_and_requires_a_named_macro_with_a_key_step() {
        for invalid in [
            "",
            "Ctrl+",
            "Ctrl+Control+C",
            "A+B",
            "F25",
            "Numpad10",
            "Ctrl+C,,Ctrl+V",
            "-1ms",
            "+1s",
            "1.5s",
            "18446744073709551616ms",
            "150ms, 2s",
        ] {
            assert!(
                validate_definitions(&[definition("Test", "F13", invalid)]).is_err(),
                "{invalid}"
            );
        }
        assert!(validate_definitions(&[definition(" ", "F13", "A")]).is_err());
        assert!(validate_definitions(&[definition("Test", "Alt+F12", "A")]).is_err());
        assert!(validate_definitions(&[definition("Test", "F13", "F12, S, 0ms")]).is_ok());
    }

    #[test]
    fn assignment_only_macros_do_not_register_but_still_check_for_loops() {
        let mut defs = vec![
            definition("Copy", "", "Ctrl+C"),
            definition("Paste", " ", "Ctrl+V"),
        ];
        assert!(
            parse_definitions(&defs)
                .unwrap()
                .iter()
                .all(|m| m.trigger.is_none())
        );
        assert!(global_shortcuts(&defs).is_err());
        defs.push(definition("Cut", "F13", "Ctrl+X"));
        let globals = global_shortcuts(&defs).unwrap();
        assert_eq!(globals.len(), 1);
        assert_eq!(globals[0].name, "Cut");
        defs[0].sequence = "F13".into();
        assert!(validate_definitions(&defs).is_err());
    }

    #[test]
    fn rejects_duplicate_triggers_and_trigger_chords_in_sequences() {
        let copy = definition("Copy", "Ctrl+Alt+F1", "Ctrl+C");
        let duplicate = definition("Paste", "alt+control+f1", "Ctrl+V");
        assert!(
            validate_definitions(&[copy.clone(), duplicate])
                .unwrap_err()
                .contains("same trigger")
        );
        let collision = definition("Paste", "F14", "Alt+Ctrl+F1");
        assert!(
            validate_definitions(&[copy, collision])
                .unwrap_err()
                .contains("matches the trigger")
        );
        let recursion = definition("Recursive", "F15", "F15");
        assert!(
            validate_definitions(&[recursion])
                .unwrap_err()
                .contains("matches the trigger")
        );
    }

    #[test]
    fn interruption_wakes_the_windows_queue_without_keyboard_input() {
        let stop_event = Arc::new(create_stop_event().unwrap());
        let worker_event = Arc::clone(&stop_event);
        let worker = thread::spawn(move || {
            loop {
                if wait_for_messages(&worker_event, INFINITE).unwrap() {
                    break;
                }
                take_message();
            }
        });
        let mut runtime = MacroRuntime {
            stop_event,
            worker: Some(worker),
            errors: mpsc::sync_channel(1).1,
        };
        assert!(runtime.is_running());
        runtime.stop();
        assert!(!runtime.is_running());
        assert!(stop_requested(&runtime.stop_event));
    }

    #[test]
    fn cleans_up_only_accepted_key_down_events() {
        let inputs = [
            keyboard_input(VK_LCONTROL, false),
            keyboard_input(VK_LSHIFT, false),
            keyboard_input(VK_A, false),
            keyboard_input(VK_A, true),
            keyboard_input(VK_LSHIFT, true),
            keyboard_input(VK_LCONTROL, true),
        ];
        let expected = [
            &[][..],
            &[VK_LCONTROL],
            &[VK_LSHIFT, VK_LCONTROL],
            &[VK_A, VK_LSHIFT, VK_LCONTROL],
            &[VK_LSHIFT, VK_LCONTROL],
            &[VK_LCONTROL],
            &[],
        ];
        for (sent, expected) in expected.into_iter().enumerate() {
            let releases = unsent_releases(&inputs, sent);
            assert_eq!(releases.len(), expected.len());
            for (release, expected) in releases.iter().zip(expected) {
                let key = unsafe { release.Anonymous.ki };
                assert_eq!(key.wVk, *expected);
                assert_ne!(key.dwFlags & KEYEVENTF_KEYUP, 0);
            }
        }
    }
}

//! Keep the window and device worker alive while Windows rebuilds the desktop.
use std::{
    cell::Cell,
    fs::OpenOptions,
    io::Write,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    },
};

pub const CHECK: &str = "--resume-check";
pub const RECOVERED: &str = "--recovered-after-sleep";
pub const RENDER_ERROR: i32 = 82;
const SETTLE: Duration = Duration::from_millis(1200);
const FALLBACK: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Ready,
    Suspending(Instant),
    Waking(Instant),
}

impl Phase {
    fn deadline(&mut self, now: Instant) -> Option<Instant> {
        match *self {
            Self::Ready => None,
            Self::Suspending(end) | Self::Waking(end) if now < end => Some(end),
            // A cancelled suspend or a missing broadcast must never freeze the UI.
            Self::Suspending(_) => {
                *self = Self::Waking(now + SETTLE);
                Some(now + SETTLE)
            }
            Self::Waking(_) => {
                *self = Self::Ready;
                None
            }
        }
    }
}

thread_local! {
    static PHASE: Cell<Phase> = const { Cell::new(Phase::Ready) };
}

pub fn render_deadline() -> Option<Instant> {
    let mut phase = PHASE.get();
    if phase == Phase::Ready {
        return None;
    }
    let deadline = phase.deadline(Instant::now());
    PHASE.set(phase);
    if deadline.is_none() {
        record("resuming graphics");
    }
    deadline
}

static POWER_EPOCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// The tray receives power events on the UI thread. HID workers need the
// same settling window even when the UI is hidden and never repaints.
static USB_READY: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn power_transition(delay: Duration) {
    *USB_READY.lock().unwrap() = Some(Instant::now() + delay);
    POWER_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Release);
}

pub fn usb_ready() -> Option<Instant> {
    *USB_READY.lock().unwrap()
}

pub fn power_epoch() -> usize {
    POWER_EPOCH.load(std::sync::atomic::Ordering::Acquire)
}

pub fn suspend(background: bool) {
    if matches!(PHASE.get(), Phase::Suspending(_)) {
        return;
    }
    power_transition(FALLBACK + SETTLE);
    PHASE.set(Phase::Suspending(Instant::now() + FALLBACK));
    record("suspend");
    // The graphics driver can terminate the process without unwinding Rust.
    // Only during sleep transitions, start a short-lived copy with no UI,
    // graphics context, input hooks or device access.
    let started = std::env::current_exe().and_then(|exe| {
        let mut cmd = Command::new(exe);
        cmd.arg(CHECK).arg(std::process::id().to_string());
        if background {
            cmd.arg(super::startup::TRAY_ARG);
        }
        cmd.spawn()
    });
    if started.is_err() {
        record("resume check unavailable");
    }
}

pub fn wake() {
    power_transition(SETTLE);
    PHASE.set(Phase::Waking(Instant::now() + SETTLE));
    record("resume");
}

pub fn ending() {
    PHASE.set(Phase::Ready);
}

// Never restart on a normal exit, update, sign-out or common task termination.
// Cover the renderer failure, Rust panic/abort and abnormal native graphics exits.
fn recoverable(code: u32) -> bool {
    code == RENDER_ERROR as u32
        || matches!(
            code,
            101 | 3 | 0xc0000005 | 0xc0000409 | 0x6e760034 | 0x6e760038 | 0x6e76003b
        )
}

fn wait_for_exit(pid: u32, timeout: u32) -> Option<u32> {
    if pid == std::process::id() || pid == 0 {
        return None;
    }
    let path = std::env::current_exe().ok()?;
    let handle = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null() {
        return None;
    }
    // Hold the exact process through the wait, even if Windows reuses its PID.
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut file = [0u16; 4096];
    let mut len = file.len() as u32;
    let mut code = 0;
    unsafe {
        if QueryFullProcessImageNameW(process.as_raw_handle(), 0, file.as_mut_ptr(), &mut len) == 0
            || !path
                .as_os_str()
                .encode_wide()
                .eq(file[..len as usize].iter().copied())
            || WaitForSingleObject(process.as_raw_handle(), timeout) != WAIT_OBJECT_0
            || GetExitCodeProcess(process.as_raw_handle(), &mut code) == 0
        {
            return None;
        }
    }
    Some(code)
}

pub fn check() {
    let Some(pid) = std::env::args().nth(2).and_then(|s| s.parse().ok()) else {
        return;
    };
    // Windows 8+ excludes time asleep from this kernel wait. No periodic polling.
    let Some(code) = wait_for_exit(pid, 25_000) else {
        return;
    };
    record(&format!("exit during sleep transition {code:#010x}"));
    if !recoverable(code) {
        return;
    }
    std::thread::sleep(SETTLE);
    if let Ok(exe) = std::env::current_exe() {
        let mut command = Command::new(exe);
        command.arg(RECOVERED);
        if std::env::args().nth(3).as_deref() == Some(super::startup::TRAY_ARG) {
            command.arg(super::startup::TRAY_ARG);
        }
        if command.spawn().is_err() {
            record("relaunch failed");
        }
    }
}

// Local lifecycle breadcrumbs only. No keystrokes, device identifiers or
// profile contents. No writes on the normal frame or lighting paths.
pub fn record(event: &str) {
    if cfg!(test) {
        return;
    }
    let Ok(path) = crate::storage::path() else {
        return;
    };
    let path = path.with_file_name("lifecycle.log");
    let rotate = path.metadata().is_ok_and(|m| m.len() >= 32 * 1024);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!rotate)
        .truncate(rotate)
        .open(path)
    {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(file, "{now} {} {event}", std::process::id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gl_waits_for_resume_and_recovers_if_broadcast_is_lost() {
        let now = Instant::now();
        let mut phase = Phase::Suspending(now + FALLBACK);
        assert_eq!(phase.deadline(now), Some(now + FALLBACK));
        let wake = now + Duration::from_secs(4 * 3600);
        assert_eq!(phase.deadline(wake), Some(wake + SETTLE));
        assert_eq!(phase.deadline(wake + SETTLE), None);
        assert_eq!(phase.deadline(wake + SETTLE), None);
        super::wake();
        assert!(render_deadline().is_some());
        ending();
        assert!(render_deadline().is_none());
    }

    #[test]
    fn resume_recovery_is_limited_to_abnormal_exits() {
        for code in [0, 1, 259, u32::MAX, 0xc000013a, 0x40010004] {
            assert!(!recoverable(code));
        }
        for code in [101, RENDER_ERROR as u32, 0x6e76003b, 0xc0000005] {
            assert!(recoverable(code));
        }
    }
}

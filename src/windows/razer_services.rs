//! Opt-in Windows service and per-user Razer startup control in Preferences.
//! Only the short-lived helper requests elevation. It accepts no paths or service names.
mod sign_in;
use std::{
    io,
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_SERVICE_DOES_NOT_EXIST,
            ERROR_SUCCESS, WAIT_OBJECT_0,
        },
        System::{Com::*, Registry::*, Services::*, Threading::*},
        UI::Shell::{
            SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
        },
    },
    w,
};

const PAUSE: &str = "--pause-razer-background";
const RESTORE: &str = "--restore-razer-background";
// Fixed service keys, never display-name patterns. No drivers or shared hosts.
// Stop the updater before the other components and restore in reverse order.
// StartupV1 stores these by position. Append only.
const SERVICES: [(&str, &str); 7] = [
    ("RGS", "RGSUpdater.exe"),
    ("RazerExperienceService", "RazerExperienceService.exe"),
    (
        "Razer Chroma SDK Diagnostic Service",
        "RzDiagnosticService.exe",
    ),
    ("Razer Chroma SDK Server", "RzSDKServer.exe"),
    ("Razer Chroma SDK Service", "RzSDKService.exe"),
    ("Razer Elevation Service", "razer_elevation_service.exe"),
    ("Razer Game Manager Service 3", "GameManagerService3.exe"),
];
const KEY: *const u16 = w!(r"SOFTWARE\Emerald\RazerPause");
const BACKUP: *const u16 = w!("StartupV1");
type Saved = [u8; SERVICES.len()];
const RUNNING: u8 = 8;
const DELAYED: u8 = 16;

pub fn helper_request() -> Option<bool> {
    let mut args = std::env::args_os().skip(1);
    let arg = args.next()?;
    if args.next().is_some() {
        return None;
    }
    if arg == PAUSE {
        Some(true)
    } else if arg == RESTORE {
        Some(false)
    } else {
        None
    }
}

fn win(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
fn manager() -> io::Result<Handle> {
    let h = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
    if h.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Handle(h))
    }
}
fn open(scm: &Handle, i: usize, edit: bool) -> io::Result<Option<Handle>> {
    let mut access = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
    if edit {
        access |= SERVICE_CHANGE_CONFIG | SERVICE_STOP | SERVICE_START;
    }
    let h = unsafe { OpenServiceW(scm.0, wide(SERVICES[i].0).as_ptr(), access) };
    if !h.is_null() {
        return Ok(Some(Handle(h)));
    }
    let e = io::Error::last_os_error();
    if e.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST as i32) {
        Ok(None)
    } else {
        Err(e)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    mode: u32,
    delayed: bool,
    status: u32,
}
impl State {
    fn original(self) -> io::Result<u8> {
        if self.status == SERVICE_STOPPED && self.mode == SERVICE_DISABLED {
            return Ok(0);
        }
        if !matches!(self.status, SERVICE_RUNNING | SERVICE_STOPPED)
            || !matches!(self.mode, SERVICE_AUTO_START | SERVICE_DEMAND_START)
        {
            return Err(io::Error::other("Service is changing state"));
        }
        Ok(self.mode as u8
            | if self.status == SERVICE_RUNNING {
                RUNNING
            } else {
                0
            }
            | if self.delayed { DELAYED } else { 0 })
    }
    fn paused(self) -> bool {
        self.status == SERVICE_STOPPED && self.mode == SERVICE_DISABLED
    }
}
fn valid_record(record: u8) -> bool {
    let mode = (record & !(RUNNING | DELAYED)) as u32;
    record == 0
        || mode == SERVICE_AUTO_START
        || (mode == SERVICE_DEMAND_START && record & DELAYED == 0)
}
fn decode_record(bytes: &[u8]) -> io::Result<Saved> {
    // Early v0.2.0 pauses predate Game Manager. Never infer an original
    // startup mode for a service the old version didn't touch.
    if !matches!(bytes.len(), 6 | 7) || !bytes.iter().copied().all(valid_record) {
        return Err(io::Error::other("Invalid startup backup"));
    }
    let mut saved = [0; SERVICES.len()];
    saved[..bytes.len()].copy_from_slice(bytes);
    Ok(saved)
}

fn backup() -> io::Result<Option<Saved>> {
    let mut bytes = [0u8; SERVICES.len()];
    let mut size = bytes.len() as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            KEY,
            BACKUP,
            RRF_RT_REG_BINARY,
            null_mut(),
            bytes.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match code {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => decode_record(&bytes[..size as usize]).map(Some),
        _ => Err(io::Error::from_raw_os_error(code as i32)),
    }
}
fn save(bytes: Option<&Saved>) -> io::Result<()> {
    let code = unsafe {
        match bytes {
            Some(b) => RegSetKeyValueW(
                HKEY_LOCAL_MACHINE,
                KEY,
                BACKUP,
                REG_BINARY,
                b.as_ptr().cast(),
                b.len() as u32,
            ),
            None => RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, KEY, BACKUP),
        }
    };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

fn status(h: &Handle) -> io::Result<u32> {
    let mut state = SERVICE_STATUS::default();
    win(unsafe { QueryServiceStatus(h.0, &mut state) })?;
    Ok(state.dwCurrentState)
}
fn expected_image(path: &str, expected: &str) -> bool {
    let exe = path.trim().trim_matches('"');
    std::path::Path::new(exe).is_absolute()
        && exe
            .rsplit('\\')
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case(expected))
}
fn read(h: &Handle, i: usize) -> io::Result<State> {
    // QueryServiceConfigW is capped at 8 KiB. Keep the struct pointer aligned.
    let mut buf = [0usize; 8192 / size_of::<usize>()];
    let mut needed = 0;
    let ptr = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    win(unsafe { QueryServiceConfigW(h.0, ptr, 8192, &mut needed) })?;
    let cfg = unsafe { &*ptr };
    if cfg.dwServiceType != SERVICE_WIN32_OWN_PROCESS || cfg.lpBinaryPathName.is_null() {
        return Err(io::Error::other("Unexpected service type"));
    }
    let image = unsafe { windows::core::PCWSTR(cfg.lpBinaryPathName).to_string() }
        .map_err(|_| io::Error::other("Invalid service image"))?;
    if !expected_image(&image, SERVICES[i].1) {
        return Err(io::Error::other("Unexpected service image"));
    }
    let mut delay = SERVICE_DELAYED_AUTO_START_INFO::default();
    if cfg.dwStartType == SERVICE_AUTO_START {
        win(unsafe {
            QueryServiceConfig2W(
                h.0,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                (&mut delay as *mut SERVICE_DELAYED_AUTO_START_INFO).cast(),
                size_of_val(&delay) as u32,
                &mut needed,
            )
        })?;
    }
    Ok(State {
        mode: cfg.dwStartType,
        delayed: delay.fDelayedAutostart != 0,
        status: status(h)?,
    })
}
fn mode(h: &Handle, start: u32, delayed: bool) -> io::Result<()> {
    win(unsafe {
        ChangeServiceConfigW(
            h.0,
            SERVICE_NO_CHANGE,
            start,
            SERVICE_NO_CHANGE,
            null(),
            null(),
            null_mut(),
            null(),
            null(),
            null(),
            null(),
        )
    })?;
    if start == SERVICE_AUTO_START {
        let delay = SERVICE_DELAYED_AUTO_START_INFO {
            fDelayedAutostart: delayed.into(),
        };
        win(unsafe {
            ChangeServiceConfig2W(
                h.0,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                (&delay as *const SERVICE_DELAYED_AUTO_START_INFO).cast(),
            )
        })?;
    }
    Ok(())
}
fn running(h: &Handle, start: bool) -> io::Result<()> {
    let want = if start {
        SERVICE_RUNNING
    } else {
        SERVICE_STOPPED
    };
    let until = Instant::now() + Duration::from_secs(12);
    let mut issued = false;
    loop {
        let current = status(h)?;
        if current == want {
            return Ok(());
        }
        if Instant::now() >= until {
            return Err(io::Error::other("Service timed out"));
        }
        if !issued && matches!(current, SERVICE_STOPPED | SERVICE_RUNNING) {
            if start {
                win(unsafe { StartServiceW(h.0, 0, null()) })?;
            } else {
                win(unsafe {
                    ControlService(h.0, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default())
                })?;
            }
            issued = true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[derive(Clone, Copy, Default)]
pub struct Summary {
    pub installed: usize,
    pub running: usize,
    pub managed: bool,
    pub paused: bool,
    pub sign_in: bool,
}
pub fn inspect() -> io::Result<Summary> {
    let scm = manager()?;
    let startup = sign_in::read()?;
    let mut s = Summary {
        managed: backup()?.is_some() || startup.saved.is_some(),
        sign_in: startup.current.is_some(),
        ..Default::default()
    };
    let mut paused = 0;
    for i in 0..SERVICES.len() {
        if let Some(h) = open(&scm, i, false)? {
            let state = read(&h, i)?;
            s.installed += 1;
            s.running += usize::from(state.status != SERVICE_STOPPED);
            paused += usize::from(state.paused());
        }
    }
    s.paused = !s.sign_in && (s.installed > 0 || s.managed) && paused == s.installed;
    Ok(s)
}

// Keep the recovery record until every service was restored, including
// across a PC restart or an interrupted UAC helper.
fn restore(scm: &Handle, saved: Saved, keep: Option<&Saved>) -> io::Result<()> {
    let mut failed = false;
    for (i, entry) in saved.into_iter().enumerate().rev() {
        if entry == 0 {
            continue;
        }
        let result = (|| -> io::Result<()> {
            let Some(h) = open(scm, i, true)? else {
                return Ok(());
            }; // since uninstalled
            let current = read(&h, i)?;
            let original = (entry & !(RUNNING | DELAYED)) as u32;
            let delayed = entry & DELAYED != 0;
            // Another installer or administrator may have reconfigured this service.
            if current.mode != SERVICE_DISABLED && current.mode != original {
                return Ok(());
            }
            if current.mode != original || current.delayed != delayed {
                mode(&h, original, delayed)?;
            }
            if entry & RUNNING != 0 {
                running(&h, true)?;
            }
            let after = read(&h, i)?;
            if after.mode != original || after.delayed != delayed {
                return Err(io::Error::other("Startup mode differs"));
            }
            Ok(())
        })();
        failed |= result.is_err();
    }
    if failed {
        return Err(io::Error::other("Restore incomplete"));
    }
    save(keep)
}

fn merge_originals(previous: Option<Saved>, changes: Saved) -> Saved {
    let old = previous.unwrap_or_default();
    std::array::from_fn(|i| if old[i] == 0 { changes[i] } else { old[i] })
}

fn update(pause: bool) -> io::Result<()> {
    let scm = manager()?;
    let previous = backup()?;
    if !pause {
        return previous.map_or(Ok(()), |saved| restore(&scm, saved, None));
    }
    if !matches!(
        super::synapse::status(),
        super::synapse::Status::Clear | super::synapse::Status::BackgroundComponents
    ) {
        return Err(io::Error::other("Exit Synapse first"));
    }
    let mut changes = [0; SERVICES.len()];
    let mut targets = Vec::new();
    for (i, entry) in changes.iter_mut().enumerate() {
        let Some(h) = open(&scm, i, true)? else {
            continue;
        };
        *entry = read(&h, i)?.original()?;
        if *entry != 0 {
            targets.push((i, h));
        }
    }
    if targets.is_empty() {
        return Ok(());
    }
    let saved = merge_originals(previous, changes);
    pause_transaction(
        &targets,
        || save(Some(&saved)),
        |(_, h)| mode(h, SERVICE_DISABLED, false),
        |(i, h)| {
            running(h, false)?;
            if !read(h, *i)?.paused() {
                return Err(io::Error::other("Pause incomplete"));
            }
            Ok(())
        },
        || restore(&scm, changes, previous.as_ref()),
    )
}

// Record every original mode before changing any. Block relaunches across
// the entire set before stopping a single service.
fn pause_transaction<T>(
    targets: &[T],
    record: impl FnOnce() -> io::Result<()>,
    disable: impl FnMut(&T) -> io::Result<()>,
    stop: impl FnMut(&T) -> io::Result<()>,
    rollback: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    record()?;
    let result = (|| -> io::Result<()> {
        targets.iter().try_for_each(disable)?;
        targets.iter().try_for_each(stop)?;
        Ok(())
    })();
    if result.is_err() {
        rollback()?;
    }
    result
}
pub fn change(pause: bool) -> i32 {
    // Only one helper may take a snapshot or restore it at a time.
    unsafe {
        let lock = CreateMutexW(null(), 0, w!(r"Global\Emerald.RazerPause.3da1434c"));
        if lock.is_null() {
            return 1;
        }
        let acquired = matches!(
            WaitForSingleObject(lock, 0),
            WAIT_OBJECT_0 | windows_sys::Win32::Foundation::WAIT_ABANDONED
        );
        let success = acquired && update(pause).is_ok();
        if acquired {
            ReleaseMutex(lock);
        }
        CloseHandle(lock);
        i32::from(!success)
    }
}

// Keep HKCU work in the requesting account. UAC may use another administrator's credentials.
fn set_pause(pause: bool) -> io::Result<()> {
    let startup = sign_in::read()?;
    if pause {
        let changed = startup.pause()?;
        if let Err(error) = elevate(true) {
            if changed {
                sign_in::read()?.restore()?;
            }
            return Err(error);
        }
    } else {
        if backup()?.is_some() {
            elevate(false)?;
        }
        sign_in::read()?.restore()?;
    }
    Ok(())
}

pub fn extend_pause() -> io::Result<()> {
    if backup()?.is_none() {
        return Err(io::Error::other("No active pause to extend"));
    }
    set_pause(true)
}

fn elevate(pause: bool) -> io::Result<()> {
    let exe: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let args = wide(if pause { PAUSE } else { RESTORE });
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: exe.as_ptr(),
        lpParameters: args.as_ptr(),
        ..Default::default()
    };
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let launched = win(ShellExecuteExW(&mut info));
        if com >= 0 {
            CoUninitialize();
        }
        launched?;
        let handle = info.hProcess;
        if handle.is_null() {
            return Err(io::Error::other("Missing helper handle"));
        }
        let mut code = 1;
        let success = WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(handle, &mut code) != 0
            && code == 0;
        CloseHandle(handle);
        if !success {
            return Err(io::Error::other("Service change failed"));
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct Control {
    pub summary: Option<Summary>,
    pub error: Option<&'static str>,
    pub changing: Option<bool>,
    checked: Option<Instant>,
    pending: Option<std::thread::JoinHandle<(Option<Summary>, Option<&'static str>)>>,
}
impl Control {
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.pending.as_ref().is_some_and(|h| h.is_finished()) {
            let (summary, error) = self
                .pending
                .take()
                .unwrap()
                .join()
                .unwrap_or((None, Some("Could not check services.")));
            if self.changing.take().is_some() || error.is_some() {
                self.error = error;
            }
            if summary.is_none() {
                self.error = Some("Windows service details are unavailable.");
            } else if self.error == Some("Windows service details are unavailable.") {
                self.error = None;
            }
            self.summary = summary;
            self.checked = Some(Instant::now());
        }
        if self.pending.is_none()
            && self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.start(ctx, None);
        }
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    pub fn start(&mut self, ctx: &egui::Context, request: Option<bool>) {
        if self.changing.is_some() {
            return;
        }
        self.changing = request;
        let ctx = ctx.clone();
        self.pending = Some(std::thread::spawn(move || {
            let error = request.and_then(|pause| {
                if pause && let Err(reason) = super::synapse::close_for_pause() {
                    return Some(reason);
                }
                set_pause(pause).err().map(|e| {
                    if e.raw_os_error() == Some(ERROR_CANCELLED as i32) {
                        "Canceled. No settings changed."
                    } else if pause {
                        "Couldn’t pause all services. Check Synapse and try again."
                    } else {
                        "Restore incomplete. Switch off again to retry."
                    }
                })
            });
            let summary = inspect().ok();
            let error = match (request, summary) {
                (Some(true), Some(s)) if s.managed && !s.paused => {
                    Some("Pause incomplete. Switch off to restore the original settings.")
                }
                _ => error,
            };
            ctx.request_repaint();
            (summary, error)
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_partial_pause_rolls_back_and_failed_backup_changes_nothing() {
        use std::cell::RefCell;
        let n = SERVICES.len();
        let targets: Vec<_> = (1..=n).collect();
        for fail in 0..=2 * n + 1 {
            let steps = RefCell::new(Vec::new());
            let attempt = |i: usize| {
                steps.borrow_mut().push(i);
                if fail == i {
                    Err(io::Error::other("simulated failure"))
                } else {
                    Ok(())
                }
            };
            let result = pause_transaction(
                &targets,
                || attempt(0),
                |i| attempt(*i),
                |i| attempt(i + n),
                || attempt(2 * n + 2),
            );
            let mut expected: Vec<_> = (0..=fail.min(2 * n)).collect();
            if (1..=2 * n).contains(&fail) {
                expected.push(2 * n + 2);
            }
            assert_eq!(steps.into_inner(), expected);
            assert_eq!(result.is_ok(), fail == 2 * n + 1);
        }
    }

    #[test]
    fn backup_preserves_only_eligible_modes_and_original_running_state() {
        for mode in [SERVICE_AUTO_START, SERVICE_DEMAND_START] {
            for status in [SERVICE_RUNNING, SERVICE_STOPPED] {
                for delayed in [false, true] {
                    if mode == SERVICE_DEMAND_START && delayed {
                        continue;
                    }
                    let value = State {
                        mode,
                        status,
                        delayed,
                    }
                    .original()
                    .unwrap();
                    assert!(valid_record(value));
                    assert_eq!((value & 7) as u32, mode);
                    assert_eq!(value & RUNNING != 0, status == SERVICE_RUNNING);
                    assert_eq!(value & DELAYED != 0, delayed);
                }
            }
        }
        let mut s = State {
            mode: SERVICE_DISABLED,
            status: SERVICE_STOPPED,
            delayed: false,
        };
        assert_eq!(s.original().unwrap(), 0);
        s.status = SERVICE_START_PENDING;
        assert!(s.original().is_err());
        assert!(!valid_record(255));
        assert!(!valid_record(SERVICE_BOOT_START as u8 | RUNNING));
    }
    #[test]
    fn exact_service_images_only() {
        assert!(expected_image(
            r#""C:\Program Files\RGSUpdater\x64\RGSUpdater.exe""#,
            "RGSUpdater.exe"
        ));
        assert!(!expected_image(
            r"C:\tools\OtherRGSUpdater.exe",
            "RGSUpdater.exe"
        ));
        assert!(!expected_image(r"RGSUpdater.exe", "RGSUpdater.exe"));
        assert_eq!(SERVICES.len(), 7);
    }

    #[test]
    fn expanding_pause_keeps_the_six_original_service_settings() {
        let initial = decode_record(&[10, 10, 10, 10, 10, 11]).unwrap();
        assert_eq!(initial[6], 0);
        let extended = merge_originals(Some(initial), [2, 0, 0, 0, 0, 0, 10]);
        assert_eq!(extended, [10, 10, 10, 10, 10, 11, 10]);
        assert_eq!(decode_record(&extended).unwrap(), extended);
        assert!(decode_record(&[0; 5]).is_err());
        assert!(decode_record(&[0; 8]).is_err());
        assert!(decode_record(&[0, 0, 0, 0, 0, 0, 255]).is_err());
    }

    #[test]
    #[ignore = "Read-only check of the machine's Windows services"]
    fn inspect_installed_services() {
        let s = inspect().unwrap();
        eprintln!(
            "installed={} running={} managed={} paused={}",
            s.installed, s.running, s.managed, s.paused
        );
    }
}

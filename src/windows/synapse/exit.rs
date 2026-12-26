//! User-requested shutdown only. Keep app exit in the interactive user's
//! process, separate from the elevated service helper.
use super::{RazerProcesses, Status, process_snapshot};
use std::{
    ffi::OsString,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::{
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{
            CREATE_NO_WINDOW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    },
    UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE},
};

const VERIFY_FAILED: &str =
    "Could not verify the running Razer app. Exit All Apps from the Razer tray icon and try again.";
const STILL_OPEN: &str =
    "Razer is still running. Choose Exit All Apps from its tray icon and try again.";

// Use the running executable only if it is the installed engine or its versioned
// sibling. Never run a path or arguments supplied by a registry entry.
fn installed_engine(root: &Path, image: &Path) -> bool {
    let dir = root.join(r"Razer\RazerAppEngine");
    let same = |expected: PathBuf| image.as_os_str().eq_ignore_ascii_case(expected.as_os_str());
    if same(dir.join("RazerAppEngine.exe")) {
        return true;
    }
    let Some(version) = image
        .parent()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str())
        .and_then(|s| s.strip_prefix("app-"))
    else {
        return false;
    };
    version
        .split('.')
        .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
        && same(
            dir.join(format!("app-{version}"))
                .join("RazerAppEngine.exe"),
        )
}

fn in_this_session(pid: u32) -> bool {
    let (mut current, mut other) = (0, 0);
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut current) != 0
            && ProcessIdToSessionId(pid, &mut other) != 0
            && current == other
    }
}

fn installed(pid: u32, engine: bool) -> Option<PathBuf> {
    if !in_this_session(pid) {
        return None;
    }
    let mut path = [0u16; 4096];
    let mut len = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
    }
    let image = PathBuf::from(OsString::from_wide(&path[..len as usize]));
    ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .any(|root| {
            if engine {
                installed_engine(&root, &image)
            } else {
                image.as_os_str().eq_ignore_ascii_case(
                    root.join(r"Razer\Synapse3\WPFUI\Framework\Razer Synapse 3.exe")
                        .as_os_str(),
                )
            }
        })
        .then_some(image)
}

unsafe extern "system" fn close_window(hwnd: HWND, target: LPARAM) -> i32 {
    let mut owner = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut owner);
        if owner == target as u32 {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
    1
}

fn request_exit(apps: &RazerProcesses) -> Result<(), &'static str> {
    if !apps.app_engines.is_empty() {
        // AppEngine handles this as a second-instance request to exit all its apps.
        let engine = apps
            .app_engines
            .iter()
            .find_map(|&pid| installed(pid, true))
            .ok_or(VERIFY_FAILED)?;
        Command::new(engine)
            .arg("--exit-application")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|_| STILL_OPEN)?;
    }
    for &pid in &apps.synapse3 {
        installed(pid, false).ok_or(VERIFY_FAILED)?;
        unsafe { EnumWindows(Some(close_window), pid as LPARAM) };
    }
    Ok(())
}

fn close_then_wait(
    mut scan: impl FnMut() -> Option<RazerProcesses>,
    exit: impl FnOnce(&RazerProcesses) -> Result<(), &'static str>,
    mut retry: impl FnMut() -> bool,
) -> Result<(), &'static str> {
    let mut apps = scan().ok_or(VERIFY_FAILED)?;
    if apps.status(false).conflict() {
        exit(&apps)?;
        loop {
            apps = scan().ok_or(VERIFY_FAILED)?;
            if !apps.status(false).conflict() {
                break;
            }
            if !retry() {
                return Err(STILL_OPEN);
            }
        }
    }
    if apps.status(false) == Status::Synapse3Service {
        return Err("The Synapse 3 service is still running. Exit Synapse 3 and try again.");
    }
    Ok(())
}

pub(crate) fn close_for_pause() -> Result<(), &'static str> {
    let deadline = Instant::now() + Duration::from_secs(10);
    close_then_wait(process_snapshot, request_exit, || {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(150));
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_installed_engine_paths_are_accepted() {
        let root = Path::new(r"C:\Program Files");
        for path in [
            r"Razer\RazerAppEngine\RazerAppEngine.exe",
            r"Razer\RazerAppEngine\app-4.0.896\RazerAppEngine.exe",
        ] {
            assert!(installed_engine(root, &root.join(path)));
        }
        for path in [
            r"C:\Users\other\RazerAppEngine.exe",
            r"Razer\RazerAppEngine\app-..\RazerAppEngine.exe",
            r"Razer\RazerAppEngine\app-1\other.exe",
        ] {
            assert!(!installed_engine(root, &root.join(path)));
        }
    }

    #[test]
    fn one_exit_request_waits_for_all_processes_and_fails_closed() {
        let active = || RazerProcesses {
            app_engines: vec![101, 102],
            ..Default::default()
        };
        let mut scans = [active(), active(), RazerProcesses::default()].into_iter();
        let mut calls = 0;
        assert_eq!(
            close_then_wait(
                || scans.next(),
                |_| {
                    calls += 1;
                    Ok(())
                },
                || true
            ),
            Ok(())
        );
        assert_eq!(calls, 1);
        assert_eq!(
            close_then_wait(|| Some(active()), |_| Ok(()), || false),
            Err(STILL_OPEN)
        );
        assert_eq!(
            close_then_wait(|| None, |_| panic!(), || false),
            Err(VERIFY_FAILED)
        );
        assert_eq!(
            close_then_wait(|| Some(Default::default()), |_| panic!(), || false),
            Ok(())
        );
    }
}

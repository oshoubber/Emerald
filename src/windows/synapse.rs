mod exit;
pub(crate) use exit::close_for_pause;
use std::mem::size_of;

/// Only launch the machine-installed Razer app on an explicit user request.
pub fn open() -> Result<(), String> {
    let root = std::env::var_os("ProgramFiles").ok_or("Program Files unavailable.")?;
    let engine = std::path::PathBuf::from(root).join(r"Razer\RazerAppEngine\RazerAppEngine.exe");
    if !engine.is_file() {
        return Err(
            "Synapse 4 was not found in Program Files. Open Synapse from the Start menu.".into(),
        );
    }
    std::process::Command::new(engine)
        .arg("--url-params=apps=synapse")
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open Razer Synapse. {err}"))
}

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_FILES, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
};

const EXIT_APPS: &str = "Razer apps can override Emerald’s device settings. Right-click the Razer icon in the Windows system tray and choose Exit All Apps.";

const BACKGROUND_COMPONENTS: &[&str] = &[
    "GameManagerService3.exe",
    "RGSUpdater.exe",
    "razer_elevation_service.exe",
    "RazerExperienceService.exe",
    "RazerCentralService.exe",
    "RzAppManager.exe",
    "RzBTLEManager.exe",
    "RzDeviceManager.exe",
    "RzDeviceManagerEx.exe",
    "RzDiagnosticService.exe",
    "RzEngineMon.exe",
    "RzIoTDeviceManager.exe",
    "RzSDKServer.exe",
    "RzSDKService.exe",
    "RzSmartlightingDeviceManager.exe",
    "RzWDLDeviceManager.exe",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Synapse3And4,
    Synapse3,
    Synapse4,
    AppEngine,
    Synapse3Service,
    BackgroundComponents,
    Clear,
    Unavailable,
}

impl Status {
    pub fn conflict(self) -> bool {
        matches!(
            self,
            Self::Synapse3And4 | Self::Synapse3 | Self::Synapse4 | Self::AppEngine
        )
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::Synapse3And4 => "Synapse 3 and 4 detected",
            Self::Synapse3 => "Synapse 3 detected",
            Self::Synapse4 => "Synapse 4 detected",
            Self::AppEngine => "Razer AppEngine detected",
            Self::Synapse3Service => "Synapse 3 service detected",
            Self::BackgroundComponents => "Razer background components detected",
            Self::Clear => "Synapse not detected",
            Self::Unavailable => "Synapse status unavailable",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Synapse3And4 | Self::Synapse3 | Self::Synapse4 | Self::AppEngine => EXIT_APPS,
            Self::Synapse3Service => {
                "The background service can remain after Synapse exits. If Synapse is in the system tray, use its Exit All Apps option."
            }
            Self::BackgroundComponents => {
                "Device and Chroma services can remain after you exit Synapse."
            }
            Self::Clear => {
                "If you open Synapse, use Exit All Apps from its icon in the Windows system tray before changing device settings here."
            }
            Self::Unavailable => {
                "Check the Windows system tray. If Synapse is open, right-click its icon and choose Exit All Apps."
            }
        }
    }
}

#[derive(Default)]
struct RazerProcesses {
    synapse3: Vec<u32>,
    synapse3_service: bool,
    app_engines: Vec<u32>,
    background: bool,
}

impl RazerProcesses {
    fn record(&mut self, pid: u32, name: &[u16]) {
        if ascii_name(name, "Razer Synapse 3.exe") {
            self.synapse3.push(pid);
        } else if ascii_name(name, "Razer Synapse Service.exe")
            || ascii_name(name, "Razer Synapse Service Process.exe")
        {
            self.synapse3_service = true;
        } else if ascii_name(name, "RazerAppEngine.exe") {
            self.app_engines.push(pid);
        } else if BACKGROUND_COMPONENTS
            .iter()
            .any(|exe| ascii_name(name, exe))
        {
            self.background = true;
        }
    }

    fn status(&self, synapse4: bool) -> Status {
        match (!self.synapse3.is_empty(), synapse4) {
            (true, true) => Status::Synapse3And4,
            (true, false) => Status::Synapse3,
            (false, true) => Status::Synapse4,
            (false, false) if !self.app_engines.is_empty() => Status::AppEngine,
            (false, false) if self.synapse3_service => Status::Synapse3Service,
            (false, false) if self.background => Status::BackgroundComponents,
            (false, false) => Status::Clear,
        }
    }
}

fn ascii_name(actual: &[u16], expected: &str) -> bool {
    actual.len() == expected.len()
        && actual.iter().zip(expected.bytes()).all(|(&wide, ascii)| {
            u8::try_from(wide).is_ok_and(|byte| byte.eq_ignore_ascii_case(&ascii))
        })
}

fn process_snapshot() -> Option<RazerProcesses> {
    struct Snapshot(HANDLE);
    impl Drop for Snapshot {
        fn drop(&mut self) {
            // The snapshot holds a read-only view of the running process list.
            unsafe { CloseHandle(self.0) };
        }
    }

    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return None;
    }
    let snapshot = Snapshot(raw);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
        return None;
    }
    let mut processes = RazerProcesses::default();
    loop {
        let name_end = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        processes.record(entry.th32ProcessID, &entry.szExeFile[..name_end]);
        if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
            return (unsafe { GetLastError() } == ERROR_NO_MORE_FILES).then_some(processes);
        }
    }
}

fn synapse4_window_title(title: &[u16]) -> bool {
    ["Razer Synapse", "Razer Synapse 4", "Razer Synapse 4 Beta"]
        .iter()
        .any(|expected| ascii_name(title, expected))
}

fn has_synapse4_window(app_engines: &[u32]) -> bool {
    struct WindowSearch<'a> {
        app_engines: &'a [u32],
        found: bool,
    }

    unsafe extern "system" fn check_window(window: HWND, context: LPARAM) -> i32 {
        // EnumWindows calls synchronously with the live WindowSearch below.
        let search = unsafe { &mut *(context as *mut WindowSearch<'_>) };
        let mut owner = 0;
        if unsafe { GetWindowThreadProcessId(window, &mut owner) } == 0
            || !search.app_engines.contains(&owner)
        {
            return 1;
        }

        let mut title = [0u16; 64];
        let len = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
        if len > 0 && synapse4_window_title(&title[..len as usize]) {
            search.found = true;
            return 0;
        }
        1
    }

    if app_engines.is_empty() {
        return false;
    }
    let mut search = WindowSearch {
        app_engines,
        found: false,
    };
    // Synapse and Chroma use the same AppEngine executable. Only a Synapse
    // window owned by it identifies which app the engine is showing.
    unsafe {
        EnumWindows(
            Some(check_window),
            (&mut search as *mut WindowSearch<'_>) as LPARAM,
        )
    };
    search.found
}

pub fn status() -> Status {
    let Some(processes) = process_snapshot() else {
        return Status::Unavailable;
    };
    processes.status(has_synapse4_window(&processes.app_engines))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn background_components_do_not_confirm_synapse() {
        let mut processes = RazerProcesses::default();
        processes.record(23, &wide("RzDeviceManager.exe"));
        processes.record(24, &wide("RzSDKService.exe"));
        assert_eq!(processes.status(false), Status::BackgroundComponents);
        assert!(!processes.status(false).conflict());
        processes.record(25, &wide("Razer Synapse Service Process.exe"));
        assert_eq!(processes.status(false), Status::Synapse3Service);
        assert!(!processes.status(false).conflict());
    }

    #[test]
    fn appengine_is_shared_until_a_synapse_window_is_found() {
        let mut processes = RazerProcesses::default();
        processes.record(42, &wide("RAZERAppEngine.exe"));
        assert_eq!(processes.status(false), Status::AppEngine);
        assert!(processes.status(false).conflict());
        assert!(synapse4_window_title(&wide("RAZER Synapse 4")));
        assert!(!synapse4_window_title(&wide("Razer Chroma")));
        assert!(!synapse4_window_title(&wide(
            "Razer Synapse 4 Support - Brave"
        )));
        assert_eq!(processes.status(true), Status::Synapse4);
        assert!(processes.status(true).conflict());
    }

    #[test]
    fn confirms_the_dedicated_synapse3_app() {
        let mut processes = RazerProcesses::default();
        processes.record(42, &wide("Razer Synapse 3.exe"));
        assert_eq!(processes.status(false), Status::Synapse3);
        assert!(processes.status(false).conflict());
        assert_eq!(processes.status(true), Status::Synapse3And4);
        assert!(processes.status(true).conflict());
    }
}

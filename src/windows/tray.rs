use crate::service::Job;
use std::{
    cell::{Cell, RefCell},
    io,
    mem::size_of,
    ptr::null_mut,
    sync::mpsc,
    time::Duration,
};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT,
            RECT, WPARAM,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{
                HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
                UnregisterPowerSettingNotification,
            },
            SystemServices::GUID_SESSION_DISPLAY_STATUS,
            Threading::CreateMutexW,
        },
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETFOCUS, NIM_SETVERSION, NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4,
                NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW,
                DBT_DEVNODES_CHANGED, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DestroyMenu,
                DestroyWindow, ENDSESSION_CLOSEAPP, ENDSESSION_LOGOFF, FindWindowW, GetCursorPos,
                GetSystemMetrics, GetWindowThreadProcessId, HICON, IDI_APPLICATION, IMAGE_ICON,
                IsIconic, LR_SHARED, LoadIconW, LoadImageW, MF_GRAYED, MF_STRING,
                PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, PostMessageW,
                RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SW_HIDE,
                SW_RESTORE, SW_SHOW, SW_SHOWMINNOACTIVE, SetForegroundWindow, ShowWindow,
                TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CLOSE,
                WM_CONTEXTMENU, WM_DEVICECHANGE, WM_ENDSESSION, WM_LBUTTONUP, WM_NULL,
                WM_POWERBROADCAST, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
    w,
};

const INSTANCE: *const u16 = w!("Local\\Emerald.Tray.71b57cb9-22c2-4710-88ec-54ee6139501e");
const CLASS: *const u16 = w!("Emerald.Tray.71b57cb9-22c2-4710-88ec-54ee6139501e");
const TRAY_EVENT: u32 = WM_APP + 1;
const ACTIVATE: u32 = WM_APP + 2;
const HIDE_WINDOW: u32 = WM_APP + 3;
const ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
const SHOW: i32 = 1;
const EXIT: i32 = 2;

thread_local! {
    static TRAY: Cell<TrayState> = const { Cell::new(TrayState::EMPTY) };
    static UI_FRAMES: Cell<usize> = const { Cell::new(0) };
    static SERVICE: RefCell<Option<mpsc::Sender<Job>>> = const { RefCell::new(None) };
    static DISPLAY_OFF: Cell<bool> = const { Cell::new(false) };
}

pub fn connect_service(tx: mpsc::Sender<Job>) {
    if !TRAY.get().host.is_null() {
        let _ = tx.send(Job::DisplayOff(DISPLAY_OFF.get()));
        SERVICE.with_borrow_mut(|service| *service = Some(tx));
    }
}

fn send(job: Job) {
    SERVICE.with_borrow(|service| {
        if let Some(tx) = service {
            let _ = tx.send(job);
        }
    });
}

pub fn background() -> bool {
    let s = TRAY.get();
    s.hidden || (!s.window.is_null() && unsafe { IsIconic(s.window) } != 0)
}

pub fn frame() {
    UI_FRAMES.set(UI_FRAMES.get().wrapping_add(1));
}

#[derive(Clone, Copy)]
struct TrayState {
    host: HWND,
    window: HWND,
    icon: HICON,
    taskbar_created: u32,
    needs_icon: bool,
    hidden: bool,
    menu_open: bool,
    writing: bool,
    exit_requested: bool,
    ending_session: bool,
}

impl TrayState {
    const EMPTY: Self = Self {
        host: null_mut(),
        window: null_mut(),
        icon: null_mut(),
        taskbar_created: 0,
        needs_icon: false,
        hidden: false,
        menu_open: false,
        writing: false,
        exit_requested: false,
        ending_session: false,
    };
}

// The named object is held for the lifetime of the event loop. No thread takes ownership of it.
pub struct Instance(HANDLE);

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Tray {
    host: HWND,
    display_notify: HPOWERNOTIFY,
}

impl Instance {
    pub fn claim(start_hidden: bool) -> io::Result<Option<Self>> {
        // On simultaneous launches the first process may still be creating its tray window.
        for _ in 0..100 {
            let handle = unsafe { CreateMutexW(std::ptr::null(), 0, INSTANCE) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let instance = Instance(handle);
            if !exists {
                return Ok(Some(instance));
            }
            drop(instance);
            if start_hidden || activate_existing() {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err(io::Error::other(
            "Could not reach the running Emerald window",
        ))
    }
}

impl Tray {
    pub fn attach(cc: &eframe::CreationContext<'_>, start_hidden: bool) -> io::Result<Self> {
        let handle = cc.window_handle().map_err(io::Error::other)?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err(io::Error::other(
                "Emerald requires a Win32 window for its tray icon",
            ));
        };
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
            if taskbar_created == 0 {
                return Err(io::Error::last_os_error());
            }
            if RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: module,
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            }) == 0
            {
                return Err(io::Error::last_os_error());
            }
            // A hidden top-level window receives Explorer broadcasts and owns the native menu.
            let host = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Emerald tray"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                std::ptr::null(),
            );
            if host.is_null() {
                return Err(io::Error::last_os_error());
            }
            let icon = LoadImageW(
                module,
                ICON_ID as usize as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            );
            let icon = if icon.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                icon
            };
            TRAY.set(TrayState {
                host,
                window: handle.hwnd.get() as HWND,
                icon,
                taskbar_created,
                ..TrayState::EMPTY
            });
            let display_notify = RegisterPowerSettingNotification(
                host,
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );
            if start_hidden {
                hide(TRAY.get());
            }
            Ok(Self {
                host,
                display_notify,
            })
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let state = TRAY.replace(TrayState::EMPTY);
        SERVICE.with_borrow_mut(|service| *service = None);
        unsafe {
            if self.display_notify != 0 {
                UnregisterPowerSettingNotification(self.display_notify);
            }
            if state.needs_icon {
                Shell_NotifyIconW(NIM_DELETE, &icon_data(state));
            }
            DestroyWindow(self.host);
        }
    }
}

fn system_shutdown(flags: u32) -> bool {
    flags & (ENDSESSION_CLOSEAPP | ENDSESSION_LOGOFF) == 0
}

fn activate_existing() -> bool {
    unsafe {
        let host = FindWindowW(CLASS, std::ptr::null());
        if host.is_null() {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(host, &mut pid) == 0 {
            return false;
        }
        // A shortcut launch can pass its foreground permission to the existing process.
        AllowSetForegroundWindow(pid);
        PostMessageW(host, ACTIVATE, 0, 0) != 0
    }
}

pub fn set_writing(writing: bool) {
    let mut state = TRAY.get();
    state.writing = writing;
    TRAY.set(state);
}

pub fn cancel_close(writing: bool) -> bool {
    let mut state = TRAY.get();
    let exit_requested = std::mem::take(&mut state.exit_requested);
    TRAY.set(state);
    if state.ending_session {
        false
    } else if writing {
        true
    } else if exit_requested || state.window.is_null() {
        false
    } else {
        unsafe { PostMessageW(state.host, HIDE_WINDOW, 0, 0) != 0 }
    }
}

fn icon_data(state: TrayState) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: state.host,
        uID: ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: TRAY_EVENT,
        hIcon: state.icon,
        ..NOTIFYICONDATAW::default()
    };
    for (dest, src) in data.szTip.iter_mut().zip("Emerald".encode_utf16()) {
        *dest = src;
    }
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    data
}

fn ensure_icon(state: TrayState) -> bool {
    let data = icon_data(state);
    unsafe {
        if Shell_NotifyIconW(NIM_MODIFY, &data) == 0 && Shell_NotifyIconW(NIM_ADD, &data) == 0 {
            return false;
        }
        if Shell_NotifyIconW(NIM_SETVERSION, &data) == 0 {
            Shell_NotifyIconW(NIM_DELETE, &data);
            return false;
        }
    }
    true
}

fn hide(mut state: TrayState) {
    state.needs_icon = true;
    state.hidden = ensure_icon(state);
    TRAY.set(state);
    // If Explorer is unavailable, leave a normal taskbar button for recovery.
    let command = if state.hidden {
        SW_HIDE
    } else {
        SW_SHOWMINNOACTIVE
    };
    unsafe { ShowWindow(state.window, command) };
}

fn show() {
    let mut state = TRAY.get();
    if state.window.is_null() || state.ending_session {
        return;
    }
    state.hidden = false;
    TRAY.set(state);
    unsafe {
        let command = if IsIconic(state.window) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(state.window, command);
        // A hidden window may have consumed the worker's last repaint request.
        // Ensure the first restored frame sees any cached update offer.
        PostMessageW(
            state.window,
            windows_sys::Win32::UI::WindowsAndMessaging::WM_PAINT,
            0,
            0,
        );
        SetForegroundWindow(state.window);
    }
}

pub fn exit_for_update(ctx: &egui::Context) {
    let mut state = TRAY.get();
    state.exit_requested = true;
    TRAY.set(state);
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

fn request_exit() {
    let mut state = TRAY.get();
    if state.window.is_null() || (state.writing && !state.ending_session) {
        return;
    }
    if unsafe { PostMessageW(state.window, WM_CLOSE, 0, 0) } != 0 {
        state.exit_requested = true;
        TRAY.set(state);
    }
}

fn menu_anchor(host: HWND) -> POINT {
    let mut cursor = POINT::default();
    let mut icon = RECT::default();
    let identifier = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: host,
        uID: ICON_ID,
        ..NOTIFYICONIDENTIFIER::default()
    };
    unsafe {
        GetCursorPos(&mut cursor);
        if Shell_NotifyIconGetRect(&identifier, &mut icon) >= 0
            && (!(icon.left..icon.right).contains(&cursor.x)
                || !(icon.top..icon.bottom).contains(&cursor.y))
        {
            return POINT {
                x: icon.left,
                y: icon.bottom,
            };
        }
    }
    cursor
}

fn show_menu() {
    let mut state = TRAY.get();
    if state.menu_open || state.ending_session || state.window.is_null() {
        return;
    }
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        state.menu_open = true;
        TRAY.set(state);
        AppendMenuW(menu, MF_STRING, SHOW as usize, w!("Show"));
        let disabled = if state.writing { MF_GRAYED } else { 0 };
        AppendMenuW(menu, MF_STRING | disabled, EXIT as usize, w!("Exit"));
        let anchor = menu_anchor(state.host);
        SetForegroundWindow(state.host);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            anchor.x,
            anchor.y,
            0,
            state.host,
            std::ptr::null(),
        );
        // TrackPopupMenu runs a nested event loop and may have changed the tray state.
        state = TRAY.get();
        state.menu_open = false;
        TRAY.set(state);
        PostMessageW(state.host, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match command {
            SHOW => show(),
            EXIT => request_exit(),
            _ => {
                Shell_NotifyIconW(NIM_SETFOCUS, &icon_data(state));
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut state = TRAY.get();
    if hwnd == state.host {
        match msg {
            // Read-only, cumulative UI draw count for local performance checks.
            m if m == WM_APP + 4 => return UI_FRAMES.get() as LRESULT,
            HIDE_WINDOW if !state.window.is_null() && !state.writing && !state.ending_session => {
                hide(state);
                return 0;
            }
            ACTIVATE => {
                show();
                return 0;
            }
            TRAY_EVENT if (lparam >> 16) as u16 == ICON_ID as u16 => {
                match lparam as u16 as u32 {
                    NIN_SELECT | NIN_KEYSELECT | WM_LBUTTONUP => show(),
                    WM_CONTEXTMENU => show_menu(),
                    _ => {}
                }
                return 0;
            }
            WM_CLOSE => return 0,
            WM_DEVICECHANGE if wparam == DBT_DEVNODES_CHANGED as usize => {
                send(Job::InventoryChanged);
                return 1;
            }
            WM_POWERBROADCAST if wparam == PBT_POWERSETTINGCHANGE as usize && lparam != 0 => {
                // The registered session-display setting contains one DWORD.
                let setting = lparam as *const POWERBROADCAST_SETTING;
                let guid = unsafe { (*setting).PowerSetting };
                let expected = GUID_SESSION_DISPLAY_STATUS;
                if guid.data1 == expected.data1
                    && guid.data2 == expected.data2
                    && guid.data3 == expected.data3
                    && guid.data4 == expected.data4
                    && unsafe { (*setting).DataLength } == size_of::<u32>() as u32
                {
                    let display =
                        unsafe { (&raw const (*setting).Data).cast::<u32>().read_unaligned() };
                    if display <= 2 {
                        let off = display == 0;
                        if DISPLAY_OFF.replace(off) != off {
                            send(Job::DisplayOff(off));
                        }
                    }
                }
                return 1;
            }
            WM_POWERBROADCAST if wparam == PBT_APMSUSPEND as usize && !state.ending_session => {
                super::resume::suspend(background());
                return 1;
            }
            WM_POWERBROADCAST
                if wparam == PBT_APMRESUMEAUTOMATIC as usize && !state.ending_session =>
            {
                super::resume::wake();
                send(Job::InventoryChanged);
                // A hidden window can miss a repaint while Explorer rebuilds.
                if state.needs_icon && !ensure_icon(state) && state.hidden {
                    state.hidden = false;
                    TRAY.set(state);
                    unsafe { ShowWindow(state.window, SW_SHOWMINNOACTIVE) };
                }
                unsafe {
                    PostMessageW(
                        state.window,
                        windows_sys::Win32::UI::WindowsAndMessaging::WM_PAINT,
                        0,
                        0,
                    );
                }
                return 1;
            }
            WM_ENDSESSION if wparam != 0 => {
                super::resume::ending();
                super::resume::record("session ending");
                if !state.ending_session {
                    let (done, finished) = mpsc::channel();
                    send(Job::Stop {
                        shutdown: system_shutdown(lparam as u32),
                        done,
                    });
                    // Windows can end the session immediately after this handler
                    // returns. Give the serialized device worker bounded time.
                    let _ = finished.recv_timeout(Duration::from_millis(1500));
                }
                state.ending_session = true;
                TRAY.set(state);
                request_exit();
                return 0;
            }
            _ if msg == state.taskbar_created && state.needs_icon && !state.ending_session => {
                if !ensure_icon(state) && state.hidden {
                    state.hidden = false;
                    TRAY.set(state);
                    unsafe { ShowWindow(state.window, SW_SHOWMINNOACTIVE) };
                }
                return 0;
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[test]
fn only_system_end_session_blanks_the_dock() {
    use windows_sys::Win32::UI::WindowsAndMessaging::ENDSESSION_CRITICAL;
    assert!(system_shutdown(0));
    assert!(system_shutdown(ENDSESSION_CRITICAL));
    assert!(!system_shutdown(ENDSESSION_CLOSEAPP));
    assert!(!system_shutdown(ENDSESSION_LOGOFF | ENDSESSION_CRITICAL));
}

use std::{cell::Cell, ffi::c_void, mem::size_of, ptr::null};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DWMSBT_NONE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmDefWindowProc,
            DwmSetWindowAttribute,
        },
        Gdi::{
            CombineRgn, CreateRectRgn, DeleteObject, InvalidateRect, RGN_OR, ScreenToClient,
            SetRectRgn, SetWindowRgn,
        },
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
            TrackMouseEvent,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GWL_STYLE, GetClientRect, GetWindowLongW, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT,
            HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTMAXBUTTON, HTRIGHT, HTTOP, HTTOPLEFT,
            HTTOPRIGHT, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IsZoomed, LoadCursorW,
            PostMessageW, SC_MAXIMIZE, SC_RESTORE, SetCursor, WM_CANCELMODE, WM_CAPTURECHANGED,
            WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
            WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SETCURSOR,
            WM_SIZE, WM_SYSCOMMAND, WS_MAXIMIZEBOX, WS_SIZEBOX,
        },
    },
};

const SUBCLASS_ID: usize = 0;
const BORDER: f32 = 10.0;
pub const NAV_WIDTH: f32 = 448.;
pub fn nav_width(w: f32) -> f32 {
    NAV_WIDTH.min(w - 486.)
}
const CORNER: f32 = 18.0;

#[derive(Clone, Copy)]
struct CaptionState {
    hwnd: HWND,
    modal_open: bool,
    zoom: f32,
    hovered: bool,
    pressed: bool,
}

impl CaptionState {
    const INITIAL: Self = Self {
        hwnd: std::ptr::null_mut(),
        modal_open: false,
        zoom: 1.0,
        hovered: false,
        pressed: false,
    };
}

thread_local! {
    static OUTLINE: Cell<Option<Outline>> = const { Cell::new(None) };
    static CAPTION: Cell<CaptionState> = const { Cell::new(CaptionState::INITIAL) };
}

pub fn attach(cc: &eframe::CreationContext<'_>) -> Result<(), String> {
    let handle = cc.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Emerald’s native caption requires a Win32 window".into());
    };
    let hwnd = handle.hwnd.get() as *mut c_void;
    for (attribute, value) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32),
        (DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        // Leave a single antialiased edge to the app, with no second system curve or backdrop.
        unsafe {
            DwmSetWindowAttribute(hwnd, attribute as u32, (&value as *const u32).cast(), 4);
        }
    }
    // eframe creates the application on the thread that owns this HWND.
    if unsafe { SetWindowSubclass(hwnd, Some(window_proc), SUBCLASS_ID, 0) } == 0 {
        return Err("Windows could not install the Emerald window subclass".into());
    }
    CAPTION.set(CaptionState {
        hwnd,
        ..CaptionState::INITIAL
    });
    Ok(())
}

pub fn window() -> HWND {
    CAPTION.get().hwnd
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Outline {
    width: i32,
    height: i32,
    radius: f32,
}

impl Outline {
    // First pixel with nonzero coverage in the shader's half-pixel AA band.
    // The native region removes only the fully transparent pixels. Windows
    // would otherwise show a second, tighter curve underneath the outline.
    fn inset(self, y: i32) -> i32 {
        let r = self.radius;
        let dy = (r - y as f32 - 0.5).max(0.);
        let dx = ((r + 0.5).powi(2) - dy * dy).sqrt();
        ((r - 0.5 - dx).floor() as i32 + 1).max(0)
    }

    fn apply(self, hwnd: HWND) -> bool {
        // Both handles are ours until a successful SetWindowRgn transfers the
        // completed region to Windows. The scratch row is always released.
        unsafe {
            let n = self.radius.ceil() as i32;
            let region = CreateRectRgn(0, n, self.width, self.height - n);
            if region.is_null() {
                return false;
            }
            let row = CreateRectRgn(0, 0, 0, 0);
            let built = !row.is_null()
                && (0..n).all(|y| {
                    let x = self.inset(y);
                    [y, self.height - y - 1].into_iter().all(|v| {
                        SetRectRgn(row, x, v, self.width - x, v + 1) != 0
                            && CombineRgn(region, region, row, RGN_OR) != 0
                    })
                });
            if !row.is_null() {
                DeleteObject(row);
            }
            if built && SetWindowRgn(hwnd, region, 1) != 0 {
                true
            } else {
                DeleteObject(region);
                false
            }
        }
    }
}

/// Match the native boundary to the renderer in physical pixels. Window
/// regions are relative to the whole borderless HWND and survive resizes.
pub fn corner_radius_px(ctx: &egui::Context) -> f32 {
    let hwnd = CAPTION.get().hwnd;
    let mut bounds = RECT::default();
    if hwnd.is_null() || unsafe { GetWindowRect(hwnd, &mut bounds) } == 0 {
        return 0.;
    }
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let flush = ctx
        .input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true))
        || unsafe { IsZoomed(hwnd) != 0 || arranged(hwnd) };
    let radius = CORNER * ctx.native_pixels_per_point().unwrap_or(1.);
    let shape = (!flush && width.min(height) > 2 * radius.ceil() as i32).then_some(Outline {
        width,
        height,
        radius,
    });
    set_outline(hwnd, shape);
    shape.map_or(0., |o| o.radius)
}

fn set_outline(hwnd: HWND, shape: Option<Outline>) {
    if shape != OUTLINE.get() {
        let ok = match shape {
            Some(o) => o.apply(hwnd),
            None => unsafe { SetWindowRgn(hwnd, std::ptr::null_mut(), 1) != 0 },
        };
        if ok {
            OUTLINE.set(shape);
        } else if OUTLINE.get().is_some() {
            // An obsolete region would cut off the new size. Fall back to alpha.
            unsafe {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            }
            OUTLINE.set(None);
        }
    }
}

#[test]
fn native_outline_includes_the_aa_band_at_common_display_scales() {
    for dpi in [96, 120, 144, 168, 192, 216, 240, 288, 384] {
        let radius = CORNER * dpi as f32 / 96.;
        let shape = Outline {
            width: 1000,
            height: 680,
            radius,
        };
        for y in 0..=radius.ceil() as i32 {
            let inset = shape.inset(y);
            for x in 0..=radius.ceil() as i32 {
                let dx = (radius - x as f32 - 0.5).max(0.);
                let dy = (radius - y as f32 - 0.5).max(0.);
                assert_eq!(
                    x >= inset,
                    dx * dx + dy * dy < (radius + 0.5).powi(2),
                    "dpi={dpi}, x={x}, y={y}"
                );
            }
        }
    }
}

#[cfg(feature = "visual-fixtures")]
pub fn check_corners(image: &egui::ColorImage) {
    use windows_sys::Win32::Graphics::Gdi::{GetWindowRgn, PtInRegion};
    let shape = OUTLINE.get().expect("Expected a restored window region");
    let (w, h) = (shape.width, shape.height);
    assert_eq!([w as usize, h as usize], image.size);
    let r = shape.radius;
    let n = r.ceil() as i32;
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        assert!(!region.is_null());
        let hwnd = CAPTION.get().hwnd;
        assert_ne!(GetWindowRgn(hwnd, region), 0);
        for y in 0..=n {
            for x in 0..=n {
                let d = (r - x as f32 - 0.5)
                    .max(0.)
                    .hypot((r - y as f32 - 0.5).max(0.));
                let coverage = (r + 0.5 - d).clamp(0., 1.);
                for i in [x, w - x - 1] {
                    for j in [y, h - y - 1] {
                        let inside = PtInRegion(region, i, j) != 0;
                        let px = image[(i as usize, j as usize)];
                        assert_eq!(inside, coverage > 0., "Native shape mismatch at {i},{j}");
                        assert!(
                            (px.a() as f32 - 255. * coverage).abs() <= 2.,
                            "GPU edge at {i},{j} has alpha {}, expected {}",
                            px.a(),
                            coverage * 255.
                        );
                        if !inside {
                            assert_eq!(px, egui::Color32::TRANSPARENT);
                        }
                    }
                }
            }
        }
        // Check the real non-client targets on the inactive fixture without
        // moving the cursor, sending input or opening the Windows snap flyout.
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
        let k = n / 2;
        for (x, y, hit) in [
            (k, k, HTTOPLEFT),
            (w - k, k, HTTOPRIGHT),
            (k, h - k, HTBOTTOMLEFT),
            (w - k, h - k, HTBOTTOMRIGHT),
            (1, h / 2, HTLEFT),
            (w - 2, h / 2, HTRIGHT),
            (w / 2, 1, HTTOP),
            (w / 2, h - 2, HTBOTTOM),
        ] {
            assert_ne!(PtInRegion(region, x, y), 0);
            let screen =
                ((bounds.left + x) as u16 as LPARAM) | (((bounds.top + y) as u16 as LPARAM) << 16);
            assert_eq!(native_hit(hwnd, screen, true), Some(hit));
        }
        // Exercise the square/borderless transition without maximizing a
        // test window onto the user's screen.
        set_outline(hwnd, None);
        assert_eq!(GetWindowRgn(hwnd, region), 0);
        set_outline(hwnd, Some(shape));
        assert_ne!(GetWindowRgn(hwnd, region), 0);
        DeleteObject(region);
    }
    eprintln!("Verified four native and rendered corners at {w} x {h}, radius {r}px");
}

// Resolve the snap query at runtime so older Windows versions can still launch.
unsafe fn arranged(hwnd: HWND) -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type Query = unsafe extern "system" fn(HWND) -> i32;
    static QUERY: OnceLock<Option<Query>> = OnceLock::new();
    let query = QUERY.get_or_init(|| unsafe {
        let module = GetModuleHandleW(windows_sys::w!("user32.dll"));
        GetProcAddress(module, c"IsWindowArranged".as_ptr().cast())
            .map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(f))
    });
    query.is_some_and(|f| unsafe { f(hwnd) != 0 })
}

/// Keep hit testing aligned with egui's current zoom and modal input.
pub fn set_caption_state(modal_open: bool, zoom: f32) {
    CAPTION.with(|cell| {
        let mut state = cell.get();
        if state.hwnd.is_null() {
            return;
        }
        state.modal_open = modal_open;
        if zoom.is_finite() && zoom > 0.0 {
            state.zoom = zoom;
        }
        if modal_open {
            state.hovered = false;
            let release = state.pressed;
            state.pressed = false;
            cell.set(state);
            if release {
                release_capture(state.hwnd);
            }
        } else {
            cell.set(state);
        }
    });
}

/// Native pointer feedback for the custom-painted maximize/restore button.
pub fn maximize_feedback() -> (bool, bool) {
    let state = CAPTION.get();
    (state.hovered, state.hovered && state.pressed)
}

#[derive(Clone, Copy)]
struct WindowMetrics {
    width: i32,
    height: i32,
    dpi: u32,
    zoom: f32,
    maximized: bool,
    resizable: bool,
    maximizable: bool,
    modal_open: bool,
}

fn client_hit(point: POINT, window: WindowMetrics) -> Option<u32> {
    if !(0..window.width).contains(&point.x) || !(0..window.height).contains(&point.y) {
        return None;
    }

    let scale = if window.dpi == 0 {
        1.0
    } else {
        window.dpi as f32 / 96.0
    };
    let left = point.x as f32 / scale;
    let right = (window.width - point.x) as f32 / scale;
    let top = point.y as f32 / scale;
    let bottom = (window.height - point.y) as f32 / scale;

    if window.resizable && !window.maximized {
        let corner = [
            (left < CORNER && top < CORNER, HTTOPLEFT),
            (right <= CORNER && top < CORNER, HTTOPRIGHT),
            (left < CORNER && bottom <= CORNER, HTBOTTOMLEFT),
            (right <= CORNER && bottom <= CORNER, HTBOTTOMRIGHT),
        ];
        let border = [
            (left < BORDER, HTLEFT),
            (right <= BORDER, HTRIGHT),
            (top < BORDER, HTTOP),
            (bottom <= BORDER, HTBOTTOM),
        ];
        if let Some((_, hit)) = corner.into_iter().chain(border).find(|(inside, _)| *inside) {
            return Some(hit);
        }
    }

    let x = left / window.zoom;
    let y = top / window.zoom;
    let from_right = right / window.zoom;
    let width = window.width as f32 / (scale * window.zoom);
    if window.modal_open || !(6.0..68.0).contains(&y) || x < 8.0 || from_right < 8.0 {
        return Some(HTCLIENT);
    }

    // Match the current egui header's tab strip, Preferences and caption buttons.
    if (23.0..68.0).contains(&y) {
        let tabs_start = (width - nav_width(width)) * 0.5;
        if (tabs_start..tabs_start + nav_width(width)).contains(&x) {
            return Some(HTCLIENT);
        }
    }
    if (17.0..57.0).contains(&y) && from_right > 13.0 && from_right <= 139.0 {
        let maximize = from_right > 55.0 && from_right <= 97.0 && window.maximizable;
        return Some(if maximize { HTMAXBUTTON } else { HTCLIENT });
    }
    if (17.0..57.0).contains(&y) && from_right > 158.0 && from_right <= 238.0 {
        return Some(HTCLIENT);
    }
    Some(HTCAPTION)
}

fn point_from_lparam(lparam: LPARAM) -> POINT {
    // Screen coordinates can be negative on monitors left of or above the primary.
    POINT {
        x: (lparam as i16) as i32,
        y: ((lparam >> 16) as i16) as i32,
    }
}

fn native_hit(hwnd: HWND, lparam: LPARAM, screen_coordinates: bool) -> Option<u32> {
    let mut point = point_from_lparam(lparam);
    let mut rect = RECT::default();
    let state = CAPTION.get();
    unsafe {
        if (screen_coordinates && ScreenToClient(hwnd, &mut point) == 0)
            || GetClientRect(hwnd, &mut rect) == 0
        {
            return None;
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        client_hit(
            point,
            WindowMetrics {
                width: rect.right,
                height: rect.bottom,
                dpi: GetDpiForWindow(hwnd),
                zoom: state.zoom,
                maximized: IsZoomed(hwnd) != 0,
                resizable: style & WS_SIZEBOX != 0,
                maximizable: style & WS_MAXIMIZEBOX != 0,
                modal_open: state.modal_open,
            },
        )
    }
}

fn release_capture(hwnd: HWND) {
    unsafe {
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
    }
}

fn feedback(hwnd: HWND, hovered: bool, pressed: bool) {
    CAPTION.with(|cell| {
        let mut state = cell.get();
        if state.hwnd == hwnd && (state.hovered != hovered || state.pressed != pressed) {
            state.hovered = hovered;
            state.pressed = pressed;
            cell.set(state);
            // Request an asynchronous WM_PAINT through winit without entering egui
            // from the subclass callback.
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let state = CAPTION.get();
    // Some Win32 calls below can reenter the subclass. No thread-local state is held borrowed.
    unsafe {
        match msg {
            windows_sys::Win32::UI::WindowsAndMessaging::WM_INPUT => {
                crate::macros::recorder::on_input(hwnd, lparam);
            }
            windows_sys::Win32::UI::WindowsAndMessaging::WM_KILLFOCUS => {
                crate::app::assignment::disarm();
                crate::macros::recorder::lost_focus();
            }
            windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN
            | windows_sys::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN => {
                crate::app::assignment::window_key(wparam as u16, lparam);
            }
            WM_NCHITTEST => {
                if let Some(hit) = native_hit(hwnd, lparam, true) {
                    return hit as LRESULT;
                }
            }
            WM_SETCURSOR if wparam as HWND == hwnd => {
                let cursor = match lparam as u16 as u32 {
                    HTLEFT | HTRIGHT => IDC_SIZEWE,
                    HTTOP | HTBOTTOM => IDC_SIZENS,
                    HTTOPLEFT | HTBOTTOMRIGHT => IDC_SIZENWSE,
                    HTTOPRIGHT | HTBOTTOMLEFT => IDC_SIZENESW,
                    _ => null(),
                };
                if !cursor.is_null() {
                    SetCursor(LoadCursorW(std::ptr::null_mut(), cursor));
                    return 1;
                }
            }
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => {
                let hovered = msg == WM_NCMOUSEMOVE && wparam == HTMAXBUTTON as usize;
                if hovered && !state.hovered {
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    });
                }
                feedback(hwnd, hovered, state.pressed);
                // Let the system observe non-client hover for its Snap Layouts flyout.
                let mut result = 0;
                if DwmDefWindowProc(hwnd, msg, wparam, lparam, &mut result) != 0 {
                    return result;
                }
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK
                if wparam == HTMAXBUTTON as usize
                    && native_hit(hwnd, lparam, true) == Some(HTMAXBUTTON) =>
            {
                SetCapture(hwnd);
                feedback(hwnd, true, GetCapture() == hwnd);
                return 0;
            }
            WM_MOUSEMOVE if state.pressed => {
                feedback(
                    hwnd,
                    native_hit(hwnd, lparam, false) == Some(HTMAXBUTTON),
                    true,
                );
                return 0;
            }
            WM_LBUTTONUP | WM_NCLBUTTONUP if state.pressed => {
                let activate = native_hit(hwnd, lparam, msg == WM_NCLBUTTONUP) == Some(HTMAXBUTTON);
                feedback(hwnd, activate, false);
                release_capture(hwnd);
                if activate {
                    let command = if IsZoomed(hwnd) != 0 {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    };
                    PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
                }
                return 0;
            }
            WM_CANCELMODE if state.pressed => {
                feedback(hwnd, false, false);
                release_capture(hwnd);
            }
            WM_CAPTURECHANGED if state.pressed => feedback(hwnd, false, false),
            WM_SIZE if state.hovered && !state.pressed => feedback(hwnd, false, false),
            WM_NCDESTROY => {
                if state.hwnd == hwnd {
                    CAPTION.set(CaptionState::INITIAL);
                    OUTLINE.set(None);
                }
                RemoveWindowSubclass(hwnd, Some(window_proc), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: WindowMetrics = WindowMetrics {
        width: 1000,
        height: 680,
        dpi: 96,
        zoom: 1.0,
        maximized: false,
        resizable: true,
        maximizable: true,
        modal_open: false,
    };

    fn assert_hits(window: WindowMetrics, cases: &[((i32, i32), u32)]) {
        for &((x, y), expected) in cases {
            assert_eq!(
                client_hit(POINT { x, y }, window),
                Some(expected),
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn restored_edges_and_corners_take_precedence() {
        assert_hits(
            DEFAULT,
            &[
                ((8, 340), HTLEFT),
                ((992, 340), HTRIGHT),
                ((500, 8), HTTOP),
                ((500, 672), HTBOTTOM),
                ((8, 8), HTTOPLEFT),
                ((992, 8), HTTOPRIGHT),
                ((8, 672), HTBOTTOMLEFT),
                ((992, 672), HTBOTTOMRIGHT),
                ((17, 17), HTTOPLEFT),
                ((983, 663), HTBOTTOMRIGHT),
                ((19, 19), HTCAPTION),
                ((981, 661), HTCLIENT),
                ((10, 340), HTCLIENT),
                ((989, 340), HTCLIENT),
            ],
        );
    }

    #[test]
    fn maximized_and_nonresizable_windows_keep_client_edges() {
        let cases = [
            ((1, 340), HTCLIENT),
            ((999, 340), HTCLIENT),
            ((500, 1), HTCLIENT),
            ((500, 679), HTCLIENT),
            ((1, 1), HTCLIENT),
            ((999, 1), HTCLIENT),
            ((1, 679), HTCLIENT),
            ((999, 679), HTCLIENT),
            ((200, 35), HTCAPTION),
            ((925, 35), HTMAXBUTTON),
        ];
        assert_hits(
            WindowMetrics {
                maximized: true,
                ..DEFAULT
            },
            &cases,
        );
        assert_hits(
            WindowMetrics {
                resizable: false,
                ..DEFAULT
            },
            &cases,
        );
    }

    #[test]
    fn scaled_border_and_caption_follow_window_dpi() {
        assert_hits(
            WindowMetrics {
                width: 1500,
                height: 1020,
                dpi: 144,
                ..DEFAULT
            },
            &[
                ((12, 510), HTLEFT),
                ((15, 510), HTCLIENT),
                ((1485, 510), HTRIGHT),
                ((1484, 510), HTCLIENT),
                ((750, 12), HTTOP),
                ((750, 1008), HTBOTTOM),
                ((25, 25), HTTOPLEFT),
                ((1475, 25), HTTOPRIGHT),
                ((25, 995), HTBOTTOMLEFT),
                ((1475, 995), HTBOTTOMRIGHT),
                ((1387, 53), HTMAXBUTTON),
            ],
        );
        assert_hits(
            WindowMetrics {
                width: 1250,
                height: 850,
                dpi: 120,
                ..DEFAULT
            },
            &[
                ((12, 425), HTLEFT),
                ((13, 425), HTCLIENT),
                ((1240, 840), HTBOTTOMRIGHT),
                ((1157, 46), HTMAXBUTTON),
            ],
        );
        assert_hits(
            WindowMetrics {
                width: 1250,
                height: 850,
                zoom: 1.25,
                ..DEFAULT
            },
            &[((12, 425), HTCLIENT), ((1157, 46), HTMAXBUTTON)],
        );
    }

    #[test]
    fn interactive_header_items_and_open_modals_remain_client_areas() {
        assert_hits(
            DEFAULT,
            &[
                ((70, 37), HTCAPTION),
                ((250, 37), HTCAPTION),
                ((275, 37), HTCAPTION),
                ((276, 37), HTCLIENT),
                ((377, 37), HTCLIENT),
                ((497, 37), HTCLIENT),
                ((617, 37), HTCLIENT),
                ((723, 37), HTCLIENT),
                ((724, 37), HTCAPTION),
                ((761, 37), HTCAPTION),
                ((762, 17), HTCLIENT),
                ((800, 37), HTCLIENT),
                ((822, 37), HTCLIENT),
                ((880, 37), HTCLIENT),
                ((922, 37), HTMAXBUTTON),
                ((966, 37), HTCLIENT),
            ],
        );
        assert_hits(
            WindowMetrics {
                modal_open: true,
                ..DEFAULT
            },
            &[
                ((70, 37), HTCLIENT),
                ((922, 37), HTCLIENT),
                ((992, 672), HTBOTTOMRIGHT),
            ],
        );
        assert_hits(
            WindowMetrics {
                maximizable: false,
                ..DEFAULT
            },
            &[((922, 37), HTCLIENT)],
        );
    }

    #[test]
    fn signed_screen_coordinates_and_outside_client_points_are_preserved() {
        let packed = (i32::from(-280_i16 as u16) << 16) | i32::from(-1920_i16 as u16);
        let point = point_from_lparam(packed as LPARAM);
        assert_eq!((point.x, point.y), (-1920, -280));
        for (x, y) in [(-1, 0), (0, -1), (1000, 0), (0, 680)] {
            assert_eq!(client_hit(POINT { x, y }, DEFAULT), None);
        }
    }
}

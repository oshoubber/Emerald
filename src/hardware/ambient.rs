//! Shared low-resolution color sampler. A weak reference lets the last
//! Ambient stream release all screen colors immediately on stop.
use std::{
    ptr::null_mut,
    sync::{Arc, Mutex, Weak},
    time::Instant,
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
};

pub type Grid = [[[u8; 3]; 22]; 6];
type Sample = Option<(Instant, Grid)>;
static ACTIVE: Mutex<Weak<Mutex<Sample>>> = Mutex::new(Weak::new());
pub struct Display(Arc<Mutex<Sample>>);
const ERROR: &str = "Could not sample the primary display.";
const W: usize = 22 * 4;
const H: usize = 6 * 6;

impl Display {
    pub fn new() -> Result<Self, String> {
        let mut slot = ACTIVE.lock().map_err(|_| ERROR)?;
        let shared = slot.upgrade().unwrap_or_else(|| Arc::new(Mutex::new(None)));
        *slot = Arc::downgrade(&shared);
        Ok(Self(shared))
    }
    pub fn sample(&self) -> Result<Grid, String> {
        let mut sample = self.0.lock().map_err(|_| ERROR)?;
        if let Some((time, grid)) = sample.as_ref()
            && time.elapsed().as_millis() < 120
        {
            return Ok(*grid);
        }
        // Keep all GDI handles on this thread. Never request a full-size
        // destination bitmap, save pixels to disk, or include layered windows.
        let grid = unsafe {
            let dc = GetDC(null_mut());
            if dc.is_null() {
                return Err(ERROR.into());
            }
            let result = scaled(
                dc,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            );
            ReleaseDC(null_mut(), dc);
            result?
        };
        *sample = Some((Instant::now(), grid));
        Ok(grid)
    }
}

fn scaled(src: HDC, w: i32, h: i32) -> Result<Grid, String> {
    if w <= 0 || h <= 0 {
        return Err(ERROR.into());
    }
    unsafe {
        let dst = CreateCompatibleDC(src);
        if dst.is_null() {
            return Err(ERROR.into());
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = W as i32;
        info.bmiHeader.biHeight = -(H as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let image = CreateDIBSection(src, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if image.is_null() {
            DeleteDC(dst);
            return Err(ERROR.into());
        }
        let old = SelectObject(dst, image);
        let ok = !old.is_null()
            && !bits.is_null()
            && SetStretchBltMode(dst, COLORONCOLOR) != 0
            && StretchBlt(dst, 0, 0, W as i32, H as i32, src, 0, 0, w, h, SRCCOPY) != 0
            && GdiFlush() != 0;
        let grid = if ok {
            // The selected top-down 32-bit DIB has W*4 byte aligned rows.
            Some(average(std::slice::from_raw_parts(
                bits.cast::<[u8; 4]>(),
                W * H,
            )))
        } else {
            None
        };
        if !old.is_null() {
            SelectObject(dst, old);
        }
        DeleteDC(dst);
        DeleteObject(image);
        grid.ok_or_else(|| ERROR.to_owned())
    }
}

fn average(bgra: &[[u8; 4]]) -> Grid {
    let mut sums = [[[0u16; 3]; 22]; 6];
    for (i, p) in bgra.iter().enumerate() {
        let sum = &mut sums[i / W / 6][i % W / 4];
        for j in 0..3 {
            sum[j] += u16::from(p[2 - j]);
        }
    }
    sums.map(|row| row.map(|rgb| rgb.map(|s| ((s + 12) / 24) as u8)))
}

#[test]
fn synthetic_bitmap_maps_to_top_down_rgb() {
    let mut image = vec![[0, 0, 255, 0]; W * H];
    image[W * H / 2..].fill([255, 0, 0, 0]);
    let grid = average(&image);
    assert_eq!(grid[0][21], [255, 0, 0]);
    assert_eq!(grid[5][0], [0, 0, 255]);
    // Exercise the Windows transfer using an in-memory bitmap only.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let bitmap = CreateBitmap(4, 4, 1, 32, null_mut());
        let old = SelectObject(dc, bitmap);
        assert_ne!(PatBlt(dc, 0, 0, 4, 4, WHITENESS), 0);
        let result = scaled(dc, 4, 4);
        SelectObject(dc, old);
        DeleteDC(dc);
        DeleteObject(bitmap);
        assert_eq!(result.unwrap()[5][21], [255; 3]);
    }
}

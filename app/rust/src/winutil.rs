//! Native helpers behind api::window.

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
pub use other::*;

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn find(h: HWND, out: LPARAM) -> BOOL {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid != GetCurrentProcessId() || !GetWindow(h, GW_OWNER).is_null() {
            return 1;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(h, name.as_mut_ptr(), name.len() as i32);
        if String::from_utf16_lossy(&name[..n.max(0) as usize]) == "FLUTTER_RUNNER_WIN32_WINDOW" {
            *(out as *mut HWND) = h;
            return 0;
        }
        1
    }

    fn hwnd() -> Option<HWND> {
        let mut h: HWND = std::ptr::null_mut();
        unsafe { EnumWindows(Some(find), &mut h as *mut HWND as LPARAM) };
        (!h.is_null()).then_some(h)
    }

    pub fn place(width: f64, height: f64, center: bool, offscreen: bool) -> bool {
        let Some(h) = hwnd() else { return false };
        unsafe {
            if offscreen && IsWindowVisible(h) == 0 && (IsZoomed(h) != 0 || IsIconic(h) != 0) {
                // a hidden window that was maximized or minimized: make it a normal, still hidden window
                let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
                wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                GetWindowPlacement(h, &mut wp);
                wp.showCmd = SW_HIDE as u32;
                wp.flags = 0;
                SetWindowPlacement(h, &wp);
            }
            let mut wr: RECT = std::mem::zeroed();
            let mut cr: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut wr);
            GetClientRect(h, &mut cr);
            let frame_w = (wr.right - wr.left) - (cr.right - cr.left);
            let frame_h = (wr.bottom - wr.top) - (cr.bottom - cr.top);
            let mon = if center || offscreen {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST)
            } else {
                MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
            };
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut mi);
            let work = mi.rcWork;
            let (mut dx, mut dy) = (96u32, 96u32);
            if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
                dx = 96;
            }
            let scale = dx as f64 / 96.0;
            let ww = work.right - work.left;
            let wh = work.bottom - work.top;
            let w = (((width * scale).round() as i32) + frame_w).min(ww);
            let hh = (((height * scale).round() as i32) + frame_h).min(wh);
            let (x, y) = if offscreen {
                (-32000, -32000)
            } else if center {
                (work.left + (ww - w) / 2, work.top + (wh - hh) / 2)
            } else {
                let x = wr.left.clamp(work.left, (work.right - w).max(work.left));
                let y = wr.top.clamp(work.top, (work.bottom - hh).max(work.top));
                (x, y)
            };
            SetWindowPos(h, std::ptr::null_mut(), x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE) != 0
        }
    }

    unsafe fn cursor_monitor() -> (RECT, f64) {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
            dx = 96;
        }
        (mi.rcWork, dx as f64 / 96.0)
    }

    pub fn work_area() -> Vec<f64> {
        unsafe {
            let (w, scale) = cursor_monitor();
            vec![(w.right - w.left) as f64 / scale - 16.0, (w.bottom - w.top) as f64 / scale - 48.0]
        }
    }

    pub fn front() -> bool {
        let Some(h) = hwnd() else { return false };
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            // above the other windows once, without staying "always on top"
            let same = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, same);
            SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, same);
            BringWindowToTop(h);
            SetForegroundWindow(h) != 0
        }
    }

    pub fn menu_theme(mode: i32) -> bool {
        // uxtheme's SetPreferredAppMode (ordinal 135) and FlushMenuThemes (136): the documented way
        // apps such as Explorer and Notepad get dark context menus. 1 = follow Windows, 2 = dark, 3 = light.
        let app_mode = match mode {
            1 => 2,
            2 => 3,
            _ => 1,
        };
        unsafe {
            let name: Vec<u16> = "uxtheme.dll\0".encode_utf16().collect();
            let lib = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if lib.is_null() {
                return false;
            }
            let Some(set) = GetProcAddress(lib, 135usize as *const u8) else { return false };
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(app_mode);
            if let Some(flush) = GetProcAddress(lib, 136usize as *const u8) {
                let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
                flush();
            }
            true
        }
    }

    pub fn info() -> Vec<i32> {
        let Some(h) = hwnd() else { return vec![] };
        unsafe {
            let mut wr: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut wr);
            vec![(IsWindowVisible(h) != 0) as i32, wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top]
        }
    }
}

#[cfg(not(windows))]
mod other {
    pub fn place(_: f64, _: f64, _: bool, _: bool) -> bool {
        false
    }
    pub fn front() -> bool {
        false
    }
    pub fn menu_theme(_: i32) -> bool {
        false
    }
    pub fn info() -> Vec<i32> {
        vec![]
    }
    pub fn work_area() -> Vec<f64> {
        vec![]
    }
}

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use raw_window_handle::RawWindowHandle;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HWND_NOTOPMOST, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetCursorPos, SetWindowLongPtrW, SetWindowPos,
    WS_EX_TOOLWINDOW,
};

use crate::sim::MonitorRect;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "Pawsel";

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn list_monitors() -> Vec<MonitorRect> {
    let mut monitors: Vec<MonitorRect> = Vec::new();
    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(lparam as *mut Vec<MonitorRect>) };
        let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, &mut info as *mut _ as *mut _) } != 0 {
            let r = info.monitorInfo.rcMonitor;
            let w = info.monitorInfo.rcWork;
            let name_len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let name = String::from_utf16_lossy(&info.szDevice[..name_len]);
            list.push(MonitorRect {
                name,
                x: r.left as f32,
                y: r.top as f32,
                width: (r.right - r.left).max(1) as f32,
                height: (r.bottom - r.top).max(1) as f32,
                work_x: w.left as f32,
                work_y: w.top as f32,
                work_width: (w.right - w.left).max(1) as f32,
                work_height: (w.bottom - w.top).max(1) as f32,
                scale_factor: 1.0,
                is_primary: (info.monitorInfo.dwFlags & 1) != 0,
            });
        }
        1
    }

    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(callback),
            &mut monitors as *mut _ as LPARAM,
        );
    }
    monitors
}

pub fn global_cursor_pos() -> Option<(f32, f32)> {
    let mut pt = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        Some((pt.x as f32, pt.y as f32))
    } else {
        None
    }
}

pub fn set_cursor_pos(x: i32, y: i32) -> bool {
    unsafe { SetCursorPos(x, y) != 0 }
}

pub struct Win32OverlayHelper {
    styled: bool,
    last_always_on_top: Option<bool>,
}

impl Win32OverlayHelper {
    pub fn new() -> Self {
        Self {
            styled: false,
            last_always_on_top: None,
        }
    }

    pub fn apply_window_styles(&mut self, handle: RawWindowHandle, always_on_top: bool) {
        let RawWindowHandle::Win32(h) = handle else {
            return;
        };
        let hwnd = h.hwnd.get() as HWND;
        if !self.styled {
            unsafe {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_TOOLWINDOW as isize);
            }
            self.styled = true;
        }
        if self.last_always_on_top != Some(always_on_top) {
            unsafe {
                let z = if always_on_top {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                };
                SetWindowPos(
                    hwnd,
                    z,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            self.last_always_on_top = Some(always_on_top);
        }
    }

    pub fn window_origin_physical(&self, handle: RawWindowHandle) -> Option<(f32, f32)> {
        let RawWindowHandle::Win32(h) = handle else {
            return None;
        };
        let hwnd = h.hwnd.get() as HWND;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
            Some((rect.left as f32, rect.top as f32))
        } else {
            None
        }
    }
}

impl Default for Win32OverlayHelper {
    fn default() -> Self {
        Self::new()
    }
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let subkey = to_wide(RUN_KEY);
    let value_name = to_wide(APP_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) };
    if status != 0 {
        return Err(format!("Failed to open Run registry key (code {status})"));
    }

    let result = if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve current executable: {e}"))?;
        let quoted = format!("\"{}\" --background", exe.display());
        let data = to_wide(&quoted);
        let bytes = data.len() * 2;
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                bytes as u32,
            )
        };
        if rc != 0 {
            Err(format!(
                "Failed to set autostart registry value (code {rc})"
            ))
        } else {
            Ok(())
        }
    } else {
        let rc = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        // ERROR_FILE_NOT_FOUND (2) is fine when disabling
        if rc != 0 && rc != 2 {
            Err(format!(
                "Failed to delete autostart registry value (code {rc})"
            ))
        } else {
            Ok(())
        }
    };
    unsafe { RegCloseKey(hkey) };
    result
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_KEY);
    let value_name = to_wide(APP_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return false;
    }
    let mut dtype: u32 = 0;
    let mut size: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            ptr::null_mut(),
            &mut dtype,
            ptr::null_mut(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    rc == 0
}

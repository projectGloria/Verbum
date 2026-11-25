use crate::platform::{ActiveAppContext, MonitorRect};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    SetForegroundWindow,
};

pub fn get_foreground_context() -> ActiveAppContext {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return ActiveAppContext::default();
        }
        context_for_hwnd(hwnd)
    }
}

pub fn context_for_hwnd(hwnd: HWND) -> ActiveAppContext {
    unsafe {
        let mut title_buf = [0u16; 512];
        let title_len = GetWindowTextW(hwnd, &mut title_buf);
        let window_title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize])
        } else {
            String::new()
        };

        let mut class_buf = [0u16; 256];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        let class_name = if class_len > 0 {
            String::from_utf16_lossy(&class_buf[..class_len as usize])
        } else {
            String::new()
        };

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut exe_name = String::new();
        if pid != 0 {
            if let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut path_buf = [0u16; 1024];
                let mut size = path_buf.len() as u32;
                if QueryFullProcessImageNameW(
                    proc_handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(path_buf.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
                {
                    let full = String::from_utf16_lossy(&path_buf[..size as usize]);
                    if let Some(base) = Path::new(&full).file_name().and_then(|s| s.to_str()) {
                        exe_name = base.to_lowercase();
                    }
                }
                let _ = CloseHandle(proc_handle);
            }
        }

        ActiveAppContext {
            hwnd: hwnd.0 as isize,
            exe_name,
            window_title,
            class_name,
        }
    }
}

pub fn get_active_monitor_work_area(origin_hwnd: isize) -> MonitorRect {
    unsafe {
        let hwnd = if origin_hwnd != 0 {
            HWND(origin_hwnd as *mut core::ffi::c_void)
        } else {
            GetForegroundWindow()
        };
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let r = info.rcWork;
            return MonitorRect {
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            };
        }
    }
    MonitorRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    }
}

pub fn restore_foreground_window(hwnd_val: isize) {
    if hwnd_val == 0 {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
        let _ = SetForegroundWindow(hwnd);
        let deadline = Instant::now() + Duration::from_millis(160);
        while Instant::now() < deadline {
            if GetForegroundWindow() == hwnd {
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
    }
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "Verbum\0".encode_utf16().collect();

    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status.is_err() {
            return Err(format!("Failed to open HKCU Run registry key: {status:?}"));
        }

        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to resolve current exe path: {e}"))?;
            let quoted = format!("\"{}\"", exe.display());
            let mut data: Vec<u16> = quoted.encode_utf16().collect();
            data.push(0);
            let bytes =
                std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), Some(0), REG_SZ, Some(bytes))
        } else {
            let r = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            // Ignore ERROR_FILE_NOT_FOUND (2) when deleting a value that wasn't set
            if r.0 == 2 {
                windows::Win32::Foundation::ERROR_SUCCESS
            } else {
                r
            }
        };

        let _ = RegCloseKey(hkey);
        if result.is_err() {
            return Err(format!("Failed to update Run registry value: {result:?}"));
        }
    }
    Ok(())
}

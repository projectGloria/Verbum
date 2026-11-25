use crate::models::{BodyType, PasteChord};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
pub mod windows;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveAppContext {
    pub hwnd: isize,
    pub exe_name: String,
    pub window_title: String,
    pub class_name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone)]
pub enum HookMessage {
    KeyText(String),
    Backspace,
    BoundaryReset,
    FocusChanged(ActiveAppContext),
    HotkeyPalette(ActiveAppContext),
    HotkeyPause,
    ClipboardTextChanged(String),
}

#[derive(Debug, Clone)]
pub struct InjectionPayload {
    pub delete_chars: usize,
    pub plain_text: String,
    pub html_fragment: Option<String>,
    pub image_path: Option<String>,
    pub body_type: BodyType,
    pub cursor_rewind: usize,
}

#[allow(unused_variables)]
pub fn current_foreground_context() -> ActiveAppContext {
    #[cfg(windows)]
    {
        windows::window::get_foreground_context()
    }
    #[cfg(not(windows))]
    {
        ActiveAppContext::default()
    }
}

#[allow(unused_variables)]
pub fn active_monitor_work_area(origin_hwnd: isize) -> MonitorRect {
    #[cfg(windows)]
    {
        windows::window::get_active_monitor_work_area(origin_hwnd)
    }
    #[cfg(not(windows))]
    {
        MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }
}

#[allow(unused_variables)]
pub fn restore_foreground_window(hwnd: isize) {
    #[cfg(windows)]
    {
        windows::window::restore_foreground_window(hwnd);
    }
}

#[allow(unused_variables)]
pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::window::set_launch_at_login(enabled)
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[allow(unused_variables)]
pub fn get_clipboard_text() -> Option<String> {
    #[cfg(windows)]
    {
        windows::clipboard::get_clipboard_text()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[allow(unused_variables)]
pub fn inject_expansion(
    payload: &InjectionPayload,
    paste_chord: PasteChord,
    unicode_threshold: usize,
    settle_ms: u64,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::injector::inject_payload(payload, paste_chord, unicode_threshold, settle_ms)
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

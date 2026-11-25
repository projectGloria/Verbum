use crate::platform::windows::injector::VERBM_EXTRA_INFO;
use crate::platform::windows::window::{context_for_hwnd, get_foreground_context};
use crate::platform::HookMessage;
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, GetKeyboardState, ToUnicodeEx, VIRTUAL_KEY, VK_BACK,
    VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LWIN,
    VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN,
};

struct HookState {
    tx: Sender<HookMessage>,
    palette_hotkey_alt_space: AtomicBool,
}

static HOOK_STATE: OnceLock<HookState> = OnceLock::new();

fn is_key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }

    let msg = wparam.0 as u32;
    if msg != WM_KEYDOWN && msg != WM_SYSKEYDOWN {
        return CallNextHookEx(None, code, wparam, lparam);
    }

    let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    if (kb.flags.0 & LLKHF_INJECTED.0) != 0 || kb.dwExtraInfo == VERBM_EXTRA_INFO {
        return CallNextHookEx(None, code, wparam, lparam);
    }

    let Some(state) = HOOK_STATE.get() else {
        return CallNextHookEx(None, code, wparam, lparam);
    };

    let vk = VIRTUAL_KEY(kb.vkCode as u16);
    let ctrl = is_key_down(VK_CONTROL);
    let alt = is_key_down(VK_MENU);
    let shift = is_key_down(VK_SHIFT);
    let win = is_key_down(VK_LWIN) || is_key_down(VK_RWIN);

    // Quick-Search Palette hotkey: Alt+Space (when enabled) or Ctrl+Shift+Space
    let is_alt_space = state.palette_hotkey_alt_space.load(Ordering::Relaxed)
        && vk == VK_SPACE
        && alt
        && !ctrl
        && !shift
        && !win;
    let is_ctrl_shift_space = vk == VK_SPACE && ctrl && shift && !alt && !win;
    if is_alt_space || is_ctrl_shift_space {
        let ctx = get_foreground_context();
        let _ = state.tx.try_send(HookMessage::HotkeyPalette(ctx));
        return LRESULT(1);
    }

    // Global Pause/Resume hotkey: Ctrl+Alt+Shift+P
    if vk == VIRTUAL_KEY('P' as u16) && ctrl && alt && shift && !win {
        let _ = state.tx.try_send(HookMessage::HotkeyPause);
        return LRESULT(1);
    }

    if vk == VK_BACK && !ctrl && !alt && !win {
        let _ = state.tx.try_send(HookMessage::Backspace);
        return CallNextHookEx(None, code, wparam, lparam);
    }

    if vk == VK_RETURN && !ctrl && !alt && !win {
        let _ = state.tx.try_send(HookMessage::KeyText("\n".to_string()));
        return CallNextHookEx(None, code, wparam, lparam);
    }

    if vk == VK_TAB && !ctrl && !alt && !win {
        let _ = state.tx.try_send(HookMessage::KeyText("\t".to_string()));
        return CallNextHookEx(None, code, wparam, lparam);
    }

    if matches!(
        vk,
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE | VK_ESCAPE
    ) || ctrl
        || win
        || (alt && !ctrl)
    {
        let _ = state.tx.try_send(HookMessage::BoundaryReset);
        return CallNextHookEx(None, code, wparam, lparam);
    }

    let mut key_state = [0u8; 256];
    if GetKeyboardState(&mut key_state).is_ok() {
        // Ensure real async modifier bits are reflected accurately
        if shift {
            key_state[VK_SHIFT.0 as usize] = 0x80;
        }
        if is_key_down(VK_CAPITAL) {
            key_state[VK_CAPITAL.0 as usize] |= 0x01;
        }
        let fg = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(tid);
        let mut utf16_buf = [0u16; 8];
        // Bit 2 (0x04) preserves keyboard dead-key state on Windows 10/11
        let count = ToUnicodeEx(
            kb.vkCode,
            kb.scanCode,
            &key_state,
            &mut utf16_buf,
            0x04,
            Some(hkl),
        );
        if count > 0 {
            let s = String::from_utf16_lossy(&utf16_buf[..count as usize]);
            if !s.is_empty() && !s.chars().all(|c| c.is_control()) {
                let _ = state.tx.try_send(HookMessage::KeyText(s));
            }
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN {
            if let Some(state) = HOOK_STATE.get() {
                let _ = state.tx.try_send(HookMessage::BoundaryReset);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND && !hwnd.0.is_null() {
        if let Some(state) = HOOK_STATE.get() {
            let ctx = context_for_hwnd(hwnd);
            let _ = state.tx.try_send(HookMessage::FocusChanged(ctx));
        }
    }
}

pub struct WindowsHookGuard {
    thread_id: Arc<AtomicU32>,
    join: Option<thread::JoinHandle<()>>,
}

impl WindowsHookGuard {
    pub fn start(tx: Sender<HookMessage>, alt_space_enabled: bool) -> Result<Self, String> {
        let _ = HOOK_STATE.set(HookState {
            tx,
            palette_hotkey_alt_space: AtomicBool::new(alt_space_enabled),
        });
        if let Some(state) = HOOK_STATE.get() {
            state
                .palette_hotkey_alt_space
                .store(alt_space_enabled, Ordering::Relaxed);
        }

        let thread_id = Arc::new(AtomicU32::new(0));
        let thread_id_clone = Arc::clone(&thread_id);

        let join = thread::Builder::new()
            .name("verbum-win32-hook".into())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                thread_id_clone.store(tid, Ordering::Release);

                let kb_hook: HHOOK =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0)
                        .unwrap_or_default();
                let ms_hook: HHOOK =
                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).unwrap_or_default();
                let fg_hook: HWINEVENTHOOK = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if !kb_hook.0.is_null() {
                    let _ = UnhookWindowsHookEx(kb_hook);
                }
                if !ms_hook.0.is_null() {
                    let _ = UnhookWindowsHookEx(ms_hook);
                }
                if !fg_hook.0.is_null() {
                    let _ = UnhookWinEvent(fg_hook);
                }
            })
            .map_err(|e| format!("Failed to spawn hook thread: {e}"))?;

        Ok(Self {
            thread_id,
            join: Some(join),
        })
    }

    pub fn set_alt_space_enabled(&self, enabled: bool) {
        if let Some(state) = HOOK_STATE.get() {
            state
                .palette_hotkey_alt_space
                .store(enabled, Ordering::Relaxed);
        }
    }
}

impl Drop for WindowsHookGuard {
    fn drop(&mut self) {
        let tid = self.thread_id.load(Ordering::Acquire);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

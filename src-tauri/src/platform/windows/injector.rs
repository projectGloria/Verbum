use crate::models::{BodyType, PasteChord};
use crate::platform::windows::clipboard::{
    set_clipboard_html, set_clipboard_image, set_clipboard_text, ClipboardSnapshot,
};
use crate::platform::InjectionPayload;
use std::path::Path;
use std::thread;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_INSERT, VK_LEFT,
    VK_SHIFT, VK_V,
};

pub const VERBM_EXTRA_INFO: usize = 0x56455242;

fn key_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: VERBM_EXTRA_INFO,
            },
        },
    }
}

fn unicode_input(scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scan,
                dwFlags: KEYEVENTF_UNICODE | flags,
                time: 0,
                dwExtraInfo: VERBM_EXTRA_INFO,
            },
        },
    }
}

fn dispatch_inputs(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        for chunk in inputs.chunks(64) {
            SendInput(chunk, std::mem::size_of::<INPUT>() as i32);
            if inputs.len() > 64 {
                thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

pub fn send_backspaces(count: usize) {
    if count == 0 {
        return;
    }
    let mut inputs = Vec::with_capacity(count * 2);
    for _ in 0..count {
        inputs.push(key_input(VK_BACK, KEYBD_EVENT_FLAGS(0)));
        inputs.push(key_input(VK_BACK, KEYEVENTF_KEYUP));
    }
    dispatch_inputs(&inputs);
}

pub fn send_left_arrows(count: usize) {
    if count == 0 {
        return;
    }
    let mut inputs = Vec::with_capacity(count * 2);
    for _ in 0..count {
        inputs.push(key_input(VK_LEFT, KEYEVENTF_EXTENDEDKEY));
        inputs.push(key_input(VK_LEFT, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
    }
    dispatch_inputs(&inputs);
}

pub fn send_unicode_text(text: &str) {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for ch in text.chars() {
        if ch == '\n' {
            inputs.push(key_input(VIRTUAL_KEY(0x0D), KEYBD_EVENT_FLAGS(0)));
            inputs.push(key_input(VIRTUAL_KEY(0x0D), KEYEVENTF_KEYUP));
            continue;
        }
        let mut buf = [0u16; 2];
        for &code_unit in ch.encode_utf16(&mut buf).iter() {
            inputs.push(unicode_input(code_unit, KEYBD_EVENT_FLAGS(0)));
            inputs.push(unicode_input(code_unit, KEYEVENTF_KEYUP));
        }
    }
    dispatch_inputs(&inputs);
}

fn send_paste_chord(chord: PasteChord) {
    let inputs = match chord {
        PasteChord::ShiftInsert => vec![
            key_input(VK_SHIFT, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_INSERT, KEYEVENTF_EXTENDEDKEY),
            key_input(VK_INSERT, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
            key_input(VK_SHIFT, KEYEVENTF_KEYUP),
        ],
        PasteChord::CtrlShiftV => vec![
            key_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_SHIFT, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_V, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_V, KEYEVENTF_KEYUP),
            key_input(VK_SHIFT, KEYEVENTF_KEYUP),
            key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        ],
        _ => vec![
            key_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_V, KEYBD_EVENT_FLAGS(0)),
            key_input(VK_V, KEYEVENTF_KEYUP),
            key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        ],
    };
    dispatch_inputs(&inputs);
}

pub fn inject_payload(
    payload: &InjectionPayload,
    paste_chord: PasteChord,
    unicode_threshold: usize,
    settle_ms: u64,
) -> Result<(), String> {
    if payload.delete_chars > 0 {
        send_backspaces(payload.delete_chars);
        thread::sleep(Duration::from_millis(8));
    }

    let is_short_plain = payload.body_type == BodyType::Plain
        && payload.html_fragment.is_none()
        && payload.image_path.is_none()
        && !payload.plain_text.contains('\n')
        && !payload.plain_text.contains('\r')
        && payload.plain_text.chars().count() <= unicode_threshold;

    let force_unicode = paste_chord == PasteChord::Unicode
        && payload.body_type == BodyType::Plain
        && payload.image_path.is_none();

    if (is_short_plain && matches!(paste_chord, PasteChord::Auto | PasteChord::Unicode))
        || force_unicode
    {
        send_unicode_text(&payload.plain_text);
    } else {
        let snapshot = ClipboardSnapshot::capture();
        let set_res = match payload.body_type {
            BodyType::Image => {
                let path = payload
                    .image_path
                    .as_deref()
                    .unwrap_or(payload.plain_text.as_str());
                set_clipboard_image(Path::new(path))
            }
            BodyType::Markdown | BodyType::Html => {
                if let Some(html) = &payload.html_fragment {
                    set_clipboard_html(html, &payload.plain_text)
                } else {
                    set_clipboard_text(&payload.plain_text)
                }
            }
            BodyType::Plain => set_clipboard_text(&payload.plain_text),
        };

        if let Err(err) = set_res {
            snapshot.restore();
            return Err(err);
        }

        thread::sleep(Duration::from_millis(12));
        send_paste_chord(paste_chord);
        thread::sleep(Duration::from_millis(settle_ms.max(40)));
        snapshot.restore();
    }

    if payload.cursor_rewind > 0 {
        thread::sleep(Duration::from_millis(10));
        send_left_arrows(payload.cursor_rewind);
    }

    Ok(())
}

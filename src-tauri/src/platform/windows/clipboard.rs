use image::ImageReader;
use std::path::Path;
use std::thread;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;

pub struct ClipboardGuard;

impl ClipboardGuard {
    pub fn open() -> Result<Self, String> {
        for _ in 0..12 {
            if unsafe { OpenClipboard(Some(HWND::default())) }.is_ok() {
                return Ok(Self);
            }
            thread::sleep(Duration::from_millis(10));
        }
        Err("Failed to open Windows clipboard after retries".into())
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

pub struct ClipboardSnapshot {
    entries: Vec<(u32, Vec<u8>)>,
}

impl ClipboardSnapshot {
    pub fn capture() -> Self {
        let mut entries = Vec::new();
        let Ok(_guard) = ClipboardGuard::open() else {
            return Self { entries };
        };

        unsafe {
            let mut fmt = EnumClipboardFormats(0);
            while fmt != 0 {
                // Skip lazy/synthetic GDI handles that cannot be cloned as raw HGLOBAL bytes reliably
                if fmt != 2 && fmt != 3 && fmt != 9 && fmt != 14 {
                    if let Ok(handle) = GetClipboardData(fmt) {
                        let hglobal = HGLOBAL(handle.0);
                        let sz = GlobalSize(hglobal);
                        if sz > 0 && sz < 32 * 1024 * 1024 {
                            let ptr = GlobalLock(hglobal);
                            if !ptr.is_null() {
                                let slice = std::slice::from_raw_parts(ptr as *const u8, sz);
                                entries.push((fmt, slice.to_vec()));
                                let _ = GlobalUnlock(hglobal);
                            }
                        }
                    }
                }
                fmt = EnumClipboardFormats(fmt);
            }
        }
        Self { entries }
    }

    pub fn restore(self) {
        let Ok(_guard) = ClipboardGuard::open() else {
            return;
        };
        unsafe {
            if EmptyClipboard().is_err() {
                return;
            }
            for (fmt, bytes) in self.entries {
                if let Ok(hglobal) = alloc_and_copy(&bytes) {
                    let _ = SetClipboardData(fmt, Some(HANDLE(hglobal.0)));
                }
            }
        }
    }
}

unsafe fn alloc_and_copy(bytes: &[u8]) -> Result<HGLOBAL, String> {
    let hglobal = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
        .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
    let ptr = GlobalLock(hglobal);
    if ptr.is_null() {
        return Err("GlobalLock returned null".into());
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
    let _ = GlobalUnlock(hglobal);
    Ok(hglobal)
}

pub fn get_clipboard_text() -> Option<String> {
    let _guard = ClipboardGuard::open().ok()?;
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
        let hglobal = HGLOBAL(handle.0);
        let sz = GlobalSize(hglobal);
        if sz < 2 {
            return None;
        }
        let ptr = GlobalLock(hglobal) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let words = std::slice::from_raw_parts(ptr, sz / 2);
        let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
        let text = String::from_utf16_lossy(&words[..end]);
        let _ = GlobalUnlock(hglobal);
        Some(text)
    }
}

fn encode_utf16_nul(text: &str) -> Vec<u8> {
    let mut words: Vec<u16> = text.encode_utf16().collect();
    words.push(0);
    let mut out = Vec::with_capacity(words.len() * 2);
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

pub fn set_clipboard_text(text: &str) -> Result<(), String> {
    let _guard = ClipboardGuard::open()?;
    let bytes = encode_utf16_nul(text);
    unsafe {
        EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;
        let hg = alloc_and_copy(&bytes)?;
        SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hg.0)))
            .map_err(|e| format!("SetClipboardData(CF_UNICODETEXT) failed: {e}"))?;
    }
    Ok(())
}

/// Builds a Windows CF_HTML payload with exact 10-digit UTF-8 byte offsets.
pub fn build_cf_html(html_fragment: &str) -> Vec<u8> {
    const PREFIX: &str = "<html>\r\n<body>\r\n<!--StartFragment-->";
    const SUFFIX: &str = "<!--EndFragment-->\r\n</body>\r\n</html>";
    let header_template = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";

    let start_html = header_template.len();
    let start_fragment = start_html + PREFIX.len();
    let end_fragment = start_fragment + html_fragment.len();
    let end_html = end_fragment + SUFFIX.len();

    let header = format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
    );
    let mut out = Vec::with_capacity(end_html + 1);
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(PREFIX.as_bytes());
    out.extend_from_slice(html_fragment.as_bytes());
    out.extend_from_slice(SUFFIX.as_bytes());
    out.push(0);
    out
}

pub fn set_clipboard_html(html_fragment: &str, plain_fallback: &str) -> Result<(), String> {
    let _guard = ClipboardGuard::open()?;
    let cf_html_name: Vec<u16> = "HTML Format\0".encode_utf16().collect();
    let cf_html_fmt = unsafe { RegisterClipboardFormatW(PCWSTR(cf_html_name.as_ptr())) };
    if cf_html_fmt == 0 {
        return Err("RegisterClipboardFormatW('HTML Format') failed".into());
    }

    let html_bytes = build_cf_html(html_fragment);
    let text_bytes = encode_utf16_nul(plain_fallback);

    unsafe {
        EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;
        let hg_html = alloc_and_copy(&html_bytes)?;
        SetClipboardData(cf_html_fmt, Some(HANDLE(hg_html.0)))
            .map_err(|e| format!("SetClipboardData(HTML Format) failed: {e}"))?;
        let hg_text = alloc_and_copy(&text_bytes)?;
        SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hg_text.0)))
            .map_err(|e| format!("SetClipboardData(CF_UNICODETEXT) failed: {e}"))?;
    }
    Ok(())
}

pub fn image_file_to_dib(path: &Path) -> Result<Vec<u8>, String> {
    let img = ImageReader::open(path)
        .map_err(|e| format!("Failed to open image {}: {e}", path.display()))?
        .decode()
        .map_err(|e| format!("Failed to decode image {}: {e}", path.display()))?
        .to_rgba8();

    let (w, h) = img.dimensions();
    let mut dib = Vec::with_capacity(40 + (w as usize * h as usize * 4));
    // BITMAPINFOHEADER (40 bytes)
    dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
    dib.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    dib.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight (positive = bottom-up)
    dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    dib.extend_from_slice(&(w * h * 4).to_le_bytes()); // biSizeImage
    dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // Bottom-up BGRA scanlines
    for y in (0..h).rev() {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            dib.push(p[2]);
            dib.push(p[1]);
            dib.push(p[0]);
            dib.push(p[3]);
        }
    }
    Ok(dib)
}

pub fn set_clipboard_image(path: &Path) -> Result<(), String> {
    let dib = image_file_to_dib(path)?;
    let _guard = ClipboardGuard::open()?;
    unsafe {
        EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;
        let hg = alloc_and_copy(&dib)?;
        SetClipboardData(CF_DIB, Some(HANDLE(hg.0)))
            .map_err(|e| format!("SetClipboardData(CF_DIB) failed: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_html_offsets_match_fragment_markers() {
        let frag = "<b>Hello</b>";
        let bytes = build_cf_html(frag);
        let text = String::from_utf8_lossy(&bytes);
        let start_html_line = text
            .lines()
            .find(|l| l.starts_with("StartHTML:"))
            .expect("StartHTML");
        let start_frag_line = text
            .lines()
            .find(|l| l.starts_with("StartFragment:"))
            .expect("StartFragment");
        let end_frag_line = text
            .lines()
            .find(|l| l.starts_with("EndFragment:"))
            .expect("EndFragment");
        let start_html: usize = start_html_line.split(':').nth(1).unwrap().parse().unwrap();
        let start_frag: usize = start_frag_line.split(':').nth(1).unwrap().parse().unwrap();
        let end_frag: usize = end_frag_line.split(':').nth(1).unwrap().parse().unwrap();

        assert_eq!(&text[start_html..start_html + 6], "<html>");
        assert_eq!(&text[start_frag..end_frag], frag);
    }
}

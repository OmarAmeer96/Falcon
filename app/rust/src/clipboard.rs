//! Clipboard watcher. On Windows it checks the clipboard's change counter twice a second
//! (one cheap system call) and only reads the text when it changed.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Starts a watcher thread that calls `on_text` with new clipboard text.
/// Starting again stops the previous watcher.
pub fn watch(on_text: impl Fn(String) -> bool + Send + 'static) {
    let my_gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::Builder::new()
        .name("falcon-clipboard".into())
        .spawn(move || {
            let mut last = sequence();
            while GENERATION.load(Ordering::SeqCst) == my_gen {
                std::thread::sleep(Duration::from_millis(500));
                let now = sequence();
                if now != last {
                    last = now;
                    if let Some(t) = read_text() {
                        if !on_text(t) {
                            break; // receiver closed
                        }
                    }
                }
            }
        })
        .ok();
}

pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

#[cfg(windows)]
fn sequence() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(windows)]
fn read_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return None;
        }
        // another program may hold the clipboard for a moment
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !opened {
            return None;
        }
        let mut out = None;
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let max = GlobalSize(h) / 2;
                let max = max.min(64 * 1024); // links are short; ignore huge texts
                let mut len = 0usize;
                while len < max && *p.add(len) != 0 {
                    len += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

#[cfg(not(windows))]
fn sequence() -> u32 {
    0
}

#[cfg(not(windows))]
fn read_text() -> Option<String> {
    None
}

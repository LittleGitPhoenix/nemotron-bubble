//! The Windows clipboard: copying text, saving and restoring its content around a
//! paste, and offering the pasted text so the app learns when the target read it.

use crate::*;

/// How often and how long `open_clipboard` tries while another app holds the clipboard.
const OPEN_ATTEMPTS: u32 = 20;
const OPEN_RETRY_DELAY: Duration = Duration::from_millis(25);

/// Formats whose data is not a block of global memory. They hold GDI handles or are
/// drawn by their owner and cannot be copied with `GlobalLock`, so a saved clipboard
/// leaves them out. `CF_BITMAP` is synthesized again by Windows from a saved `CF_DIB`.
const CF_BITMAP: u32 = 2;
const CF_METAFILEPICT: u32 = 3;
const CF_PALETTE: u32 = 9;
const CF_ENHMETAFILE: u32 = 14;
const CF_OWNERDISPLAY: u32 = 0x0080;
const CF_DSPBITMAP: u32 = 0x0082;
const CF_DSPMETAFILEPICT: u32 = 0x0083;
const CF_DSPENHMETAFILE: u32 = 0x008E;
/// `CF_PRIVATEFIRST` to `CF_PRIVATELAST` and `CF_GDIOBJFIRST` to `CF_GDIOBJLAST`.
const CF_PRIVATE_AND_GDI_OBJECTS: std::ops::RangeInclusive<u32> = 0x0200..=0x03FF;

/// Registered formats that keep clipboard content out of the Windows clipboard history
/// (Win+V), the cloud clipboard and clipboard managers. They are set with the pasted
/// text and with the restored content, so neither shows up there as a new entry.
const HISTORY_EXCLUSION_FORMATS: [&str; 4] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
    "Clipboard Viewer Ignore",
];

/// The content of the clipboard as `save_clipboard` found it: every format that is a
/// block of memory, in the order the clipboard listed them.
pub(crate) struct ClipboardSnapshot {
    formats: Vec<(u32, Vec<u8>)>,
}

/// Text offered on the clipboard with delayed rendering. Windows asks the owner window
/// for it (`WM_RENDERFORMAT`) when an app reads it, which tells the app that the
/// target has pasted. Only the engine thread pastes, so there is at most one.
struct PendingPaste {
    /// UTF-16 with its terminating null, as bytes.
    text: Vec<u8>,
    /// The process of the target window, 0 when it is unknown.
    target_process: u32,
    read: Sender<()>,
}

static PENDING_PASTE: Mutex<Option<PendingPaste>> = Mutex::new(None);

/// Copy `text` to the clipboard. It shows in the clipboard history like any copy.
pub(crate) fn set_clipboard_text(text: &str, owner_hwnd: HWND) -> Result<()> {
    unsafe {
        open_clipboard(owner_hwnd)?;
        EmptyClipboard();
        let result = set_clipboard_bytes(CF_UNICODETEXT as u32, &wide_bytes(text));
        CloseClipboard();
        result
    }
}

/// Save every format of the clipboard that can be restored later.
///
/// Apps that render their formats only on request (e.g. Excel) have to produce all of
/// them now. Formats that are no block of memory are left out, see `is_memory_format`.
pub(crate) fn save_clipboard(owner_hwnd: HWND) -> Result<ClipboardSnapshot> {
    unsafe {
        open_clipboard(owner_hwnd)?;
        let mut available = Vec::new();
        let mut format = EnumClipboardFormats(0);
        while format != 0 {
            available.push(format);
            format = EnumClipboardFormats(format);
        }

        let formats = available
            .into_iter()
            .filter(|&format| is_memory_format(format))
            .filter_map(|format| clipboard_bytes(format).map(|bytes| (format, bytes)))
            .collect();
        CloseClipboard();
        Ok(ClipboardSnapshot { formats })
    }
}

/// Put `snapshot` back on the clipboard. Returns false and leaves the clipboard alone
/// when another app has written to it since `owner_hwnd` took it over, because that
/// content is newer than the saved one.
pub(crate) fn restore_clipboard(snapshot: &ClipboardSnapshot, owner_hwnd: HWND) -> Result<bool> {
    unsafe {
        open_clipboard(owner_hwnd)?;
        if GetClipboardOwner() != owner_hwnd {
            CloseClipboard();
            return Ok(false);
        }

        EmptyClipboard();
        let mut result = Ok(true);
        for (format, bytes) in &snapshot.formats {
            if let Err(err) = set_clipboard_bytes(*format, bytes) {
                result = Err(err);
            }
        }
        // An empty clipboard stays empty.
        if !snapshot.formats.is_empty() {
            for (format, bytes) in history_exclusion_formats() {
                if !snapshot.formats.iter().any(|(saved, _)| *saved == format) {
                    let _ = set_clipboard_bytes(format, &bytes);
                }
            }
        }
        CloseClipboard();
        result
    }
}

/// Offer `text` on the clipboard for a paste. The text is rendered when an app reads it
/// (see `render_pending_paste`), and the returned receiver gets a message when that
/// app belongs to `target_process` (0: any app). The text is kept out of the
/// clipboard history. `withdraw_paste_text` ends the offer.
pub(crate) fn offer_paste_text(text: &str, owner_hwnd: HWND, target_process: u32) -> Result<Receiver<()>> {
    let (read, read_rx) = bounded(1);
    *lock_pending_paste() = Some(PendingPaste { text: wide_bytes(text), target_process, read });
    unsafe {
        if let Err(err) = open_clipboard(owner_hwnd) {
            withdraw_paste_text();
            return Err(err);
        }
        EmptyClipboard();
        // A null handle asks Windows to send WM_RENDERFORMAT when the text is needed.
        // SetClipboardData then returns null on success too, so the error code decides.
        SetLastError(0);
        SetClipboardData(CF_UNICODETEXT as u32, null_mut());
        let offered = GetLastError() == 0;
        for (format, bytes) in history_exclusion_formats() {
            let _ = set_clipboard_bytes(format, &bytes);
        }
        CloseClipboard();
        if !offered {
            withdraw_paste_text();
            return Err(anyhow!("clipboard set failed"));
        }
    }
    Ok(read_rx)
}

/// End the offer of `offer_paste_text`. A later request for the text gets nothing.
pub(crate) fn withdraw_paste_text() {
    *lock_pending_paste() = None;
}

/// Handles `WM_RENDERFORMAT`: the app that has the clipboard open reads the offered text.
pub(crate) unsafe fn render_pending_paste(format: u32) {
    if format != CF_UNICODETEXT as u32 {
        return;
    }
    let pending = lock_pending_paste();
    let Some(pending) = pending.as_ref() else {
        return;
    };
    if set_clipboard_bytes(format, &pending.text).is_ok() && opened_by_process(pending.target_process) {
        let _ = pending.read.try_send(());
    }
}

/// Handles `WM_RENDERALLFORMATS`: the owner window closes while the text is still offered.
pub(crate) unsafe fn render_all_pending_pastes(owner_hwnd: HWND) {
    if OpenClipboard(owner_hwnd) == 0 {
        return;
    }
    if GetClipboardOwner() == owner_hwnd {
        render_pending_paste(CF_UNICODETEXT as u32);
    }
    CloseClipboard();
}

/// The process that owns `hwnd`, 0 for no window.
pub(crate) fn window_process(hwnd: HWND) -> u32 {
    if hwnd.is_null() {
        return 0;
    }
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    process
}

/// Whether the clipboard is open by `process`. An app that opened it without a window
/// cannot be told apart and counts as that process, as does any app for process 0.
unsafe fn opened_by_process(process: u32) -> bool {
    let opener = GetOpenClipboardWindow();
    process == 0 || opener.is_null() || window_process(opener) == process
}

fn is_memory_format(format: u32) -> bool {
    !matches!(
        format,
        CF_BITMAP
            | CF_METAFILEPICT
            | CF_PALETTE
            | CF_ENHMETAFILE
            | CF_OWNERDISPLAY
            | CF_DSPBITMAP
            | CF_DSPMETAFILEPICT
            | CF_DSPENHMETAFILE
    ) && !CF_PRIVATE_AND_GDI_OBJECTS.contains(&format)
}

/// The formats of `HISTORY_EXCLUSION_FORMATS` with their data, a DWORD 0 each. For
/// "CanIncludeInClipboardHistory" and "CanUploadToCloudClipboard" the 0 means no, the
/// other two only have to be present.
fn history_exclusion_formats() -> Vec<(u32, [u8; 4])> {
    HISTORY_EXCLUSION_FORMATS
        .iter()
        .map(|name| unsafe { RegisterClipboardFormatW(wide_null(name).as_ptr()) })
        .filter(|&format| format != 0)
        .map(|format| (format, 0u32.to_ne_bytes()))
        .collect()
}

/// `text` as UTF-16 with a terminating null, as bytes for `set_clipboard_bytes`.
fn wide_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_ne_bytes)
        .collect()
}

fn lock_pending_paste() -> std::sync::MutexGuard<'static, Option<PendingPaste>> {
    PENDING_PASTE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Open the clipboard for `owner_hwnd`, retrying while another app holds it open.
unsafe fn open_clipboard(owner_hwnd: HWND) -> Result<()> {
    for attempt in 0..OPEN_ATTEMPTS {
        if OpenClipboard(owner_hwnd) != 0 {
            return Ok(());
        }
        if attempt + 1 < OPEN_ATTEMPTS {
            thread::sleep(OPEN_RETRY_DELAY);
        }
    }
    Err(anyhow!("clipboard is busy"))
}

/// The data of `format` on the open clipboard, None when it cannot be read.
unsafe fn clipboard_bytes(format: u32) -> Option<Vec<u8>> {
    let handle = GetClipboardData(format);
    if handle.is_null() {
        return None;
    }
    let size = GlobalSize(handle);
    let locked = GlobalLock(handle) as *const u8;
    if size == 0 || locked.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(locked, size).to_vec();
    GlobalUnlock(handle);
    Some(bytes)
}

/// Put `bytes` as `format` on the open clipboard.
unsafe fn set_clipboard_bytes(format: u32, bytes: &[u8]) -> Result<()> {
    let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
    if handle.is_null() {
        return Err(anyhow!("clipboard allocation failed"));
    }
    let locked = GlobalLock(handle) as *mut u8;
    if locked.is_null() {
        GlobalFree(handle as HGLOBAL);
        return Err(anyhow!("clipboard lock failed"));
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked, bytes.len());
    GlobalUnlock(handle);

    // On success the clipboard owns the memory.
    if SetClipboardData(format, handle).is_null() {
        GlobalFree(handle as HGLOBAL);
        return Err(anyhow!("clipboard set failed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_MESSAGE, WM_CLOSE};

    #[test]
    fn only_memory_formats_are_saved() {
        let custom = unsafe { RegisterClipboardFormatW(wide_null("NemotronBubbleTest").as_ptr()) };
        for format in [CF_UNICODETEXT as u32, 1, 8, 15, 17, custom] {
            assert!(is_memory_format(format), "format {format}");
        }
        for format in [CF_BITMAP, CF_ENHMETAFILE, CF_METAFILEPICT, CF_PALETTE, CF_OWNERDISPLAY, 0x0200, 0x03FF] {
            assert!(!is_memory_format(format), "format {format}");
        }
    }

    unsafe extern "system" fn owner_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_RENDERFORMAT => {
                render_pending_paste(wparam as u32);
                0
            }
            WM_RENDERALLFORMATS => {
                render_all_pending_pastes(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    /// A message-only window on its own thread that owns the clipboard, like the bubble.
    fn spawn_owner_window() -> (HWND, thread::JoinHandle<()>) {
        let (hwnd_tx, hwnd_rx) = bounded(1);
        let thread = thread::spawn(move || unsafe {
            let class = wide_null("NemotronBubbleClipboardTest");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(owner_proc);
            wc.hInstance = GetModuleHandleW(null());
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), wc.hInstance, null());
            hwnd_tx.send(hwnd as isize).unwrap();
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        });
        let hwnd = hwnd_rx.recv().unwrap() as HWND;
        assert!(!hwnd.is_null());
        (hwnd, thread)
    }

    /// The text on the clipboard, read by this thread without a window.
    fn read_clipboard_text() -> Option<String> {
        unsafe {
            open_clipboard(null_mut()).unwrap();
            let bytes = clipboard_bytes(CF_UNICODETEXT as u32);
            CloseClipboard();
            let units: Vec<u16> = bytes?.chunks_exact(2).map(|pair| u16::from_ne_bytes([pair[0], pair[1]])).collect();
            Some(String::from_utf16_lossy(&units[..units.iter().position(|&unit| unit == 0)?]))
        }
    }

    /// Uses the real clipboard of the session and puts its content back at the end.
    /// Run it explicitly with `--ignored`.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn a_paste_restores_the_clipboard_after_the_target_read_it() {
        let (owner, thread) = spawn_owner_window();
        let users_clipboard = save_clipboard(owner).unwrap();

        let custom = unsafe { RegisterClipboardFormatW(wide_null("NemotronBubbleTest").as_ptr()) };
        unsafe {
            open_clipboard(owner).unwrap();
            EmptyClipboard();
            set_clipboard_bytes(CF_UNICODETEXT as u32, &wide_bytes("copied before")).unwrap();
            set_clipboard_bytes(custom, &[1, 2, 3, 4]).unwrap();
            CloseClipboard();
        }
        let saved = save_clipboard(owner).unwrap();

        // This process plays the target. Reading the text renders it and reports the read.
        let read = offer_paste_text("dictated text", owner, std::process::id()).unwrap();
        assert!(read.try_recv().is_err(), "nothing has read the text yet");
        assert_eq!(read_clipboard_text().as_deref(), Some("dictated text"));
        assert!(read.recv_timeout(Duration::from_secs(1)).is_ok(), "the read was not reported");

        assert!(restore_clipboard(&saved, owner).unwrap());
        withdraw_paste_text();
        assert_eq!(read_clipboard_text().as_deref(), Some("copied before"));
        let custom_bytes = unsafe {
            open_clipboard(null_mut()).unwrap();
            let bytes = clipboard_bytes(custom);
            CloseClipboard();
            bytes
        };
        assert_eq!(custom_bytes.as_deref().map(|bytes| &bytes[..4]), Some(&[1u8, 2, 3, 4][..]));

        let restored = restore_clipboard(&users_clipboard, owner);
        unsafe { PostMessageW(owner, WM_CLOSE, 0, 0) };
        thread.join().unwrap();
        assert!(restored.unwrap(), "the clipboard of the user was not restored");
    }
}

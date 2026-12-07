//! Getting text into other apps: clipboard, Ctrl+V and Unicode keystrokes.

use crate::*;

/// Type `text` at the cursor of the target window, for live typing. Failures only
/// show in the status line, the dictation goes on.
pub(crate) fn type_live_text(app: &Arc<AppState>, text: &str) {
    if text.is_empty() {
        return;
    }

    let delay_ms = settings_snapshot(app).paste_delay_ms;
    if let Err(err) =
        type_unicode_text(text, hwnd_from_app(app), target_hwnd_from_app(app), delay_ms)
    {
        update_ui(app, |ui| {
            ui.status = format!("Live typing failed: {err}");
        });
    }
}

/// How long a paste waits for the target app to read the text before the saved
/// clipboard content comes back anyway.
const PASTE_READ_TIMEOUT: Duration = Duration::from_secs(2);
/// Some apps read the text in more than one go, so the restore waits a moment after
/// the first read.
const PASTE_READ_GRACE: Duration = Duration::from_millis(100);

/// Paste `text` into the target window with Ctrl+V. The content the clipboard had
/// before comes back afterwards, except formats that are no block of memory (see
/// `save_clipboard`). Neither the text nor the restored content shows up as a new
/// entry in the clipboard history.
pub(crate) fn paste_text_to_target(
    text: &str,
    owner_hwnd: HWND,
    target_hwnd: HWND,
    delay_ms: u64,
) -> Result<()> {
    if text.trim().is_empty() {
        return Ok(());
    }

    let target = if target_hwnd.is_null() {
        unsafe { GetForegroundWindow() }
    } else {
        target_hwnd
    };
    let saved = match save_clipboard(owner_hwnd) {
        Ok(saved) => Some(saved),
        Err(err) => {
            log_error(&format!("The clipboard could not be saved and is not restored after the paste: {err:#}"));
            None
        }
    };

    let pasted = offer_paste_text(text, owner_hwnd, window_process(target)).and_then(|read| {
        unsafe {
            if !target.is_null()
                && target != owner_hwnd
                && IsWindow(target) != 0
                && SetForegroundWindow(target) != 0
            {
                thread::sleep(Duration::from_millis(delay_ms));
            }
            send_ctrl_v()?;
        }
        // The text is rendered only when the target reads it, so the restore must not
        // come earlier. Otherwise the target would paste the saved content.
        match read.recv_timeout(PASTE_READ_TIMEOUT) {
            Ok(()) => thread::sleep(PASTE_READ_GRACE),
            Err(_) => log_info("The target app did not read the pasted text in time. The clipboard is restored anyway."),
        }
        Ok(())
    });

    if let Some(saved) = saved {
        match restore_clipboard(&saved, owner_hwnd) {
            Ok(true) => {}
            Ok(false) => log_info("The clipboard changed during the paste and is not restored."),
            Err(err) => log_error(&format!("Restoring the clipboard after the paste failed: {err:#}")),
        }
    }
    withdraw_paste_text();
    pasted
}

/// Prepend key-up events for any modifier the user is physically holding, so an
/// injected keystroke isn't folded into a Ctrl/Alt/Shift/Win shortcut (e.g. the
/// Ctrl from the Ctrl+Space hotkey turning a typed char, a paste, or Enter into a
/// command). Shared by every injection path.
pub(crate) unsafe fn push_modifier_releases(inputs: &mut Vec<INPUT>) {
    for vk in [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
        if (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 {
            inputs.push(keyboard_input(vk, KEYEVENTF_KEYUP));
        }
    }
}

pub(crate) unsafe fn send_ctrl_v() -> Result<()> {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(8);
    push_modifier_releases(&mut inputs); // clear stray Shift/Alt/Win before our clean Ctrl+V
    inputs.push(keyboard_input(VK_CONTROL, 0));
    inputs.push(keyboard_input('V' as u16, 0));
    inputs.push(keyboard_input('V' as u16, KEYEVENTF_KEYUP));
    inputs.push(keyboard_input(VK_CONTROL, KEYEVENTF_KEYUP));

    let sent = SendInput(
        inputs.len() as u32,
        inputs.as_ptr(),
        std::mem::size_of::<INPUT>() as i32,
    );

    if sent != inputs.len() as u32 {
        return Err(anyhow!("Ctrl+V injection failed"));
    }

    Ok(())
}

pub(crate) fn keyboard_input(vk: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub(crate) fn unicode_input(unit: u16, extra_flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | extra_flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Type text directly as synthesized Unicode keystrokes. Unlike the Ctrl+V path
/// this never touches the clipboard, so live dictation can stream into the cursor
/// without clobbering whatever the user has copied. UTF-16 (incl. surrogate pairs)
/// is sent verbatim.
///
/// Critically, it first releases any modifier the user is physically holding
/// (e.g. the Ctrl from the Ctrl+Space stop hotkey). Otherwise Windows folds the
/// injected characters into Ctrl/Alt+key shortcuts and the focused app fires them
/// (opening tabs, switching apps, etc.).
pub(crate) unsafe fn send_unicode(text: &str) -> Result<()> {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2 + 4);
    push_modifier_releases(&mut inputs);
    for unit in text.encode_utf16() {
        inputs.push(unicode_input(unit, 0));
        inputs.push(unicode_input(unit, KEYEVENTF_KEYUP));
    }
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = SendInput(
        inputs.len() as u32,
        inputs.as_ptr(),
        std::mem::size_of::<INPUT>() as i32,
    );
    if sent != inputs.len() as u32 {
        return Err(anyhow!("unicode injection failed"));
    }
    Ok(())
}

/// Synthesize a single Enter key press (used by Enter-to-stop to submit the text
/// after the full transcript has been typed).
pub(crate) unsafe fn send_enter() -> Result<()> {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(7);
    push_modifier_releases(&mut inputs); // ensure a clean Enter, not Ctrl/Shift+Enter
    inputs.push(keyboard_input(VK_RETURN, 0));
    inputs.push(keyboard_input(VK_RETURN, KEYEVENTF_KEYUP));
    let sent = SendInput(
        inputs.len() as u32,
        inputs.as_ptr(),
        std::mem::size_of::<INPUT>() as i32,
    );
    if sent != inputs.len() as u32 {
        return Err(anyhow!("Enter injection failed"));
    }
    Ok(())
}

/// Live-type a chunk into the remembered target window without using the clipboard.
/// Only steals focus back to the target if our own window is currently foreground
/// (e.g. recording was started from the tray menu); otherwise it types into whatever
/// already has focus, keeping things snappy with no per-chunk focus flicker.
pub(crate) fn type_unicode_text(
    text: &str,
    owner_hwnd: HWND,
    target_hwnd: HWND,
    delay_ms: u64,
) -> Result<()> {
    if text.trim().is_empty() {
        return Ok(());
    }
    unsafe {
        let foreground = GetForegroundWindow();
        // Only grab focus back if our own window currently holds it (e.g. recording
        // was started from the tray). Validate the target still exists first so a
        // stale handle can't redirect keystrokes into the wrong window.
        if (foreground == null_mut() || foreground == owner_hwnd)
            && target_hwnd != null_mut()
            && target_hwnd != owner_hwnd
            && IsWindow(target_hwnd) != 0
            && SetForegroundWindow(target_hwnd) != 0
        {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        send_unicode(text)
    }
}


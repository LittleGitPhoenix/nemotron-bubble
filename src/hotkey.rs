//! Shortcuts: the Enter hotkey while dictating, labels, and capturing the shortcut of
//! a profile. The profile hotkeys themselves are registered in src/profile.rs.

use crate::*;

pub(crate) const ENTER_HOTKEY_ID: i32 = 43;
pub(crate) unsafe fn register_enter_hotkey(hwnd: HWND) {
    if hwnd != null_mut() {
        RegisterHotKey(hwnd, ENTER_HOTKEY_ID, MOD_NOREPEAT, VK_RETURN as u32);
    }
}

pub(crate) unsafe fn unregister_enter_hotkey(hwnd: HWND) {
    if hwnd != null_mut() {
        UnregisterHotKey(hwnd, ENTER_HOTKEY_ID);
    }
}

pub(crate) fn key_is_down(vk: u16) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Localised name of a single key ("Space", "F8", "A", ...).
pub(crate) fn key_name(vk: u32) -> String {
    // Windows names Space in the system language ("LEER" on German systems),
    // which reads oddly next to the English "Ctrl"/"Alt"; name it ourselves.
    if vk == VK_SPACE as u32 {
        return "Space".to_string();
    }
    unsafe {
        let scan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        if scan != 0 {
            let lparam = (scan << 16) as i32;
            let mut buf = [0u16; 64];
            let len = GetKeyNameTextW(lparam, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                return String::from_utf16_lossy(&buf[..len as usize]);
            }
        }
    }
    format!("Key {vk}")
}

/// Human-readable shortcut label like "Ctrl + Shift + Space".
pub(crate) fn hotkey_label(mods: u32, vk: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    if mods & MOD_CONTROL != 0 {
        parts.push("Ctrl".to_string());
    }
    if mods & MOD_ALT != 0 {
        parts.push("Alt".to_string());
    }
    if mods & MOD_SHIFT != 0 {
        parts.push("Shift".to_string());
    }
    if mods & MOD_WIN != 0 {
        parts.push("Win".to_string());
    }
    parts.push(key_name(vk));
    parts.join(" + ")
}

/// The status text while the app waits for a dictation, naming the shortcut of the
/// active profile.
pub(crate) fn ready_status(settings: &AppSettings) -> String {
    match settings.active_shortcut() {
        Some(shortcut) => format!("Ready. Press {} to start.", shortcut.label()),
        None => "Ready. Click the bubble to start.".to_string(),
    }
}

/// The character that Ctrl + Alt (+ Shift) + `vk` types on the current keyboard
/// layout, where Windows treats Ctrl + Alt as AltGr. E.g. "@" for Ctrl + Alt + Q on a
/// German keyboard. None when the combination types nothing.
pub(crate) fn altgr_character(mods: u32, vk: u32) -> Option<String> {
    if mods & (MOD_CONTROL | MOD_ALT) != (MOD_CONTROL | MOD_ALT) || mods & MOD_WIN != 0 {
        return None;
    }
    let mut state = [0u8; 256];
    for key in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        state[key as usize] = 0x80;
    }
    if mods & MOD_SHIFT != 0 {
        state[VK_SHIFT as usize] = 0x80;
    }
    let mut buffer = [0u16; 8];
    // Flag 4 leaves the keyboard state (dead keys) of the thread untouched.
    let length = unsafe {
        let scan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        ToUnicodeEx(vk, scan, state.as_ptr(), buffer.as_mut_ptr(), buffer.len() as i32, 4, GetKeyboardLayout(0))
    };
    let text = String::from_utf16_lossy(&buffer[..length.max(0) as usize]);
    (length > 0 && !text.trim().is_empty() && !text.chars().any(char::is_control)).then_some(text)
}

/// Enter capture mode for the shortcut of the profile at `index`: free all profile
/// shortcuts so the next chord arrives as WM_KEYDOWN, and pull keyboard focus to the
/// application window.
pub(crate) fn start_hotkey_capture(app: &Arc<AppState>, index: usize) {
    app.capture_profile.store(index, Ordering::SeqCst);
    app.capturing_hotkey.store(true, Ordering::SeqCst);
    unregister_profile_hotkeys(app);
    unsafe {
        let window = application_window_hwnd_from_app(app);
        if window != null_mut() {
            SetFocus(window);
        }
    }
    update_ui(app, |ui| {
        ui.status = "Press the keys. Esc cancels, Backspace removes the shortcut.".to_string();
    });
}

pub(crate) fn cancel_hotkey_capture(app: &Arc<AppState>) {
    if !app.capturing_hotkey.swap(false, Ordering::SeqCst) {
        return;
    }
    register_profile_hotkeys(app);
    update_ui(app, |ui| {
        ui.status = "Shortcut unchanged.".to_string();
    });
}

/// Give the captured profile `shortcut` (None removes it). A combination that is
/// taken by another profile or another app keeps the previous shortcut.
pub(crate) fn apply_captured_hotkey(app: &Arc<AppState>, shortcut: Option<Shortcut>) {
    app.capturing_hotkey.store(false, Ordering::SeqCst);
    let index = app.capture_profile.load(Ordering::SeqCst);
    let previous = settings_snapshot(app).profiles.get(index).and_then(|profile| profile.shortcut);
    if !set_profile_shortcut(app, index, shortcut) {
        register_profile_hotkeys(app);
        return;
    }
    let taken = register_profile_hotkeys(app);
    let status = match shortcut {
        None => "Shortcut removed.".to_string(),
        Some(shortcut) if taken.contains(&shortcut.label()) => {
            set_profile_shortcut(app, index, previous);
            register_profile_hotkeys(app);
            format!("{} is taken by another app. Try another.", shortcut.label())
        }
        Some(shortcut) => match altgr_character(shortcut.mods, shortcut.vk) {
            Some(character) => {
                let shift = if shortcut.mods & MOD_SHIFT != 0 { "Shift + " } else { "" };
                // The status line is narrow, and the chip already shows the new shortcut.
                format!("Set. It blocks AltGr + {shift}{}, which types {character}.", key_name(shortcut.vk))
            }
            None => format!("Shortcut set to {}.", shortcut.label()),
        },
    };
    update_ui(app, |ui| ui.status = status);
}

/// Handle a key press while capturing a new shortcut.
pub(crate) fn handle_capture_key(app: &Arc<AppState>, vk: u32) {
    let v = vk as u16;
    if v == VK_CONTROL || v == VK_SHIFT || v == VK_MENU || v == VK_LWIN || v == VK_RWIN {
        // A bare modifier. Keep waiting for the main key.
        return;
    }
    if v == VK_ESCAPE {
        cancel_hotkey_capture(app);
        return;
    }
    let mut mods = 0u32;
    if key_is_down(VK_CONTROL) {
        mods |= MOD_CONTROL;
    }
    if key_is_down(VK_MENU) {
        mods |= MOD_ALT;
    }
    if key_is_down(VK_SHIFT) {
        mods |= MOD_SHIFT;
    }
    if key_is_down(VK_LWIN) || key_is_down(VK_RWIN) {
        mods |= MOD_WIN;
    }
    if v == VK_BACK && mods == 0 {
        apply_captured_hotkey(app, None);
        return;
    }
    // Letters and digits would hijack normal typing without a modifier.
    let needs_mod = (0x30..=0x5A).contains(&vk);
    if mods == 0 && needs_mod {
        update_ui(app, |ui| {
            ui.status = "Add Ctrl, Alt, or Shift to that key.".to_string();
        });
        return; // stay in capture mode
    }
    apply_captured_hotkey(app, Some(Shortcut { mods, vk }));
}

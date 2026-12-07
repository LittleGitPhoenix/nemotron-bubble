//! Window class, message loop and message dispatch.

use crate::*;

pub(crate) const CLASS_NAME: &str = "NemotronBubbleWindow";
pub(crate) const WM_UI_UPDATE: u32 = WM_APP + 1;
/// Open the application window on the Dictation tab to show the model notice (posted by any thread).
pub(crate) const WM_SHOW_MODEL_NOTICE: u32 = WM_APP + 2;

pub(crate) unsafe fn run_window(app: Arc<AppState>) -> Result<()> {
    let hinstance = GetModuleHandleW(null());
    if hinstance == null_mut() {
        return Err(anyhow!("GetModuleHandleW failed"));
    }

    let class_name = wide_null(CLASS_NAME);
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: null_mut(),
        lpszClassName: class_name.as_ptr(),
        ..std::mem::zeroed()
    };

    if RegisterClassW(&wc) == 0 {
        return Err(anyhow!("RegisterClassW failed"));
    }

    let title = wide_null("Nemotron Floating Bubble");
    // No WS_VISIBLE: per-pixel-alpha layered windows are made visible only after the
    // first UpdateLayeredWindow so there is never a blank flash.
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        WIDTH,
        HEIGHT,
        null_mut(),
        null_mut(),
        hinstance,
        null_mut(),
    );

    if hwnd == null_mut() {
        return Err(anyhow!("CreateWindowExW failed"));
    }
    // NOTE: a per-pixel-alpha window driven by UpdateLayeredWindow must NOT also call
    // SetLayeredWindowAttributes, and needs no window region — the alpha gives the shape.

    app.hwnd.store(hwnd as isize, Ordering::SeqCst);
    place_window(hwnd);
    render_bubble(hwnd);
    add_tray_icon(hwnd);
    create_bubble_tooltip(hwnd);
    // A microphone missing at startup was recorded before this window existed.
    sync_indicators(hwnd);

    let application_window_title = wide_null("Nemotron Bubble");
    let application_window_hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        class_name.as_ptr(),
        application_window_title.as_ptr(),
        WS_POPUP,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        null_mut(),
        null_mut(),
        hinstance,
        null_mut(),
    );
    if application_window_hwnd != null_mut() {
        SetLayeredWindowAttributes(application_window_hwnd, 0, 246, LWA_ALPHA);
        app.application_window_hwnd
            .store(application_window_hwnd as isize, Ordering::SeqCst);
        place_application_window(application_window_hwnd, WindowOrigin::Tray); // re-placed whenever shown
        apply_application_window_rounding(application_window_hwnd);
        ShowWindow(application_window_hwnd, SW_HIDE);
    }

    let taken = register_profile_hotkeys(&app);
    if !taken.is_empty() {
        update_ui(&app, |ui| {
            ui.status = format!("{} is taken by another app. Choose another.", taken.join(", "));
        });
    }

    if settings_snapshot(&app).show_floating_bubble {
        ShowWindow(hwnd, SW_SHOWNA);
    } else {
        ShowWindow(hwnd, SW_HIDE);
    }

    // A selected model that is not installed opens the Dictation tab with its notice,
    // whether or not the model would be preloaded.
    if let Some(notice) = selected_model_notice(&settings_snapshot(&app)) {
        show_model_notice(&app, notice);
    }

    // Drive waveform + tray animation from a single UI-thread timer.
    SetTimer(hwnd, ANIM_TIMER_ID, ANIM_INTERVAL_MS, None);
    // Asks regularly whether an automatic update check is due (setting off: nothing happens).
    SetTimer(hwnd, UPDATE_TIMER_ID, UPDATE_TIMER_MS, None);

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    Ok(())
}

pub(crate) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => 0,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if is_application_window(hwnd) {
                paint_application_window(hwnd);
            } else {
                paint(hwnd);
            }
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                id if profile_of_hotkey(id).is_some() => {
                    if let (Some(app), Some(index)) = (APP.get(), profile_of_hotkey(id)) {
                        profile_shortcut_pressed(app, index);
                    }
                }
                ENTER_HOTKEY_ID => {
                    if let Some(app) = APP.get() {
                        if app.recording.load(Ordering::SeqCst) {
                            // Stop, then the engine re-injects Enter once the full
                            // transcript has been typed (so the text submits).
                            app.enter_pending.store(true, Ordering::SeqCst);
                            stop_recording(app);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if is_application_window(hwnd) {
                if let Some(app) = APP.get() {
                    if app.capturing_hotkey.load(Ordering::SeqCst) {
                        handle_capture_key(app, wparam as u32);
                        return 0;
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            if is_application_window(hwnd) && begin_scrollbar_press(hwnd, x, y) {
                return 0;
            }
            if should_start_drag(hwnd, x, y) {
                begin_drag(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            // The message's own coordinates, so a drag also works with posted messages.
            if continue_scrollbar_press(lparam_point(lparam).1) {
                return 0;
            }
            continue_drag();
            if !is_application_window(hwnd) {
                let (x, y) = lparam_point(lparam);
                bubble_mouse_move(hwnd, x, y);
            }
            0
        }
        WM_MOUSELEAVE => {
            if !is_application_window(hwnd) {
                bubble_mouse_leave(hwnd);
            }
            0
        }
        WM_CAPTURECHANGED => {
            cancel_scrollbar_press();
            0
        }
        WM_LBUTTONUP => {
            if end_scrollbar_press() {
                return 0;
            }
            let (x, y) = lparam_point(lparam);
            let was_click = end_drag();
            if was_click {
                if is_application_window(hwnd) {
                    handle_application_window_click(x, y);
                } else {
                    handle_click(x, y);
                }
            }
            0
        }
        // A right-click on the bubble opens its menu. The tray icon sends its clicks as WM_TRAYICON.
        WM_RBUTTONUP => {
            if !is_application_window(hwnd) {
                show_bubble_menu(hwnd);
            }
            0
        }
        WM_TRAYICON => {
            match lparam as u32 {
                WM_LBUTTONUP => toggle_application_window(WindowOrigin::Tray),
                WM_RBUTTONUP => show_tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            handle_command(loword(wparam as usize) as usize);
            0
        }
        // Entries of the owner-drawn popup menus (src/ui/menu.rs).
        WM_MEASUREITEM if measure_menu_item(lparam) => 1,
        WM_DRAWITEM if draw_menu_item(lparam) => 1,
        WM_TIMER => {
            if wparam == ANIM_TIMER_ID {
                on_anim_tick(hwnd);
            } else if wparam == MIC_RETRY_TIMER_ID {
                if let Some(app) = APP.get() {
                    retry_audio_capture(app);
                }
            } else if wparam == UPDATE_TIMER_ID {
                if let Some(app) = APP.get() {
                    update_timer_tick(app);
                }
            } else if wparam == COPY_FLASH_TIMER_ID {
                // the "copied" checkmark has been shown long enough
                KillTimer(hwnd, COPY_FLASH_TIMER_ID);
                if let Some(app) = APP.get() {
                    *app.copied_flash.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                }
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(app) = APP.get() {
                if is_application_window(hwnd) {
                    // high word of wparam: signed wheel delta, 120 per notch
                    let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
                    scroll_active_tab(app, -delta * HISTORY_WHEEL_STEP / 120);
                }
            }
            0
        }
        WM_SHOW_MODEL_NOTICE => {
            if let Some(app) = APP.get() {
                set_settings_tab(app, TAB_MODEL);
                // The notice points at the model list, which is at the top of the tab.
                app.dictation_scroll.store(0, Ordering::SeqCst);
                show_application_window(WindowOrigin::Bubble);
            }
            0
        }
        WM_UI_UPDATE => {
            if is_application_window(hwnd) {
                InvalidateRect(hwnd, null(), 0);
            } else {
                render_bubble(hwnd);
                sync_indicators(hwnd);
            }
            0
        }
        // The text of a paste is offered with delayed rendering (src/clipboard.rs).
        WM_RENDERFORMAT => {
            render_pending_paste(wparam as u32);
            0
        }
        WM_RENDERALLFORMATS => {
            render_all_pending_pastes(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(app) = APP.get() {
                if hwnd == hwnd_from_app(app) {
                    let _ = app.engine_tx.send(EngineCommand::Shutdown);
                    KillTimer(hwnd, ANIM_TIMER_ID);
                    KillTimer(hwnd, MIC_RETRY_TIMER_ID);
                    KillTimer(hwnd, UPDATE_TIMER_ID);
                    unregister_profile_hotkeys(app);
                    remove_tray_icon(hwnd);
                    PostQuitMessage(0);
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub(crate) fn handle_command(command: usize) {
    match command {
        IDM_START_STOP => toggle_recording(),
        IDM_SHOW_HIDE => toggle_window_visibility(),
        IDM_UPDATE => {
            if let Some(app) = APP.get() {
                open_update_panel(app, WindowOrigin::Tray);
            }
        }
        IDM_OPEN_WINDOW => show_application_window(WindowOrigin::Bubble),
        id if (IDM_PROFILE_BASE..IDM_LANG_BASE).contains(&id) => {
            if let Some(app) = APP.get() {
                select_profile(app, id - IDM_PROFILE_BASE);
            }
        }
        id if (IDM_LANG_BASE..IDM_LANG_BASE + LANGUAGES.len()).contains(&id) => {
            if let Some(app) = APP.get() {
                select_language(app, LANGUAGES[id - IDM_LANG_BASE].code);
            }
        }
        id if (IDM_MIC_BASE..IDM_MIC_BASE + IDM_MIC_MAX).contains(&id) => {
            if let Some(app) = APP.get() {
                select_microphone_menu_item(app, id - IDM_MIC_BASE);
            }
        }
        id if (IDM_AUTO_STOP_BASE..IDM_AUTO_STOP_BASE + SILENCE_AUTO_STOP_CHOICES.len()).contains(&id) => {
            if let Some(app) = APP.get() {
                select_silence_auto_stop(app, SILENCE_AUTO_STOP_CHOICES[id - IDM_AUTO_STOP_BASE]);
            }
        }
        id if (IDM_THEME_BASE..IDM_THEME_BASE + ThemeChoice::ALL.len()).contains(&id) => {
            if let Some(app) = APP.get() {
                select_theme(app, ThemeChoice::ALL[id - IDM_THEME_BASE]);
            }
        }
        id if (IDM_BUBBLE_DISPLAY_BASE..IDM_BUBBLE_DISPLAY_BASE + BubbleDisplay::ALL.len()).contains(&id) => {
            if let Some(app) = APP.get() {
                select_bubble_display(app, BubbleDisplay::ALL[id - IDM_BUBBLE_DISPLAY_BASE]);
            }
        }
        id if (IDM_COMPUTE_BASE..IDM_COMPUTE_BASE + ComputeChoice::ALL.len()).contains(&id) => {
            if let Some(app) = APP.get() {
                select_compute(app, ComputeChoice::ALL[id - IDM_COMPUTE_BASE]);
            }
        }
        IDM_QUIT => unsafe {
            let Some(app) = APP.get() else {
                return;
            };
            let hwnd = hwnd_from_app(app);
            if hwnd != null_mut() {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            }
        },
        _ => {}
    }
}


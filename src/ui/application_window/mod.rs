//! The application window: frame (header, tab bar, card, version), placement and the
//! dispatch of painting and clicks to the active tab.

mod dictation_tab;
mod history_tab;
mod model_notice;
mod settings_tab;
mod update_panel;
mod widgets;

pub(crate) use dictation_tab::*;
pub(crate) use history_tab::*;
pub(crate) use model_notice::*;
pub(crate) use settings_tab::*;
pub(crate) use update_panel::*;
pub(crate) use widgets::*;

use std::cell::Cell;

use crate::*;

// Application window: header, a tab bar (History | Dictation | Settings) and one card
// that shows the active tab. The width fits one column of settings rows.
pub(crate) const WINDOW_WIDTH: i32 = 404;
pub(crate) const WINDOW_HEIGHT: i32 = 822;
// Space below the card. It holds the version label at the bottom right and leaves room
// below it for the window border of themes that have one.
pub(crate) const WINDOW_FOOTER_H: i32 = 42;
// The radius of the window's rounded corners.
pub(crate) const WINDOW_CORNER_RADIUS: f32 = 9.0;
pub(crate) const WINDOW_CARD_LEFT: i32 = 20;
pub(crate) const WINDOW_CARD_TOP: i32 = 118;
// Content area inside the card. The right padding is wider than the left one, because it
// also holds the scrollbar (SCROLLBAR_X).
pub(crate) const WINDOW_INNER_LEFT: i32 = 40;
pub(crate) const WINDOW_INNER_RIGHT: i32 = WINDOW_WIDTH - 52;
pub(crate) const TAB_BAR_TOP: i32 = 78;
pub(crate) const TAB_BAR_BOTTOM: i32 = 108;
pub(crate) const TAB_LABELS: [&str; 3] = ["History", "Dictation", "Settings"];
pub(crate) const TAB_HISTORY: usize = 0;
// The Dictation tab. It was the Model tab before it also held the output and recording settings.
pub(crate) const TAB_MODEL: usize = 1;
pub(crate) const TAB_SETTINGS: usize = 2;
// Windows icon-font glyphs (Segoe MDL2 Assets / Segoe Fluent Icons).
pub(crate) const GLYPH_CLOSE: &str = "\u{E8BB}";
pub(crate) const SETTINGS_TOGGLE_STARTUP: usize = 2001;
pub(crate) const SETTINGS_TOGGLE_PRELOAD: usize = 2002;
pub(crate) const SETTINGS_TOGGLE_REFINE: usize = 2003;
pub(crate) const SETTINGS_TOGGLE_ALSO_COPY: usize = 2004;
pub(crate) const SETTINGS_TOGGLE_SOUNDS: usize = 2006;
pub(crate) const SETTINGS_TOGGLE_WAVEFORM: usize = 2007;
pub(crate) const SETTINGS_TOGGLE_BUBBLE_CLICK_WINDOW: usize = 2008;
pub(crate) const SETTINGS_TOGGLE_FLOATING_BUBBLE: usize = 2009;
pub(crate) const SETTINGS_TOGGLE_TRAY_WAVEFORM: usize = 2010;
pub(crate) const SETTINGS_TOGGLE_ENTER_STOPS: usize = 2011;
pub(crate) const SETTINGS_TOGGLE_AUTO_UPDATE: usize = 2012;

/// Show `menu` below a button of the application window and destroy it afterwards.
/// The choice arrives as WM_COMMAND and is handled by handle_command.
pub(crate) unsafe fn show_menu_below(app: &Arc<AppState>, menu: HMENU, button: RectI) {
    let hwnd = application_window_hwnd_from_app(app);
    if hwnd == null_mut() || menu == null_mut() {
        if menu != null_mut() {
            DestroyMenu(menu);
        }
        return;
    }
    let mut point = POINT {
        x: button.left,
        y: button.bottom + 2,
    };
    ClientToScreen(hwnd, &mut point);
    SetForegroundWindow(hwnd);
    track_popup_menu(menu, 0, point.x, point.y, hwnd);
}

pub(crate) struct SettingRow {
    pub(crate) id: usize,
    pub(crate) title: &'static str,
    pub(crate) detail: &'static str,
    pub(crate) enabled: bool,
}

pub(crate) fn setting_rows(settings: &AppSettings) -> Vec<SettingRow> {
    vec![
        SettingRow {
            id: SETTINGS_TOGGLE_STARTUP,
            title: "Start with Windows",
            detail: "Launch automatically after sign-in.",
            enabled: settings.start_with_windows,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_PRELOAD,
            title: "Preload the model",
            detail: "Use RAM so the first dictation starts faster.",
            enabled: settings.preload_model,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_REFINE,
            title: "Refine on stop",
            detail: "Transcribe again on stop. More accurate.",
            enabled: settings.refine_on_stop,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_ALSO_COPY,
            title: "Also copy to clipboard",
            detail: "Copy the whole text once when you stop.",
            enabled: settings.also_copy_to_clipboard,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_SOUNDS,
            title: "Soft sound cues",
            detail: "Short low-volume start and stop chimes.",
            enabled: settings.sounds_enabled,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_WAVEFORM,
            title: "Waveform animation",
            detail: "Show live mic levels while recording.",
            enabled: settings.waveform_enabled,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_BUBBLE_CLICK_WINDOW,
            title: "Bubble click opens window",
            detail: "Off makes a bubble click toggle recording.",
            enabled: settings.bubble_click_opens_window,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_FLOATING_BUBBLE,
            title: "Show floating bubble",
            detail: "Off keeps control in the tray only.",
            enabled: settings.show_floating_bubble,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_TRAY_WAVEFORM,
            title: "Animate the tray icon",
            detail: "Pulse the taskbar tray icon while speaking.",
            enabled: settings.tray_waveform_enabled,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_ENTER_STOPS,
            title: "Enter stops recording",
            detail: "Press Enter to finish and submit the text.",
            enabled: settings.enter_stops_recording,
        },
        SettingRow {
            id: SETTINGS_TOGGLE_AUTO_UPDATE,
            title: "Check for updates automatically",
            detail: "At start and every hour, from GitHub.",
            enabled: settings.check_updates_automatically,
        },
    ]
}

pub(crate) unsafe fn paint_application_window(hwnd: HWND) {
    let Some(app) = APP.get() else {
        return;
    };
    let settings = settings_snapshot(app);

    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc == null_mut() {
        return;
    }
    // The profile whose shortcut chip waits for keys.
    let capturing = app
        .capturing_hotkey
        .load(Ordering::SeqCst)
        .then(|| app.capture_profile.load(Ordering::SeqCst));
    let (status, model_status, model_notice) = {
        let ui = lock_ui(app);
        (ui.status.clone(), ui.model_status.clone(), ui.model_notice)
    };
    if let Some(mut canvas) = Canvas::new(WINDOW_WIDTH, WINDOW_HEIGHT) {
        let tab = app.settings_tab.load(Ordering::SeqCst);
        let items = history_snapshot(app);
        let view = HistoryView {
            items: &items,
            scroll: app.history_scroll.load(Ordering::SeqCst),
            copied: *app.copied_flash.lock().unwrap_or_else(|poisoned| poisoned.into_inner()),
        };
        let settings_view = SettingsTabView {
            scroll: settings_tab_scroll(app),
            microphone_in_use: open_microphone_name(),
        };
        let dictation_scroll = dictation_tab_scroll(app);
        let downloads = downloads_snapshot(app);
        let update = update_view(app);
        let layout = render_application_window(
            &mut canvas,
            &settings,
            &status,
            &model_status,
            &view,
            &settings_view,
            dictation_scroll,
            &downloads,
            model_notice,
            &update,
            capturing,
            tab,
        );
        canvas.blit_to(hdc);
        // Remember what the list looked like, for clicks and wheel scrolling.
        let history = layout.history;
        app.history_content_h.store(history.content_h, Ordering::SeqCst);
        if history.scroll != view.scroll {
            app.history_scroll.store(history.scroll, Ordering::SeqCst);
        }
        *app.history_hits.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = history.hits;
        *app.model_notice_callout.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
            layout.model_notice_callout;
    }
    EndPaint(hwnd, &ps);
}

/// What opened the application window; decides where it appears.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowOrigin {
    /// A click on the floating bubble: open next to the bubble.
    Bubble,
    /// A click on the tray icon: open next to the tray (at the cursor).
    Tray,
}

/// Position the application window next to what opened it, kept inside that
/// monitor's work area: above the anchor when it is in the lower half of the
/// screen (bubble at the bottom, taskbar at the bottom), otherwise below it.
pub(crate) unsafe fn place_application_window(hwnd: HWND, origin: WindowOrigin) {
    const GAP: i32 = 8;
    // Anchor rectangle: the bubble's pill, or a point at the cursor (tray click).
    let anchor = match origin {
        WindowOrigin::Bubble => {
            let bubble = APP.get().map(|app| hwnd_from_app(app)).unwrap_or(null_mut());
            let mut rect: RECT = std::mem::zeroed();
            if bubble != null_mut() && IsWindowVisible(bubble) != 0 && GetWindowRect(bubble, &mut rect) != 0 {
                // Ignore the transparent shadow margin around the pill.
                RECT {
                    left: rect.left + BUBBLE_MARGIN,
                    top: rect.top + BUBBLE_MARGIN,
                    right: rect.right - BUBBLE_MARGIN,
                    bottom: rect.bottom - BUBBLE_MARGIN,
                }
            } else {
                cursor_rect()
            }
        }
        WindowOrigin::Tray => cursor_rect(),
    };
    let center = POINT {
        x: (anchor.left + anchor.right) / 2,
        y: (anchor.top + anchor.bottom) / 2,
    };
    let work = work_area(Some(center));

    let x = (center.x - WINDOW_WIDTH / 2)
        .min(work.right - WINDOW_WIDTH - GAP)
        .max(work.left + GAP);
    let in_lower_half = center.y > (work.top + work.bottom) / 2;
    let y = if in_lower_half {
        anchor.top - WINDOW_HEIGHT - GAP
    } else {
        anchor.bottom + GAP
    }
    .min(work.bottom - WINDOW_HEIGHT - GAP)
    .max(work.top + GAP);

    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        SWP_NOACTIVATE,
    );
}

pub(crate) unsafe fn apply_application_window_rounding(hwnd: HWND) {
    let corner_diameter = (WINDOW_CORNER_RADIUS * 2.0) as i32;
    let region = CreateRoundRectRgn(0, 0, WINDOW_WIDTH + 1, WINDOW_HEIGHT + 1, corner_diameter, corner_diameter);
    if region != null_mut() {
        SetWindowRgn(hwnd, region, 1);
    }
}

/// Open the application window if hidden, close it if already showing.
pub(crate) fn toggle_application_window(origin: WindowOrigin) {
    let Some(app) = APP.get() else {
        return;
    };
    unsafe {
        let hwnd = application_window_hwnd_from_app(app);
        if hwnd == null_mut() {
            return;
        }
        if IsWindowVisible(hwnd) != 0 {
            cancel_hotkey_capture(app);
            ShowWindow(hwnd, SW_HIDE);
        } else {
            show_application_window(origin);
        }
    }
}

/// Open the application window next to `origin`, or bring it to the front if it is already open.
pub(crate) fn show_application_window(origin: WindowOrigin) {
    let Some(app) = APP.get() else {
        return;
    };
    unsafe {
        let hwnd = application_window_hwnd_from_app(app);
        if hwnd == null_mut() {
            return;
        }
        if IsWindowVisible(hwnd) == 0 {
            place_application_window(hwnd, origin);
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
    }
}

pub(crate) fn is_application_window(hwnd: HWND) -> bool {
    APP.get()
        .map(|app| hwnd == application_window_hwnd_from_app(app))
        .unwrap_or(false)
}

/// The close "X" in the top-right corner of the header.
pub(crate) fn close_button_rect() -> RectI {
    RectI {
        left: WINDOW_WIDTH - 54,
        top: 18,
        right: WINDOW_WIDTH - 14,
        bottom: 50,
    }
}

/// One tab of the tab bar (History | Model | Settings), spanning the card width.
pub(crate) fn settings_tab_rect(tab: usize) -> RectI {
    let width = (WINDOW_WIDTH - 2 * WINDOW_CARD_LEFT) / TAB_LABELS.len() as i32;
    let left = WINDOW_CARD_LEFT + tab as i32 * width;
    RectI {
        left,
        top: TAB_BAR_TOP,
        right: left + width,
        bottom: TAB_BAR_BOTTOM,
    }
}

/// The row of a switch on the Settings tab, see `SETTINGS_TAB_TOGGLES`. The Dictation
/// tab places its own, see `dictation_layout`.
pub(crate) fn toggle_rect(id: usize) -> RectI {
    option_row_rect(settings_toggle_row_top(id).unwrap_or_default())
}

/// Switch the application window to `tab`.
pub(crate) fn set_settings_tab(app: &Arc<AppState>, tab: usize) {
    app.settings_tab.store(tab, Ordering::SeqCst);
    unsafe {
        let hwnd = application_window_hwnd_from_app(app);
        if hwnd != null_mut() {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}


/// A press on the scrollbar, held until the button is released. `grab_offset` is the
/// distance from the thumb's top to the press when the thumb was grabbed, and None when
/// the press paged the track instead.
#[derive(Clone, Copy)]
struct ScrollbarPress {
    grab_offset: Option<f32>,
}

thread_local! {
    // Only the UI thread handles mouse messages.
    static SCROLLBAR_PRESS: Cell<Option<ScrollbarPress>> = const { Cell::new(None) };
}

/// The scrollbar of the active tab, or None when the tab does not scroll or an overlay
/// (update panel, model notice) covers the card.
fn active_scrollbar(app: &Arc<AppState>, tab: usize) -> Option<Scrollbar> {
    let update = update_view(app);
    if update.state.panel_open && update.state.available.is_some() {
        return None;
    }
    let bar = match tab {
        TAB_HISTORY => {
            let content_h = app.history_content_h.load(Ordering::SeqCst);
            let max = (content_h - (HISTORY_LIST_BOTTOM - HISTORY_LIST_TOP)).max(0);
            history_scrollbar(content_h, app.history_scroll.load(Ordering::SeqCst).clamp(0, max))
        }
        TAB_MODEL => {
            if lock_ui(app).model_notice.is_some() {
                return None;
            }
            dictation_scrollbar(&settings_snapshot(app), dictation_tab_scroll(app))
        }
        _ => settings_scrollbar(settings_tab_scroll(app)),
    };
    bar.visible().then_some(bar)
}

/// Scroll the active tab by `delta` pixels.
pub(crate) fn scroll_active_tab(app: &Arc<AppState>, delta: i32) {
    match app.settings_tab.load(Ordering::SeqCst) {
        TAB_HISTORY => scroll_history(app, delta),
        TAB_MODEL => scroll_dictation_tab(app, delta),
        _ => scroll_settings_tab(app, delta),
    }
}

/// A button press at `x`, `y` in the application window. A press on the thumb starts
/// dragging it, a press on the track beside it scrolls by one view toward the press.
/// Returns true when the press hit the scrollbar.
pub(crate) fn begin_scrollbar_press(hwnd: HWND, x: i32, y: i32) -> bool {
    let Some(app) = APP.get() else {
        return false;
    };
    let Some(bar) = active_scrollbar(app, app.settings_tab.load(Ordering::SeqCst)) else {
        return false;
    };
    if !bar.track_rect().contains(x, y) {
        return false;
    }
    let (thumb_top, thumb_h) = bar.thumb();
    let y = y as f32;
    let grab_offset = if y < thumb_top {
        scroll_active_tab(app, -bar.view_h);
        None
    } else if y > thumb_top + thumb_h {
        scroll_active_tab(app, bar.view_h);
        None
    } else {
        Some(y - thumb_top)
    };
    // The capture keeps the moves and the release coming while the cursor is outside.
    unsafe {
        SetCapture(hwnd);
    }
    SCROLLBAR_PRESS.with(|press| press.set(Some(ScrollbarPress { grab_offset })));
    true
}

/// A mouse move to window `y` while the button is held. Moves a grabbed thumb along.
/// Returns true while a scrollbar press is held.
pub(crate) fn continue_scrollbar_press(y: i32) -> bool {
    let Some(press) = SCROLLBAR_PRESS.with(Cell::get) else {
        return false;
    };
    let Some(app) = APP.get() else {
        return true;
    };
    if let Some(grab_offset) = press.grab_offset {
        if let Some(bar) = active_scrollbar(app, app.settings_tab.load(Ordering::SeqCst)) {
            let target = bar.scroll_for_thumb_top(y as f32 - grab_offset);
            scroll_active_tab(app, target - bar.scroll);
        }
    }
    true
}

/// The button release. Returns true when it ended a scrollbar press, which is no click.
pub(crate) fn end_scrollbar_press() -> bool {
    let Some(_) = SCROLLBAR_PRESS.with(Cell::take) else {
        return false;
    };
    unsafe {
        ReleaseCapture();
    }
    true
}

/// The window lost the mouse capture (e.g. to a popup), so the press is over.
pub(crate) fn cancel_scrollbar_press() {
    SCROLLBAR_PRESS.with(|press| press.set(None));
}

pub(crate) fn handle_application_window_click(x: i32, y: i32) {
    let Some(app) = APP.get() else {
        return;
    };

    let tab = app.settings_tab.load(Ordering::SeqCst);

    // The update panel covers the card of every tab, so it sees clicks there first.
    if handle_update_panel_click(app, x, y) {
        return;
    }

    // Shortcut chip of a profile: click to begin capture, click again to cancel.
    if tab == TAB_MODEL && handle_profile_shortcut_click(app, x, y) {
        return;
    }
    // Any other click ends an in-progress capture before doing its thing.
    if app.capturing_hotkey.load(Ordering::SeqCst) {
        cancel_hotkey_capture(app);
    }

    if close_button_rect().contains(x, y) {
        unsafe {
            let hwnd = application_window_hwnd_from_app(app);
            if hwnd != null_mut() {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
        return;
    }

    for index in 0..TAB_LABELS.len() {
        if settings_tab_rect(index).contains(x, y) {
            set_settings_tab(app, index);
            return;
        }
    }

    if handle_footer_click(app, x, y) {
        return;
    }

    match tab {
        TAB_HISTORY => handle_history_tab_click(app, x, y),
        TAB_MODEL => {
            if !handle_model_notice_click(app, x, y) {
                handle_dictation_tab_click(app, x, y);
            }
        }
        TAB_SETTINGS => handle_settings_tab_click(app, x, y),
        _ => {}
    }
}

/// What a paint of the application window leaves behind for clicks and scrolling.
pub(crate) struct WindowLayout {
    /// The History list (copy-icon hit areas, content height), empty on the other tabs.
    pub(crate) history: HistoryLayout,
    /// The callout of the model notice, when it was drawn.
    pub(crate) model_notice_callout: Option<RectI>,
}

/// Render the entire application window into a canvas: the frame (header, tab bar,
/// card, version footer) and the content of the active `tab`. `status` is the latest
/// status message, shown under the title. `model_notice` is drawn over the Dictation tab.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn render_application_window(
    canvas: &mut Canvas,
    settings: &AppSettings,
    status: &str,
    model_status: &str,
    history: &HistoryView,
    settings_view: &SettingsTabView,
    dictation_scroll: i32,
    downloads: &[ModelDownloadState],
    model_notice: Option<ModelNotice>,
    update: &UpdateView,
    capturing: Option<usize>,
    tab: usize,
) -> WindowLayout {
    let rows = setting_rows(settings);
    let cw = canvas.w;
    let ch = canvas.h;
    let card_left = WINDOW_CARD_LEFT as f32;
    let card_top = WINDOW_CARD_TOP as f32;
    let card_w = (cw - 2 * WINDOW_CARD_LEFT) as f32;
    let card_h = (ch - WINDOW_CARD_TOP - WINDOW_FOOTER_H) as f32;

    // History list geometry: measure first (needs the DC), then draw.
    let mut list = if tab == TAB_HISTORY {
        measure_history_list(canvas.hdc, history)
    } else {
        HistoryList::default()
    };
    let notice = match model_notice {
        Some(notice) if tab == TAB_MODEL => Some(measure_model_notice(canvas.hdc, notice)),
        _ => None,
    };

    let colors = theme();
    // -------- pass 1: anti-aliased shapes straight into the pixel buffer --------
    {
        let buf = canvas.pixels();
        let (background_top, background_bottom) = colors.window_background;
        let (accent_top, accent_bottom) = colors.accent;
        fill_round_rect(buf, cw, ch, 0.0, 0.0, cw as f32, ch as f32, 0.0, background_top, background_bottom, 1.0);
        fill_round_rect(buf, cw, ch, 28.0, 26.0, 4.0, 32.0, 2.0, accent_top, accent_bottom, 1.0);

        // tab bar: thin baseline, accent underline below the active tab
        let base_y = TAB_BAR_BOTTOM as f32;
        fill_round_rect(buf, cw, ch, card_left, base_y - 1.0, card_w, 1.0, 0.0, colors.line, colors.line, 1.0);
        let active = settings_tab_rect(tab);
        let underline_w = 56.0;
        let underline_x = (active.left + active.right) as f32 / 2.0 - underline_w / 2.0;
        fill_round_rect(buf, cw, ch, underline_x, base_y - 3.0, underline_w, 3.0, 1.5, accent_top, accent_bottom, 1.0);

        // the card of the active tab
        let (card_top_color, card_bottom_color) = colors.card;
        fill_round_rect(buf, cw, ch, card_left, card_top, card_w, card_h, 16.0, card_top_color, card_bottom_color, 1.0);

        match tab {
            TAB_HISTORY => draw_history_shapes(buf, cw, ch, &list),
            TAB_MODEL => draw_dictation_shapes(buf, cw, ch, settings, downloads, dictation_scroll, capturing),
            _ => draw_settings_tab_shapes(buf, cw, ch, settings, &rows, settings_view, update),
        }

        if let Some(pending) = update.pending() {
            let pill = footer_pill_rect(&pending.version.to_string());
            draw_footer_pill_shape(buf, cw, ch, pill, update.state.panel_open);
        }

        // The border a few pixels inside the window edge, with the window background
        // around it. WINDOW_FOOTER_H keeps the version label clear of it.
        if let Some(border) = colors.window_border {
            const INSET: f32 = 6.0;
            const BORDER_WIDTH: f32 = 2.0;
            const CORNER_RADIUS: f32 = 6.0;
            let bounds = (INSET, INSET, cw as f32 - 2.0 * INSET, ch as f32 - 2.0 * INSET);
            stroke_round_rect_inside(buf, cw, ch, bounds, CORNER_RADIUS, BORDER_WIDTH, border);
        }
    }

    // -------- pass 2: ClearType text on top via GDI --------
    let dc = canvas.hdc;
    SetBkMode(dc, TRANSPARENT as i32);

    SelectObject(dc, title_font() as _);
    SetTextColor(dc, colorref(colors.title_text));
    text_left(dc, "Nemotron Bubble", 42, 22, cw - 110, 34);

    // Status line between the title and the tab bar, cut off with "..." when too long.
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(colors.status_text));
    text_left_ellipsis(
        dc,
        status,
        RectI {
            left: 42,
            top: 57,
            right: cw - 34,
            bottom: TAB_BAR_TOP - 2,
        },
    );

    // close: the ChromeClose glyph of the Windows icon font, like a title bar's X
    SelectObject(dc, icon_font() as _);
    SetTextColor(dc, colorref(colors.close_glyph));
    text_center(dc, GLYPH_CLOSE, close_button_rect());

    // tab labels
    SelectObject(dc, ui_font() as _);
    for (index, label) in TAB_LABELS.iter().enumerate() {
        let color = if index == tab { colors.bright_text } else { colors.status_text };
        SetTextColor(dc, colorref(color));
        let rect = settings_tab_rect(index);
        text_center(dc, label, RectI { bottom: rect.bottom - 4, ..rect });
    }

    match tab {
        TAB_HISTORY => draw_history_text(dc, history, &mut list),
        TAB_MODEL => draw_dictation_text(dc, settings, model_status, &rows, downloads, dictation_scroll, capturing),
        _ => draw_settings_tab_text(dc, settings, &rows, settings_view, update),
    }
    // The model notice goes on top of the finished Dictation tab, so its scrim dims
    // the tab's texts too: shapes into the pixels (after GDI is done), then its texts.
    if let Some(notice) = &notice {
        GdiFlush();
        draw_model_notice_shapes(canvas.pixels(), cw, ch, notice);
        draw_model_notice_text(dc, notice);
    }
    // The update panel goes over everything of the card, on any tab.
    if update.state.panel_open && update.state.available.is_some() {
        GdiFlush();
        draw_update_panel_shapes(canvas.pixels(), cw, ch, update);
        draw_update_panel_text(dc, update);
    }

    // version footer, bottom right below the card, with the pill of an available update
    let pending = update.pending().map(|pending| pending.version.to_string());
    draw_footer_text(dc, pending.as_deref());

    WindowLayout {
        history: list.layout,
        model_notice_callout: notice.map(|notice| notice.callout),
    }
}

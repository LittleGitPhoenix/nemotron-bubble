//! The Settings tab in five sections: Microphone, Floating bubble, Feedback (sounds,
//! tray icon), Speech engine (processing, preloading) and App (theme, autostart,
//! updates). Everything about a dictation itself is on the Dictation tab, in the
//! profiles. The tab is taller than the card, so it scrolls.

use crate::*;

// Layout in content coordinates, which equal window coordinates at scroll offset 0.
// Microphone: the heading names the device in use, the device button is below it.
pub(crate) const MICROPHONE_SECTION_TOP: i32 = FIRST_SECTION_TOP;
// Floating bubble: two switches, the position picker, the display button and the
// waveform switch.
pub(crate) const BUBBLE_SECTION_TOP: i32 = MICROPHONE_SECTION_TOP + SECTION_TRACK_H + SECTION_GAP;
const BUBBLE_ROWS_TOP: i32 = BUBBLE_SECTION_TOP + SECTION_HEADING_H;
pub(crate) const BUBBLE_POSITION_ROW_TOP: i32 = BUBBLE_ROWS_TOP + 2 * OPTION_ROW_H;
pub(crate) const BUBBLE_DISPLAY_ROW_TOP: i32 = BUBBLE_POSITION_ROW_TOP + OPTION_ROW_H;
const WAVEFORM_ROW_TOP: i32 = BUBBLE_DISPLAY_ROW_TOP + OPTION_ROW_H;
// Feedback: two switches.
pub(crate) const FEEDBACK_SECTION_TOP: i32 = WAVEFORM_ROW_TOP + OPTION_ROW_H + SECTION_GAP;
const FEEDBACK_ROWS_TOP: i32 = FEEDBACK_SECTION_TOP + SECTION_HEADING_H;
// Speech engine: Processing with its segmented control below the title, then the
// Preload switch.
pub(crate) const ENGINE_SECTION_TOP: i32 = FEEDBACK_ROWS_TOP + 2 * OPTION_ROW_H + SECTION_GAP;
pub(crate) const PROCESSING_ROW_TOP: i32 = ENGINE_SECTION_TOP + SECTION_HEADING_H;
const PRELOAD_ROW_TOP: i32 = PROCESSING_ROW_TOP + SECTION_TRACK_H;
// App: the theme button, two switches and the Updates row with its state and the
// Check now button.
pub(crate) const APP_SECTION_TOP: i32 = PRELOAD_ROW_TOP + OPTION_ROW_H + SECTION_GAP;
pub(crate) const THEME_ROW_TOP: i32 = APP_SECTION_TOP + SECTION_HEADING_H;
const APP_SWITCHES_TOP: i32 = THEME_ROW_TOP + OPTION_ROW_H;
pub(crate) const UPDATES_ROW_TOP: i32 = APP_SWITCHES_TOP + 2 * OPTION_ROW_H;
// The visible part of the tab is the card. The rest is reached by scrolling.
pub(crate) const SETTINGS_VIEW_TOP: i32 = WINDOW_CARD_TOP;
pub(crate) const SETTINGS_VIEW_BOTTOM: i32 = WINDOW_HEIGHT - WINDOW_FOOTER_H;
// The bubble position picker: a small screen with a taskbar strip at the bottom and
// six clickable spots (two rows of three) above it.
const PICKER_WIDTH: i32 = 96;
const PICKER_HEIGHT: i32 = 42;
const PICKER_TASKBAR_HEIGHT: i32 = 6;
const PICKER_COLUMNS: i32 = 3;
// The bubble display and theme buttons fit their widest value ("Waveform",
// "Monokai") plus padding.
const THEME_BUTTON_WIDTH: i32 = 116;
const CHECK_NOW_BUTTON_WIDTH: i32 = 116;
// Bottom of the content: the Updates row plus the card's padding.
pub(crate) const SETTINGS_CONTENT_BOTTOM: i32 = UPDATES_ROW_TOP + 44 + 12;
pub(crate) const SETTINGS_MAX_SCROLL: i32 = if SETTINGS_CONTENT_BOTTOM > SETTINGS_VIEW_BOTTOM {
    SETTINGS_CONTENT_BOTTOM - SETTINGS_VIEW_BOTTOM
} else {
    0
};

/// What the Settings tab shows besides the settings: how far it is scrolled and
/// which input device the open microphone stream records from.
pub(crate) struct SettingsTabView {
    pub(crate) scroll: i32,
    pub(crate) microphone_in_use: Option<String>,
}

/// The current scroll offset of the Settings tab.
pub(crate) fn settings_tab_scroll(app: &Arc<AppState>) -> i32 {
    app.settings_scroll.load(Ordering::SeqCst).clamp(0, SETTINGS_MAX_SCROLL)
}

/// Scroll the Settings tab by `delta` pixels (mouse wheel).
pub(crate) fn scroll_settings_tab(app: &Arc<AppState>, delta: i32) {
    let old = settings_tab_scroll(app);
    let new = (old + delta).clamp(0, SETTINGS_MAX_SCROLL);
    if new != old {
        app.settings_scroll.store(new, Ordering::SeqCst);
        unsafe {
            let hwnd = application_window_hwnd_from_app(app);
            if hwnd != null_mut() {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }
}

/// Content y of a click at window y, or None when the click is outside the card.
fn settings_content_y(app: &Arc<AppState>, y: i32) -> Option<i32> {
    (SETTINGS_VIEW_TOP..SETTINGS_VIEW_BOTTOM)
        .contains(&y)
        .then(|| y + settings_tab_scroll(app))
}

/// Where a content rectangle currently is in the window.
fn settings_on_screen(app: &Arc<AppState>, rect: RectI) -> RectI {
    rect.shifted(-settings_tab_scroll(app))
}

/// Popup menu with the color themes, current one checked.
pub(crate) unsafe fn show_theme_menu(app: &Arc<AppState>) {
    let menu = CreatePopupMenu();
    if menu == null_mut() {
        return;
    }
    let current = settings_snapshot(app).theme;
    for (index, choice) in ThemeChoice::ALL.iter().enumerate() {
        let flags = if *choice == current { MF_STRING | MF_CHECKED } else { MF_STRING };
        append_menu_item(menu, flags, IDM_THEME_BASE + index, choice.label());
    }
    show_menu_below(app, menu, settings_on_screen(app, settings_theme_rect()));
}

/// Popup menu with the bubble display modes, current one checked.
pub(crate) unsafe fn show_bubble_display_menu(app: &Arc<AppState>) {
    let menu = CreatePopupMenu();
    if menu == null_mut() {
        return;
    }
    let current = settings_snapshot(app).bubble_display;
    for (index, display) in BubbleDisplay::ALL.iter().enumerate() {
        let flags = if *display == current { MF_STRING | MF_CHECKED } else { MF_STRING };
        append_menu_item(menu, flags, IDM_BUBBLE_DISPLAY_BASE + index, display.label());
    }
    show_menu_below(app, menu, settings_on_screen(app, settings_bubble_display_rect()));
}

/// Popup menu with "Windows default" and the connected input devices, current
/// one checked. A selected device that is not connected is listed greyed out.
pub(crate) unsafe fn show_microphone_menu(app: &Arc<AppState>) {
    let menu = CreatePopupMenu();
    if menu == null_mut() {
        return;
    }
    let current = settings_snapshot(app).microphone;
    let mut names = input_device_names();
    names.truncate(IDM_MIC_MAX - 1);

    let checked = |selected: bool| if selected { MF_STRING | MF_CHECKED } else { MF_STRING };
    append_menu_item(menu, checked(current.is_empty()), IDM_MIC_BASE, "Windows default");
    append_menu_separator(menu);
    if names.is_empty() {
        append_menu_item(menu, MF_STRING | MF_GRAYED, 0, "No microphone found");
    }
    for (index, name) in names.iter().enumerate() {
        append_menu_item(menu, checked(*name == current), IDM_MIC_BASE + 1 + index, name);
    }
    if !current.is_empty() && !names.contains(&current) {
        let text = format!("{current} (not connected)");
        append_menu_item(menu, MF_STRING | MF_GRAYED | MF_CHECKED, 0, &text);
    }
    MICROPHONE_MENU.with(|menu_names| *menu_names.borrow_mut() = names);
    show_menu_below(app, menu, settings_on_screen(app, settings_microphone_rect()));
}

/// The full-width microphone button (opens the device popup menu).
pub(crate) fn settings_microphone_rect() -> RectI {
    section_track_rect(MICROPHONE_SECTION_TOP)
}

/// The switches of the Settings tab with the content y of their rows, top to bottom.
/// The others are on the Dictation tab.
pub(crate) const SETTINGS_TAB_TOGGLES: [(usize, i32); 8] = [
    (SETTINGS_TOGGLE_FLOATING_BUBBLE, BUBBLE_ROWS_TOP),
    (SETTINGS_TOGGLE_BUBBLE_CLICK_WINDOW, BUBBLE_ROWS_TOP + OPTION_ROW_H),
    (SETTINGS_TOGGLE_WAVEFORM, WAVEFORM_ROW_TOP),
    (SETTINGS_TOGGLE_SOUNDS, FEEDBACK_ROWS_TOP),
    (SETTINGS_TOGGLE_TRAY_WAVEFORM, FEEDBACK_ROWS_TOP + OPTION_ROW_H),
    (SETTINGS_TOGGLE_PRELOAD, PRELOAD_ROW_TOP),
    (SETTINGS_TOGGLE_STARTUP, APP_SWITCHES_TOP),
    (SETTINGS_TOGGLE_AUTO_UPDATE, APP_SWITCHES_TOP + OPTION_ROW_H),
];

/// Content y of the row of the switch `id` when it is on the Settings tab.
pub(crate) fn settings_toggle_row_top(id: usize) -> Option<i32> {
    SETTINGS_TAB_TOGGLES.iter().find(|(toggle, _)| *toggle == id).map(|(_, top)| *top)
}

/// Whether the switch `id` is on the Settings tab (the others are on the Dictation tab).
fn on_settings_tab(id: usize) -> bool {
    settings_toggle_row_top(id).is_some()
}

/// The section headings of the Settings tab: content y, title and detail line.
const SETTINGS_SECTIONS: [(i32, &str, &str); 5] = [
    (MICROPHONE_SECTION_TOP, "Microphone", ""),
    (BUBBLE_SECTION_TOP, "Floating bubble", "The small window on the desktop."),
    (FEEDBACK_SECTION_TOP, "Feedback", "Signals while you dictate."),
    (ENGINE_SECTION_TOP, "Speech engine", "Where the model runs and when it loads."),
    (APP_SECTION_TOP, "App", "Look, startup and updates."),
];

/// The bubble display button (opens the display popup menu), right of its label.
pub(crate) fn settings_bubble_display_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - THEME_BUTTON_WIDTH,
        top: BUBBLE_DISPLAY_ROW_TOP + 6,
        right: WINDOW_INNER_RIGHT,
        bottom: BUBBLE_DISPLAY_ROW_TOP + 38,
    }
}

/// The theme button (opens the theme popup menu), right of its label.
pub(crate) fn settings_theme_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - THEME_BUTTON_WIDTH,
        top: THEME_ROW_TOP + 6,
        right: WINDOW_INNER_RIGHT,
        bottom: THEME_ROW_TOP + 38,
    }
}

/// The Check now button of the Updates row.
pub(crate) fn check_now_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - CHECK_NOW_BUTTON_WIDTH,
        top: UPDATES_ROW_TOP + 6,
        right: WINDOW_INNER_RIGHT,
        bottom: UPDATES_ROW_TOP + 38,
    }
}

/// The state line of the Updates row. With an available version it opens the update panel.
fn updates_detail_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_LEFT,
        top: UPDATES_ROW_TOP + 21,
        right: check_now_rect().left - 10,
        bottom: UPDATES_ROW_TOP + 39,
    }
}

/// The state line of the Updates row and its color.
fn updates_detail(update: &UpdateView) -> (String, Rgb) {
    let colors = theme();
    let grey = colors.detail_text;
    let state = &update.state;
    if state.activity == UpdateActivity::Checking {
        return ("Checking GitHub...".to_string(), grey);
    }
    if let Some(error) = &state.check_error {
        return (format!("Check failed: {error}"), colors.error_text);
    }
    match (&state.available, update.skipped, &state.checked_at) {
        (Some(available), false, _) => (format!("Version {} available.", available.version), colors.info_text),
        (Some(available), true, _) => (format!("Version {} skipped.", available.version), grey),
        (None, _, Some(time)) => (format!("Up to date, checked {time}."), colors.success_text),
        (None, _, None) => ("Not checked yet.".to_string(), grey),
    }
}

/// The small screen of the bubble position picker, right of its label.
pub(crate) fn bubble_position_picker_rect() -> RectI {
    let top = BUBBLE_POSITION_ROW_TOP + 3;
    RectI {
        left: WINDOW_INNER_RIGHT - PICKER_WIDTH,
        top,
        right: WINDOW_INNER_RIGHT,
        bottom: top + PICKER_HEIGHT,
    }
}

/// The clickable cell of one position in the picker. Cells are in BubblePosition::ALL
/// order: the top row left to right, then the bottom row.
pub(crate) fn bubble_position_spot_rect(position: BubblePosition) -> RectI {
    let index = BubblePosition::ALL.iter().position(|p| *p == position).unwrap_or(0) as i32;
    let picker = bubble_position_picker_rect();
    let cell_width = PICKER_WIDTH / PICKER_COLUMNS;
    let cell_height = (PICKER_HEIGHT - PICKER_TASKBAR_HEIGHT) / 2;
    let left = picker.left + (index % PICKER_COLUMNS) * cell_width;
    let top = picker.top + (index / PICKER_COLUMNS) * cell_height;
    RectI {
        left,
        top,
        right: left + cell_width,
        bottom: top + cell_height,
    }
}

/// The picker at `picker` (already shifted to the drawing position): a screen with a
/// taskbar strip and a small pill per position, the selected one in the accent color.
fn draw_bubble_position_picker(buf: &mut [u32], cw: i32, ch: i32, picker: RectI, selected: BubblePosition, dy: i32) {
    let colors = theme();
    let (frame, screen) = (colors.picker_frame, colors.picker_screen);
    let (accent_top, accent_bottom) = colors.accent;
    let (x, y) = (picker.left as f32, picker.top as f32);
    let (w, h) = (PICKER_WIDTH as f32, PICKER_HEIGHT as f32);
    // The frame is the outer shape, the screen surface is inset by its width.
    fill_round_rect(buf, cw, ch, x, y, w, h, 7.0, frame, frame, 1.0);
    fill_round_rect(buf, cw, ch, x + 1.5, y + 1.5, w - 3.0, h - 3.0, 5.5, screen, screen, 1.0);
    let taskbar = PICKER_TASKBAR_HEIGHT as f32;
    fill_round_rect(buf, cw, ch, x + 1.5, y + h - taskbar - 1.5, w - 3.0, taskbar, 2.0, frame, frame, 1.0);
    for position in BubblePosition::ALL {
        let cell = bubble_position_spot_rect(position).shifted(dy);
        let (cx, cy) = ((cell.left + cell.right) as f32 / 2.0, (cell.top + cell.bottom) as f32 / 2.0);
        if position == selected {
            fill_round_rect(buf, cw, ch, cx - 9.0, cy - 4.0, 18.0, 8.0, 4.0, accent_top, accent_bottom, 1.0);
        } else {
            fill_round_rect(buf, cw, ch, cx - 8.0, cy - 3.5, 16.0, 7.0, 3.5, frame, frame, 1.0);
        }
    }
}

/// Background track of the Processing (CPU / GPU / Auto) segmented control.
pub(crate) fn compute_track_rect() -> RectI {
    section_track_rect(PROCESSING_ROW_TOP)
}

/// One segment of the Processing control.
pub(crate) fn compute_rect(choice: ComputeChoice) -> RectI {
    let index = ComputeChoice::ALL.iter().position(|c| *c == choice).unwrap_or(0);
    segment_rect(compute_track_rect(), index, ComputeChoice::ALL.len())
}

pub(crate) fn handle_settings_tab_click(app: &Arc<AppState>, x: i32, y: i32) {
    let Some(y) = settings_content_y(app, y) else {
        return;
    };
    for (id, _) in SETTINGS_TAB_TOGGLES {
        if toggle_rect(id).contains(x, y) {
            toggle_setting(app, id);
            return;
        }
    }
    if let Some(choice) = ComputeChoice::ALL.into_iter().find(|choice| compute_rect(*choice).contains(x, y)) {
        select_compute(app, choice);
        return;
    }
    if check_now_rect().contains(x, y) {
        check_for_app_update(app, true);
    } else if updates_detail_rect().contains(x, y) {
        open_update_panel(app, WindowOrigin::Tray);
    } else if settings_microphone_rect().contains(x, y) {
        unsafe { show_microphone_menu(app) };
    } else if settings_bubble_display_rect().contains(x, y) {
        unsafe { show_bubble_display_menu(app) };
    } else if settings_theme_rect().contains(x, y) {
        unsafe { show_theme_menu(app) };
    } else if let Some(position) = BubblePosition::ALL
        .into_iter()
        .find(|position| bubble_position_spot_rect(*position).contains(x, y))
    {
        select_bubble_position(app, position);
    }
}

/// Pass 1 of the Settings tab: shortcut button, microphone button, toggle switches,
/// bubble position picker, drop-down buttons (all clipped to the card), and the scrollbar.
pub(crate) fn draw_settings_tab_shapes(
    buf: &mut [u32],
    cw: i32,
    ch: i32,
    settings: &AppSettings,
    rows: &[SettingRow],
    view: &SettingsTabView,
    update: &UpdateView,
) {
    let view_h = SETTINGS_VIEW_BOTTOM - SETTINGS_VIEW_TOP;
    let start = (SETTINGS_VIEW_TOP * cw) as usize;
    let end = (SETTINGS_VIEW_BOTTOM * cw) as usize;
    if end > buf.len() {
        return;
    }
    {
        // Drawing into the card's rows only clips everything scrolled out of it.
        let card = &mut buf[start..end];
        let dy = -view.scroll - SETTINGS_VIEW_TOP;
        // A divider in the gap before every section but the first.
        for (top, _, _) in &SETTINGS_SECTIONS[1..] {
            draw_divider(card, cw, view_h, top - SECTION_GAP / 2 + dy);
        }
        draw_segment_track(card, cw, view_h, compute_track_rect().shifted(dy));
        draw_button_bg(card, cw, view_h, compute_rect(settings.compute).shifted(dy), true);
        draw_button_bg(card, cw, view_h, settings_microphone_rect().shifted(dy), false);
        for row in rows.iter().filter(|row| on_settings_tab(row.id)) {
            draw_toggle(card, cw, view_h, toggle_rect(row.id).shifted(dy), row.enabled);
        }
        let picker = bubble_position_picker_rect().shifted(dy);
        draw_bubble_position_picker(card, cw, view_h, picker, settings.bubble_position, dy);
        draw_button_bg(card, cw, view_h, settings_bubble_display_rect().shifted(dy), false);
        draw_button_bg(card, cw, view_h, settings_theme_rect().shifted(dy), false);
        // Check now: the accent while the check runs.
        draw_button_bg(card, cw, view_h, check_now_rect().shifted(dy), update.state.activity == UpdateActivity::Checking);
    }
    draw_scrollbar(buf, cw, ch, &settings_scrollbar(view.scroll));
}

/// The scrollbar of the Settings tab, inset by 12 px at both ends of the card.
pub(crate) fn settings_scrollbar(scroll: i32) -> Scrollbar {
    let view_h = SETTINGS_VIEW_BOTTOM - SETTINGS_VIEW_TOP;
    Scrollbar {
        track_top: SETTINGS_VIEW_TOP + 12,
        track_h: view_h - 24,
        view_h,
        content_h: SETTINGS_CONTENT_BOTTOM - SETTINGS_VIEW_TOP,
        scroll,
    }
}

/// Pass 2 of the Settings tab: section headings, microphone, processing, toggle texts
/// and the rows with a control on the right, clipped to the card.
pub(crate) unsafe fn draw_settings_tab_text(
    dc: HDC,
    settings: &AppSettings,
    rows: &[SettingRow],
    view: &SettingsTabView,
    update: &UpdateView,
) {
    let dy = -view.scroll;
    IntersectClipRect(dc, WINDOW_CARD_LEFT, SETTINGS_VIEW_TOP, WINDOW_WIDTH - WINDOW_CARD_LEFT, SETTINGS_VIEW_BOTTOM);

    let colors = theme();
    // The Microphone section names the device in use, see below.
    for (top, title, detail) in &SETTINGS_SECTIONS[1..] {
        section_heading(dc, top + dy, title, detail);
    }

    // Microphone: heading with the device in use, then the device button.
    let in_use = match &view.microphone_in_use {
        Some(name) => format!("In use: {name}."),
        None => "No microphone is open.".to_string(),
    };
    section_heading(dc, MICROPHONE_SECTION_TOP + dy, "Microphone", &in_use);
    let button = settings_microphone_rect().shifted(dy);
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.bright_text));
    text_left_ellipsis(
        dc,
        microphone_label(&settings.microphone),
        RectI {
            left: button.left + 14,
            right: button.right - 34,
            ..button
        },
    );
    text_center(
        dc,
        "\u{25BE}",
        RectI {
            left: button.right - 34,
            right: button.right - 10,
            ..button
        },
    );

    // Processing: title and detail, then one segment per choice.
    plain_heading(
        dc,
        PROCESSING_ROW_TOP + 1 + dy,
        "Processing",
        "Auto tries the GPU, then the CPU.",
    );
    SelectObject(dc, ui_font() as _);
    for choice in ComputeChoice::ALL {
        // The selected segment is a primary button.
        let color = if choice == settings.compute { colors.button_primary_text } else { colors.soft_text };
        SetTextColor(dc, colorref(color));
        text_center(dc, choice.label(), compute_rect(choice).shifted(dy));
    }

    for row in rows.iter().filter(|row| on_settings_tab(row.id)) {
        draw_toggle_text(dc, row, toggle_rect(row.id).shifted(dy));
    }

    // bubble position: the detail names the position, the picker is drawn in pass 1
    let position = format!("{}.", settings.bubble_position.label());
    row_label(dc, BUBBLE_POSITION_ROW_TOP + dy, "Bubble position", &position);

    // bubble display: label + detail on the left, popup button on the right
    row_label(dc, BUBBLE_DISPLAY_ROW_TOP + dy, "Bubble display", "Ticker also shows the words.");
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.bright_text));
    text_center(
        dc,
        &format!("{}  \u{25BE}", settings.bubble_display.label()),
        settings_bubble_display_rect().shifted(dy),
    );

    // theme: label + detail on the left, popup button on the right
    row_label(dc, THEME_ROW_TOP + dy, "Theme", "Colors of the bubble and windows.");
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.bright_text));
    text_center(dc, &format!("{}  \u{25BE}", settings.theme.label()), settings_theme_rect().shifted(dy));

    // Updates: the state line (a link to the panel while a version is available) and Check now
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.heading_text));
    text_left(dc, "Updates", 40, UPDATES_ROW_TOP + 1 + dy, 200, 20);
    let (detail, color) = updates_detail(update);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(color));
    text_left_ellipsis(dc, &detail, updates_detail_rect().shifted(dy));
    SelectObject(dc, ui_font() as _);
    // The button is a primary one while the check runs.
    let checking = update.state.activity == UpdateActivity::Checking;
    SetTextColor(dc, colorref(colors.button_colors(checking).1));
    let label = if checking { "Checking..." } else { "Check now" };
    text_center(dc, label, check_now_rect().shifted(dy));

    SelectClipRgn(dc, null_mut());
}

/// Title and detail line of a row at `row_top` whose control sits on the right.
unsafe fn row_label(dc: HDC, row_top: i32, title: &str, detail: &str) {
    row_label_colored(dc, row_top, title, detail, theme().detail_text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_rows_follow_each_other_without_gaps_or_overlaps() {
        // (top, height) of every heading and row. A section starts one gap below the
        // end of the previous one.
        // The Microphone section has its device button below the heading.
        let mut blocks: Vec<(i32, i32)> = SETTINGS_SECTIONS
            .iter()
            .map(|(top, _, _)| (*top, if *top == MICROPHONE_SECTION_TOP { SECTION_TRACK_H } else { SECTION_HEADING_H }))
            .collect();
        blocks.extend(SETTINGS_TAB_TOGGLES.iter().map(|(_, top)| (*top, OPTION_ROW_H)));
        blocks.extend([BUBBLE_POSITION_ROW_TOP, BUBBLE_DISPLAY_ROW_TOP, THEME_ROW_TOP, UPDATES_ROW_TOP].map(|top| (top, OPTION_ROW_H)));
        blocks.push((PROCESSING_ROW_TOP, SECTION_TRACK_H));
        blocks.sort();

        assert_eq!(blocks[0].0, FIRST_SECTION_TOP);
        for pair in blocks.windows(2) {
            let ((top, height), (next, _)) = (pair[0], pair[1]);
            let gap = if SETTINGS_SECTIONS.iter().any(|(section, _, _)| *section == next) { SECTION_GAP } else { 0 };
            assert_eq!(top + height + gap, next, "The block at {next} does not follow the one at {top}.");
        }
        let (last_top, last_height) = blocks[blocks.len() - 1];
        assert_eq!(last_top, UPDATES_ROW_TOP, "The Updates row comes last.");
        assert!(SETTINGS_CONTENT_BOTTOM >= last_top + last_height);
    }
}

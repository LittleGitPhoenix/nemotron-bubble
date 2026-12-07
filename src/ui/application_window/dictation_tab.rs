//! The Dictation tab: the profiles, the speech model list with downloads, the
//! options of the selected model, where the text goes and how a dictation ends.
//! Everything below the profiles belongs to the active profile. The tab is taller
//! than the card, so it scrolls. Options the selected model does not have are left
//! out, so the rows below them move up.

use crate::*;

// Layout in content coordinates, which equal window coordinates at scroll offset 0.
// Profiles: one row per profile below the heading, the + to add one in the heading line.
const PROFILES_SECTION_TOP: i32 = FIRST_SECTION_TOP;
const PROFILE_ROWS_TOP: i32 = PROFILES_SECTION_TOP + SECTION_HEADING_H;
pub(crate) const PROFILE_ROW_H: i32 = 54;
// The + that adds a profile: length and thickness of its bars in pixels.
const PLUS_SIZE: f32 = 15.0;
const PLUS_THICKNESS: f32 = 3.0;
// The shortcut chip of a profile row: its label plus padding, at least this wide.
const SHORTCUT_CHIP_MIN_WIDTH: i32 = 72;
/// The speech model section as the model notice sees it: the notice is drawn in
/// window coordinates and scrolls the tab so that the section is here. The model
/// rectangles below (`model_rect`, `download_button_rect`, ...) are in these
/// coordinates, the tab adds `DictationLayout::models_shift`.
pub(crate) const MODEL_SECTION_TOP: i32 = 230;
/// The model list: one row per ModelChoice::ALL entry below the section heading.
pub(crate) const MODEL_ROWS_TOP: i32 = MODEL_SECTION_TOP + 48;
pub(crate) const MODEL_ROW_H: i32 = 78;
const MODEL_ROWS_BOTTOM: i32 = MODEL_ROWS_TOP + ModelChoice::ALL.len() as i32 * MODEL_ROW_H;
const LANGUAGE_BUTTON_WIDTH: i32 = 140;
// The auto-stop button fits its widest value ("5 min") plus padding.
const AUTO_STOP_BUTTON_WIDTH: i32 = 88;
// The visible part of the tab is the card. The rest is reached by scrolling.
const DICTATION_VIEW_TOP: i32 = WINDOW_CARD_TOP;
const DICTATION_VIEW_BOTTOM: i32 = WINDOW_HEIGHT - WINDOW_FOOTER_H;

/// Where the rows below the profiles are for `settings`. Rows the selected model
/// does not have are None.
pub(crate) struct DictationLayout {
    pub(crate) profile_count: usize,
    /// How far the speech model section is below `MODEL_SECTION_TOP`.
    pub(crate) models_shift: i32,
    pub(crate) options_top: i32,
    /// Whether the Options section is there. Otherwise Output takes its place.
    pub(crate) options_shown: bool,
    pub(crate) language_row: Option<i32>,
    pub(crate) refine_row: Option<i32>,
    pub(crate) output_top: i32,
    pub(crate) also_copy_row: Option<i32>,
    pub(crate) recording_top: i32,
    pub(crate) enter_stops_row: i32,
    pub(crate) auto_stop_row: i32,
    pub(crate) content_bottom: i32,
}

pub(crate) fn dictation_layout(settings: &AppSettings) -> DictationLayout {
    let traits = selected_model_traits(settings);
    let profile_count = settings.profiles.len().max(1);
    let models_top = PROFILE_ROWS_TOP + profile_count as i32 * PROFILE_ROW_H + SECTION_GAP;
    let models_shift = models_top - MODEL_SECTION_TOP;
    let options_top = MODEL_ROWS_BOTTOM + models_shift + SECTION_GAP;
    let mut y = options_top + SECTION_HEADING_H;
    let mut row = |shown: bool| {
        shown.then(|| {
            let top = y;
            y += OPTION_ROW_H;
            top
        })
    };
    let language_row = row(language_selectable(settings));
    let refine_row = row(traits.is_some_and(ModelTraits::can_refine));
    // A model without options (Nemotron English) has no Options section.
    let options_shown = language_row.is_some() || refine_row.is_some();

    let output_top = if options_shown { y + SECTION_GAP } else { options_top };
    y = output_top + SECTION_TRACK_H;
    let live = effective_output(settings, refines_on_stop(settings)) == OutputMode::Live;
    let also_copy_row = live.then(|| {
        let top = y;
        y += OPTION_ROW_H;
        top
    });

    let recording_top = y + SECTION_GAP;
    let enter_stops_row = recording_top + SECTION_HEADING_H;
    let auto_stop_row = enter_stops_row + OPTION_ROW_H;
    DictationLayout {
        profile_count,
        models_shift,
        options_top,
        options_shown,
        language_row,
        refine_row,
        output_top,
        also_copy_row,
        recording_top,
        enter_stops_row,
        auto_stop_row,
        content_bottom: auto_stop_row + OPTION_ROW_H + 12,
    }
}

/// How far the tab can scroll for `settings`.
fn dictation_max_scroll(settings: &AppSettings) -> i32 {
    (dictation_layout(settings).content_bottom - DICTATION_VIEW_BOTTOM).max(0)
}

/// The current scroll offset of the Dictation tab. A shown model notice keeps the
/// speech model section at `MODEL_SECTION_TOP`, because the notice points at it.
pub(crate) fn dictation_tab_scroll(app: &Arc<AppState>) -> i32 {
    let settings = settings_snapshot(app);
    if lock_ui(app).model_notice.is_some() {
        return dictation_layout(&settings).models_shift;
    }
    let max = dictation_max_scroll(&settings);
    app.dictation_scroll.load(Ordering::SeqCst).clamp(0, max)
}

/// Scroll the Dictation tab by `delta` pixels (mouse wheel).
pub(crate) fn scroll_dictation_tab(app: &Arc<AppState>, delta: i32) {
    if lock_ui(app).model_notice.is_some() {
        return;
    }
    let old = dictation_tab_scroll(app);
    let new = (old + delta).clamp(0, dictation_max_scroll(&settings_snapshot(app)));
    if new != old {
        app.dictation_scroll.store(new, Ordering::SeqCst);
        unsafe {
            let hwnd = application_window_hwnd_from_app(app);
            if hwnd != null_mut() {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }
}

/// Content y of a click at window y, or None when the click is outside the card.
fn dictation_content_y(app: &Arc<AppState>, y: i32) -> Option<i32> {
    (DICTATION_VIEW_TOP..DICTATION_VIEW_BOTTOM)
        .contains(&y)
        .then(|| y + dictation_tab_scroll(app))
}

/// Where a content rectangle currently is in the window.
fn dictation_on_screen(app: &Arc<AppState>, rect: RectI) -> RectI {
    rect.shifted(-dictation_tab_scroll(app))
}

/// A switch or drop-down row at `top`, as wide as the toggle rows of the Settings tab.
pub(crate) fn option_row_rect(top: i32) -> RectI {
    RectI {
        left: 32,
        top,
        right: WINDOW_INNER_RIGHT + 4,
        bottom: top + 44,
    }
}

/// A drop-down button of `width` at the right of the row at `row_top`.
pub(crate) fn row_button_rect(row_top: i32, width: i32) -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - width,
        top: row_top + 6,
        right: WINDOW_INNER_RIGHT,
        bottom: row_top + 38,
    }
}

/// The Language button of the layout, when the selected model takes a language.
fn language_rect(layout: &DictationLayout) -> Option<RectI> {
    layout.language_row.map(|top| row_button_rect(top, LANGUAGE_BUTTON_WIDTH))
}

fn auto_stop_rect(layout: &DictationLayout) -> RectI {
    row_button_rect(layout.auto_stop_row, AUTO_STOP_BUTTON_WIDTH)
}

fn profile_row_top(index: usize) -> i32 {
    PROFILE_ROWS_TOP + index as i32 * PROFILE_ROW_H
}

/// The clickable row of the profile at `index`. The active one is highlighted.
pub(crate) fn profile_rect(index: usize) -> RectI {
    let top = profile_row_top(index);
    RectI {
        left: WINDOW_INNER_LEFT - 8,
        top: top + 2,
        right: WINDOW_INNER_RIGHT + 1,
        bottom: top + PROFILE_ROW_H - 2,
    }
}

/// The ✕ that removes the profile at `index`, on the name line. Only shown while
/// there is more than one profile.
pub(crate) fn profile_delete_rect(index: usize) -> RectI {
    let top = profile_row_top(index);
    RectI {
        left: WINDOW_INNER_RIGHT - 29,
        top: top + 5,
        right: WINDOW_INNER_RIGHT - 5,
        bottom: top + 27,
    }
}

/// What the shortcut chip of a profile says: its shortcut, "Shortcut" without one,
/// or "Press keys..." while it is captured.
pub(crate) fn shortcut_chip_label(shortcut: Option<Shortcut>, capturing: bool) -> String {
    match (capturing, shortcut) {
        (true, _) => "Press keys...".to_string(),
        (false, Some(shortcut)) => shortcut.short_label(),
        (false, None) => "Shortcut".to_string(),
    }
}

/// The shortcut chip of the profile at `index` with `label`, on the summary line.
pub(crate) fn profile_shortcut_rect(index: usize, label: &str) -> RectI {
    let top = profile_row_top(index);
    let width = (unsafe { text_width_in(small_font(), label) } + 22).max(SHORTCUT_CHIP_MIN_WIDTH);
    RectI {
        left: WINDOW_INNER_RIGHT - 5 - width,
        top: top + 28,
        right: WINDOW_INNER_RIGHT - 5,
        bottom: top + 49,
    }
}

/// The + at the right of the Profiles heading, in the column of the ✕ of the rows.
pub(crate) fn new_profile_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - 29,
        top: PROFILES_SECTION_TOP - 1,
        right: WINDOW_INNER_RIGHT - 5,
        bottom: PROFILES_SECTION_TOP + 21,
    }
}

/// The tag in front of a profile's name, `width` wide (see `tag_width`).
fn profile_tag_rect(index: usize, width: i32) -> RectI {
    let top = profile_row_top(index) + 9;
    RectI {
        left: WINDOW_INNER_LEFT + 22,
        top,
        right: WINDOW_INNER_LEFT + 22 + width,
        bottom: top + 15,
    }
}

/// Width of a tag chip with `tag` in it.
pub(crate) fn tag_width(tag: &str) -> i32 {
    unsafe { text_width_in(badge_font(), tag) + 10 }
}

/// A tag chip at `rect`: a small rounded rectangle in the tag color.
pub(crate) fn draw_tag_shape(buf: &mut [u32], cw: i32, ch: i32, rect: RectI) {
    let fill = theme().tag_fill;
    let (x, y) = (rect.left as f32, rect.top as f32);
    let (w, h) = ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
    fill_round_rect(buf, cw, ch, x, y, w, h, 4.0, fill, fill, 1.0);
}

/// The label of a tag chip at `rect`.
pub(crate) unsafe fn draw_tag_text(dc: HDC, tag: &str, rect: RectI) {
    SelectObject(dc, badge_font() as _);
    SetTextColor(dc, colorref(theme().tag_text));
    text_center(dc, tag, rect);
}

/// Popup menu under the Language button of the Dictation tab.
pub(crate) unsafe fn show_language_menu(app: &Arc<AppState>) {
    let settings = settings_snapshot(app);
    let Some(button) = language_rect(&dictation_layout(&settings)) else {
        return;
    };
    let menu = build_language_menu(&settings, app.recording.load(Ordering::SeqCst));
    show_menu_below(app, menu, dictation_on_screen(app, button));
}

/// The Language menu of the Dictation tab with the languages of the selected model,
/// the current one checked. A saved language the model does not offer leaves
/// Auto-detect checked, the one the model uses. Everything is greyed out while
/// dictating or with an English model selected.
pub(crate) unsafe fn build_language_menu(settings: &AppSettings, recording: bool) -> HMENU {
    let menu = CreatePopupMenu();
    if menu == null_mut() {
        return menu;
    }
    let family = selected_model_traits(settings).map_or(ModelFamily::Nemotron, |traits| traits.family);
    let current = model_language(family, &settings.language);
    let enabled = !recording && language_selectable(settings);
    for (index, language) in LANGUAGES.iter().enumerate() {
        if !language.offered_by(family) {
            continue;
        }
        let mut flags = MF_STRING;
        if language.code == current {
            flags |= MF_CHECKED;
        }
        if !enabled {
            flags |= MF_GRAYED;
        }
        append_menu_item(menu, flags, IDM_LANG_BASE + index, language.label);
        if index == 0 {
            append_menu_separator(menu);
        }
    }
    menu
}

/// Popup menu with the auto-stop durations, current one checked.
pub(crate) unsafe fn show_auto_stop_menu(app: &Arc<AppState>) {
    let menu = CreatePopupMenu();
    if menu == null_mut() {
        return;
    }
    let settings = settings_snapshot(app);
    for (index, seconds) in SILENCE_AUTO_STOP_CHOICES.iter().enumerate() {
        let mut flags = MF_STRING;
        if *seconds == settings.silence_auto_stop_secs {
            flags |= MF_CHECKED;
        }
        append_menu_item(menu, flags, IDM_AUTO_STOP_BASE + index, &silence_auto_stop_label(*seconds));
        if index == 0 {
            // Between Off and the durations.
            append_menu_separator(menu);
        }
    }
    let button = auto_stop_rect(&dictation_layout(&settings));
    show_menu_below(app, menu, dictation_on_screen(app, button));
}

/// One segment of the Output control.
fn output_rect(layout: &DictationLayout, output: OutputMode) -> RectI {
    let index = OutputMode::ALL.iter().position(|mode| *mode == output).unwrap_or(0);
    segment_rect(section_track_rect(layout.output_top), index, OutputMode::ALL.len())
}

/// Top of the model list row of `choice`, see `MODEL_SECTION_TOP`.
fn model_row_top(choice: ModelChoice) -> i32 {
    let index = ModelChoice::ALL.iter().position(|c| *c == choice).unwrap_or(0);
    MODEL_ROWS_TOP + index as i32 * MODEL_ROW_H
}

/// The clickable row of `choice` in the model list, see `MODEL_SECTION_TOP`. The
/// selected one is highlighted. It ends before the scrollbar, which sits 12 px right
/// of the content.
pub(crate) fn model_rect(choice: ModelChoice) -> RectI {
    let top = model_row_top(choice);
    RectI {
        left: WINDOW_INNER_LEFT - 8,
        top: top + 2,
        right: WINDOW_INNER_RIGHT + 1,
        bottom: top + MODEL_ROW_H - 2,
    }
}

/// The whole model list, e.g. for the model notice to point at.
pub(crate) fn model_list_rect() -> RectI {
    RectI {
        top: model_rect(ModelChoice::ALL[0]).top,
        bottom: model_rect(ModelChoice::ALL[ModelChoice::ALL.len() - 1]).bottom,
        ..model_rect(ModelChoice::ALL[0])
    }
}

/// The "Check for updates" button at the right of the Speech model heading.
pub(crate) fn check_updates_rect() -> RectI {
    RectI {
        left: WINDOW_INNER_RIGHT - 150,
        top: MODEL_SECTION_TOP + 4,
        right: WINDOW_INNER_RIGHT,
        bottom: MODEL_SECTION_TOP + 36,
    }
}

/// The action button (Download, Update, Resume, Retry, Cancel) in the model list row
/// of the downloadable model `index` (in DOWNLOADABLE_MODELS order). It sits next to
/// the two short lower lines, so the names above it get the full width.
pub(crate) fn download_button_rect(index: usize) -> RectI {
    let top = model_row_top(DOWNLOADABLE_MODELS[index]);
    RectI {
        left: WINDOW_INNER_RIGHT - 48,
        top: top + 38,
        right: WINDOW_INNER_RIGHT - 8,
        bottom: top + 70,
    }
}

/// The icon (Segoe MDL2 Assets) of a model row's action. The line below the model
/// names the state, so the button needs no text and leaves the names their width.
fn download_glyph(action: &str) -> &'static str {
    match action {
        "Download" => "\u{E896}", // Download
        "Update" => "\u{E895}",   // Sync
        "Resume" => "\u{E768}",   // Play
        "Retry" => "\u{E72C}",    // Refresh
        _ => "\u{E711}",          // Cancel
    }
}

/// Right end of the text in a model row: the row's, or before the action button.
const MODEL_TEXT_RIGHT: i32 = WINDOW_INNER_RIGHT - 8;

/// The thin progress bar at the bottom of a model row. With an action button (Cancel
/// while downloading) it ends before the button.
fn download_progress_rect(index: usize, with_button: bool) -> RectI {
    let top = model_row_top(DOWNLOADABLE_MODELS[index]) + MODEL_ROW_H - 9;
    RectI {
        left: WINDOW_INNER_LEFT + 22,
        top,
        right: if with_button { download_button_rect(index).left - 8 } else { MODEL_TEXT_RIGHT },
        bottom: top + 3,
    }
}

/// What a model row shows in its third line: the detail and its color, the action
/// button (if any) and the progress (0..1) of a running download or verification.
struct DownloadRowView {
    detail: String,
    color: Rgb,
    button: Option<&'static str>,
    progress: Option<f32>,
}

impl DownloadRowView {
    /// Every action is a primary button except Cancel.
    fn primary(&self) -> bool {
        self.button.is_some_and(|label| label != "Cancel")
    }
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
}

fn download_row_view(state: &ModelDownloadState) -> DownloadRowView {
    let colors = theme();
    let grey = colors.detail_text;
    let row = |detail: String, color: Rgb, button: Option<&'static str>, progress: Option<f32>| DownloadRowView {
        detail,
        color,
        button,
        progress,
    };
    let remote_size = state.remote.as_ref().map(|remote| remote.total_size());
    match &state.activity {
        DownloadActivity::Checking => row("Checking for updates...".to_string(), grey, None, None),
        DownloadActivity::Verifying { percent } => row(
            format!("Verifying the files... {percent} %"),
            grey,
            None,
            Some(*percent as f32 / 100.0),
        ),
        DownloadActivity::Downloading { done, total } if *total > 0 => row(
            format!("Downloading {} % of {}", done * 100 / total, gigabytes(*total)),
            grey,
            Some("Cancel"),
            Some(*done as f32 / *total as f32),
        ),
        DownloadActivity::Downloading { .. } => {
            row("Starting the download...".to_string(), grey, Some("Cancel"), None)
        }
        DownloadActivity::Cancelling => row("Cancelling...".to_string(), grey, None, None),
        DownloadActivity::Installing => row("Installing...".to_string(), grey, None, None),
        DownloadActivity::Idle => {
            if let Some(error) = &state.error {
                // A failed download can be retried. A failed check is repeated with its own button.
                let retry = state.installed_dir.is_none() || state.up_to_date == Some(false);
                return row(format!("Failed: {error}"), colors.error_text, retry.then_some("Retry"), None);
            }
            if state.installed_dir.is_none() {
                return if state.partial_bytes > 0 {
                    row(
                        format!("Partly downloaded ({})", gigabytes(state.partial_bytes)),
                        grey,
                        Some("Resume"),
                        None,
                    )
                } else {
                    let size = remote_size.map(|size| format!(", {}", gigabytes(size))).unwrap_or_default();
                    row(format!("Not downloaded{size}"), grey, Some("Download"), None)
                };
            }
            match (state.up_to_date, &state.remote) {
                (Some(false), Some(remote)) => row(
                    format!("Update available: {}", remote.date),
                    colors.info_text,
                    Some("Update"),
                    None,
                ),
                (Some(true), _) => row(
                    format!("Version {}, up to date", state.local_date.as_deref().unwrap_or("unknown")),
                    colors.success_text,
                    None,
                    None,
                ),
                _ => match &state.local_date {
                    Some(date) => row(
                        format!("Version {date}, {}", gigabytes(state.installed_bytes)),
                        grey,
                        None,
                        None,
                    ),
                    None => row(
                        format!("Downloaded, {}. Version unknown.", gigabytes(state.installed_bytes)),
                        grey,
                        None,
                        None,
                    ),
                },
            }
        }
    }
}

/// The third line of the Predefined row: what the folder holds.
fn predefined_detail(settings: &AppSettings) -> (String, Rgb) {
    let colors = theme();
    if !model_choice_available(settings, ModelChoice::Predefined) {
        return ("Not set.".to_string(), colors.disabled_text);
    }
    match predefined_model_traits(&settings.model_dir) {
        Some(traits) => (format!("Contains {}.", traits.label()), colors.detail_text),
        None => ("No usable model in the folder.".to_string(), colors.error_text),
    }
}

pub(crate) fn handle_dictation_tab_click(app: &Arc<AppState>, x: i32, y: i32) {
    let Some(y) = dictation_content_y(app, y) else {
        return;
    };
    let settings = settings_snapshot(app);
    let layout = dictation_layout(&settings);

    if handle_profiles_click(app, &layout, x, y) {
        return;
    }
    // The model rectangles are in the coordinates of the model notice.
    let model_y = y - layout.models_shift;
    // The download buttons lie inside the model rows, so they come first.
    if handle_downloads_click(app, x, model_y) {
        return;
    }
    for choice in ModelChoice::ALL {
        if model_rect(choice).contains(x, model_y) {
            select_model(app, choice);
            return;
        }
    }
    if language_rect(&layout).is_some_and(|rect| rect.contains(x, y)) {
        unsafe { show_language_menu(app) };
        return;
    }
    let toggles = [
        (layout.refine_row, SETTINGS_TOGGLE_REFINE),
        (layout.also_copy_row, SETTINGS_TOGGLE_ALSO_COPY),
        (Some(layout.enter_stops_row), SETTINGS_TOGGLE_ENTER_STOPS),
    ];
    for (row, id) in toggles {
        if row.is_some_and(|top| option_row_rect(top).contains(x, y)) {
            toggle_setting(app, id);
            return;
        }
    }
    for output in OutputMode::ALL {
        if output_rect(&layout, output).contains(x, y) {
            if output == OutputMode::Live && refines_on_stop(&settings) {
                update_ui(app, |ui| {
                    ui.status = "Type live is off while Refine on stop is on.".to_string();
                });
            } else {
                select_output(app, output);
            }
            return;
        }
    }
    if auto_stop_rect(&layout).contains(x, y) {
        unsafe { show_auto_stop_menu(app) };
    }
}

/// Clicks on the profile rows: the ✕ removes a profile, the rest of a row selects the
/// profile. The shortcut chips are handled first, see `handle_profile_shortcut_click`.
/// Returns true when one was handled.
/// Click on the shortcut chip of a profile: capture a new shortcut for it, or cancel a
/// running capture with a second click. It comes before every other click, which
/// cancels a running capture. Returns false when the click was elsewhere.
pub(crate) fn handle_profile_shortcut_click(app: &Arc<AppState>, x: i32, y: i32) -> bool {
    if lock_ui(app).model_notice.is_some() {
        return false;
    }
    let Some(y) = dictation_content_y(app, y) else {
        return false;
    };
    let capturing = app.capturing_hotkey.load(Ordering::SeqCst);
    let captured = app.capture_profile.load(Ordering::SeqCst);
    let profiles = settings_snapshot(app).profiles;
    let Some(index) = (0..profiles.len()).find(|index| {
        let label = shortcut_chip_label(profiles[*index].shortcut, capturing && captured == *index);
        profile_shortcut_rect(*index, &label).contains(x, y)
    }) else {
        return false;
    };
    let same = captured == index;
    if capturing {
        cancel_hotkey_capture(app);
    }
    if !(capturing && same) {
        start_hotkey_capture(app, index);
    }
    true
}

fn handle_profiles_click(app: &Arc<AppState>, layout: &DictationLayout, x: i32, y: i32) -> bool {
    if new_profile_rect().contains(x, y) {
        add_profile(app);
        return true;
    }
    for index in 0..layout.profile_count {
        if layout.profile_count > 1 && profile_delete_rect(index).contains(x, y) {
            delete_profile(app, index);
            return true;
        }
        if profile_rect(index).contains(x, y) {
            select_profile(app, index);
            return true;
        }
    }
    false
}

/// Clicks on the Check button and the download buttons, at `y` in the coordinates
/// of the model notice. Returns true when one was handled.
fn handle_downloads_click(app: &Arc<AppState>, x: i32, y: i32) -> bool {
    let downloads = downloads_snapshot(app);
    let busy = downloads.iter().any(ModelDownloadState::busy);
    if check_updates_rect().contains(x, y) {
        if !busy {
            check_for_model_updates(app);
        }
        return true;
    }
    for (index, state) in downloads.iter().enumerate() {
        if !download_button_rect(index).contains(x, y) {
            continue;
        }
        let choice = DOWNLOADABLE_MODELS[index];
        match download_row_view(state).button {
            Some("Cancel") => cancel_model_download(app, choice),
            Some(_) if busy => update_ui(app, |ui| {
                ui.status = "Wait until the running download or check has finished.".to_string();
            }),
            Some(_) => start_model_download(app, choice),
            // A row without a button selects its model like a click anywhere else on it.
            None => return false,
        }
        return true;
    }
    false
}

/// A highlighted row with an accent border, for the active profile and the selected model.
fn draw_selected_row(buf: &mut [u32], cw: i32, ch: i32, rect: RectI) {
    let colors = theme();
    let (x, y) = (rect.left as f32, rect.top as f32);
    let (w, h) = ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
    fill_round_rect(buf, cw, ch, x, y, w, h, 10.0, colors.accent.0, colors.accent.0, 1.0);
    fill_round_rect(buf, cw, ch, x + 1.0, y + 1.0, w - 2.0, h - 2.0, 9.0, colors.segment_track.0, colors.segment_track.1, 1.0);
}

/// A radio button centered at `cx`, `cy`: a ring, filled with a dot when `on`.
fn draw_radio(buf: &mut [u32], cw: i32, ch: i32, cx: f32, cy: f32, on: bool) {
    let colors = theme();
    let ring = if on { colors.accent.0 } else { colors.toggle_off.0 };
    let bounds = (cx - 9.0, cy - 9.0, cx + 9.0, cy + 9.0);
    fill_sdf(buf, cw, ch, bounds, ring, 1.0, |px, py| ((px - cx).hypot(py - cy) - 6.0).abs() - 1.0);
    if on {
        fill_sdf(buf, cw, ch, bounds, ring, 1.0, |px, py| (px - cx).hypot(py - cy) - 3.2);
    }
}

/// Pass 1 of the Dictation tab: profile rows, controls, model list, switches and
/// buttons (all clipped to the card), and the scrollbar. `capturing` is the profile
/// whose shortcut is being captured.
pub(crate) fn draw_dictation_shapes(
    buf: &mut [u32],
    cw: i32,
    ch: i32,
    settings: &AppSettings,
    downloads: &[ModelDownloadState],
    scroll: i32,
    capturing: Option<usize>,
) {
    let view_h = DICTATION_VIEW_BOTTOM - DICTATION_VIEW_TOP;
    let start = (DICTATION_VIEW_TOP * cw) as usize;
    let end = (DICTATION_VIEW_BOTTOM * cw) as usize;
    if end > buf.len() {
        return;
    }
    let layout = dictation_layout(settings);
    let labels = profile_labels(settings);
    let colors = theme();
    {
        // Drawing into the card's rows only clips everything scrolled out of it.
        let card = &mut buf[start..end];
        let dy = -scroll - DICTATION_VIEW_TOP;
        // The model rectangles are in the coordinates of the model notice.
        let model_dy = dy + layout.models_shift;
        let divider = |card: &mut [u32], y: i32| draw_divider(card, cw, view_h, y + dy);

        // Profiles: the active one highlighted, then radio, tag, ✕ and shortcut chip per row.
        draw_selected_row(card, cw, view_h, profile_rect(labels.active).shifted(dy));
        for (index, tag) in labels.tags.iter().enumerate() {
            let top = profile_row_top(index) + dy;
            draw_radio(card, cw, view_h, (WINDOW_INNER_LEFT + 7) as f32, (top + 17) as f32, index == labels.active);
            draw_tag_shape(card, cw, view_h, profile_tag_rect(index, tag_width(tag)).shifted(dy));
            let label = shortcut_chip_label(labels.shortcuts[index], capturing == Some(index));
            let chip = profile_shortcut_rect(index, &label).shifted(dy);
            if capturing == Some(index) {
                draw_button_bg(card, cw, view_h, chip, true);
            } else if labels.shortcuts[index].is_some() {
                draw_button_bg(card, cw, view_h, chip, false);
            } else {
                // An empty chip: an outline only.
                let (x, y, w, h) = (chip.left as f32, chip.top as f32, (chip.right - chip.left) as f32, (chip.bottom - chip.top) as f32);
                stroke_round_rect_inside(card, cw, view_h, (x, y, w, h), h / 2.0, 1.0, colors.toggle_off.0);
            }
        }
        // The + that adds a profile: two rounded bars, bolder than the icon font's glyph.
        let plus = new_profile_rect().shifted(dy);
        let (center_x, center_y) = ((plus.left + plus.right) as f32 / 2.0, (plus.top + plus.bottom) as f32 / 2.0);
        let (arm, bar) = (PLUS_SIZE / 2.0, PLUS_THICKNESS);
        let color = colors.add_icon;
        fill_round_rect(card, cw, view_h, center_x - arm, center_y - bar / 2.0, PLUS_SIZE, bar, bar / 2.0, color, color, 1.0);
        fill_round_rect(card, cw, view_h, center_x - bar / 2.0, center_y - arm, bar, PLUS_SIZE, bar / 2.0, color, color, 1.0);

        divider(card, MODEL_SECTION_TOP + layout.models_shift - SECTION_GAP / 2);
        draw_button_bg(card, cw, view_h, check_updates_rect().shifted(model_dy), false);
        draw_selected_row(card, cw, view_h, model_rect(settings.model).shifted(model_dy));
        for choice in ModelChoice::ALL {
            let top = model_row_top(choice) + model_dy;
            draw_radio(card, cw, view_h, (WINDOW_INNER_LEFT + 7) as f32, (top + 16) as f32, choice == settings.model);
        }
        for (index, state) in downloads.iter().enumerate() {
            let view = download_row_view(state);
            if view.button.is_some() {
                draw_button_bg(card, cw, view_h, download_button_rect(index).shifted(model_dy), view.primary());
            }
            if let Some(progress) = view.progress {
                let (track, (accent_top, accent_bottom)) = (colors.progress_track, colors.accent);
                let bar = download_progress_rect(index, view.button.is_some()).shifted(model_dy);
                let width = (bar.right - bar.left) as f32;
                let (x, y, h) = (bar.left as f32, bar.top as f32, (bar.bottom - bar.top) as f32);
                fill_round_rect(card, cw, view_h, x, y, width, h, 1.5, track, track, 1.0);
                let filled = (width * progress.clamp(0.0, 1.0)).max(h);
                fill_round_rect(card, cw, view_h, x, y, filled, h, 1.5, accent_top, accent_bottom, 1.0);
            }
        }

        if layout.options_shown {
            divider(card, layout.options_top - SECTION_GAP / 2);
        }
        if let Some(button) = language_rect(&layout) {
            draw_button_bg(card, cw, view_h, button.shifted(dy), false);
        }
        if let Some(top) = layout.refine_row {
            draw_toggle(card, cw, view_h, option_row_rect(top).shifted(dy), settings.refine_on_stop);
        }

        divider(card, layout.output_top - SECTION_GAP / 2);
        draw_segment_track(card, cw, view_h, section_track_rect(layout.output_top).shifted(dy));
        let output = effective_output(settings, refines_on_stop(settings));
        draw_button_bg(card, cw, view_h, output_rect(&layout, output).shifted(dy), true);
        if let Some(top) = layout.also_copy_row {
            draw_toggle(card, cw, view_h, option_row_rect(top).shifted(dy), settings.also_copy_to_clipboard);
        }

        divider(card, layout.recording_top - SECTION_GAP / 2);
        draw_toggle(card, cw, view_h, option_row_rect(layout.enter_stops_row).shifted(dy), settings.enter_stops_recording);
        draw_button_bg(card, cw, view_h, auto_stop_rect(&layout).shifted(dy), false);
    }
    draw_scrollbar(buf, cw, ch, &dictation_scrollbar(settings, scroll));
}

/// The scrollbar of the Dictation tab, inset by 12 px at both ends of the card.
pub(crate) fn dictation_scrollbar(settings: &AppSettings, scroll: i32) -> Scrollbar {
    let view_h = DICTATION_VIEW_BOTTOM - DICTATION_VIEW_TOP;
    Scrollbar {
        track_top: DICTATION_VIEW_TOP + 12,
        track_h: view_h - 24,
        view_h,
        content_h: dictation_layout(settings).content_bottom - DICTATION_VIEW_TOP,
        scroll,
    }
}

/// Pass 2 of the Dictation tab: headings, profile and model names, states, option
/// and button texts, clipped to the card.
pub(crate) unsafe fn draw_dictation_text(
    dc: HDC,
    settings: &AppSettings,
    model_status: &str,
    rows: &[SettingRow],
    downloads: &[ModelDownloadState],
    scroll: i32,
    capturing: Option<usize>,
) {
    let dy = -scroll;
    IntersectClipRect(dc, WINDOW_CARD_LEFT, DICTATION_VIEW_TOP, WINDOW_WIDTH - WINDOW_CARD_LEFT, DICTATION_VIEW_BOTTOM);
    let layout = dictation_layout(settings);
    let labels = profile_labels(settings);
    let colors = theme();

    // Profiles: tag, name, summary, ✕ and shortcut per row, then the + in the heading line.
    section_heading(
        dc,
        PROFILES_SECTION_TOP + dy,
        "Profiles",
        "Everything below belongs to the selected profile.",
    );
    for (index, name) in labels.names.iter().enumerate() {
        let top = profile_row_top(index) + dy;
        let tag = profile_tag_rect(index, tag_width(&labels.tags[index])).shifted(dy);
        draw_tag_text(dc, &labels.tags[index], tag);
        let several = labels.names.len() > 1;
        let name_right = if several { profile_delete_rect(index).left - 6 } else { WINDOW_INNER_RIGHT - 8 };
        SelectObject(dc, ui_font() as _);
        SetTextColor(dc, colorref(colors.heading_text));
        text_left_ellipsis(dc, name, RectI { left: tag.right + 7, top: top + 6, right: name_right, bottom: top + 27 });
        let chip_text = shortcut_chip_label(labels.shortcuts[index], capturing == Some(index));
        let chip = profile_shortcut_rect(index, &chip_text).shifted(dy);
        SelectObject(dc, small_font() as _);
        SetTextColor(dc, colorref(colors.detail_text));
        let summary = RectI { left: WINDOW_INNER_LEFT + 22, top: top + 28, right: chip.left - 8, bottom: top + 47 };
        text_left_ellipsis(dc, &labels.summaries[index], summary);
        let chip_color = match (capturing == Some(index), labels.shortcuts[index]) {
            (true, _) => colors.button_primary_text,
            (false, Some(_)) => colors.bright_text,
            (false, None) => colors.detail_text,
        };
        SetTextColor(dc, colorref(chip_color));
        text_center(dc, &chip_text, chip);
        if several {
            SelectObject(dc, icon_font() as _);
            SetTextColor(dc, colorref(colors.detail_text));
            text_center(dc, GLYPH_CLOSE, profile_delete_rect(index).shifted(dy));
        }
    }

    // Speech model: heading with what is loaded, Check button, one row per model. The
    // model rectangles are in the coordinates of the model notice.
    let model_dy = dy + layout.models_shift;
    section_title(dc, "Speech model", MODEL_SECTION_TOP + 1 + model_dy, 150);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(colors.detail_text));
    let check = check_updates_rect();
    text_left_ellipsis(
        dc,
        model_status,
        RectI {
            left: WINDOW_INNER_LEFT,
            top: MODEL_SECTION_TOP + 21 + model_dy,
            right: check.left - 8,
            bottom: MODEL_SECTION_TOP + 39 + model_dy,
        },
    );
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.bright_text));
    text_center(dc, "Check for updates", check.shifted(model_dy));

    for choice in ModelChoice::ALL {
        let top = model_row_top(choice) + model_dy;
        // Greyed out: nothing predefined, or still being downloaded.
        let available = model_choice_available(settings, choice) && !model_arriving(downloads, choice);
        let index = DOWNLOADABLE_MODELS.iter().position(|model| *model == choice);
        let view = index.and_then(|index| downloads.get(index)).map(download_row_view);
        let text_left_x = WINDOW_INNER_LEFT + 22;
        // The two lower lines end before the action button, the names above it do not.
        let short_right = match (&view, index) {
            (Some(view), Some(index)) if view.button.is_some() => download_button_rect(index).left - 8,
            _ => MODEL_TEXT_RIGHT,
        };
        let line = |line_top: i32, height: i32, right: i32| RectI {
            left: text_left_x,
            top: top + line_top,
            right,
            bottom: top + line_top + height,
        };
        // The app's name, the model's name at NVIDIA, what it can do, its download state.
        // Predefined has no NVIDIA name, so its lines move up.
        SelectObject(dc, ui_font() as _);
        SetTextColor(dc, colorref(if available { colors.heading_text } else { colors.disabled_text }));
        text_left_ellipsis(dc, choice.label(), line(6, 20, MODEL_TEXT_RIGHT));
        let mut next_line = 25;
        SelectObject(dc, small_font() as _);
        if let Some(upstream) = choice.upstream_name() {
            SetTextColor(dc, colorref(if available { colors.info_text } else { colors.disabled_text }));
            text_left_ellipsis(dc, upstream, line(next_line, 16, MODEL_TEXT_RIGHT));
            next_line += 15;
        }
        SetTextColor(dc, colorref(if available { colors.soft_text } else { colors.disabled_text }));
        text_left_ellipsis(dc, choice.capabilities(), line(next_line, 16, short_right));
        let (detail, color) = match &view {
            Some(view) => (view.detail.clone(), view.color),
            None => predefined_detail(settings),
        };
        SetTextColor(dc, colorref(color));
        text_left_ellipsis(dc, &detail, line(next_line + 15, 16, short_right));
        if let (Some(view), Some(index)) = (&view, index) {
            if let Some(label) = view.button {
                SelectObject(dc, icon_font_large() as _);
                SetTextColor(dc, colorref(colors.button_colors(view.primary()).1));
                text_center(dc, download_glyph(label), download_button_rect(index).shifted(model_dy));
            }
        }
    }

    // Options of the selected model
    if layout.options_shown {
        let model_name = selected_model_traits(settings).map_or_else(|| settings.model.label().to_string(), ModelTraits::label);
        section_heading(dc, layout.options_top + dy, "Options", &format!("For {model_name}."));
    }
    if let Some(top) = layout.language_row {
        let family = selected_model_traits(settings).map_or(ModelFamily::Nemotron, |traits| traits.family);
        let used = model_language(family, &settings.language);
        let saved = normalize_language(&settings.language);
        // The button shows the language in use. A saved one the model does not
        // offer is named here, it comes back with a model that offers it.
        let (detail, color) = if used != saved {
            (format!("{} is not offered here.", language_label(saved)), colors.info_text)
        } else {
            ("The language you speak.".to_string(), colors.detail_text)
        };
        row_label_colored(dc, top + dy, "Language", &detail, color);
        SelectObject(dc, ui_font() as _);
        SetTextColor(dc, colorref(colors.bright_text));
        if let Some(button) = language_rect(&layout) {
            text_center(dc, &format!("{}  \u{25BE}", language_label(used)), button.shifted(dy));
        }
    }
    let row_text = |id: usize, top: i32| {
        if let Some(row) = rows.iter().find(|row| row.id == id) {
            draw_toggle_text(dc, row, option_row_rect(top).shifted(dy));
        }
    };
    if let Some(top) = layout.refine_row {
        row_text(SETTINGS_TOGGLE_REFINE, top);
    }

    // Output: what happens to the text, one segment per mode
    let refining = refines_on_stop(settings);
    let output = effective_output(settings, refining);
    let (detail, color) = if refining && settings.output == OutputMode::Live {
        ("Type live is off while Refine on stop is on.".to_string(), colors.info_text)
    } else {
        (output.detail().to_string(), colors.detail_text)
    };
    section_heading_colored(dc, layout.output_top + dy, "Output", &detail, color);
    SelectObject(dc, ui_font() as _);
    for mode in OutputMode::ALL {
        let color = if mode == output {
            colors.button_primary_text
        } else if mode == OutputMode::Live && refining {
            colors.disabled_text
        } else {
            colors.soft_text
        };
        SetTextColor(dc, colorref(color));
        text_center(dc, mode.label(), output_rect(&layout, mode).shifted(dy));
    }
    if let Some(top) = layout.also_copy_row {
        row_text(SETTINGS_TOGGLE_ALSO_COPY, top);
    }

    // Recording: how a dictation ends
    section_heading(dc, layout.recording_top + dy, "Recording", "How a dictation ends.");
    row_text(SETTINGS_TOGGLE_ENTER_STOPS, layout.enter_stops_row);
    row_label_colored(dc, layout.auto_stop_row + dy, "Auto-stop on silence", "Ends a forgotten dictation.", colors.detail_text);
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(colors.bright_text));
    let value = silence_auto_stop_label(settings.silence_auto_stop_secs);
    text_center(dc, &format!("{value}  \u{25BE}"), auto_stop_rect(&layout).shifted(dy));

    SelectClipRgn(dc, null_mut());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_with(model: ModelChoice, profiles: usize) -> AppSettings {
        let mut settings = AppSettings { model, ..AppSettings::default() };
        settings.ensure_profiles(&serde_json::Value::Null);
        settings.profiles = vec![settings.profiles[0].clone(); profiles];
        settings
    }

    #[test]
    fn rows_of_options_the_model_does_not_have_are_left_out() {
        let mut settings = settings_with(ModelChoice::English, 1);
        let english = dictation_layout(&settings);
        assert!(english.language_row.is_none() && english.refine_row.is_none());
        assert!(!english.options_shown);
        assert_eq!(english.output_top, english.options_top, "Output takes the place of the empty Options section.");
        assert!(english.also_copy_row.is_some(), "live typing has Also copy");

        settings.model = ModelChoice::UnifiedMultilingual;
        let unified = dictation_layout(&settings);
        assert_eq!(unified.language_row, Some(unified.options_top + SECTION_HEADING_H));
        assert_eq!(unified.refine_row, Some(unified.options_top + SECTION_HEADING_H + OPTION_ROW_H));
        // Refining turns live typing into pasting, which has no Also copy.
        assert!(unified.also_copy_row.is_none());
        settings.refine_on_stop = false;
        assert!(dictation_layout(&settings).also_copy_row.is_some());
    }

    #[test]
    fn each_profile_moves_the_model_list_down_by_one_row() {
        let one = dictation_layout(&settings_with(ModelChoice::English, 1));
        let three = dictation_layout(&settings_with(ModelChoice::English, 3));
        assert_eq!(three.models_shift - one.models_shift, 2 * PROFILE_ROW_H);
        assert_eq!(three.content_bottom - one.content_bottom, 2 * PROFILE_ROW_H);
        // The model section follows the profile rows with a gap.
        assert_eq!(profile_row_top(1) + SECTION_GAP, MODEL_SECTION_TOP + one.models_shift);
        assert!(one.models_shift > 0, "The model notice scrolls the tab down to the list.");
    }

    #[test]
    fn the_parts_of_a_profile_row_lie_inside_it_without_overlapping() {
        let (row, delete, chip, tag) = (profile_rect(1), profile_delete_rect(1), profile_shortcut_rect(1, "Ctrl+Alt+Shift+F12"), profile_tag_rect(1, 30));
        for part in [delete, chip, tag] {
            assert!(row.left < part.left && part.right < row.right && row.top < part.top && part.bottom <= row.bottom);
        }
        assert!(delete.bottom <= chip.top + 1);
        assert!(profile_rect(0).bottom < profile_rect(1).top);
        assert!(new_profile_rect().bottom < profile_rect(0).top);
    }

    #[test]
    fn download_buttons_lie_inside_their_model_rows() {
        for (index, choice) in DOWNLOADABLE_MODELS.iter().enumerate() {
            let (row, button) = (model_rect(*choice), download_button_rect(index));
            assert!(row.left < button.left && button.right < row.right);
            assert!(row.top < button.top && button.bottom < row.bottom);
        }
        assert_eq!(model_list_rect().bottom, model_rect(ModelChoice::Predefined).bottom);
    }

    #[test]
    fn every_download_action_has_its_own_icon() {
        let glyphs: Vec<_> = ["Download", "Update", "Resume", "Retry", "Cancel"].into_iter().map(download_glyph).collect();
        for (index, glyph) in glyphs.iter().enumerate() {
            assert!(!glyphs[index + 1..].contains(glyph), "Icon {glyph:?} is used twice.");
        }
    }

    #[test]
    fn the_model_list_is_visible_while_the_model_notice_shows() {
        assert!(model_list_rect().bottom < DICTATION_VIEW_BOTTOM);
    }
}

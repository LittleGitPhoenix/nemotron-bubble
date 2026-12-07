//! The floating bubble: drawing, animation, placement and dragging.

use crate::*;
use windows_sys::Win32::Graphics::Gdi::{ANTIALIASED_QUALITY, DT_NOCLIP};

// Floating bubble: a soft-shadowed pill rendered with per-pixel alpha. The window
// is larger than the pill so the drop shadow has room to fall off smoothly.
pub(crate) const BUBBLE_MARGIN: i32 = 10;
/// Pill width of the waveform display.
pub(crate) const PILL_W: i32 = 120;
/// Pill width of the ticker display, wide enough for about six words.
pub(crate) const TICKER_PILL_W: i32 = 280;
pub(crate) const PILL_H: i32 = 54;
/// Window width of the waveform display. The ticker display is wider, see `window_width`.
pub(crate) const WIDTH: i32 = PILL_W + BUBBLE_MARGIN * 2;
pub(crate) const HEIGHT: i32 = PILL_H + BUBBLE_MARGIN * 2;
/// Bars of the waveform display. Wider pills get proportionally more, see `wave_bar_count`.
pub(crate) const WAVE_BARS: usize = 18;
pub(crate) const ANIM_TIMER_ID: usize = 77;
pub(crate) const ANIM_INTERVAL_MS: u32 = 33; // ~30 fps

// The bars start right of the status dot and end before the pill's right edge.
const STATUS_DOT_CX: f32 = 15.0;
const STATUS_DOT_R: f32 = 4.5;
const WAVE_LEFT_INSET: f32 = STATUS_DOT_CX + STATUS_DOT_R + 6.0;
const WAVE_RIGHT_INSET: f32 = 12.0;
// The tag of the active profile replaces the status dot: a chip with rounded ends,
// starting this far right of the pill's left edge. The bars and texts start right of it.
const TAG_CHIP_LEFT: f32 = 7.0;
const TAG_CHIP_H: f32 = 18.0;

// Ticker: the text runs from right of the status dot to shortly before the pill's
// right edge and fades out softly at both ends.
const TICKER_LEFT_INSET: f32 = STATUS_DOT_CX + STATUS_DOT_R + 8.0;
const TICKER_RIGHT_INSET: f32 = 16.0;
const TICKER_EDGE_FADE: f32 = 18.0;
/// Text height of the ticker font in pixels.
const TICKER_FONT_HEIGHT: i32 = 14;
/// Scroll speed while the text keeps up. A backlog of words speeds it up, see `advance_ticker`.
const TICKER_BASE_SPEED: f32 = 80.0;
/// Strength of the waveform while text is shown over it.
pub(crate) const TICKER_WAVE_STRENGTH: f32 = 0.25;
/// How long the last words stay after a dictation, and how long they take to fade out.
const TICKER_HOLD: Duration = Duration::from_millis(2000);
const TICKER_FADE: Duration = Duration::from_millis(600);
/// Radius in pixels of the dark halo that keeps the text readable over the bars.
const TICKER_HALO_RADIUS: i32 = 2;

pub(crate) static TICKER_FONT: OnceCell<isize> = OnceCell::new();

/// The pill width of a display mode.
pub(crate) fn pill_width(display: BubbleDisplay) -> i32 {
    match display {
        BubbleDisplay::Waveform => PILL_W,
        BubbleDisplay::Ticker => TICKER_PILL_W,
    }
}

/// The bubble window's width for a display mode: the pill plus the shadow room.
pub(crate) fn window_width(display: BubbleDisplay) -> i32 {
    pill_width(display) + BUBBLE_MARGIN * 2
}

/// The display mode from the settings (Waveform before the app state exists).
pub(crate) fn current_display() -> BubbleDisplay {
    APP.get()
        .map(|app| settings_snapshot(app).bubble_display)
        .unwrap_or_default()
}

/// Width of the chip with the profile tag `tag`.
fn tag_chip_width(tag: &str) -> f32 {
    (unsafe { text_width_in(badge_font(), tag) } + 10).max(TAG_CHIP_H as i32) as f32
}

/// The right end of the status mark in pill coordinates: the tag chip, or the dot
/// without a tag.
fn status_mark_right(tag: Option<&str>) -> f32 {
    match tag {
        Some(tag) => TAG_CHIP_LEFT + tag_chip_width(tag),
        None => STATUS_DOT_CX + STATUS_DOT_R,
    }
}

/// Bars for a pill of `pill_width`, at the same spacing as the 18 bars of the waveform pill.
pub(crate) fn wave_bar_count(pill_width: i32) -> usize {
    let base_area = PILL_W as f32 - WAVE_LEFT_INSET - WAVE_RIGHT_INSET;
    let area = pill_width as f32 - WAVE_LEFT_INSET - WAVE_RIGHT_INSET;
    ((WAVE_BARS as f32 * area / base_area).round() as usize).max(1)
}

/// The words of the running or last dictation that the ticker shows.
#[derive(Debug)]
pub(crate) struct Ticker {
    /// Recognized text, without the words that already scrolled out on the left.
    text: String,
    /// How many pixels of the text have scrolled in from the right edge.
    shown: f32,
    /// When the dictation ended. The text stays for TICKER_HOLD and then fades out.
    stopped_at: Option<Instant>,
    /// Strength of the waveform behind the text: 1 without text, eased towards
    /// TICKER_WAVE_STRENGTH while text is shown.
    wave_strength: f32,
    last_tick: Option<Instant>,
}

impl Default for Ticker {
    fn default() -> Self {
        Self {
            text: String::new(),
            shown: 0.0,
            stopped_at: None,
            wave_strength: 1.0,
            last_tick: None,
        }
    }
}

impl Ticker {
    /// Start over for a new dictation. The waveform strength eases on from where it is.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.shown = 0.0;
        self.stopped_at = None;
    }

    /// Append newly recognized text as it came from the model.
    pub(crate) fn push(&mut self, text: &str) {
        let text = if self.text.is_empty() { text.trim_start() } else { text };
        self.text.push_str(text);
    }

    /// Opacity of the text: 1 while recording and during TICKER_HOLD, then fading to 0.
    fn alpha(&self, now: Instant) -> f32 {
        let Some(stopped_at) = self.stopped_at else {
            return 1.0;
        };
        let fading = now.saturating_duration_since(stopped_at).saturating_sub(TICKER_HOLD);
        (1.0 - fading.as_secs_f32() / TICKER_FADE.as_secs_f32()).clamp(0.0, 1.0)
    }
}

pub(crate) struct DragState {
    pub(crate) hwnd: isize,
    pub(crate) start_cursor: POINT,
    pub(crate) start_rect: RECT,
    pub(crate) moved: bool,
}

/// Move the floating bubble to another preset position and save it.
pub(crate) fn select_bubble_position(app: &Arc<AppState>, position: BubblePosition) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.bubble_position = position;
        settings.clone()
    };
    save_settings(&settings);
    unsafe {
        let hwnd = hwnd_from_app(app);
        if hwnd != null_mut() {
            place_window(hwnd);
        }
    }
    update_ui(app, |ui| {
        ui.status = format!("Bubble position: {}.", position.label());
    });
}

/// Switch what the floating bubble shows and save it. The bubble takes the width of
/// the new mode at its preset position.
pub(crate) fn select_bubble_display(app: &Arc<AppState>, display: BubbleDisplay) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.bubble_display = display;
        settings.clone()
    };
    save_settings(&settings);
    unsafe {
        let hwnd = hwnd_from_app(app);
        if hwnd != null_mut() {
            place_window(hwnd);
        }
    }
    // update_ui repaints the bubble in its new size.
    update_ui(app, |ui| {
        ui.status = format!("Bubble display: {}.", display.label());
    });
}

pub(crate) fn toggle_window_visibility() {
    let Some(app) = APP.get() else {
        return;
    };
    unsafe {
        let hwnd = hwnd_from_app(app);
        if hwnd == null_mut() {
            return;
        }
        let visible = {
            let mut ui = lock_ui(app);
            ui.visible = !ui.visible;
            ui.visible
        };
        ShowWindow(hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
    }
}

// --- Global shortcut (customizable hotkey) ---------------------------------

pub(crate) fn handle_click(x: i32, y: i32) {
    let Some(app) = APP.get() else {
        return;
    };
    let pill_width = pill_width(settings_snapshot(app).bubble_display);
    // The close badge is drawn while the mouse is over the bubble, so a real click
    // on its spot always sees it.
    if bubble_close_hit(pill_width, x, y) {
        log_info("Quit via the close button of the bubble.");
        handle_command(IDM_QUIT);
        return;
    }
    // The record badge is shown on hover as well, so the same holds for it.
    if bubble_record_hit(pill_width, x, y) {
        toggle_recording();
        unsafe {
            refresh_bubble_tooltip(hwnd_from_app(app));
        }
        return;
    }
    if UPDATE_BADGE_SHOWN.load(Ordering::SeqCst) && bubble_update_hit(x, y) {
        open_update_panel(app, WindowOrigin::Bubble);
        return;
    }
    if settings_snapshot(app).bubble_click_opens_window {
        toggle_application_window(WindowOrigin::Bubble);
    } else {
        toggle_recording();
    }
}

pub(crate) fn should_start_drag(hwnd: HWND, x: i32, y: i32) -> bool {
    if is_application_window(hwnd) {
        y < 84 && !close_button_rect().contains(x, y)
    } else {
        true
    }
}

pub(crate) fn begin_drag(hwnd: HWND) {
    let Some(app) = APP.get() else {
        return;
    };
    unsafe {
        let mut point: POINT = std::mem::zeroed();
        let mut rect: RECT = std::mem::zeroed();
        if GetCursorPos(&mut point) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        SetCapture(hwnd);
        let mut drag = app
            .drag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *drag = Some(DragState {
            hwnd: hwnd as isize,
            start_cursor: point,
            start_rect: rect,
            moved: false,
        });
    }
}

pub(crate) fn continue_drag() {
    let Some(app) = APP.get() else {
        return;
    };
    let mut drag = app
        .drag
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(state) = drag.as_mut() else {
        return;
    };

    unsafe {
        let mut point: POINT = std::mem::zeroed();
        if GetCursorPos(&mut point) == 0 {
            return;
        }
        let dx = point.x - state.start_cursor.x;
        let dy = point.y - state.start_cursor.y;
        if dx.abs() > 3 || dy.abs() > 3 {
            state.moved = true;
        }
        SetWindowPos(
            state.hwnd as HWND,
            HWND_TOPMOST,
            state.start_rect.left + dx,
            state.start_rect.top + dy,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE,
        );
    }
}

pub(crate) fn end_drag() -> bool {
    let Some(app) = APP.get() else {
        return true;
    };
    unsafe {
        ReleaseCapture();
    }
    let mut drag = app
        .drag
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let was_click = drag.as_ref().map(|state| !state.moved).unwrap_or(true);
    *drag = None;
    was_click
}

/// Called from the audio thread with the latest instantaneous bar height (0..1).
/// Smooths it with a fast attack / slow release so the meter feels responsive but
/// never jittery, then stashes it for the UI-thread animation timer to sample.
/// Does no GDI work — drawing only happens on the UI thread.
pub(crate) fn report_level(app: &Arc<AppState>, target: f32, rms: f32) {
    let target = target.clamp(0.0, 1.0);
    let mut ui = lock_ui(app);
    let prev = ui.current_level;
    let smoothed = if target > prev {
        prev * 0.4 + target * 0.6
    } else {
        prev * 0.78 + target * 0.22
    };
    ui.current_level = smoothed.clamp(0.0, 1.0);
    if rms > VOICE_RMS_THRESHOLD {
        ui.last_voice = Instant::now();
    }
}

/// UI-thread tick: scroll the rolling waveform buffer by one sample of the current
/// level. When idle the level decays smoothly to zero so the bars settle instead of
/// freezing. Returns the peak bar height so callers can decide whether to keep
/// animating. Runs at the timer rate, which decouples scroll speed from the mic
/// callback rate for a steady, even flow. The buffer holds one sample per bar of the
/// current display (`bars`), padded with silence on the left when it grows.
pub(crate) fn advance_waveform(app: &Arc<AppState>, bars: usize) -> f32 {
    let mut ui = lock_ui(app);
    if !ui.recording {
        ui.current_level *= 0.80;
        if ui.current_level < 0.001 {
            ui.current_level = 0.0;
        }
    }
    let level = ui.current_level;
    ui.waveform.push(level);
    let length = ui.waveform.len();
    if length > bars {
        ui.waveform.drain(..length - bars);
    } else if length < bars {
        ui.waveform.splice(0..0, std::iter::repeat_n(0.0, bars - length));
    }
    ui.waveform.iter().copied().fold(level, f32::max)
}

/// The font of the ticker. Grayscale anti-aliasing, because its coverage is read
/// from a black and white mask (ClearType would give colored fringes).
pub(crate) fn ticker_font() -> isize {
    *TICKER_FONT.get_or_init(|| unsafe {
        let face = wide_null("Segoe UI");
        CreateFontW(
            -TICKER_FONT_HEIGHT,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        ) as isize
    })
}

/// Where the end of the text comes to rest, in window coordinates: one fade width
/// before the right edge of the text area, so the last word is fully visible once
/// the text has caught up. New words slide in through the fade on the right.
fn ticker_text_end() -> f32 {
    BUBBLE_MARGIN as f32 + TICKER_PILL_W as f32 - TICKER_RIGHT_INSET - TICKER_EDGE_FADE
}

/// UI-thread tick of the ticker: scroll the text in, drop the words that left on
/// the left, fade it out after the dictation and ease the waveform strength. Returns
/// true while the ticker still changes, so the bubble needs repainting.
pub(crate) fn advance_ticker(app: &Arc<AppState>, display: BubbleDisplay) -> bool {
    let now = Instant::now();
    let mut ui = lock_ui(app);
    let (recording, refining) = (ui.recording, ui.refining);
    let switched = ui.profile_notice.is_some_and(|at| at.elapsed() < PROFILE_NOTICE_DURATION);
    let ticker = &mut ui.ticker;
    let elapsed = ticker
        .last_tick
        .map_or(Duration::from_millis(ANIM_INTERVAL_MS as u64), |last| now.saturating_duration_since(last));
    let dt = elapsed.as_secs_f32().min(0.1);
    ticker.last_tick = Some(now);

    if display != BubbleDisplay::Ticker {
        *ticker = Ticker::default();
        return false;
    }

    // Any end of a dictation, including errors, starts the hold time. While the
    // text is refined, the words stay until the refined text has been delivered.
    if refining {
        ticker.stopped_at = None;
    } else if !recording && !ticker.text.is_empty() && ticker.stopped_at.is_none() {
        ticker.stopped_at = Some(now);
    }
    if ticker.alpha(now) <= 0.0 {
        ticker.clear();
    }

    if !ticker.text.is_empty() {
        let font = ticker_font();
        // Steady base speed, plus extra speed in proportion to the backlog, so a burst
        // of words never piles up and the text does not stop and start with every chunk.
        let text_width = unsafe { text_width_in(font, &ticker.text) } as f32;
        let backlog = text_width - ticker.shown;
        if backlog > 0.0 {
            let speed = TICKER_BASE_SPEED * (1.0 + (backlog - 50.0).max(0.0) / 50.0);
            ticker.shown += backlog.min(speed * dt);
        }
        // Drop the words that scrolled out completely on the left, so the text stays
        // short. The text starts `shown` pixels left of its resting end, so a leading
        // word is gone once its width is less than what extends beyond the left edge.
        let left = BUBBLE_MARGIN as f32 + TICKER_LEFT_INSET;
        loop {
            let leading_spaces = ticker.text.len() - ticker.text.trim_start().len();
            let Some(space) = ticker.text[leading_spaces..].find(' ') else {
                break;
            };
            let end = leading_spaces + space + 1;
            let word_width = unsafe { text_width_in(font, &ticker.text[..end]) } as f32;
            if word_width >= ticker.shown - (ticker_text_end() - left) {
                break;
            }
            ticker.text.drain(..end);
            ticker.shown -= word_width;
        }
    }

    // While refining or after a profile switch, the ticker shows its own text over the
    // dimmed waveform instead.
    let target = if ticker.text.is_empty() && !refining && !switched { 1.0 } else { TICKER_WAVE_STRENGTH };
    ticker.wave_strength += (target - ticker.wave_strength) * (dt / 0.25).min(1.0);
    if (ticker.wave_strength - target).abs() < 0.005 {
        ticker.wave_strength = target;
    }
    // Refining pulses its text, so it needs frames as well.
    refining || !ticker.text.is_empty() || ticker.wave_strength != target
}

/// What the bubble shows while the text is refined: in the ticker display instead of
/// the words, in the narrower waveform display over the dimmed bars.
const REFINING_TEXT: &str = "Refining the text...";
const REFINING_TEXT_SHORT: &str = "Refining";
/// One cycle of the refining text's pulse.
const REFINING_PULSE: Duration = Duration::from_millis(1600);

thread_local! {
    /// When the bubble (UI thread) first drew the running refining, so its pulse
    /// starts at full strength. Cleared when a frame without refining is drawn.
    static REFINING_SINCE: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// The refining text that fits the pill of `display`.
fn refining_text(display: BubbleDisplay) -> &'static str {
    match display {
        BubbleDisplay::Waveform => REFINING_TEXT_SHORT,
        BubbleDisplay::Ticker => REFINING_TEXT,
    }
}

/// Opacity of REFINING_TEXT `elapsed` into the pulse: between 0.45 and 1, starting at 1.
fn refining_alpha(elapsed: Duration) -> f32 {
    let phase = elapsed.as_secs_f32() / REFINING_PULSE.as_secs_f32() * std::f32::consts::TAU;
    0.725 + 0.275 * phase.cos()
}

/// Render the floating bubble into a layered window: drop shadow, glassy pill,
/// status dot, the mirrored anti-aliased waveform and, in the ticker display, the
/// recognized words.
pub(crate) unsafe fn render_bubble(hwnd: HWND) {
    if hwnd == null_mut() {
        return;
    }
    let Some(app) = APP.get() else {
        return;
    };
    let settings = settings_snapshot(app);
    let display = settings.bubble_display;
    let labels = profile_labels(&settings);
    let tag = labels.tags.get(labels.active).map(String::as_str);
    let (waveform, recording, refining, mic_missing, ticker, switched_at) = {
        let ui = lock_ui(app);
        let ticker = &ui.ticker;
        let switched_at = ui.profile_notice.filter(|at| at.elapsed() < PROFILE_NOTICE_DURATION);
        // The ticker shows the words. While refining or right after a profile switch,
        // both displays show a text of their own instead, see below.
        let ticker_text = (display == BubbleDisplay::Ticker && !ui.refining && switched_at.is_none() && !ticker.text.is_empty())
            .then(|| (ticker.text.clone(), ticker.shown, ticker.alpha(Instant::now())));
        (
            ui.waveform.clone(),
            ui.recording,
            ui.refining,
            ui.mic_error.is_some(),
            (ticker_text, ticker.wave_strength),
            switched_at,
        )
    };
    // After a switch the new profile shows for a moment: its language in the narrow
    // pill, its name in the ticker pill. It fades out at the end. Refining comes first.
    let profile_text = switched_at.filter(|_| !refining).map(|at| {
        let text = match display {
            BubbleDisplay::Waveform => profile_language_label(&settings),
            BubbleDisplay::Ticker => labels.names[labels.active].clone(),
        };
        let left = PROFILE_NOTICE_DURATION.saturating_sub(at.elapsed()).as_secs_f32();
        (text, (left / 0.3).min(1.0))
    });
    let (ticker_text, ticker_wave_strength) = ticker;
    // The refining text is centred in the pill and pulses gently.
    let refining_text_alpha = if refining {
        let started = REFINING_SINCE.with(|since| {
            let started = since.get().unwrap_or_else(Instant::now);
            since.set(Some(started));
            started
        });
        Some(refining_alpha(started.elapsed()))
    } else {
        REFINING_SINCE.with(|since| since.set(None));
        None
    };
    // The ticker eases its bars itself. The waveform display dims them while the
    // refining text covers them.
    let wave_strength = match display {
        BubbleDisplay::Ticker => ticker_wave_strength,
        BubbleDisplay::Waveform if refining || profile_text.is_some() => TICKER_WAVE_STRENGTH,
        BubbleDisplay::Waveform => 1.0,
    };
    let update_pending = pending_update_version(app).is_some();
    UPDATE_BADGE_SHOWN.store(update_pending, Ordering::SeqCst);

    let pill_width = pill_width(display);
    let (width, height) = (window_width(display), HEIGHT);
    let Some(mut canvas) = Canvas::new(width, height) else {
        return;
    };
    canvas.clear_transparent();
    let look = BubbleLook {
        pill_width,
        waveform: &waveform,
        recording,
        refining,
        wave_enabled: settings.waveform_enabled,
        mic_missing: mic_missing && !recording,
        wave_strength,
        tag,
    };
    paint_bubble_into(canvas.pixels(), width, height, 0.0, 0.0, &look);
    if let Some((text, shown, alpha)) = ticker_text {
        draw_ticker_text(canvas.pixels(), width, height, &text, shown, alpha, tag);
    }
    if let Some(alpha) = refining_text_alpha {
        draw_refining_text(canvas.pixels(), width, height, display, alpha, tag);
    } else if let Some((text, alpha)) = &profile_text {
        draw_centred_text(canvas.pixels(), width, height, text, display, *alpha, tag);
    }
    {
        let buf = canvas.pixels();
        if update_pending {
            draw_update_badge(buf, width, height, UPDATE_HOVER.load(Ordering::SeqCst));
        }
        if BUBBLE_HOVER.load(Ordering::SeqCst) {
            draw_record_badge(buf, width, height, pill_width, recording, RECORD_HOVER.load(Ordering::SeqCst));
            draw_close_badge(buf, width, height, pill_width, CLOSE_HOVER.load(Ordering::SeqCst));
        }
    }
    canvas.present_layered(hwnd);
}

/// Draw the ticker text into the bubble buffer: `text` scrolled in by `shown` pixels,
/// so it ends at `ticker_text_end` once `shown` is its full width, over a dark halo,
/// faded out at both edges of the text area and drawn with `alpha`. The area starts
/// right of the chip of `tag`.
pub(crate) fn draw_ticker_text(buf: &mut [u32], cw: i32, ch: i32, text: &str, shown: f32, alpha: f32, tag: Option<&str>) {
    let area = TextArea::in_pill(TICKER_PILL_W, TICKER_EDGE_FADE, tag);
    draw_bubble_text(buf, cw, ch, text, ticker_text_end() - shown, &area, alpha);
}

/// Draw the refining text of `display` centred in the bubble, with `alpha`.
pub(crate) fn draw_refining_text(buf: &mut [u32], cw: i32, ch: i32, display: BubbleDisplay, alpha: f32, tag: Option<&str>) {
    draw_centred_text(buf, cw, ch, refining_text(display), display, alpha, tag);
}

/// Draw `text` in the pill of `display` with `alpha`: centred on the pill, or with a
/// tag chip centred in the space right of it. It does not move, so it needs no fades
/// at the edges.
pub(crate) fn draw_centred_text(buf: &mut [u32], cw: i32, ch: i32, text: &str, display: BubbleDisplay, alpha: f32, tag: Option<&str>) {
    let pill_width = pill_width(display);
    let width = unsafe { text_width_in(ticker_font(), text) } as f32;
    let area = TextArea::in_pill(pill_width, 0.0, tag);
    let centre = match tag {
        Some(_) => (area.left + area.right) / 2.0,
        None => BUBBLE_MARGIN as f32 + pill_width as f32 / 2.0,
    };
    draw_bubble_text(buf, cw, ch, text, centre - width / 2.0, &area, alpha);
}

/// The area text may cover in the bubble, in window coordinates.
struct TextArea {
    left: f32,
    right: f32,
    /// Width of the fade-out at both edges, 0 for none.
    edge_fade: f32,
}

impl TextArea {
    /// The area in a pill of `pill_width`: right of the status dot or the chip of
    /// `tag` to shortly before the pill's right edge.
    fn in_pill(pill_width: i32, edge_fade: f32, tag: Option<&str>) -> Self {
        Self {
            left: BUBBLE_MARGIN as f32 + status_mark_right(tag) + TICKER_LEFT_INSET - STATUS_DOT_CX - STATUS_DOT_R,
            right: BUBBLE_MARGIN as f32 + pill_width as f32 - TICKER_RIGHT_INSET,
            edge_fade,
        }
    }
}

/// Draw `text` starting at `text_left` (window coordinates) in the ticker font over a
/// dark halo, clipped to `area` and faded out at its edges, with `alpha`. GDI renders
/// the text white on black into a mask, whose brightness is the coverage.
fn draw_bubble_text(buf: &mut [u32], cw: i32, ch: i32, text: &str, text_left: f32, area: &TextArea, alpha: f32) {
    let &TextArea { left, right, edge_fade } = area;
    let mask_left = left.floor() as i32;
    let mask_width = right.ceil() as i32 - mask_left;
    let mask_top = BUBBLE_MARGIN;
    let mask_height = PILL_H;
    let Some(mut mask) = (unsafe { Canvas::new(mask_width, mask_height) }) else {
        return;
    };
    mask.clear_transparent();
    unsafe {
        let old_font = SelectObject(mask.hdc, ticker_font() as _);
        SetBkMode(mask.hdc, TRANSPARENT as i32);
        SetTextColor(mask.hdc, rgb(255, 255, 255));
        // One pixel below the centre looks centred, because the line has no descenders mostly.
        let text_left = text_left.round() as i32 - mask_left;
        let mut rect = RECT {
            left: text_left,
            top: 1,
            right: text_left + 100_000,
            bottom: mask_height + 1,
        };
        let wide = wide_null(text);
        DrawTextW(
            mask.hdc,
            wide.as_ptr(),
            -1,
            &mut rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_NOCLIP,
        );
        SelectObject(mask.hdc, old_font);
        GdiFlush();
    }
    let coverage: Vec<f32> = mask.pixels().iter().map(|pixel| ((pixel >> 8) & 0xff) as f32 / 255.0).collect();

    let colors = theme();
    let (text_color, halo_color) = (colors.content_text, colors.pill.1);
    let fade = |x: f32| {
        if x <= left || x >= right {
            0.0
        } else if edge_fade <= 0.0 {
            1.0
        } else {
            ((x - left) / edge_fade).min((right - x) / edge_fade).min(1.0)
        }
    };
    let at = |x: i32, y: i32| coverage[(y * mask_width + x) as usize];
    for y in 0..mask_height {
        let by = y + mask_top;
        if by < 0 || by >= ch {
            continue;
        }
        for x in 0..mask_width {
            let bx = x + mask_left;
            if bx < 0 || bx >= cw {
                continue;
            }
            let edge = fade(bx as f32 + 0.5) * alpha;
            if edge <= 0.0 {
                continue;
            }
            // The halo is the strongest coverage nearby, which widens the glyphs a little.
            let mut halo: f32 = 0.0;
            for dy in -TICKER_HALO_RADIUS..=TICKER_HALO_RADIUS {
                for dx in -TICKER_HALO_RADIUS..=TICKER_HALO_RADIUS {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && nx < mask_width && ny >= 0 && ny < mask_height {
                        halo = halo.max(at(nx, ny));
                    }
                }
            }
            let index = (by * cw + bx) as usize;
            let (hr, hg, hb) = (halo_color.0 as f32, halo_color.1 as f32, halo_color.2 as f32);
            blend_px(buf, index, hr, hg, hb, halo * 0.7 * edge);
            let cover = at(x, y);
            if cover > 0.0 {
                let (tr, tg, tb) = (text_color.0 as f32, text_color.1 as f32, text_color.2 as f32);
                blend_px(buf, index, tr, tg, tb, cover * edge);
            }
        }
    }
}

// --- Update badge ---------------------------------------------------------------

/// Centre of the update badge: the close badge mirrored to the pill's top-left
/// edge, with the same radius. Unlike the close badge it is always shown while an
/// update is available.
const UPDATE_CX: f32 = (BUBBLE_MARGIN + 12) as f32;
const UPDATE_CY: f32 = BADGE_CY;
/// The badge was drawn by the last render, and the mouse is over it.
static UPDATE_BADGE_SHOWN: AtomicBool = AtomicBool::new(false);
static UPDATE_HOVER: AtomicBool = AtomicBool::new(false);

/// True when (x, y) in bubble window coordinates hits the update badge.
pub(crate) fn bubble_update_hit(x: i32, y: i32) -> bool {
    (x as f32 + 0.5 - UPDATE_CX).hypot(y as f32 + 0.5 - UPDATE_CY) <= CLOSE_R + 2.0
}

/// Round accent badge with an up arrow, lighter while the mouse is over it.
fn draw_update_badge(buf: &mut [u32], cw: i32, ch: i32, hot: bool) {
    let (cx, cy, r) = (UPDATE_CX, UPDATE_CY, CLOSE_R);
    let colors = theme();
    let bounds = (cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0);
    fill_sdf(buf, cw, ch, bounds, colors.badge_ring, 0.9, |x, y| (x - cx).hypot(y - cy) - (r + 1.2));
    let fill = if hot { colors.update_badge_hot } else { colors.update_badge };
    fill_sdf(buf, cw, ch, bounds, fill, 1.0, |x, y| (x - cx).hypot(y - cy) - r);
    // Arrow: a shaft and two wings meeting at the tip, in the color of the notice badges' labels.
    let (tip, base, wing) = (cy - 4.0, cy + 4.0, 3.2);
    fill_sdf(buf, cw, ch, bounds, colors.badge_text, 1.0, |x, y| {
        let shaft = sd_segment(x, y, cx, tip, cx, base);
        let left = sd_segment(x, y, cx - wing, tip + wing, cx, tip);
        let right = sd_segment(x, y, cx + wing, tip + wing, cx, tip);
        shaft.min(left).min(right) - 0.85
    });
}

// --- Close badge --------------------------------------------------------------

/// Vertical centre of the badges on the pill's top edge and their radius (window coordinates).
const BADGE_CY: f32 = (BUBBLE_MARGIN + 4) as f32;
const CLOSE_R: f32 = 8.0;
/// The mouse is over the bubble, and over its close badge.
static BUBBLE_HOVER: AtomicBool = AtomicBool::new(false);
static CLOSE_HOVER: AtomicBool = AtomicBool::new(false);

/// Horizontal centre of the close badge. It sits on the top-right edge of a pill of
/// `pill_width` and is shown only while the mouse is over the bubble.
fn close_badge_cx(pill_width: i32) -> f32 {
    (BUBBLE_MARGIN + pill_width - 12) as f32
}

/// True when (x, y) in bubble window coordinates hits the close badge. The hit
/// area is a little larger than the badge, which is small.
pub(crate) fn bubble_close_hit(pill_width: i32, x: i32, y: i32) -> bool {
    (x as f32 + 0.5 - close_badge_cx(pill_width)).hypot(y as f32 + 0.5 - BADGE_CY) <= CLOSE_R + 2.0
}

/// Round close badge with an ✕, red while the mouse is over it.
fn draw_close_badge(buf: &mut [u32], cw: i32, ch: i32, pill_width: i32, hot: bool) {
    let (cx, cy, r) = (close_badge_cx(pill_width), BADGE_CY, CLOSE_R);
    let colors = theme();
    let bounds = (cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0);
    // dark ring that separates the badge from the pill edge
    fill_sdf(buf, cw, ch, bounds, colors.badge_ring, 0.9, |x, y| (x - cx).hypot(y - cy) - (r + 1.2));
    let (fill, cross) = if hot {
        (colors.close_hot, colors.badge_glyph_hot)
    } else {
        (colors.badge_fill, colors.badge_glyph)
    };
    fill_sdf(buf, cw, ch, bounds, fill, 1.0, |x, y| (x - cx).hypot(y - cy) - r);
    let arm = 3.0;
    fill_sdf(buf, cw, ch, bounds, cross, 1.0, |x, y| {
        let a = sd_segment(x, y, cx - arm, cy - arm, cx + arm, cy + arm);
        let b = sd_segment(x, y, cx - arm, cy + arm, cx + arm, cy - arm);
        a.min(b) - 0.85
    });
}

// --- Record badge -------------------------------------------------------------

/// The mouse is over the record badge.
static RECORD_HOVER: AtomicBool = AtomicBool::new(false);

/// Horizontal centre of the record badge: left of the close badge on the pill's top
/// edge, with the same radius. Like the close badge it is shown only while the mouse
/// is over the bubble. The hit areas of both badges are 2 px apart.
fn record_badge_cx(pill_width: i32) -> f32 {
    close_badge_cx(pill_width) - 22.0
}

/// True when (x, y) in bubble window coordinates hits the record badge.
pub(crate) fn bubble_record_hit(pill_width: i32, x: i32, y: i32) -> bool {
    (x as f32 + 0.5 - record_badge_cx(pill_width)).hypot(y as f32 + 0.5 - BADGE_CY) <= CLOSE_R + 2.0
}

/// Round badge that starts or stops the dictation: a red dot while idle and a
/// square while recording. Its background lightens while the mouse is over it.
fn draw_record_badge(buf: &mut [u32], cw: i32, ch: i32, pill_width: i32, recording: bool, hot: bool) {
    let (cx, cy, r) = (record_badge_cx(pill_width), BADGE_CY, CLOSE_R);
    let colors = theme();
    let bounds = (cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0);
    // dark ring that separates the badge from the pill edge
    fill_sdf(buf, cw, ch, bounds, colors.badge_ring, 0.9, |x, y| (x - cx).hypot(y - cy) - (r + 1.2));
    let fill = if hot { colors.badge_fill_hot } else { colors.badge_fill };
    fill_sdf(buf, cw, ch, bounds, fill, 1.0, |x, y| (x - cx).hypot(y - cy) - r);
    if recording {
        // Stop: a square with slightly rounded corners.
        let (half, corner) = (3.2, 0.8);
        let glyph = if hot { colors.badge_glyph_hot } else { colors.badge_glyph };
        fill_sdf(buf, cw, ch, bounds, glyph, 1.0, |x, y| {
            let dx = (x - cx).abs() - (half - corner);
            let dy = (y - cy).abs() - (half - corner);
            dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - corner
        });
    } else {
        // Start: the red of the recording status dot.
        let glyph = if hot { colors.recording_hot } else { colors.recording };
        fill_sdf(buf, cw, ch, bounds, glyph, 1.0, |x, y| (x - cx).hypot(y - cy) - 3.2);
    }
}

/// WM_MOUSEMOVE on the bubble: show the record and close badges and highlight
/// the one under the mouse. Asks for WM_MOUSELEAVE so the badges disappear again.
pub(crate) unsafe fn bubble_mouse_move(hwnd: HWND, x: i32, y: i32) {
    if !BUBBLE_HOVER.swap(true, Ordering::SeqCst) {
        let mut track = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut track);
        render_bubble(hwnd);
    }
    let pill_width = pill_width(current_display());
    let hot = bubble_close_hit(pill_width, x, y);
    if CLOSE_HOVER.swap(hot, Ordering::SeqCst) != hot {
        render_bubble(hwnd);
    }
    let record_hot = bubble_record_hit(pill_width, x, y);
    if RECORD_HOVER.swap(record_hot, Ordering::SeqCst) != record_hot {
        render_bubble(hwnd);
        refresh_bubble_tooltip(hwnd);
    }
    let update_hot = UPDATE_BADGE_SHOWN.load(Ordering::SeqCst) && bubble_update_hit(x, y);
    if UPDATE_HOVER.swap(update_hot, Ordering::SeqCst) != update_hot {
        render_bubble(hwnd);
        refresh_bubble_tooltip(hwnd);
    }
}

/// WM_MOUSELEAVE on the bubble: hide the record and close badges.
pub(crate) unsafe fn bubble_mouse_leave(hwnd: HWND) {
    BUBBLE_HOVER.store(false, Ordering::SeqCst);
    CLOSE_HOVER.store(false, Ordering::SeqCst);
    let record_was_hot = RECORD_HOVER.swap(false, Ordering::SeqCst);
    if UPDATE_HOVER.swap(false, Ordering::SeqCst) || record_was_hot {
        refresh_bubble_tooltip(hwnd);
    }
    render_bubble(hwnd);
}

/// What `paint_bubble_into` draws.
pub(crate) struct BubbleLook<'a> {
    pub(crate) pill_width: i32,
    /// One level per bar, oldest first.
    pub(crate) waveform: &'a [f32],
    pub(crate) recording: bool,
    /// The dictation has stopped and its text is refined: the border and the dot
    /// take the accent color instead of the recording color.
    pub(crate) refining: bool,
    pub(crate) wave_enabled: bool,
    /// The dot turns amber and a crossed-out microphone replaces the waveform.
    pub(crate) mic_missing: bool,
    /// Opacity factor of the bars: 1 normally, less while ticker text covers them.
    pub(crate) wave_strength: f32,
    /// The tag of the active profile, drawn in a chip instead of the status dot.
    pub(crate) tag: Option<&'a str>,
}

/// Draw the bubble (shadow, glassy pill, status dot, waveform) into a premultiplied
/// pixel buffer. The bubble's margin box is placed at (ox, oy) so it can be composited
/// anywhere, which the live layered window and the asset exporter both use.
pub(crate) fn paint_bubble_into(buf: &mut [u32], cw: i32, ch: i32, ox: f32, oy: f32, look: &BubbleLook) {
    let BubbleLook {
        pill_width,
        waveform,
        recording,
        refining,
        wave_enabled,
        mic_missing,
        wave_strength,
        tag,
    } = *look;
    let px = ox + BUBBLE_MARGIN as f32;
    let py = oy + BUBBLE_MARGIN as f32;
    let pw = pill_width as f32;
    let ph = PILL_H as f32;
    let radius = ph / 2.0;
    let colors = theme();

    // soft drop shadow, nudged down a touch; it must stay within BUBBLE_MARGIN
    // (sides: 1 + blur = 9 px, bottom: 2 + blur = 10 px) or it gets clipped
    fill_shadow(buf, cw, ch, px - 1.0, py + 1.0, pw + 2.0, ph + 1.0, radius, 8.0, 0.45);

    // glassy pill body with a subtle top-to-bottom gradient
    fill_round_rect(buf, cw, ch, px, py, pw, ph, radius, colors.pill.0, colors.pill.1, 0.98);
    // faint inner highlight along the top edge
    fill_round_rect(
        buf,
        cw,
        ch,
        px + 2.0,
        py + 1.5,
        pw - 4.0,
        ph * 0.5,
        radius,
        (255, 255, 255),
        (255, 255, 255),
        colors.pill_sheen_alpha,
    );

    // A border around the pill while recording, in the accent color while refining.
    if recording {
        stroke_round_rect_inside(buf, cw, ch, (px, py, pw, ph), radius, 2.0, colors.pill_recording_border);
    } else if refining {
        stroke_round_rect_inside(buf, cw, ch, (px, py, pw, ph), radius, 2.0, colors.accent.0);
    }

    // The status mark on the left: the profile's tag chip, or a dot without a tag or
    // microphone. The chip keeps the dot's colors, but at full strength when idle,
    // so its label stays readable.
    let dot_r = STATUS_DOT_R;
    let dot_cx = px + STATUS_DOT_CX;
    let dot_cy = py + ph / 2.0;
    let tag = tag.filter(|_| !mic_missing);
    let (dot_col, dot_a) = if recording {
        (colors.recording, 0.95)
    } else if refining {
        (colors.accent.0, 0.95)
    } else if mic_missing {
        (colors.mic_missing, 0.95)
    } else if tag.is_some() {
        (colors.status_idle, 1.0)
    } else {
        (colors.status_idle, 0.7)
    };
    match tag {
        Some(tag) => {
            let chip = RectI {
                left: (px + TAG_CHIP_LEFT).round() as i32,
                top: (dot_cy - TAG_CHIP_H / 2.0).round() as i32,
                right: (px + TAG_CHIP_LEFT + tag_chip_width(tag)).round() as i32,
                bottom: (dot_cy + TAG_CHIP_H / 2.0).round() as i32,
            };
            let (x, y, w, h) = (chip.left as f32, chip.top as f32, (chip.right - chip.left) as f32, TAG_CHIP_H);
            fill_round_rect(buf, cw, ch, x, y, w, h, h / 2.0, dot_col, dot_col, dot_a);
            draw_chip_text(buf, cw, ch, tag, chip, colors.bubble_tag_text);
        }
        None => fill_round_rect(
            buf,
            cw,
            ch,
            dot_cx - dot_r,
            dot_cy - dot_r,
            dot_r * 2.0,
            dot_r * 2.0,
            dot_r,
            dot_col,
            dot_col,
            dot_a,
        ),
    }

    // The crossed-out microphone sits in the centre of the pill. The waveform fills the
    // remainder of the pill right of the status mark.
    if mic_missing {
        draw_mic_off(buf, cw, ch, px + pw / 2.0, py + ph / 2.0);
        return;
    }
    let active = recording && wave_enabled;
    draw_wave_bars(buf, cw, ch, waveform, active, wave_strength, px + status_mark_right(tag), px + pw, py, ph);
}

/// Draw `text` centred in `rect` in the tag font and `color`. GDI renders the text
/// white on black into a mask, whose brightness is the coverage.
fn draw_chip_text(buf: &mut [u32], cw: i32, ch: i32, text: &str, rect: RectI, color: Rgb) {
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let Some(mut mask) = (unsafe { Canvas::new(width, height) }) else {
        return;
    };
    mask.clear_transparent();
    unsafe {
        let old_font = SelectObject(mask.hdc, badge_font() as _);
        SetBkMode(mask.hdc, TRANSPARENT as i32);
        SetTextColor(mask.hdc, rgb(255, 255, 255));
        text_center(mask.hdc, text, RectI { left: 0, top: 0, right: width, bottom: height });
        SelectObject(mask.hdc, old_font);
        GdiFlush();
    }
    let (red, green, blue) = (color.0 as f32, color.1 as f32, color.2 as f32);
    for (index, pixel) in mask.pixels().iter().enumerate() {
        let cover = ((pixel >> 8) & 0xff) as f32 / 255.0;
        let (x, y) = (rect.left + index as i32 % width, rect.top + index as i32 / width);
        if cover > 0.0 && (0..cw).contains(&x) && (0..ch).contains(&y) {
            blend_px(buf, (y * cw + x) as usize, red, green, blue, cover);
        }
    }
}

/// Crossed-out microphone glyph, about 22 px tall, centred at (cx, cy).
fn draw_mic_off(buf: &mut [u32], cw: i32, ch: i32, cx: f32, cy: f32) {
    let color = theme().mic_missing;
    let alpha = 0.95;
    // capsule
    fill_round_rect(buf, cw, ch, cx - 4.0, cy - 11.0, 8.0, 13.0, 4.0, color, color, alpha);
    // holder: the lower half of a ring around the capsule
    let (ring_cy, ring_r) = (cy - 2.0, 7.5);
    fill_sdf(buf, cw, ch, (cx - 9.0, ring_cy, cx + 9.0, ring_cy + 9.0), color, alpha, |x, y| {
        let ring = ((x - cx).hypot(y - ring_cy) - ring_r).abs() - 0.9;
        ring.max(ring_cy - y)
    });
    // stand and foot
    fill_sdf(buf, cw, ch, (cx - 1.0, cy + 5.0, cx + 1.0, cy + 10.0), color, alpha, |x, y| {
        sd_segment(x, y, cx, cy + 6.0, cx, cy + 9.0) - 0.9
    });
    fill_sdf(buf, cw, ch, (cx - 5.0, cy + 8.0, cx + 5.0, cy + 11.0), color, alpha, |x, y| {
        sd_segment(x, y, cx - 3.5, cy + 9.5, cx + 3.5, cy + 9.5) - 0.9
    });
    // slash with a gap in the pill colour, so it reads as crossed out
    let (ax, ay, bx, by) = (cx - 8.0, cy - 11.0, cx + 8.0, cy + 10.0);
    let slash_box = (ax - 4.0, ay - 4.0, bx + 4.0, by + 4.0);
    fill_sdf(buf, cw, ch, slash_box, theme().pill_gap, 1.0, |x, y| {
        sd_segment(x, y, ax, ay, bx, by) - 2.6
    });
    fill_sdf(buf, cw, ch, slash_box, color, alpha, |x, y| {
        sd_segment(x, y, ax, ay, bx, by) - 1.1
    });
}

// --- "No microphone" indicator ----------------------------------------------

/// Retry timer that reopens the microphone once one is back.
pub(crate) const MIC_RETRY_TIMER_ID: usize = 79;
pub(crate) const MIC_RETRY_INTERVAL_MS: u32 = 3000;
/// Tooltip control of the floating bubble (0 when it could not be created).
pub(crate) static BUBBLE_TOOLTIP: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    // The mic_error and the available update version the tray icon, the tooltips
    // and the retry timer last showed.
    static SHOWN_INDICATORS: RefCell<(Option<String>, Option<String>)> = const { RefCell::new((None, None)) };
}

/// Create the bubble's tooltip. It stays inactive while a microphone is available.
pub(crate) unsafe fn create_bubble_tooltip(bubble: HWND) {
    let controls = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_WIN95_CLASSES,
    };
    InitCommonControlsEx(&controls);
    let tooltip = CreateWindowExW(
        WS_EX_TOPMOST,
        TOOLTIPS_CLASSW,
        null(),
        WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        bubble,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    if tooltip == null_mut() {
        log_error("Could not create the tooltip of the bubble.");
        return;
    }
    let mut text = wide_null("");
    let info = bubble_tool_info(bubble, text.as_mut_ptr());
    SendMessageW(tooltip, TTM_ADDTOOLW, 0, &info as *const _ as LPARAM);
    SendMessageW(tooltip, TTM_SETMAXTIPWIDTH, 0, 360);
    SendMessageW(tooltip, TTM_ACTIVATE, 0, 0);
    BUBBLE_TOOLTIP.store(tooltip as isize, Ordering::SeqCst);
}

/// The bubble's only tool: the whole window, subclassed so the tooltip sees the mouse.
unsafe fn bubble_tool_info(bubble: HWND, text: *mut u16) -> TTTOOLINFOW {
    let mut info: TTTOOLINFOW = std::mem::zeroed();
    // Without lpReserved (the "V2" size): accepted by comctl32 5 and 6 alike. The
    // exe has no common controls 6 manifest, and version 5 rejects the full size.
    info.cbSize = (std::mem::size_of::<TTTOOLINFOW>() - std::mem::size_of::<*mut c_void>()) as u32;
    info.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
    info.hwnd = bubble;
    info.uId = bubble as usize;
    info.lpszText = text;
    info
}

/// Bring the tray icon, both tooltips and the retry timer in line with
/// `UiState::mic_error` and the available update. Runs on the UI thread after
/// every UI update.
pub(crate) unsafe fn sync_indicators(hwnd: HWND) {
    let Some(app) = APP.get() else {
        return;
    };
    let (error, recording) = {
        let ui = lock_ui(app);
        (ui.mic_error.clone(), ui.recording)
    };
    let update = pending_update_version(app);
    let shown_now = (error.clone(), update.clone());
    let changed = SHOWN_INDICATORS.with(|shown| {
        let mut shown = shown.borrow_mut();
        if *shown == shown_now {
            false
        } else {
            *shown = shown_now;
            true
        }
    });
    if !changed {
        return;
    }

    update_tray_tooltip(hwnd, error.as_deref(), update.as_deref());
    if !recording {
        update_tray_icon(hwnd, make_tray_icon(0.0, false, error.is_some(), update.is_some()));
    }
    refresh_bubble_tooltip(hwnd);

    if error.is_some() {
        SetTimer(hwnd, MIC_RETRY_TIMER_ID, MIC_RETRY_INTERVAL_MS, None);
    } else {
        KillTimer(hwnd, MIC_RETRY_TIMER_ID);
    }
}

/// The bubble's tooltip has a single tool, the whole window. It names the action
/// of the record badge while the mouse is over it, the available update while the
/// mouse is over the update badge, else the reason for a missing microphone, and
/// stays off otherwise.
unsafe fn refresh_bubble_tooltip(hwnd: HWND) {
    let tooltip = BUBBLE_TOOLTIP.load(Ordering::SeqCst) as HWND;
    let Some(app) = APP.get() else {
        return;
    };
    if tooltip == null_mut() {
        return;
    }
    let update = pending_update_version(app).filter(|_| UPDATE_HOVER.load(Ordering::SeqCst));
    let recording = app.recording.load(Ordering::SeqCst);
    let text = match (update, lock_ui(app).mic_error.clone()) {
        _ if RECORD_HOVER.load(Ordering::SeqCst) => {
            if recording { "Stop dictation" } else { "Start dictation" }.to_string()
        }
        (Some(version), _) => format!("Update to {version} available. Click for details."),
        (None, Some(reason)) => format!(
            "No microphone available\r\nReason: {reason}\r\n\r\n\
             Connect or enable a microphone (Windows Settings > System > Sound > Input). \
             It is picked up automatically."
        ),
        (None, None) => String::new(),
    };
    let mut wide = wide_null(&text);
    let info = bubble_tool_info(hwnd, wide.as_mut_ptr());
    SendMessageW(tooltip, TTM_UPDATETIPTEXTW, 0, &info as *const _ as LPARAM);
    SendMessageW(tooltip, TTM_ACTIVATE, usize::from(!text.is_empty()), 0);
}

/// Mirrored, rounded, anti-aliased waveform bars centred in the pill, one per level
/// in `wave`, with their opacity scaled by `strength`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_wave_bars(
    buf: &mut [u32],
    cw: i32,
    ch: i32,
    wave: &[f32],
    active: bool,
    strength: f32,
    left_edge: f32,
    pill_right: f32,
    py: f32,
    ph: f32,
) {
    let n = wave.len().max(1);
    let area_left = left_edge + (WAVE_LEFT_INSET - STATUS_DOT_CX - STATUS_DOT_R);
    let area_right = pill_right - WAVE_RIGHT_INSET;
    let area_w = (area_right - area_left).max(1.0);
    let pitch = area_w / n as f32;
    let bw = (pitch * 0.55).clamp(2.0, 4.0);
    let cy = py + ph / 2.0;
    let max_half = ph / 2.0 - 8.0;
    let min_half = 1.3;
    let (top, bot) = if active { theme().wave_active } else { theme().wave_idle };
    let alpha = (if active { 0.97 } else { 0.5 }) * strength;
    for (i, &lvl) in wave.iter().enumerate() {
        let v = if active { lvl.clamp(0.0, 1.0) } else { 0.0 };
        let half = (v * max_half).max(min_half);
        let cx = area_left + pitch * (i as f32 + 0.5);
        let x = cx - bw / 2.0;
        fill_round_rect(buf, cw, ch, x, cy - half, bw, half * 2.0, bw / 2.0, top, bot, alpha);
    }
}

pub(crate) unsafe fn paint(hwnd: HWND) {
    // Bubble content is delivered by UpdateLayeredWindow, not GDI. Validate the
    // paint cycle and push a fresh frame so it stays correct after restores.
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    BeginPaint(hwnd, &mut ps);
    EndPaint(hwnd, &ps);
    render_bubble(hwnd);
}

pub(crate) static ANIM_TICK: AtomicUsize = AtomicUsize::new(0);
pub(crate) static TRAY_ANIMATING: AtomicBool = AtomicBool::new(false);

/// 30 fps UI-thread heartbeat: scroll the waveform, repaint the bubble when there
/// is motion, and pulse the tray icon while recording. Keeps all GDI on the UI
/// thread; the audio thread only feeds levels.
pub(crate) unsafe fn on_anim_tick(hwnd: HWND) {
    let Some(app) = APP.get() else {
        return;
    };
    let settings = settings_snapshot(app);
    let display = settings.bubble_display;
    let peak = advance_waveform(app, wave_bar_count(pill_width(display)));
    let ticker_moving = advance_ticker(app, display);
    let (recording, refining, silent_for, switching) = {
        let ui = lock_ui(app);
        // A little longer than the switch message, for the frame without it.
        let switching = ui.profile_notice.is_some_and(|at| at.elapsed() < PROFILE_NOTICE_DURATION + Duration::from_millis(200));
        (ui.recording, ui.refining, ui.last_voice.elapsed(), switching)
    };

    // Auto-stop after a stretch of silence so a forgotten recording cannot run
    // forever (and let the model's audio buffer grow without bound). Optional.
    let auto_stop_secs = settings.silence_auto_stop_secs;
    if recording && auto_stop_secs > 0 && silent_for >= Duration::from_secs(auto_stop_secs) {
        stop_recording(app);
        update_ui(app, |ui| {
            ui.status = format!("Auto-stopped after {} of silence.", silence_auto_stop_label(auto_stop_secs));
        });
        return;
    }

    // The refining text pulses and the switch message fades, so they need frames in both displays.
    let animating = recording || refining || switching || peak > 0.004 || ticker_moving;
    if settings.show_floating_bubble && IsWindowVisible(hwnd) != 0 && animating {
        render_bubble(hwnd);
    }

    let tick = ANIM_TICK.fetch_add(1, Ordering::Relaxed);
    if recording && settings.tray_waveform_enabled {
        if tick % 3 == 0 {
            let level = lock_ui(app).current_level;
            update_tray_icon(hwnd, make_tray_icon(level, true, false, pending_update_version(app).is_some()));
        }
        TRAY_ANIMATING.store(true, Ordering::Relaxed);
    } else if TRAY_ANIMATING.swap(false, Ordering::Relaxed) {
        // Recording just ended (or animation was switched off): settle to idle.
        update_tray_icon(hwnd, make_idle_tray_icon(app));
    }
}

/// The work area (screen minus taskbar) of the monitor containing `point`, or
/// the primary monitor's for None.
pub(crate) unsafe fn work_area(point: Option<POINT>) -> RECT {
    let monitor = match point {
        Some(point) => MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST),
        None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
    };
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if monitor != null_mut() && GetMonitorInfoW(monitor, &mut info) != 0 {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

/// Move the floating bubble to its preset position on the primary monitor.
pub(crate) unsafe fn place_window(hwnd: HWND) {
    let (position, display) = APP
        .get()
        .map(|app| {
            let settings = settings_snapshot(app);
            (settings.bubble_position, settings.bubble_display)
        })
        .unwrap_or_default();
    // The ticker display is wider. At a right or center preset it grows to the left.
    let width = window_width(display);
    let work = work_area(None);
    // Margin between the visible pill and the screen edge / taskbar. The window
    // is BUBBLE_MARGIN larger than the pill on every side (transparent shadow
    // room), so the window itself sits that much closer; with PILL_GAP equal to
    // BUBBLE_MARGIN the window edge lands exactly on the work-area edge.
    const PILL_GAP: i32 = 10;
    const GAP: i32 = PILL_GAP - BUBBLE_MARGIN;
    let x = match position {
        BubblePosition::TopLeft | BubblePosition::BottomLeft => work.left + GAP,
        BubblePosition::TopCenter | BubblePosition::BottomCenter => {
            work.left + (work.right - work.left - width) / 2
        }
        BubblePosition::TopRight | BubblePosition::BottomRight => work.right - width - GAP,
    };
    let y = match position {
        BubblePosition::TopLeft | BubblePosition::TopCenter | BubblePosition::TopRight => work.top + GAP,
        _ => work.bottom - HEIGHT - GAP,
    };
    // Position only — visibility is controlled separately so the first frame is
    // rendered (via UpdateLayeredWindow) before the window is shown.
    SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, HEIGHT, SWP_NOACTIVATE);
}

/// A zero-size rectangle at the mouse cursor.
pub(crate) unsafe fn cursor_rect() -> RECT {
    let mut point: POINT = std::mem::zeroed();
    GetCursorPos(&mut point);
    RECT {
        left: point.x,
        top: point.y,
        right: point.x,
        bottom: point.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a premultiplied pixel is clearly the amber of the "no microphone" state.
    /// The pill body is bluish gray and the shadow black, so neither passes.
    fn is_amber(pixel: u32) -> bool {
        let red = ((pixel >> 16) & 0xff) as i32;
        let blue = (pixel & 0xff) as i32;
        red - blue > 100
    }

    #[test]
    fn no_microphone_icon_is_centred_in_the_pill() {
        for display in BubbleDisplay::ALL {
            let (pill_width, width) = (pill_width(display), window_width(display));
            let mut buffer = vec![0u32; (width * HEIGHT) as usize];
            let wave = vec![0.0; wave_bar_count(pill_width)];
            let look = BubbleLook {
                pill_width,
                waveform: &wave,
                recording: false,
                refining: false,
                wave_enabled: true,
                mic_missing: true,
                wave_strength: 1.0,
                tag: None,
            };
            paint_bubble_into(&mut buffer, width, HEIGHT, 0.0, 0.0, &look);
            let amber = |x: i32, y: i32| is_amber(buffer[(y * width + x) as usize]);
            let column_has_amber = |x: i32| (0..HEIGHT).any(|y| amber(x, y));

            // The amber status dot comes first from the left. The icon starts after the first
            // column without amber that follows it.
            let dot_start = (0..width).find(|&x| column_has_amber(x)).expect("Status dot not found.");
            let dot_end = (dot_start..width).find(|&x| !column_has_amber(x)).expect("Status dot never ends.");

            let (mut left, mut right, mut top, mut bottom) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
            for y in 0..HEIGHT {
                for x in dot_end..width {
                    if amber(x, y) {
                        left = left.min(x);
                        right = right.max(x);
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(left <= right, "No microphone icon found right of the status dot ({display:?}).");

            let icon_centre_x = (left + right + 1) as f32 / 2.0;
            let icon_centre_y = (top + bottom + 1) as f32 / 2.0;
            let pill_centre_x = BUBBLE_MARGIN as f32 + pill_width as f32 / 2.0;
            let pill_centre_y = BUBBLE_MARGIN as f32 + PILL_H as f32 / 2.0;
            assert!(
                (icon_centre_x - pill_centre_x).abs() <= 1.0,
                "Icon centre x {icon_centre_x} is not the pill centre x {pill_centre_x} ({display:?})."
            );
            assert!(
                (icon_centre_y - pill_centre_y).abs() <= 1.0,
                "Icon centre y {icon_centre_y} is not the pill centre y {pill_centre_y} ({display:?})."
            );
        }
    }

    #[test]
    fn update_badge_fits_the_window_and_keeps_clear_of_the_close_badge() {
        for display in BubbleDisplay::ALL {
            let (pill_width, width) = (pill_width(display), window_width(display));
            let close_cx = close_badge_cx(pill_width);
            // Both badges, with their dark ring, lie inside the window.
            let reach = CLOSE_R + 2.0;
            assert!(UPDATE_CX - reach >= 0.0 && UPDATE_CY - reach >= 0.0);
            assert!(close_cx + reach <= width as f32 && BADGE_CY + reach <= HEIGHT as f32);

            // Their hit areas are far apart, so a click never reaches the wrong one.
            let (update_x, update_y) = (UPDATE_CX as i32, UPDATE_CY as i32);
            let (close_x, close_y) = (close_cx as i32, BADGE_CY as i32);
            assert!((close_cx - UPDATE_CX).hypot(BADGE_CY - UPDATE_CY) > 2.0 * reach + 20.0);
            assert!(bubble_update_hit(update_x, update_y) && !bubble_close_hit(pill_width, update_x, update_y));
            assert!(bubble_close_hit(pill_width, close_x, close_y) && !bubble_update_hit(close_x, close_y));

            // The badge paints only around its own centre: the accent circle with the arrow.
            let mut buffer = vec![0u32; (width * HEIGHT) as usize];
            draw_update_badge(&mut buffer, width, HEIGHT, false);
            for y in 0..HEIGHT {
                for x in 0..width {
                    if buffer[(y * width + x) as usize] != 0 {
                        let distance = (x as f32 + 0.5 - UPDATE_CX).hypot(y as f32 + 0.5 - UPDATE_CY);
                        assert!(distance <= CLOSE_R + 3.0, "Pixel {x},{y} is {distance} px from the badge centre.");
                    }
                }
            }
            let pixel = buffer[((update_y + 2) * width + update_x - 6) as usize];
            let (red, blue) = (((pixel >> 16) & 0xff) as i32, (pixel & 0xff) as i32);
            assert!(blue - red > 100, "The badge is not accent blue: {pixel:08x}.");
            assert_eq!(buffer[(close_y * width + close_x) as usize], 0, "The update badge reaches the close badge.");
        }
    }

    #[test]
    fn record_badge_sits_left_of_the_close_badge_without_overlapping_it() {
        for display in BubbleDisplay::ALL {
            let (pill_width, width) = (pill_width(display), window_width(display));
            let (record_cx, close_cx) = (record_badge_cx(pill_width), close_badge_cx(pill_width));
            let reach = CLOSE_R + 2.0;
            assert!(record_cx < close_cx);
            assert!(record_cx - reach > UPDATE_CX + reach, "The record badge reaches the update badge.");

            // The hit areas are disjoint, so a click never reaches the wrong badge.
            let (record_x, record_y) = (record_cx as i32, BADGE_CY as i32);
            let (close_x, close_y) = (close_cx as i32, BADGE_CY as i32);
            assert!(close_cx - record_cx > 2.0 * reach);
            assert!(bubble_record_hit(pill_width, record_x, record_y) && !bubble_close_hit(pill_width, record_x, record_y));
            assert!(bubble_close_hit(pill_width, close_x, close_y) && !bubble_record_hit(pill_width, close_x, close_y));

            let red_minus_blue = |pixel: u32| ((pixel >> 16) & 0xff) as i32 - (pixel & 0xff) as i32;
            for recording in [false, true] {
                let mut buffer = vec![0u32; (width * HEIGHT) as usize];
                draw_record_badge(&mut buffer, width, HEIGHT, pill_width, recording, false);
                for y in 0..HEIGHT {
                    for x in 0..width {
                        if buffer[(y * width + x) as usize] != 0 {
                            let distance = (x as f32 + 0.5 - record_cx).hypot(y as f32 + 0.5 - BADGE_CY);
                            assert!(distance <= CLOSE_R + 3.0, "Pixel {x},{y} is {distance} px from the badge centre.");
                        }
                    }
                }
                // A red dot while idle, a light gray square while recording. The pixel
                // near a corner of the square lies outside the dot.
                let centre = buffer[(record_y * width + record_x) as usize];
                let corner = buffer[((record_y + 2) * width + record_x + 2) as usize];
                if recording {
                    assert!(red_minus_blue(centre).abs() < 40, "The stop square is not gray: {centre:08x}.");
                    assert!(corner & 0xff > 180, "The stop square has no corner: {corner:08x}.");
                } else {
                    assert!(red_minus_blue(centre) > 100, "The start dot is not red: {centre:08x}.");
                    assert!(corner & 0xff < 120, "The start dot is square: {corner:08x}.");
                }
            }
        }
    }

    #[test]
    fn wider_pills_get_more_bars_at_the_same_spacing() {
        assert_eq!(wave_bar_count(PILL_W), WAVE_BARS);
        assert_eq!(wave_bar_count(TICKER_PILL_W), 53);
        assert_eq!(window_width(BubbleDisplay::Waveform), WIDTH);
        assert_eq!(window_width(BubbleDisplay::Ticker), TICKER_PILL_W + 2 * BUBBLE_MARGIN);
    }

    #[test]
    fn ticker_trims_the_first_piece_and_fades_after_the_hold_time() {
        let mut ticker = Ticker::default();
        ticker.push(" Hello");
        ticker.push(" world");
        assert_eq!(ticker.text, "Hello world");

        let stopped = Instant::now();
        assert_eq!(ticker.alpha(stopped), 1.0);
        ticker.stopped_at = Some(stopped);
        assert_eq!(ticker.alpha(stopped + TICKER_HOLD), 1.0);
        let halfway = ticker.alpha(stopped + TICKER_HOLD + TICKER_FADE / 2);
        assert!((halfway - 0.5).abs() < 0.01, "Halfway through the fade the alpha is {halfway}.");
        assert_eq!(ticker.alpha(stopped + TICKER_HOLD + TICKER_FADE), 0.0);

        ticker.clear();
        assert!(ticker.text.is_empty() && ticker.stopped_at.is_none());
    }

    #[test]
    fn ticker_text_stays_inside_its_area_and_fades_at_the_edges() {
        let width = window_width(BubbleDisplay::Ticker);
        let text = "The quick brown fox jumps over the lazy dog and keeps on running";
        let text_width = unsafe { text_width_in(ticker_font(), text) } as f32;
        let area_width = TICKER_PILL_W as f32 - TICKER_LEFT_INSET - TICKER_RIGHT_INSET;
        assert!(text_width > area_width, "The test text must be wider than the ticker.");
        let mut buffer = vec![0u32; (width * HEIGHT) as usize];
        draw_ticker_text(&mut buffer, width, HEIGHT, text, text_width, 1.0, None);

        let left = BUBBLE_MARGIN as f32 + TICKER_LEFT_INSET;
        let right = BUBBLE_MARGIN as f32 + TICKER_PILL_W as f32 - TICKER_RIGHT_INSET;
        let alpha = |x: i32, y: i32| buffer[(y * width + x) as usize] >> 24;
        let column_alpha = |x: i32| (0..HEIGHT).map(|y| alpha(x, y)).max().unwrap_or(0);
        for x in 0..width {
            let centre = x as f32 + 0.5;
            if centre <= left || centre >= right {
                assert_eq!(column_alpha(x), 0, "Column {x} is outside the ticker area but painted.");
            }
        }
        // The middle is fully opaque where a glyph is, the edges are faded.
        let middle = ((left + right) / 2.0) as i32;
        let strongest_middle = (middle - 20..middle + 20).map(column_alpha).max().unwrap_or(0);
        assert!(strongest_middle > 230, "The text in the middle is too faint: {strongest_middle}.");
        let strongest_edge = column_alpha(left.ceil() as i32).max(column_alpha(right.floor() as i32 - 1));
        assert!(strongest_edge < 40, "The text is not faded at the edges: {strongest_edge}.");
    }

    #[test]
    fn the_last_word_is_fully_visible_once_the_text_has_caught_up() {
        let width = window_width(BubbleDisplay::Ticker);
        let text = "while I speak";
        let text_width = unsafe { text_width_in(ticker_font(), text) } as f32;
        let mut buffer = vec![0u32; (width * HEIGHT) as usize];
        draw_ticker_text(&mut buffer, width, HEIGHT, text, text_width, 1.0, None);

        // The final glyph ends at the resting point, left of the fade zone, so its
        // columns are drawn at full strength.
        let alpha = |x: i32, y: i32| buffer[(y * width + x) as usize] >> 24;
        let column_alpha = |x: i32| (0..HEIGHT).map(|y| alpha(x, y)).max().unwrap_or(0);
        let end = ticker_text_end().round() as i32;
        let last_glyph = (end - 6..end).map(column_alpha).max().unwrap_or(0);
        assert!(last_glyph > 230, "The end of the last word is faded: {last_glyph}.");
        // Nothing but the halo reaches into the fade zone.
        let right = BUBBLE_MARGIN as f32 + TICKER_PILL_W as f32 - TICKER_RIGHT_INSET;
        for x in end + TICKER_HALO_RADIUS + 2..right.ceil() as i32 {
            assert_eq!(column_alpha(x), 0, "Column {x} right of the resting text is painted.");
        }
    }

    #[test]
    fn the_refining_text_is_centred_in_both_displays_and_pulses() {
        for display in [BubbleDisplay::Waveform, BubbleDisplay::Ticker] {
            let width = window_width(display);
            let mut buffer = vec![0u32; (width * HEIGHT) as usize];
            draw_refining_text(&mut buffer, width, HEIGHT, display, 1.0, None);
            let column_alpha = |x: i32| (0..HEIGHT).map(|y| buffer[(y * width + x) as usize] >> 24).max().unwrap_or(0);
            let first = (0..width).find(|&x| column_alpha(x) > 0).expect("The refining text is drawn.");
            let last = (0..width).rev().find(|&x| column_alpha(x) > 0).expect("The refining text is drawn.");

            // Centred on the pill, give or take a pixel of rounding.
            let text_centre = (first + last + 1) as f32 / 2.0;
            let pill_centre = BUBBLE_MARGIN as f32 + pill_width(display) as f32 / 2.0;
            assert!((text_centre - pill_centre).abs() <= 1.5, "{display:?}: text centre {text_centre}, pill centre {pill_centre}.");
            // Not cut off: even the halo, which is wider than the glyphs, ends inside the area.
            let area = TextArea::in_pill(pill_width(display), 0.0, None);
            assert!(first as f32 > area.left, "{display:?}: the text is cut off on the left at {first}.");
            assert!(((last + 1) as f32) < area.right,"{display:?}: the text is cut off on the right at {last}.");
            // Not faded at the edges.
            let strongest = (first..=last).map(column_alpha).max().unwrap_or(0);
            assert!(strongest > 230, "{display:?}: the text is too faint: {strongest}.");
        }
        assert_eq!(refining_text(BubbleDisplay::Waveform), "Refining");
        assert_eq!(refining_text(BubbleDisplay::Ticker), "Refining the text...");

        assert!((refining_alpha(Duration::ZERO) - 1.0).abs() < 1e-6, "The pulse starts at full strength.");
        let faintest = refining_alpha(REFINING_PULSE / 2);
        assert!((faintest - 0.45).abs() < 1e-3, "Halfway through the pulse the alpha is {faintest}.");
        for step in 0..32 {
            let alpha = refining_alpha(REFINING_PULSE * step / 16);
            assert!((0.45 - 1e-3..=1.0 + 1e-6).contains(&alpha), "Alpha {alpha} is out of range.");
        }
    }
}

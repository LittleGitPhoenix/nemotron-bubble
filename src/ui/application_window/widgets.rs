//! Building blocks shared by the tabs: toggle switches, buttons, segmented controls, dividers and section headings.

use crate::*;

// The layout of the scrolling tabs (Dictation, Settings) in content coordinates.
/// The heading of the first section, 14 px below the card's top edge.
pub(crate) const FIRST_SECTION_TOP: i32 = WINDOW_CARD_TOP + 14;
/// Height of a switch or drop-down row.
pub(crate) const OPTION_ROW_H: i32 = 49;
/// A section heading (title and detail line) before its rows.
pub(crate) const SECTION_HEADING_H: i32 = 46;
/// A title and detail line with a full-width control below them (see `section_track_rect`).
pub(crate) const SECTION_TRACK_H: i32 = 86;
/// Space between sections. The divider sits in its middle.
pub(crate) const SECTION_GAP: i32 = 14;

/// Title and detail line of a section that dividers separate from the others (its
/// control sits below them). The title stands out in the section color, semibold.
pub(crate) unsafe fn section_heading(dc: HDC, top: i32, title: &str, detail: &str) {
    section_heading_colored(dc, top, title, detail, theme().detail_text);
}

/// Like `section_heading`, with the detail line in `color`, e.g. for a note.
pub(crate) unsafe fn section_heading_colored(dc: HDC, top: i32, title: &str, detail: &str, color: Rgb) {
    let width = WINDOW_INNER_RIGHT - WINDOW_INNER_LEFT;
    section_title(dc, title, top, width);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(color));
    text_left(dc, detail, WINDOW_INNER_LEFT, top + 20, width, 18);
}

/// The title of a section at `top`, `width` wide, see `section_heading`.
pub(crate) unsafe fn section_title(dc: HDC, title: &str, top: i32, width: i32) {
    SelectObject(dc, heading_font() as _);
    SetTextColor(dc, colorref(theme().section_text));
    text_left(dc, title, WINDOW_INNER_LEFT, top, width, 20);
}

/// Title and detail line of a row whose control sits below them as wide as the card,
/// like the Microphone row on the Settings tab.
pub(crate) unsafe fn plain_heading(dc: HDC, top: i32, title: &str, detail: &str) {
    let width = WINDOW_INNER_RIGHT - WINDOW_INNER_LEFT;
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(theme().heading_text));
    text_left(dc, title, WINDOW_INNER_LEFT, top, width, 20);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(theme().detail_text));
    text_left(dc, detail, WINDOW_INNER_LEFT, top + 20, width, 18);
}

/// Title and detail line of a row at `row_top` whose control (a drop-down button or
/// a picker) sits on the right. The detail line is in `color`.
pub(crate) unsafe fn row_label_colored(dc: HDC, row_top: i32, title: &str, detail: &str, color: Rgb) {
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(theme().heading_text));
    text_left(dc, title, WINDOW_INNER_LEFT, row_top + 1, 200, 20);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(color));
    text_left(dc, detail, WINDOW_INNER_LEFT, row_top + 21, 200, 18);
}

/// Title and detail text of a toggle row at `rect` (the switch itself is drawn in pass 1).
pub(crate) unsafe fn draw_toggle_text(dc: HDC, row: &SettingRow, rect: RectI) {
    SelectObject(dc, ui_font() as _);
    SetTextColor(dc, colorref(theme().heading_text));
    text_left(dc, row.title, rect.left + 8, rect.top + 1, 232, 20);
    SelectObject(dc, small_font() as _);
    SetTextColor(dc, colorref(theme().detail_text));
    text_left(dc, row.detail, rect.left + 8, rect.top + 21, 248, 18);
}

/// Dark rounded track behind a segmented control.
pub(crate) fn draw_segment_track(buf: &mut [u32], cw: i32, ch: i32, track: RectI) {
    let (top, bottom) = theme().segment_track;
    fill_round_rect(
        buf,
        cw,
        ch,
        track.left as f32,
        track.top as f32,
        (track.right - track.left) as f32,
        (track.bottom - track.top) as f32,
        13.0,
        top,
        bottom,
        1.0,
    );
}

/// Thin horizontal line between sections of a tab.
pub(crate) fn draw_divider(buf: &mut [u32], cw: i32, ch: i32, y: i32) {
    let width = (WINDOW_INNER_RIGHT - WINDOW_INNER_LEFT) as f32;
    let line = theme().line;
    fill_round_rect(buf, cw, ch, WINDOW_INNER_LEFT as f32, y as f32, width, 1.0, 0.0, line, line, 1.0);
}

/// Anti-aliased toggle switch (track + knob) inside a settings row.
pub(crate) fn draw_toggle(buf: &mut [u32], cw: i32, ch: i32, row: RectI, enabled: bool) {
    let w = 46.0;
    let h = 24.0;
    let x = (row.right - 50) as f32;
    let y = (row.top + 10) as f32;
    let colors = theme();
    let (track_top, track_bot) = if enabled { colors.toggle_on } else { colors.toggle_off };
    fill_round_rect(buf, cw, ch, x, y, w, h, h / 2.0, track_top, track_bot, 1.0);

    let kr = 9.0;
    let ky = y + h / 2.0;
    let kx = if enabled { x + w - kr - 3.0 } else { x + kr + 3.0 };
    // subtle knob shadow then the knob
    fill_round_rect(buf, cw, ch, kx - kr, ky - kr + 1.0, kr * 2.0, kr * 2.0, kr, (0, 0, 0), (0, 0, 0), 0.20);
    fill_round_rect(buf, cw, ch, kx - kr, ky - kr, kr * 2.0, kr * 2.0, kr, colors.toggle_knob.0, colors.toggle_knob.1, 1.0);
}

/// Anti-aliased button background. Primary buttons get the accent gradient.
pub(crate) fn draw_button_bg(buf: &mut [u32], cw: i32, ch: i32, rect: RectI, primary: bool) {
    let x = rect.left as f32;
    let y = rect.top as f32;
    let w = (rect.right - rect.left) as f32;
    let h = (rect.bottom - rect.top) as f32;
    let ((top, bot), _) = theme().button_colors(primary);
    fill_round_rect(buf, cw, ch, x, y, w, h, 13.0, top, bot, 1.0);
}

/// A full-width segmented-control track below a section's title and detail line.
pub(crate) fn section_track_rect(section_top: i32) -> RectI {
    RectI {
        left: WINDOW_INNER_LEFT,
        top: section_top + 44,
        right: WINDOW_INNER_RIGHT,
        bottom: section_top + 76,
    }
}

/// Segment `index` of `count` equal segments within `track`.
pub(crate) fn segment_rect(track: RectI, index: usize, count: usize) -> RectI {
    let width = (track.right - track.left) / count as i32;
    let left = track.left + index as i32 * width;
    let right = if index + 1 == count { track.right } else { left + width };
    RectI {
        left,
        top: track.top,
        right,
        bottom: track.bottom,
    }
}


// The scrollbar sits in the card's right padding, 12 px right of the content, so rows
// that end at WINDOW_INNER_RIGHT keep a visible gap to it.
pub(crate) const SCROLLBAR_X: i32 = WINDOW_INNER_RIGHT + 12;
pub(crate) const SCROLLBAR_WIDTH: i32 = 4;
const SCROLLBAR_MIN_THUMB_H: f32 = 24.0;

/// A thin vertical scrollbar: where its track is and what it scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scrollbar {
    pub(crate) track_top: i32,
    pub(crate) track_h: i32,
    /// Height of the visible part of the content.
    pub(crate) view_h: i32,
    pub(crate) content_h: i32,
    pub(crate) scroll: i32,
}

impl Scrollbar {
    /// Only content taller than the view has a scrollbar.
    pub(crate) fn visible(&self) -> bool {
        self.content_h > self.view_h
    }

    fn max_scroll(&self) -> i32 {
        (self.content_h - self.view_h).max(0)
    }

    fn thumb_h(&self) -> f32 {
        let track_h = self.track_h as f32;
        (track_h * self.view_h as f32 / self.content_h.max(1) as f32)
            .max(SCROLLBAR_MIN_THUMB_H)
            .min(track_h)
    }

    /// Top and height of the thumb.
    pub(crate) fn thumb(&self) -> (f32, f32) {
        let thumb_h = self.thumb_h();
        let max = self.max_scroll();
        let progress = if max == 0 { 0.0 } else { self.scroll.clamp(0, max) as f32 / max as f32 };
        (self.track_top as f32 + (self.track_h as f32 - thumb_h) * progress, thumb_h)
    }

    /// The track as a hit-test rectangle.
    pub(crate) fn track_rect(&self) -> RectI {
        RectI {
            left: SCROLLBAR_X,
            top: self.track_top,
            right: SCROLLBAR_X + SCROLLBAR_WIDTH - 1,
            bottom: self.track_top + self.track_h - 1,
        }
    }

    /// The scroll offset that puts the thumb's top at `thumb_top`, clamped to the content.
    pub(crate) fn scroll_for_thumb_top(&self, thumb_top: f32) -> i32 {
        let free = self.track_h as f32 - self.thumb_h();
        if free <= 0.0 {
            return 0;
        }
        let progress = (thumb_top - self.track_top as f32) / free;
        ((progress * self.max_scroll() as f32).round() as i32).clamp(0, self.max_scroll())
    }
}

/// Draw `bar` (track and thumb) when its content is taller than the view.
pub(crate) fn draw_scrollbar(buf: &mut [u32], cw: i32, ch: i32, bar: &Scrollbar) {
    if !bar.visible() {
        return;
    }
    let (thumb_top, thumb_h) = bar.thumb();
    let (track, thumb) = (theme().scrollbar_track, theme().scrollbar_thumb);
    let (x, width) = (SCROLLBAR_X as f32, SCROLLBAR_WIDTH as f32);
    fill_round_rect(buf, cw, ch, x, bar.track_top as f32, width, bar.track_h as f32, 2.0, track, track, 1.0);
    fill_round_rect(buf, cw, ch, x, thumb_top, width, thumb_h, 2.0, thumb, thumb, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(scroll: i32) -> Scrollbar {
        Scrollbar { track_top: 100, track_h: 400, view_h: 424, content_h: 1000, scroll }
    }

    #[test]
    fn the_thumb_maps_back_to_its_scroll_offset() {
        for scroll in [0, 1, 123, 300, 575, 576] {
            let bar = bar(scroll);
            let (thumb_top, _) = bar.thumb();
            assert_eq!(bar.scroll_for_thumb_top(thumb_top), scroll);
        }
    }

    #[test]
    fn dragging_the_thumb_past_the_track_clamps_the_scroll() {
        let bar = bar(200);
        assert_eq!(bar.scroll_for_thumb_top(-500.0), 0);
        assert_eq!(bar.scroll_for_thumb_top(5000.0), 576);
    }

    #[test]
    fn the_thumb_stays_inside_the_track() {
        for scroll in [0, 576, 9999] {
            let bar = bar(scroll);
            let (thumb_top, thumb_h) = bar.thumb();
            assert!(thumb_top >= 100.0 && thumb_top + thumb_h <= 500.0, "scroll {scroll}");
        }
    }
}

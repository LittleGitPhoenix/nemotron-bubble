//! Color themes. Every color of the bubble, the application window, the popup menus and
//! the tray icon comes from the active `Theme`, so a theme change only has to repaint.

use crate::*;

/// A vertical gradient from the first (top) to the second (bottom) color. Flat themes
/// use the same color twice.
pub(crate) type Gradient = (Rgb, Rgb);

/// The colors of one theme, by role.
pub(crate) struct Theme {
    // --- application window: surfaces and lines ---
    pub(crate) window_background: Gradient,
    pub(crate) card: Gradient,
    /// Dividers and the baseline of the tab bar.
    pub(crate) line: Rgb,
    /// The border along the inner edge of the application window, if the theme has one.
    pub(crate) window_border: Option<Rgb>,
    /// The title mark, the underline of the active tab, the selected bubble position
    /// and the filled part of progress bars.
    pub(crate) accent: Gradient,

    // --- application window: texts ---
    pub(crate) title_text: Rgb,
    /// Titles of rows.
    pub(crate) heading_text: Rgb,
    /// Titles of the sections that dividers separate, e.g. on the Dictation tab. They
    /// are drawn semibold (`heading_font`).
    pub(crate) section_text: Rgb,
    /// The active tab, values and the labels of normal buttons.
    pub(crate) bright_text: Rgb,
    /// The detail line below a row's title.
    pub(crate) detail_text: Rgb,
    /// The status line, inactive tabs and secondary lines of the update panel.
    pub(crate) status_text: Rgb,
    /// The own version in the footer and the arrow between two versions.
    pub(crate) faint_text: Rgb,
    pub(crate) disabled_text: Rgb,
    /// Unselected segments and the texts of the model notice.
    pub(crate) soft_text: Rgb,
    /// Less important button labels (Later) and submenu chevrons.
    pub(crate) muted_text: Rgb,
    /// The dictated text in the History tab.
    pub(crate) content_text: Rgb,
    /// Links and the check marks of menu entries.
    pub(crate) link_text: Rgb,
    /// "A newer version is available" lines.
    pub(crate) info_text: Rgb,
    pub(crate) success_text: Rgb,
    /// Icons that add something, like the + of the Profiles section.
    pub(crate) add_icon: Rgb,
    pub(crate) error_text: Rgb,
    /// The ✕ in the window header.
    pub(crate) close_glyph: Rgb,
    /// The trash glyph of the History tab.
    pub(crate) icon_glyph: Rgb,
    /// The copy glyph in front of a history entry.
    pub(crate) copy_glyph: Rgb,
    /// The tag of a profile on the Dictation tab and in the menus: fill and label.
    pub(crate) tag_fill: Rgb,
    pub(crate) tag_text: Rgb,

    // --- controls ---
    pub(crate) button: Gradient,
    pub(crate) button_primary: Gradient,
    /// The label on a primary button.
    pub(crate) button_primary_text: Rgb,
    /// Track behind a segmented control.
    pub(crate) segment_track: Gradient,
    pub(crate) scrollbar_track: Rgb,
    pub(crate) scrollbar_thumb: Rgb,
    /// The empty part of a progress bar on the card.
    pub(crate) progress_track: Rgb,
    /// The empty part of a progress bar in the update panel.
    pub(crate) panel_progress_track: Rgb,
    pub(crate) toggle_on: Gradient,
    pub(crate) toggle_off: Gradient,
    pub(crate) toggle_knob: Gradient,
    pub(crate) picker_frame: Rgb,
    pub(crate) picker_screen: Rgb,

    // --- overlays: model notice, update panel and the footer pill ---
    pub(crate) scrim: Rgb,
    pub(crate) scrim_alpha: f32,
    pub(crate) callout_fill: Rgb,
    /// Rings, badges and pointer of the model notice.
    pub(crate) notice_accent: Rgb,
    pub(crate) notice_border: Rgb,
    /// The labels on the badges of the model notice.
    pub(crate) badge_text: Rgb,
    /// Everything that announces an app update: the glyph of the update panel, the
    /// footer pill's glyph, the tray menu entry and the dot on the tray icon.
    pub(crate) update_accent: Rgb,
    pub(crate) update_border: Rgb,
    pub(crate) footer_pill: Rgb,
    pub(crate) footer_pill_hot: Rgb,
    pub(crate) footer_pill_text: Rgb,

    // --- popup menus ---
    pub(crate) menu_background: Rgb,
    pub(crate) menu_highlight: Rgb,
    pub(crate) menu_separator: Rgb,

    // --- floating bubble ---
    pub(crate) pill: Gradient,
    /// Opacity of the white sheen on the upper half of the pill.
    pub(crate) pill_sheen_alpha: f32,
    /// The gap that separates the slash of the "no microphone" glyph from the glyph.
    pub(crate) pill_gap: Rgb,
    pub(crate) status_idle: Rgb,
    /// The tag of the active profile in the status chip of the bubble, on
    /// `status_idle` or `recording`.
    pub(crate) bubble_tag_text: Rgb,
    /// The recording dot of the bubble and the tray icon, and the start glyph.
    pub(crate) recording: Rgb,
    pub(crate) recording_hot: Rgb,
    /// The "no microphone" state of the bubble and the tray icon.
    pub(crate) mic_missing: Rgb,
    pub(crate) wave_active: Gradient,
    pub(crate) wave_idle: Gradient,
    /// The dark ring that separates a badge from the pill's edge.
    /// The border around the pill while recording.
    pub(crate) pill_recording_border: Rgb,
    pub(crate) badge_ring: Rgb,
    pub(crate) badge_fill: Rgb,
    pub(crate) badge_fill_hot: Rgb,
    pub(crate) badge_glyph: Rgb,
    pub(crate) badge_glyph_hot: Rgb,
    pub(crate) close_hot: Rgb,
    pub(crate) update_badge: Rgb,
    pub(crate) update_badge_hot: Rgb,

    // --- tray icon ---
    pub(crate) tray_background: Rgb,
    pub(crate) tray_background_recording: Rgb,
    pub(crate) tray_bars: Rgb,
    pub(crate) tray_bars_recording: Rgb,
}

impl Theme {
    /// The background and the label color of a button.
    pub(crate) fn button_colors(&self, primary: bool) -> (Gradient, Rgb) {
        if primary {
            (self.button_primary, self.button_primary_text)
        } else {
            (self.button, self.bright_text)
        }
    }
}

/// The original look: cool blue-gray surfaces with a blue accent.
pub(crate) const CLASSIC: Theme = Theme {
    window_background: ((25, 27, 33), (16, 17, 21)),
    card: ((30, 33, 41), (25, 28, 35)),
    line: (44, 48, 58),
    window_border: None,
    accent: ((110, 162, 255), (84, 138, 250)),

    title_text: (237, 241, 247),
    heading_text: (233, 238, 244),
    section_text: (233, 238, 244),
    bright_text: (245, 248, 252),
    detail_text: (124, 134, 148),
    status_text: (140, 150, 164),
    faint_text: (108, 118, 132),
    disabled_text: (92, 100, 114),
    soft_text: (184, 192, 205),
    muted_text: (170, 178, 192),
    content_text: (226, 231, 239),
    link_text: (110, 162, 255),
    info_text: (130, 176, 255),
    success_text: (110, 200, 140),
    add_icon: (110, 162, 255),
    error_text: (240, 128, 128),
    close_glyph: (205, 212, 224),
    icon_glyph: (214, 220, 230),
    copy_glyph: (150, 160, 176),
    tag_fill: (196, 212, 236),
    tag_text: (22, 28, 38),

    button: ((60, 66, 78), (47, 52, 62)),
    button_primary: ((98, 152, 250), (62, 116, 238)),
    button_primary_text: (245, 248, 252),
    segment_track: ((40, 44, 54), (36, 40, 49)),
    scrollbar_track: (40, 44, 54),
    scrollbar_thumb: (92, 100, 116),
    progress_track: (40, 44, 54),
    panel_progress_track: (58, 64, 78),
    toggle_on: ((92, 152, 252), (58, 118, 240)),
    toggle_off: ((66, 72, 84), (52, 57, 67)),
    toggle_knob: ((255, 255, 255), (236, 240, 247)),
    picker_frame: (66, 72, 84),
    picker_screen: (36, 40, 49),

    scrim: (13, 15, 19),
    scrim_alpha: 0.62,
    callout_fill: (42, 47, 59),
    notice_accent: (92, 146, 248),
    notice_border: (70, 102, 163),
    badge_text: (255, 255, 255),
    update_accent: (110, 162, 255),
    update_border: (70, 102, 163),
    footer_pill: (38, 55, 90),
    footer_pill_hot: (48, 71, 117),
    footer_pill_text: (169, 200, 255),

    menu_background: (40, 44, 54),
    menu_highlight: (58, 64, 78),
    menu_separator: (60, 66, 78),

    pill: ((46, 51, 62), (26, 29, 36)),
    pill_sheen_alpha: 0.05,
    pill_gap: (36, 40, 49),
    status_idle: (104, 112, 126),
    bubble_tag_text: (255, 255, 255),
    recording: (255, 92, 92),
    recording_hot: (255, 120, 120),
    mic_missing: (255, 179, 71),
    wave_active: ((150, 192, 255), (86, 148, 250)),
    wave_idle: ((78, 86, 100), (60, 66, 78)),
    pill_recording_border: (255, 92, 92),
    badge_ring: (18, 20, 25),
    badge_fill: (70, 77, 91),
    badge_fill_hot: (98, 107, 124),
    badge_glyph: (214, 219, 228),
    badge_glyph_hot: (255, 255, 255),
    close_hot: (232, 72, 72),
    update_badge: (92, 146, 248),
    update_badge_hot: (127, 176, 255),

    tray_background: (0x1A, 0x1D, 0x21),
    tray_background_recording: (0x20, 0x24, 0x2E),
    tray_bars: (0x59, 0x61, 0x6F),
    tray_bars_recording: (0x7A, 0xB8, 0xFF),
};

// The Monokai palette (user.colors.monokai.instructions.md).
const MONOKAI_BACKGROUND: Rgb = (0x25, 0x25, 0x26);
const MONOKAI_CURRENT_LINE: Rgb = (0x2D, 0x2D, 0x30);
const MONOKAI_WHITESPACE: Rgb = (0x3B, 0x3A, 0x32);
const MONOKAI_SELECTION: Rgb = (0x48, 0x49, 0x43);
const MONOKAI_LINE_NUMBER: Rgb = (0x5A, 0x5A, 0x5A);
const MONOKAI_FOREGROUND: Rgb = (0xF1, 0xF2, 0xF3);
const MONOKAI_GRAY: Rgb = (0x75, 0x75, 0x75);
const MONOKAI_PREPROCESSOR: Rgb = (0x9B, 0x9B, 0x9B);
const MONOKAI_BLUE: Rgb = (0x66, 0xD9, 0xEF);
const MONOKAI_GREEN: Rgb = (0xA6, 0xE2, 0x2E);
const MONOKAI_ORANGE: Rgb = (0xFD, 0x97, 0x1F);
const MONOKAI_BERRY: Rgb = (0xF9, 0x26, 0x72);
const MONOKAI_PURPLE: Rgb = (0xAE, 0x81, 0xFF);
const MONOKAI_SAND: Rgb = (0xE6, 0xDB, 0xA6);

const fn flat(color: Rgb) -> Gradient {
    (color, color)
}

/// Monokai: flat dark surfaces, Blue for everything interactive, Green for success,
/// Berry for errors and recording, Orange for warnings and the model notice, Purple
/// for app updates and Sand for the dictated text.
pub(crate) const MONOKAI: Theme = Theme {
    window_background: flat(MONOKAI_BACKGROUND),
    card: flat(MONOKAI_CURRENT_LINE),
    line: MONOKAI_WHITESPACE,
    window_border: Some(MONOKAI_BERRY),
    accent: flat(MONOKAI_BLUE),

    title_text: MONOKAI_FOREGROUND,
    heading_text: MONOKAI_FOREGROUND,
    section_text: MONOKAI_GREEN,
    bright_text: MONOKAI_FOREGROUND,
    detail_text: MONOKAI_PREPROCESSOR,
    status_text: MONOKAI_PREPROCESSOR,
    faint_text: MONOKAI_GRAY,
    disabled_text: MONOKAI_LINE_NUMBER,
    soft_text: MONOKAI_PREPROCESSOR,
    muted_text: MONOKAI_PREPROCESSOR,
    content_text: MONOKAI_SAND,
    link_text: MONOKAI_BLUE,
    info_text: MONOKAI_PURPLE,
    success_text: MONOKAI_GREEN,
    add_icon: MONOKAI_GREEN,
    error_text: MONOKAI_BERRY,
    close_glyph: MONOKAI_FOREGROUND,
    icon_glyph: MONOKAI_FOREGROUND,
    copy_glyph: MONOKAI_PREPROCESSOR,
    tag_fill: MONOKAI_SAND,
    tag_text: MONOKAI_BACKGROUND,

    button: flat(MONOKAI_SELECTION),
    button_primary: flat(MONOKAI_BLUE),
    button_primary_text: MONOKAI_BACKGROUND,
    segment_track: flat(MONOKAI_WHITESPACE),
    scrollbar_track: MONOKAI_WHITESPACE,
    scrollbar_thumb: MONOKAI_LINE_NUMBER,
    progress_track: MONOKAI_WHITESPACE,
    panel_progress_track: MONOKAI_SELECTION,
    toggle_on: flat(MONOKAI_BLUE),
    toggle_off: flat(MONOKAI_LINE_NUMBER),
    toggle_knob: flat(MONOKAI_FOREGROUND),
    picker_frame: MONOKAI_LINE_NUMBER,
    picker_screen: MONOKAI_BACKGROUND,

    scrim: MONOKAI_BACKGROUND,
    scrim_alpha: 0.75,
    callout_fill: MONOKAI_CURRENT_LINE,
    notice_accent: MONOKAI_ORANGE,
    notice_border: MONOKAI_ORANGE,
    badge_text: MONOKAI_BACKGROUND,
    update_accent: MONOKAI_PURPLE,
    update_border: MONOKAI_PURPLE,
    footer_pill: MONOKAI_SELECTION,
    footer_pill_hot: MONOKAI_LINE_NUMBER,
    footer_pill_text: MONOKAI_PURPLE,

    menu_background: MONOKAI_CURRENT_LINE,
    menu_highlight: MONOKAI_SELECTION,
    menu_separator: MONOKAI_WHITESPACE,

    pill: flat(MONOKAI_BACKGROUND),
    pill_sheen_alpha: 0.0,
    pill_gap: MONOKAI_BACKGROUND,
    status_idle: MONOKAI_LINE_NUMBER,
    bubble_tag_text: MONOKAI_FOREGROUND,
    recording: MONOKAI_BERRY,
    recording_hot: MONOKAI_BERRY,
    mic_missing: MONOKAI_ORANGE,
    wave_active: flat(MONOKAI_BLUE),
    wave_idle: flat(MONOKAI_SELECTION),
    pill_recording_border: MONOKAI_BERRY,
    badge_ring: MONOKAI_BACKGROUND,
    badge_fill: MONOKAI_SELECTION,
    badge_fill_hot: MONOKAI_LINE_NUMBER,
    badge_glyph: MONOKAI_FOREGROUND,
    badge_glyph_hot: MONOKAI_FOREGROUND,
    close_hot: MONOKAI_BERRY,
    update_badge: MONOKAI_PURPLE,
    update_badge_hot: MONOKAI_PURPLE,

    tray_background: MONOKAI_BACKGROUND,
    tray_background_recording: MONOKAI_CURRENT_LINE,
    tray_bars: MONOKAI_GRAY,
    tray_bars_recording: MONOKAI_BLUE,
};

/// Index of the active theme in `ThemeChoice::ALL`.
static ACTIVE_THEME: AtomicUsize = AtomicUsize::new(0);

/// The colors everything is drawn with.
pub(crate) fn theme() -> &'static Theme {
    active_theme().colors()
}

/// The active theme choice.
pub(crate) fn active_theme() -> ThemeChoice {
    ThemeChoice::ALL
        .get(ACTIVE_THEME.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// Make `choice` the theme everything is drawn with from now on. Does not repaint.
pub(crate) fn set_active_theme(choice: ThemeChoice) {
    let index = ThemeChoice::ALL.iter().position(|known| *known == choice).unwrap_or(0);
    ACTIVE_THEME.store(index, Ordering::Relaxed);
}

/// A GDI COLORREF of `color`, for SetTextColor.
pub(crate) fn colorref(color: Rgb) -> u32 {
    rgb(color.0, color.1, color.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio of two colors (1 to 21).
    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let luminance = |(r, g, b): Rgb| {
            let linear = |c: u8| {
                let c = c as f32 / 255.0;
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
        };
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn texts_are_readable_in_every_theme() {
        for choice in ThemeChoice::ALL {
            let theme = choice.colors();
            let name = choice.label();
            for surface in [theme.card.0, theme.card.1, theme.window_background.0, theme.window_background.1] {
                let texts = [
                    ("title", theme.title_text),
                    ("heading", theme.heading_text),
                    ("section", theme.section_text),
                    ("bright", theme.bright_text),
                ];
                for (role, text) in texts {
                    assert!(contrast(text, surface) >= 7.0, "{name}: {role} text is hard to read.");
                }
                assert!(contrast(theme.detail_text, surface) >= 4.0, "{name}: detail text is hard to read.");
            }
            // The label sits in the vertical middle of the button's gradient.
            let ((top_r, top_g, top_b), (bottom_r, bottom_g, bottom_b)) = theme.button_primary;
            let middle = |top: u8, bottom: u8| ((top as u16 + bottom as u16) / 2) as u8;
            let fill = (middle(top_r, bottom_r), middle(top_g, bottom_g), middle(top_b, bottom_b));
            assert!(contrast(theme.button_primary_text, fill) >= 3.0, "{name}: primary button label is hard to read.");
            assert!(contrast(theme.badge_text, theme.notice_accent) >= 3.0, "{name}: notice badge label is hard to read.");
            assert!(contrast(theme.tag_text, theme.tag_fill) >= 7.0, "{name}: profile tag is hard to read.");
            for chip in [theme.status_idle, theme.recording] {
                assert!(contrast(theme.bubble_tag_text, chip) >= 3.0, "{name}: tag in the bubble is hard to read.");
            }
        }
    }
}

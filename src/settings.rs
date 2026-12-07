//! Settings: the persisted options, their choice types and loading/saving, plus the portable file locations.

use crate::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AppSettings {
    /// The profiles, see src/profile.rs. Never empty after `load_settings`.
    pub(crate) profiles: Vec<Profile>,
    /// Index of the profile in use. The fields marked `skip_serializing` below are
    /// its working values: read from settings.json of 1.2.0 and earlier to create
    /// the first profile, and written into the active profile on save.
    pub(crate) active_profile: usize,
    pub(crate) start_with_windows: bool,
    pub(crate) preload_model: bool,
    /// Where the text goes: typed live, pasted on stop or copied on stop. Replaces the
    /// switches "live_type_into_cursor", "copy_final_to_clipboard" and
    /// "paste_final_on_stop" of 1.1.0, see `migrate_output`.
    #[serde(skip_serializing)]
    pub(crate) output: OutputMode,
    /// With `output` Live: also copy the whole text to the clipboard on stop.
    #[serde(skip_serializing)]
    pub(crate) also_copy_to_clipboard: bool,
    /// Unified models: transcribe the whole dictation again on stop and use that
    /// text. Rules out live typing, see `effective_output`.
    #[serde(skip_serializing)]
    pub(crate) refine_on_stop: bool,
    pub(crate) sounds_enabled: bool,
    pub(crate) waveform_enabled: bool,
    /// Called "bubble_click_opens_settings" before 1.0.0, still read under that name.
    #[serde(alias = "bubble_click_opens_settings")]
    pub(crate) bubble_click_opens_window: bool,
    pub(crate) show_floating_bubble: bool,
    pub(crate) tray_waveform_enabled: bool,
    #[serde(skip_serializing)]
    pub(crate) enter_stops_recording: bool,
    /// Seconds without speech after which a dictation stops on its own. 0 is Off.
    /// Replaces the switch "silence_auto_stop" of 1.0.0, see `load_settings`.
    #[serde(skip_serializing)]
    pub(crate) silence_auto_stop_secs: u64,
    pub(crate) paste_delay_ms: u64,
    pub(crate) history_limit: usize,
    /// Which speech model to load (chosen in the application window). When missing
    /// from settings.json (first start), it is detected; see `detect_model_choice`.
    #[serde(skip_serializing)]
    pub(crate) model: ModelChoice,
    /// Model folder used by the Predefined choice (after NEMOTRON_MODEL_DIR).
    pub(crate) model_dir: String,
    /// Spoken language for the multilingual models: a code from LANGUAGES, or
    /// "auto" to let the model detect it. Kept per profile, not per model: a model
    /// that does not know it uses "auto" (see `model_language`). Ignored by the
    /// English models.
    #[serde(skip_serializing)]
    pub(crate) language: String,
    /// Where the model runs: GPU (DirectML), CPU, or Auto (GPU, else CPU).
    pub(crate) compute: ComputeChoice,
    /// Screen position of the floating bubble (one of six presets).
    pub(crate) bubble_position: BubblePosition,
    /// What the floating bubble shows while dictating: the waveform alone, or the
    /// recognized words as a ticker over the dimmed waveform.
    pub(crate) bubble_display: BubbleDisplay,
    /// Color theme of everything the app draws.
    pub(crate) theme: ThemeChoice,
    /// Input device by its Windows name, e.g. "Microphone (USB Audio)". Empty:
    /// follow the Windows default input device.
    pub(crate) microphone: String,
    /// Look for a new app version on GitHub after the start and every hour.
    pub(crate) check_updates_automatically: bool,
    /// The app version the user chose to skip, e.g. "1.2.0". Only a newer version
    /// is offered again. Empty: nothing skipped.
    pub(crate) skipped_update: String,
    /// Developer setting, off by default and switched on only by editing settings.json,
    /// for comparing speech models: save the audio of each dictation as a WAV file with
    /// its transcript in `recordings\` next to the exe. The files never leave the PC.
    pub(crate) record_audio: bool,
}

/// Preset positions of the floating bubble, in the primary monitor's work area
/// (the screen minus the taskbar). Stored as e.g. "bottom-center" in settings.json.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum BubblePosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl BubblePosition {
    /// Menu order.
    pub(crate) const ALL: [BubblePosition; 6] = [
        BubblePosition::TopLeft,
        BubblePosition::TopCenter,
        BubblePosition::TopRight,
        BubblePosition::BottomLeft,
        BubblePosition::BottomCenter,
        BubblePosition::BottomRight,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            BubblePosition::TopLeft => "Top left",
            BubblePosition::TopCenter => "Top center",
            BubblePosition::TopRight => "Top right",
            BubblePosition::BottomLeft => "Bottom left",
            BubblePosition::BottomCenter => "Bottom center",
            BubblePosition::BottomRight => "Bottom right",
        }
    }

    /// The settings.json spelling.
    pub(crate) fn key(self) -> &'static str {
        match self {
            BubblePosition::TopLeft => "top-left",
            BubblePosition::TopCenter => "top-center",
            BubblePosition::TopRight => "top-right",
            BubblePosition::BottomLeft => "bottom-left",
            BubblePosition::BottomCenter => "bottom-center",
            BubblePosition::BottomRight => "bottom-right",
        }
    }
}

impl From<String> for BubblePosition {
    fn from(value: String) -> Self {
        BubblePosition::ALL
            .into_iter()
            .find(|position| position.key().eq_ignore_ascii_case(value.trim()))
            .unwrap_or_default()
    }
}

impl From<BubblePosition> for String {
    fn from(value: BubblePosition) -> Self {
        value.key().to_string()
    }
}

/// What the floating bubble shows. Stored as e.g. "ticker" in settings.json. Unknown
/// values fall back to Waveform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum BubbleDisplay {
    /// The live microphone level only, in the compact bubble.
    #[default]
    Waveform,
    /// The recognized words scroll from right to left over the dimmed waveform, in a
    /// wider bubble.
    Ticker,
}

impl BubbleDisplay {
    /// Menu order.
    pub(crate) const ALL: [BubbleDisplay; 2] = [BubbleDisplay::Waveform, BubbleDisplay::Ticker];

    pub(crate) fn label(self) -> &'static str {
        match self {
            BubbleDisplay::Waveform => "Waveform",
            BubbleDisplay::Ticker => "Ticker",
        }
    }

    /// The settings.json spelling.
    pub(crate) fn key(self) -> &'static str {
        match self {
            BubbleDisplay::Waveform => "waveform",
            BubbleDisplay::Ticker => "ticker",
        }
    }
}

impl From<String> for BubbleDisplay {
    fn from(value: String) -> Self {
        BubbleDisplay::ALL
            .into_iter()
            .find(|display| display.key().eq_ignore_ascii_case(value.trim()))
            .unwrap_or_default()
    }
}

impl From<BubbleDisplay> for String {
    fn from(value: BubbleDisplay) -> Self {
        value.key().to_string()
    }
}

/// The color theme of the bubble, the application window, the menus and the tray icon.
/// Stored as e.g. "monokai" in settings.json. Unknown values fall back to Classic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum ThemeChoice {
    #[default]
    Classic,
    Monokai,
}

impl ThemeChoice {
    /// Menu order.
    pub(crate) const ALL: [ThemeChoice; 2] = [ThemeChoice::Classic, ThemeChoice::Monokai];

    pub(crate) fn label(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "Classic",
            ThemeChoice::Monokai => "Monokai",
        }
    }

    /// The settings.json spelling.
    pub(crate) fn key(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "classic",
            ThemeChoice::Monokai => "monokai",
        }
    }

    pub(crate) fn colors(self) -> &'static Theme {
        match self {
            ThemeChoice::Classic => &CLASSIC,
            ThemeChoice::Monokai => &MONOKAI,
        }
    }
}

impl From<String> for ThemeChoice {
    fn from(value: String) -> Self {
        ThemeChoice::ALL
            .into_iter()
            .find(|choice| choice.key().eq_ignore_ascii_case(value.trim()))
            .unwrap_or_default()
    }
}

impl From<ThemeChoice> for String {
    fn from(value: ThemeChoice) -> Self {
        value.key().to_string()
    }
}

/// The "Processing" setting. Stored as a plain string in settings.json; unknown
/// values fall back to the default (CPU).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum ComputeChoice {
    /// The default: an integrated GPU is often slower than the CPU for these
    /// small streaming chunks (measured: ~290 ms vs ~130 ms per chunk).
    #[default]
    Cpu,
    /// GPU only; loading fails with an error when no usable GPU is found.
    Gpu,
    /// GPU via DirectML when available, otherwise the CPU.
    Auto,
}

impl ComputeChoice {
    /// Display order in the settings switch and the tray submenu.
    pub(crate) const ALL: [ComputeChoice; 3] = [ComputeChoice::Cpu, ComputeChoice::Gpu, ComputeChoice::Auto];

    pub(crate) fn label(self) -> &'static str {
        match self {
            ComputeChoice::Auto => "Auto",
            ComputeChoice::Gpu => "GPU",
            ComputeChoice::Cpu => "CPU",
        }
    }
}

impl From<String> for ComputeChoice {
    fn from(value: String) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "gpu" => ComputeChoice::Gpu,
            "auto" => ComputeChoice::Auto,
            _ => ComputeChoice::Cpu,
        }
    }
}

impl From<ComputeChoice> for String {
    fn from(value: ComputeChoice) -> Self {
        value.label().to_ascii_lowercase()
    }
}

/// A spoken language and the model families that offer it.
pub(crate) struct Language {
    /// The parakeet-rs prompt key (Japanese and Vietnamese only exist with their
    /// region suffix for Nemotron).
    pub(crate) code: &'static str,
    pub(crate) label: &'static str,
    pub(crate) nemotron: bool,
    pub(crate) unified: bool,
}

const fn language(code: &'static str, label: &'static str, nemotron: bool, unified: bool) -> Language {
    Language { code, label, nemotron, unified }
}

/// The languages of the multilingual models, "auto" first, then by name. Nemotron
/// Multilingual offers NVIDIA's transcription-ready languages (15 of its 40), Unified
/// Multilingual its 25 European languages. Menu ids are indexes into this table.
pub(crate) const LANGUAGES: &[Language] = &[
    language("auto", "Auto-detect", true, true),
    language("ar", "Arabic", true, false),
    language("bg", "Bulgarian", false, true),
    language("hr", "Croatian", false, true),
    language("cs", "Czech", false, true),
    language("da", "Danish", false, true),
    language("nl", "Dutch", true, true),
    language("en", "English", true, true),
    language("et", "Estonian", false, true),
    language("fi", "Finnish", false, true),
    language("fr", "French", true, true),
    language("de", "German", true, true),
    language("el", "Greek", false, true),
    language("hi", "Hindi", true, false),
    language("hu", "Hungarian", false, true),
    language("it", "Italian", true, true),
    language("ja-JP", "Japanese", true, false),
    language("ko", "Korean", true, false),
    language("lv", "Latvian", false, true),
    language("lt", "Lithuanian", false, true),
    language("mt", "Maltese", false, true),
    language("pl", "Polish", false, true),
    language("pt", "Portuguese", true, true),
    language("ro", "Romanian", false, true),
    language("ru", "Russian", true, true),
    language("sk", "Slovak", false, true),
    language("sl", "Slovenian", false, true),
    language("es", "Spanish", true, true),
    language("sv", "Swedish", false, true),
    language("tr", "Turkish", true, false),
    language("uk", "Ukrainian", true, true),
    language("vi-VN", "Vietnamese", true, false),
];

impl Language {
    pub(crate) fn offered_by(&self, family: ModelFamily) -> bool {
        match family {
            ModelFamily::Nemotron => self.nemotron,
            ModelFamily::Unified => self.unified,
        }
    }
}

/// The canonical code for a saved language value; unknown values become "auto".
pub(crate) fn normalize_language(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|language| language.code.eq_ignore_ascii_case(code.trim()))
        .map(|language| language.code)
        .unwrap_or("auto")
}

pub(crate) fn language_label(code: &str) -> &'static str {
    let code = normalize_language(code);
    LANGUAGES
        .iter()
        .find(|language| language.code == code)
        .map(|language| language.label)
        .unwrap_or("Auto-detect")
}

/// The language a model of `family` uses for the saved `language`: the language
/// itself when the model offers it, otherwise "auto".
pub(crate) fn model_language(family: ModelFamily, language: &str) -> &'static str {
    let code = normalize_language(language);
    LANGUAGES
        .iter()
        .find(|known| known.code == code && known.offered_by(family))
        .map_or("auto", |known| known.code)
}

/// The durations offered for *Auto-stop on silence*, in seconds and menu order. 0 is Off.
pub(crate) const SILENCE_AUTO_STOP_CHOICES: [u64; 7] = [0, 10, 15, 30, 60, 120, 300];

/// Display text of an auto-stop duration, e.g. "Off", "30 s" or "2 min".
/// Values edited by hand into settings.json are shown as they are.
pub(crate) fn silence_auto_stop_label(seconds: u64) -> String {
    match seconds {
        0 => "Off".to_string(),
        seconds if seconds % 60 == 0 => format!("{} min", seconds / 60),
        seconds => format!("{seconds} s"),
    }
}

/// The two kinds of speech models the app can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModelFamily {
    /// Cache-aware streaming: each chunk is processed once. Cheap and quick to show words.
    Nemotron,
    /// Buffered streaming with context on both sides of each chunk, and offline
    /// transcription of a whole recording, which `refine_on_stop` uses.
    Unified,
}

impl ModelFamily {
    pub(crate) fn label(self) -> &'static str {
        match self {
            ModelFamily::Nemotron => "Nemotron",
            ModelFamily::Unified => "Unified",
        }
    }
}

/// What a speech model is: its family and whether it takes a language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelTraits {
    pub(crate) family: ModelFamily,
    pub(crate) multilingual: bool,
}

impl ModelTraits {
    /// E.g. "Nemotron English" or "Unified Multilingual".
    pub(crate) fn label(self) -> String {
        let scope = if self.multilingual { "Multilingual" } else { "English" };
        format!("{} {scope}", self.family.label())
    }

    /// Only Unified models can transcribe the whole dictation again on stop.
    pub(crate) fn can_refine(self) -> bool {
        self.family == ModelFamily::Unified
    }
}

/// Speech model selection. Stored as a plain string in settings.json.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum ModelChoice {
    /// The folder from NEMOTRON_MODEL_DIR, else `model_dir` in settings.json. It may
    /// hold any of the four models, see `predefined_model_traits`.
    Predefined,
    /// Nemotron English, `models\nemotron`.
    #[default]
    English,
    /// Nemotron Multilingual, `models\nemotron_multi`.
    Multilingual,
    /// Unified English, `models\unified`.
    UnifiedEnglish,
    /// Unified Multilingual, `models\unified_multi`.
    UnifiedMultilingual,
}

impl ModelChoice {
    /// Display order in the model list and the tray submenu.
    pub(crate) const ALL: [ModelChoice; 5] = [
        ModelChoice::English,
        ModelChoice::Multilingual,
        ModelChoice::UnifiedEnglish,
        ModelChoice::UnifiedMultilingual,
        ModelChoice::Predefined,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            ModelChoice::Predefined => "Predefined folder",
            ModelChoice::English => "Nemotron English",
            ModelChoice::Multilingual => "Nemotron Multilingual",
            ModelChoice::UnifiedEnglish => "Unified English",
            ModelChoice::UnifiedMultilingual => "Unified Multilingual",
        }
    }

    /// The settings.json spelling. "english" and "multilingual" are the Nemotron
    /// models, as before the Unified models existed.
    pub(crate) fn key(self) -> &'static str {
        match self {
            ModelChoice::Predefined => "predefined",
            ModelChoice::English => "english",
            ModelChoice::Multilingual => "multilingual",
            ModelChoice::UnifiedEnglish => "unified-english",
            ModelChoice::UnifiedMultilingual => "unified-multilingual",
        }
    }

    /// Parse a settings.json value; None for unknown values (e.g. the old "auto").
    pub(crate) fn parse(value: &str) -> Option<ModelChoice> {
        ModelChoice::ALL
            .into_iter()
            .find(|choice| choice.key().eq_ignore_ascii_case(value.trim()))
    }

    /// Folder name under `models\` for the standard choices; None for Predefined.
    pub(crate) fn folder_name(self) -> Option<&'static str> {
        match self {
            ModelChoice::Predefined => None,
            ModelChoice::English => Some("nemotron"),
            ModelChoice::Multilingual => Some("nemotron_multi"),
            ModelChoice::UnifiedEnglish => Some("unified"),
            ModelChoice::UnifiedMultilingual => Some("unified_multi"),
        }
    }

    /// What the standard choices are. None for Predefined, whose folder decides.
    pub(crate) fn traits(self) -> Option<ModelTraits> {
        let traits = |family, multilingual| Some(ModelTraits { family, multilingual });
        match self {
            ModelChoice::Predefined => None,
            ModelChoice::English => traits(ModelFamily::Nemotron, false),
            ModelChoice::Multilingual => traits(ModelFamily::Nemotron, true),
            ModelChoice::UnifiedEnglish => traits(ModelFamily::Unified, false),
            ModelChoice::UnifiedMultilingual => traits(ModelFamily::Unified, true),
        }
    }

    /// The model's name at NVIDIA (on Hugging Face), shown below the app's name. None
    /// for Predefined, whose folder may hold any of them.
    pub(crate) fn upstream_name(self) -> Option<&'static str> {
        match self {
            ModelChoice::Predefined => None,
            ModelChoice::English => Some("nemotron-speech-streaming-en-0.6b"),
            ModelChoice::Multilingual => Some("nemotron-3.5-asr-streaming-0.6b"),
            ModelChoice::UnifiedEnglish => Some("parakeet-unified-en-0.6b"),
            ModelChoice::UnifiedMultilingual => Some("nemotron-labs-unified-asr-0.6b"),
        }
    }

    /// What the model list shows below the name: how the model works and its languages.
    pub(crate) fn capabilities(self) -> &'static str {
        match self {
            ModelChoice::Predefined => "NEMOTRON_MODEL_DIR or model_dir",
            ModelChoice::English => "Live · English",
            ModelChoice::Multilingual => "Live · 40 languages",
            ModelChoice::UnifiedEnglish => "Live + refine · English",
            ModelChoice::UnifiedMultilingual => "Live + refine · 25 languages",
        }
    }
}

/// Where the dictated text goes. Stored as e.g. "paste" in settings.json.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum OutputMode {
    /// Typed at the cursor while speaking.
    #[default]
    Live,
    /// Pasted once when the dictation stops.
    Paste,
    /// Copied to the clipboard when the dictation stops. Nothing is typed.
    Clipboard,
}

impl OutputMode {
    /// Order of the segmented control.
    pub(crate) const ALL: [OutputMode; 3] = [OutputMode::Live, OutputMode::Paste, OutputMode::Clipboard];

    pub(crate) fn label(self) -> &'static str {
        match self {
            OutputMode::Live => "Type live",
            OutputMode::Paste => "Paste on stop",
            OutputMode::Clipboard => "Clipboard",
        }
    }

    /// The settings.json spelling.
    pub(crate) fn key(self) -> &'static str {
        match self {
            OutputMode::Live => "live",
            OutputMode::Paste => "paste",
            OutputMode::Clipboard => "clipboard",
        }
    }

    /// The line below the Output heading.
    pub(crate) fn detail(self) -> &'static str {
        match self {
            OutputMode::Live => "Types the words at the cursor while you speak.",
            OutputMode::Paste => "Pastes the whole text once when you stop.",
            OutputMode::Clipboard => "Copies the whole text when you stop.",
        }
    }
}

impl From<String> for OutputMode {
    fn from(value: String) -> Self {
        OutputMode::ALL
            .into_iter()
            .find(|mode| mode.key().eq_ignore_ascii_case(value.trim()))
            .unwrap_or_default()
    }
}

impl From<OutputMode> for String {
    fn from(value: OutputMode) -> Self {
        value.key().to_string()
    }
}

/// The output that is used: the chosen one, except that refining replaces live
/// typing by pasting, because typed text cannot be replaced by the refined text.
/// `refining` is whether the model in use refines on stop.
pub(crate) fn effective_output(settings: &AppSettings, refining: bool) -> OutputMode {
    if refining && settings.output == OutputMode::Live {
        OutputMode::Paste
    } else {
        settings.output
    }
}

impl From<String> for ModelChoice {
    /// Unknown values never invalidate the settings file; `load_settings`
    /// re-detects the choice for them.
    fn from(value: String) -> Self {
        ModelChoice::parse(&value).unwrap_or_default()
    }
}

impl From<ModelChoice> for String {
    fn from(value: ModelChoice) -> Self {
        value.key().to_string()
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_profile: 0,
            // Off by default: the app is portable and may be tried out and deleted
            // or moved again, so it must not register itself without being asked.
            start_with_windows: false,
            preload_model: true,
            // The words are typed at the cursor while speaking. The clipboard stays
            // untouched by default. Pasting or copying the transcript on stop is the
            // fallback for apps where keystroke injection misbehaves.
            output: OutputMode::Live,
            also_copy_to_clipboard: false,
            // The refined text was clearly better in every measurement (see the README).
            refine_on_stop: true,
            sounds_enabled: true,
            waveform_enabled: true,
            bubble_click_opens_window: true,
            show_floating_bubble: true,
            tray_waveform_enabled: true,
            enter_stops_recording: false,
            silence_auto_stop_secs: 15,
            paste_delay_ms: 60,
            history_limit: 20,
            model: ModelChoice::English,
            model_dir: String::new(),
            language: "auto".to_string(),
            compute: ComputeChoice::Cpu,
            bubble_position: BubblePosition::BottomRight,
            bubble_display: BubbleDisplay::Waveform,
            theme: ThemeChoice::Classic,
            microphone: String::new(),
            // Off by default: the app goes online only when the user asks for it.
            check_updates_automatically: false,
            skipped_update: String::new(),
            record_audio: false,
        }
    }
}

pub(crate) fn apply_startup_setting(enabled: bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok((run_key, _)) =
        hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
    else {
        return;
    };

    let Ok(exe) = env::current_exe() else {
        return;
    };
    let value = format!("\"{}\"", exe.display());
    if enabled {
        let _ = run_key.set_value("NemotronBubble", &value);
    } else {
        // Only remove an entry that starts this exe. Another copy of the portable
        // app in a different folder may own it, and a copy that is merely tried
        // out (autostart off by default) must not unregister that one.
        let current: Result<String, _> = run_key.get_value("NemotronBubble");
        if current.is_ok_and(|current| current.eq_ignore_ascii_case(&value)) {
            let _ = run_key.delete_value("NemotronBubble");
        }
    }
}

pub(crate) fn settings_snapshot(app: &Arc<AppState>) -> AppSettings {
    app.settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub(crate) fn toggle_setting(app: &Arc<AppState>, id: usize) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match id {
            SETTINGS_TOGGLE_STARTUP => settings.start_with_windows = !settings.start_with_windows,
            SETTINGS_TOGGLE_PRELOAD => settings.preload_model = !settings.preload_model,
            SETTINGS_TOGGLE_REFINE => settings.refine_on_stop = !settings.refine_on_stop,
            SETTINGS_TOGGLE_ALSO_COPY => {
                settings.also_copy_to_clipboard = !settings.also_copy_to_clipboard
            }
            SETTINGS_TOGGLE_SOUNDS => settings.sounds_enabled = !settings.sounds_enabled,
            SETTINGS_TOGGLE_WAVEFORM => settings.waveform_enabled = !settings.waveform_enabled,
            SETTINGS_TOGGLE_BUBBLE_CLICK_WINDOW => {
                settings.bubble_click_opens_window = !settings.bubble_click_opens_window
            }
            SETTINGS_TOGGLE_FLOATING_BUBBLE => {
                settings.show_floating_bubble = !settings.show_floating_bubble
            }
            SETTINGS_TOGGLE_TRAY_WAVEFORM => {
                settings.tray_waveform_enabled = !settings.tray_waveform_enabled
            }
            SETTINGS_TOGGLE_ENTER_STOPS => {
                settings.enter_stops_recording = !settings.enter_stops_recording
            }
            SETTINGS_TOGGLE_AUTO_UPDATE => {
                settings.check_updates_automatically = !settings.check_updates_automatically
            }
            _ => {}
        }
        settings.clone()
    };

    save_settings(&settings);
    apply_startup_setting(settings.start_with_windows);
    // If toggled during a live recording, add/remove the Enter hotkey immediately.
    if id == SETTINGS_TOGGLE_ENTER_STOPS && app.recording.load(Ordering::SeqCst) {
        unsafe {
            let hwnd = hwnd_from_app(app);
            if settings.enter_stops_recording {
                register_enter_hotkey(hwnd);
            } else {
                unregister_enter_hotkey(hwnd);
            }
        }
    }
    if settings.preload_model {
        let _ = app.engine_tx.send(EngineCommand::Preload);
    }
    unsafe {
        let hwnd = hwnd_from_app(app);
        if hwnd != null_mut() {
            if settings.show_floating_bubble {
                render_bubble(hwnd);
                ShowWindow(hwnd, SW_SHOWNA);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    refresh_tray_idle(app);
    update_ui(app, |ui| {
        ui.status = "Settings saved.".to_string();
    });
}

/// Set the *Auto-stop on silence* duration (0 is Off). A running dictation uses it right away.
pub(crate) fn select_silence_auto_stop(app: &Arc<AppState>, seconds: u64) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.silence_auto_stop_secs = seconds;
        settings.clone()
    };
    save_settings(&settings);
    update_ui(app, |ui| {
        ui.status = format!("Auto-stop on silence: {}.", silence_auto_stop_label(seconds));
    });
}

/// Switch to another color theme and repaint everything with it right away: the
/// application window, the bubble and the tray icon. Popup menus pick it up when
/// they open.
pub(crate) fn select_theme(app: &Arc<AppState>, choice: ThemeChoice) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.theme = choice;
        settings.clone()
    };
    save_settings(&settings);
    set_active_theme(choice);
    // While recording, the animation timer redraws the tray icon in the new colors.
    if !app.recording.load(Ordering::SeqCst) {
        refresh_tray_idle(app);
    }
    // update_ui repaints the bubble and the application window.
    update_ui(app, |ui| {
        ui.status = format!("Theme: {}.", choice.label());
    });
}

/// Choose where the text goes (the Output control of the Dictation tab).
pub(crate) fn select_output(app: &Arc<AppState>, output: OutputMode) {
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.output = output;
        settings.clone()
    };
    save_settings(&settings);
    update_ui(app, |ui| {
        ui.status = format!("Output: {}.", output.label());
    });
}

/// Reads the three switches of 1.1.0 into `output` and `also_copy_to_clipboard`
/// when the file has no "output" yet. Live typing wins, because it was the
/// default. A copy next to it stays as *Also copy to clipboard*. Pasting next to
/// live typing typed the text twice and is dropped. Without live typing, pasting
/// wins over copying. With all three off, the text went to the history only,
/// which no output does any more, so it is copied to the clipboard.
fn migrate_output(saved: &serde_json::Value, settings: &mut AppSettings) {
    if saved.get("output").is_some() {
        return;
    }
    let switch = |key: &str, default: bool| saved.get(key).and_then(serde_json::Value::as_bool).unwrap_or(default);
    let live = switch("live_type_into_cursor", true);
    let copy = switch("copy_final_to_clipboard", false);
    let paste = switch("paste_final_on_stop", false);
    (settings.output, settings.also_copy_to_clipboard) = if live {
        (OutputMode::Live, copy)
    } else if paste {
        (OutputMode::Paste, false)
    } else {
        (OutputMode::Clipboard, false)
    };
}

/// Reads the settings of 1.0.0, which had a switch "silence_auto_stop" instead of
/// "silence_auto_stop_secs": a switched-off auto-stop stays off.
fn migrate_silence_auto_stop(saved: &serde_json::Value, settings: &mut AppSettings) {
    if saved.get("silence_auto_stop_secs").is_none()
        && saved.get("silence_auto_stop").and_then(serde_json::Value::as_bool) == Some(false)
    {
        settings.silence_auto_stop_secs = 0;
    }
}

pub(crate) fn load_settings() -> AppSettings {
    let path = settings_path();
    let Ok(json) = read_text_file(&path) else {
        // First start: no settings yet, so pick the model from what is installed.
        let mut settings = AppSettings::default();
        settings.model = detect_model_choice(&settings.model_dir);
        settings.ensure_profiles(&serde_json::Value::Null);
        return settings;
    };
    match serde_json::from_str::<AppSettings>(&json) {
        Ok(mut settings) => {
            // The file parsed as settings, so it is valid JSON.
            let saved = serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default();
            // Settings from before profiles: no (valid) model choice saved yet, e.g.
            // from before the model picker or the old "auto" value. Detect it like
            // a first start. With profiles, each profile has its model.
            let saved_model = saved.get("model").and_then(serde_json::Value::as_str);
            if settings.profiles.is_empty() && saved_model.and_then(ModelChoice::parse).is_none() {
                settings.model = detect_model_choice(&settings.model_dir);
            }
            migrate_silence_auto_stop(&saved, &mut settings);
            migrate_output(&saved, &mut settings);
            settings.ensure_profiles(&saved);
            settings
        }
        Err(err) => {
            // The file is rewritten with defaults right after this, so keep a copy.
            let backup = path.with_extension("json.invalid");
            let _ = fs::copy(&path, &backup);
            log_error(&format!(
                "{} is invalid ({err}); using defaults. Old file kept as {}",
                path.display(),
                backup.display()
            ));
            let mut settings = AppSettings::default();
            settings.model = detect_model_choice(&settings.model_dir);
            settings.ensure_profiles(&serde_json::Value::Null);
            settings
        }
    }
}

/// Write `settings` to settings.json, with the working values in the active profile.
pub(crate) fn save_settings(settings: &AppSettings) {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut settings = settings.clone();
    settings.store_active_profile();
    if let Ok(json) = serde_json::to_string_pretty(&settings) {
        let _ = fs::write(path, json);
    }
}

pub(crate) fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub(crate) fn history_path() -> PathBuf {
    config_dir().join("history.json")
}

/// The folder containing the exe. The app is portable: everything it writes
/// lives below this folder. Deliberately NOT the working directory — "Start with
/// Windows" launches us with the working directory set to System32.
pub(crate) fn app_root_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Settings, history and generated sound cues: `<exe dir>\config`.
pub(crate) fn config_dir() -> PathBuf {
    app_root_dir().join("config")
}

/// Diagnostic log and crash log: `<exe dir>\log`.
pub(crate) fn log_dir() -> PathBuf {
    app_root_dir().join("log")
}

/// Saved dictation audio of the developer setting `record_audio`: `<exe dir>\recordings`.
pub(crate) fn recordings_dir() -> PathBuf {
    app_root_dir().join("recordings")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_language_returns_canonical_code() {
        assert_eq!(normalize_language("de"), "de");
        assert_eq!(normalize_language(" DE "), "de");
        assert_eq!(normalize_language("ja-jp"), "ja-JP");
    }

    #[test]
    fn normalize_language_falls_back_to_auto() {
        assert_eq!(normalize_language("xx"), "auto");
        assert_eq!(normalize_language(""), "auto");
        // Japanese only exists with its region suffix.
        assert_eq!(normalize_language("ja"), "auto");
    }

    #[test]
    fn language_label_matches_code() {
        assert_eq!(language_label("de"), "German");
        assert_eq!(language_label("VI-vn"), "Vietnamese");
        assert_eq!(language_label("unknown"), "Auto-detect");
    }

    #[test]
    fn language_codes_are_unique() {
        for (index, language) in LANGUAGES.iter().enumerate() {
            assert!(
                LANGUAGES[index + 1..].iter().all(|other| !other.code.eq_ignore_ascii_case(language.code)),
                "{} is listed twice",
                language.code
            );
        }
    }

    #[test]
    fn each_family_offers_its_languages() {
        let count = |family| LANGUAGES.iter().filter(|language| language.offered_by(family)).count();
        // Auto-detect plus 15 for Nemotron and 25 for Unified.
        assert_eq!(count(ModelFamily::Nemotron), 16);
        assert_eq!(count(ModelFamily::Unified), 26);
        assert_eq!(model_language(ModelFamily::Unified, "de"), "de");
        assert_eq!(model_language(ModelFamily::Unified, "ja-JP"), "auto");
        assert_eq!(model_language(ModelFamily::Nemotron, "pl"), "auto");
        assert_eq!(model_language(ModelFamily::Nemotron, "JA-jp"), "ja-JP");
    }

    #[test]
    fn model_choices_keep_their_old_keys_and_know_their_traits() {
        assert_eq!(ModelChoice::parse("english"), Some(ModelChoice::English));
        assert_eq!(ModelChoice::parse("multilingual"), Some(ModelChoice::Multilingual));
        assert_eq!(ModelChoice::parse("unified-multilingual"), Some(ModelChoice::UnifiedMultilingual));
        let unified = ModelChoice::UnifiedEnglish.traits().unwrap();
        assert!(unified.can_refine() && !unified.multilingual);
        assert_eq!(unified.label(), "Unified English");
        assert!(!ModelChoice::Multilingual.traits().unwrap().can_refine());
        assert_eq!(ModelChoice::Predefined.traits(), None);
        let folders: Vec<_> = ModelChoice::ALL.iter().filter_map(|choice| choice.folder_name()).collect();
        assert_eq!(folders, ["nemotron", "nemotron_multi", "unified", "unified_multi"]);
    }

    #[test]
    fn refining_turns_live_typing_into_pasting() {
        let mut settings = AppSettings::default();
        assert_eq!(effective_output(&settings, false), OutputMode::Live);
        assert_eq!(effective_output(&settings, true), OutputMode::Paste);
        settings.output = OutputMode::Clipboard;
        assert_eq!(effective_output(&settings, true), OutputMode::Clipboard);
    }

    #[test]
    fn old_output_switches_are_migrated() {
        let output = |json: &str| {
            let settings = load_from_json(json);
            (settings.output, settings.also_copy_to_clipboard)
        };
        assert_eq!(output("{}"), (OutputMode::Live, false));
        assert_eq!(output(r#"{ "copy_final_to_clipboard": true }"#), (OutputMode::Live, true));
        assert_eq!(output(r#"{ "paste_final_on_stop": true }"#), (OutputMode::Live, false));
        assert_eq!(output(r#"{ "live_type_into_cursor": false, "paste_final_on_stop": true, "copy_final_to_clipboard": true }"#), (OutputMode::Paste, false));
        assert_eq!(output(r#"{ "live_type_into_cursor": false, "copy_final_to_clipboard": true }"#), (OutputMode::Clipboard, false));
        assert_eq!(output(r#"{ "live_type_into_cursor": false }"#), (OutputMode::Clipboard, false));
        // A saved output wins over old switches.
        assert_eq!(output(r#"{ "output": "paste", "live_type_into_cursor": true }"#), (OutputMode::Paste, false));
        let settings = load_from_json(r#"{ "live_type_into_cursor": false }"#);
        assert!(to_json(&settings).get("live_type_into_cursor").is_none());
    }

    #[test]
    fn bubble_position_round_trips_through_its_key() {
        for position in BubblePosition::ALL {
            assert_eq!(BubblePosition::from(String::from(position)), position);
        }
        assert_eq!(BubblePosition::from(" Top-Center ".to_string()), BubblePosition::TopCenter);
        assert_eq!(BubblePosition::from("middle".to_string()), BubblePosition::BottomRight);
    }

    #[test]
    fn bubble_display_round_trips_and_defaults_to_waveform() {
        for display in BubbleDisplay::ALL {
            assert_eq!(BubbleDisplay::from(String::from(display)), display);
        }
        assert_eq!(BubbleDisplay::from(" Ticker ".to_string()), BubbleDisplay::Ticker);
        assert_eq!(BubbleDisplay::from("marquee".to_string()), BubbleDisplay::Waveform);
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.bubble_display, BubbleDisplay::Waveform);
        let settings: AppSettings = serde_json::from_str(r#"{ "bubble_display": "ticker" }"#).unwrap();
        assert_eq!(settings.bubble_display, BubbleDisplay::Ticker);
    }

    #[test]
    fn theme_choice_round_trips_and_defaults_to_classic() {
        for choice in ThemeChoice::ALL {
            assert_eq!(ThemeChoice::from(String::from(choice)), choice);
        }
        assert_eq!(ThemeChoice::from(" Monokai ".to_string()), ThemeChoice::Monokai);
        assert_eq!(ThemeChoice::from("solarized".to_string()), ThemeChoice::Classic);
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.theme, ThemeChoice::Classic);
    }

    #[test]
    fn compute_choice_round_trips_and_defaults_to_cpu() {
        for choice in ComputeChoice::ALL {
            assert_eq!(ComputeChoice::from(String::from(choice)), choice);
        }
        assert_eq!(ComputeChoice::from(" GPU ".to_string()), ComputeChoice::Gpu);
        assert_eq!(ComputeChoice::from("quantum".to_string()), ComputeChoice::Cpu);
    }

    #[test]
    fn model_choice_parse_rejects_unknown_values() {
        for choice in ModelChoice::ALL {
            assert_eq!(ModelChoice::parse(choice.key()), Some(choice));
        }
        assert_eq!(ModelChoice::parse(" Multilingual "), Some(ModelChoice::Multilingual));
        // The old "auto" value must be re-detected by load_settings.
        assert_eq!(ModelChoice::parse("auto"), None);
    }

    #[test]
    fn model_choice_folder_names() {
        assert_eq!(ModelChoice::English.folder_name(), Some("nemotron"));
        assert_eq!(ModelChoice::Multilingual.folder_name(), Some("nemotron_multi"));
        assert_eq!(ModelChoice::Predefined.folder_name(), None);
    }

    fn to_json(settings: &AppSettings) -> serde_json::Value {
        serde_json::to_value(settings).expect("settings serialize")
    }

    #[test]
    fn empty_settings_file_yields_defaults() {
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(to_json(&settings), to_json(&AppSettings::default()));
    }

    #[test]
    fn partial_settings_keep_defaults_for_missing_fields() {
        let settings: AppSettings =
            serde_json::from_str(r#"{ "model": "multilingual", "language": "de", "unknown_field": 1 }"#).unwrap();
        assert_eq!(settings.model, ModelChoice::Multilingual);
        assert_eq!(settings.language, "de");
        assert_eq!(settings.history_limit, AppSettings::default().history_limit);
    }

    #[test]
    fn invalid_choice_values_do_not_invalidate_settings() {
        let settings: AppSettings =
            serde_json::from_str(r#"{ "compute": "quantum", "bubble_position": "middle", "model": "auto" }"#).unwrap();
        assert_eq!(settings.compute, ComputeChoice::Cpu);
        assert_eq!(settings.bubble_position, BubblePosition::BottomRight);
        assert_eq!(settings.model, ModelChoice::English);
    }

    #[test]
    fn settings_round_trip_with_settings_json_spelling() {
        let mut settings = AppSettings::default();
        settings.model = ModelChoice::Predefined;
        settings.compute = ComputeChoice::Auto;
        settings.bubble_position = BubblePosition::TopLeft;
        settings.microphone = "Microphone (USB Audio)".to_string();
        settings.ensure_profiles(&serde_json::Value::Null);

        let json = to_json(&settings);
        assert_eq!(json["profiles"][0]["model"], "predefined");
        assert_eq!(json["compute"], "auto");
        assert_eq!(json["bubble_position"], "top-left");

        let restored: AppSettings = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(to_json(&restored), json);
    }

    #[test]
    fn silence_auto_stop_labels() {
        let labels: Vec<String> = SILENCE_AUTO_STOP_CHOICES.into_iter().map(silence_auto_stop_label).collect();
        assert_eq!(labels, ["Off", "10 s", "15 s", "30 s", "1 min", "2 min", "5 min"]);
        assert_eq!(silence_auto_stop_label(90), "90 s");
        assert!(SILENCE_AUTO_STOP_CHOICES.contains(&AppSettings::default().silence_auto_stop_secs));
    }

    /// Settings as `load_settings` reads them from `json`, without the model detection.
    fn load_from_json(json: &str) -> AppSettings {
        let mut settings: AppSettings = serde_json::from_str(json).unwrap();
        let saved = serde_json::from_str(json).unwrap();
        migrate_silence_auto_stop(&saved, &mut settings);
        migrate_output(&saved, &mut settings);
        settings
    }

    #[test]
    fn old_silence_auto_stop_switch_is_migrated() {
        assert_eq!(load_from_json(r#"{ "silence_auto_stop": false }"#).silence_auto_stop_secs, 0);
        assert_eq!(load_from_json(r#"{ "silence_auto_stop": true }"#).silence_auto_stop_secs, 15);
        assert_eq!(load_from_json(r#"{ "silence_auto_stop": false, "silence_auto_stop_secs": 30 }"#).silence_auto_stop_secs, 30);
        assert_eq!(load_from_json("{}").silence_auto_stop_secs, 15);
        let settings = load_from_json(r#"{ "silence_auto_stop": false }"#);
        assert!(to_json(&settings).get("silence_auto_stop").is_none());
    }

    #[test]
    fn old_bubble_click_key_is_still_read() {
        let settings: AppSettings = serde_json::from_str(r#"{ "bubble_click_opens_settings": false }"#).unwrap();
        assert!(!settings.bubble_click_opens_window);
        assert!(to_json(&settings).get("bubble_click_opens_settings").is_none());
    }
}

//! Profiles: sets of dictation settings (model, language, refining, output and how a
//! dictation ends), each with an optional shortcut that selects it and starts a
//! dictation. One profile is always active. The flat fields of `AppSettings` are its
//! working values, so a change on the Dictation tab changes the active profile.
//! Names and tags are generated from the settings, nothing is typed.

use crate::*;

/// A global shortcut: `MOD_*` flags and a virtual key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Shortcut {
    pub(crate) mods: u32,
    pub(crate) vk: u32,
}

impl Shortcut {
    /// The shortcut of 1.2.0 and earlier, which the first profile takes over.
    pub(crate) const DEFAULT: Shortcut = Shortcut { mods: MOD_CONTROL, vk: VK_SPACE as u32 };

    /// E.g. "Ctrl + Space".
    pub(crate) fn label(self) -> String {
        hotkey_label(self.mods, self.vk)
    }

    /// E.g. "Ctrl+Space", for the shortcut chips and the menus.
    pub(crate) fn short_label(self) -> String {
        self.label().replace(" + ", "+")
    }
}

/// The settings of one profile, stored in the `profiles` list of settings.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    pub(crate) model: ModelChoice,
    pub(crate) language: String,
    pub(crate) refine_on_stop: bool,
    pub(crate) output: OutputMode,
    pub(crate) also_copy_to_clipboard: bool,
    pub(crate) enter_stops_recording: bool,
    pub(crate) silence_auto_stop_secs: u64,
    /// Selects the profile and starts a dictation. None: no shortcut.
    pub(crate) shortcut: Option<Shortcut>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile::from_settings(&AppSettings::default(), None)
    }
}

impl Profile {
    /// A profile with the working values of `settings`.
    pub(crate) fn from_settings(settings: &AppSettings, shortcut: Option<Shortcut>) -> Profile {
        Profile {
            model: settings.model,
            language: settings.language.clone(),
            refine_on_stop: settings.refine_on_stop,
            output: settings.output,
            also_copy_to_clipboard: settings.also_copy_to_clipboard,
            enter_stops_recording: settings.enter_stops_recording,
            silence_auto_stop_secs: settings.silence_auto_stop_secs,
            shortcut,
        }
    }

    /// Copy the values into the working values of `settings`.
    fn apply_to(&self, settings: &mut AppSettings) {
        settings.model = self.model;
        settings.language = self.language.clone();
        settings.refine_on_stop = self.refine_on_stop;
        settings.output = self.output;
        settings.also_copy_to_clipboard = self.also_copy_to_clipboard;
        settings.enter_stops_recording = self.enter_stops_recording;
        settings.silence_auto_stop_secs = self.silence_auto_stop_secs;
    }
}

impl AppSettings {
    /// The profiles with the working values in the active one.
    pub(crate) fn current_profiles(&self) -> Vec<Profile> {
        let mut profiles = self.profiles.clone();
        if let Some(active) = profiles.get_mut(self.active_profile) {
            *active = Profile::from_settings(self, active.shortcut);
        }
        profiles
    }

    /// Write the working values into the active profile.
    pub(crate) fn store_active_profile(&mut self) {
        self.profiles = self.current_profiles();
    }

    /// Make the profile at `index` the active one and load its values.
    fn activate_profile(&mut self, index: usize) {
        self.store_active_profile();
        self.active_profile = index;
        self.profiles[index].clone().apply_to(self);
    }

    /// The shortcut of the active profile.
    pub(crate) fn active_shortcut(&self) -> Option<Shortcut> {
        self.profiles.get(self.active_profile).and_then(|profile| profile.shortcut)
    }

    /// Settings from before profiles get one profile with their values and the old
    /// global shortcut. A file with profiles gets the active one's values.
    pub(crate) fn ensure_profiles(&mut self, saved: &serde_json::Value) {
        if self.profiles.is_empty() {
            let number = |key: &str| saved.get(key).and_then(serde_json::Value::as_u64).map(|value| value as u32);
            let shortcut = match (number("hotkey_mods"), number("hotkey_vk")) {
                (Some(mods), Some(vk)) if vk != 0 => Shortcut { mods, vk },
                _ => Shortcut::DEFAULT,
            };
            self.profiles = vec![Profile::from_settings(self, Some(shortcut))];
            self.active_profile = 0;
        }
        self.active_profile = self.active_profile.min(self.profiles.len() - 1);
        self.profiles[self.active_profile].clone().apply_to(self);
    }
}

/// What the profile names and summaries need to know about the models.
pub(crate) fn profile_model_traits(settings: &AppSettings) -> impl Fn(ModelChoice) -> Option<ModelTraits> + '_ {
    move |choice| choice.traits().or_else(|| predefined_model_traits(&settings.model_dir))
}

/// The language a profile dictates in, as a code: "en" for the English models.
fn profile_language(profile: &Profile, traits: Option<ModelTraits>) -> &'static str {
    match traits {
        Some(traits) if !traits.multilingual => "en",
        Some(traits) => model_language(traits.family, &profile.language),
        None => normalize_language(&profile.language),
    }
}

fn multilingual(traits: Option<ModelTraits>) -> bool {
    traits.is_none_or(|traits| traits.multilingual)
}

/// Whether the profile's model transcribes the whole dictation again on stop.
fn profile_refines(profile: &Profile, traits: Option<ModelTraits>) -> bool {
    profile.refine_on_stop && traits.is_some_and(ModelTraits::can_refine)
}

/// The output the profile really uses, see `effective_output`.
fn profile_output(profile: &Profile, traits: Option<ModelTraits>) -> OutputMode {
    if profile_refines(profile, traits) && profile.output == OutputMode::Live {
        OutputMode::Paste
    } else {
        profile.output
    }
}

/// The settings below the model that tell two profiles with the same model and
/// language apart, in the order the names use them.
fn distinguishing_values(profile: &Profile, traits: Option<ModelTraits>) -> [String; 4] {
    let output = profile_output(profile, traits);
    let output = if output == OutputMode::Live && profile.also_copy_to_clipboard {
        "Type live + copy".to_string()
    } else {
        output.label().to_string()
    };
    let refine = match traits.is_some_and(ModelTraits::can_refine) {
        false => String::new(),
        true if profile.refine_on_stop => "Refine".to_string(),
        true => "No refine".to_string(),
    };
    let enter = if profile.enter_stops_recording { "Enter stops" } else { "Enter as usual" };
    [output, refine, enter.to_string(), auto_stop_text(profile.silence_auto_stop_secs)]
}

fn auto_stop_text(seconds: u64) -> String {
    match seconds {
        0 => "No auto-stop".to_string(),
        seconds => format!("Auto-stop {}", silence_auto_stop_label(seconds)),
    }
}

/// The generated names of all profiles, e.g. "Unified Multilingual · German". Two
/// profiles with the same model and language get the first setting that differs
/// appended, identical copies a number.
pub(crate) fn profile_names(profiles: &[Profile], traits: impl Fn(ModelChoice) -> Option<ModelTraits>) -> Vec<String> {
    let mut names: Vec<String> = profiles
        .iter()
        .map(|profile| {
            let model_traits = traits(profile.model);
            if multilingual(model_traits) {
                format!("{} · {}", profile.model.label(), language_label(profile_language(profile, model_traits)))
            } else {
                profile.model.label().to_string()
            }
        })
        .collect();
    let values: Vec<[String; 4]> = profiles
        .iter()
        .map(|profile| distinguishing_values(profile, traits(profile.model)))
        .collect();
    let base_names = names.clone();
    for (index, name) in base_names.iter().enumerate() {
        let group: Vec<usize> = (0..profiles.len()).filter(|other| base_names[*other] == *name).collect();
        if group.len() < 2 {
            continue;
        }
        let differing = (0..4).find(|value| group.iter().any(|other| values[*other][*value] != values[index][*value]));
        if let Some(value) = differing {
            names[index] = format!("{name} · {}", values[index][value]);
        }
    }
    number_duplicates(names)
}

/// "(2)", "(3)" and so on after the second and later of equal names.
fn number_duplicates(names: Vec<String>) -> Vec<String> {
    let mut numbered: Vec<String> = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let count = names[..index].iter().filter(|earlier| *earlier == name).count();
        numbered.push(if count == 0 { name.clone() } else { format!("{name} ({})", count + 1) });
    }
    numbered
}

/// The line below a profile's name: where the text goes and how the dictation ends,
/// e.g. "Paste on stop · Refine · Enter stops · Auto-stop 15 s".
pub(crate) fn profile_summary(profile: &Profile, traits: Option<ModelTraits>) -> String {
    let [output, _, _, _] = distinguishing_values(profile, traits);
    let mut parts = vec![output];
    if profile_refines(profile, traits) {
        parts.push("Refine".to_string());
    }
    if profile.enter_stops_recording {
        parts.push("Enter stops".to_string());
    }
    if profile.silence_auto_stop_secs > 0 {
        parts.push(auto_stop_text(profile.silence_auto_stop_secs));
    }
    parts.join(" · ")
}

/// The short tags of all profiles, shown in the bubble and next to the names: the
/// language code ("EN", "DE", "AUT" for auto-detect), with a digit from the second
/// profile with the same code on ("EN2").
pub(crate) fn profile_tags(profiles: &[Profile], traits: impl Fn(ModelChoice) -> Option<ModelTraits>) -> Vec<String> {
    let codes: Vec<String> = profiles
        .iter()
        .map(|profile| match profile_language(profile, traits(profile.model)) {
            "auto" => "AUT".to_string(),
            code => code.split('-').next().unwrap_or(code).to_ascii_uppercase(),
        })
        .collect();
    codes
        .iter()
        .enumerate()
        .map(|(index, code)| match codes[..index].iter().filter(|earlier| *earlier == code).count() {
            0 => code.clone(),
            count => format!("{code}{}", count + 1),
        })
        .collect()
}

/// Names, tags and summaries of the profiles as the UI shows them.
pub(crate) struct ProfileLabels {
    pub(crate) names: Vec<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) summaries: Vec<String>,
    pub(crate) shortcuts: Vec<Option<Shortcut>>,
    pub(crate) active: usize,
}

pub(crate) fn profile_labels(settings: &AppSettings) -> ProfileLabels {
    let profiles = settings.current_profiles();
    let traits = profile_model_traits(settings);
    ProfileLabels {
        names: profile_names(&profiles, &traits),
        tags: profile_tags(&profiles, &traits),
        summaries: profiles.iter().map(|profile| profile_summary(profile, traits(profile.model))).collect(),
        shortcuts: profiles.iter().map(|profile| profile.shortcut).collect(),
        active: settings.active_profile,
    }
}

/// The language of the active profile, as the narrow bubble shows it after a switch:
/// e.g. "German", "English" for the English models, "Auto" for auto-detection.
pub(crate) fn profile_language_label(settings: &AppSettings) -> String {
    let traits = profile_model_traits(settings)(settings.model);
    match profile_language(&Profile::from_settings(settings, None), traits) {
        "auto" => "Auto".to_string(),
        code => language_label(code).to_string(),
    }
}

/// How long the bubble shows the name of a profile after a switch.
pub(crate) const PROFILE_NOTICE_DURATION: Duration = Duration::from_millis(1500);

/// Make the profile at `index` the active one: its model replaces the loaded one
/// (preloaded when preloading is on), its language is applied to a loaded model.
/// Refused while dictating, `profile_shortcut_pressed` stops the dictation first.
pub(crate) fn select_profile(app: &Arc<AppState>, index: usize) {
    if app.recording.load(Ordering::SeqCst) {
        update_ui(app, |ui| {
            ui.status = "Stop dictation before switching profiles.".to_string();
        });
        return;
    }
    let (before, settings) = {
        let mut settings = app.settings.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if index >= settings.profiles.len() || index == settings.active_profile {
            return;
        }
        let before = settings.clone();
        settings.activate_profile(index);
        (before, settings.clone())
    };
    save_settings(&settings);
    let name = profile_labels(&settings).names[index].clone();
    log_info(&format!("Profile changed to {name}"));
    if settings.model != before.model {
        let _ = app.engine_tx.send(EngineCommand::Unload);
        if settings.preload_model {
            let _ = app.engine_tx.send(EngineCommand::Preload);
        }
    } else if normalize_language(&settings.language) != normalize_language(&before.language) {
        let _ = app.engine_tx.send(EngineCommand::SetLanguage(normalize_language(&settings.language).to_string()));
    }
    let notice = selected_model_notice(&settings);
    update_ui(app, |ui| {
        ui.status = format!("Profile: {name}.");
        ui.profile_notice = Some(Instant::now());
        if ui.model_notice.is_some() {
            ui.model_notice = notice;
        }
    });
    refresh_tray_idle(app);
}

/// A profile's shortcut was pressed. Without a dictation it selects the profile and
/// starts one. During a dictation with this profile it stops it. During a dictation
/// with another profile it stops that one (its text is delivered as usual), selects
/// this profile and starts again. The engine handles the commands in order, and the
/// microphone audio waits in its queue while the new model loads.
pub(crate) fn profile_shortcut_pressed(app: &Arc<AppState>, index: usize) {
    let active = settings_snapshot(app).active_profile;
    if app.recording.load(Ordering::SeqCst) {
        stop_recording(app);
        if index == active {
            return;
        }
    }
    select_profile(app, index);
    start_recording(app);
}

/// Add a copy of the active profile without a shortcut and select it.
pub(crate) fn add_profile(app: &Arc<AppState>) {
    if app.recording.load(Ordering::SeqCst) {
        update_ui(app, |ui| {
            ui.status = "Stop dictation before adding a profile.".to_string();
        });
        return;
    }
    let settings = {
        let mut settings = app.settings.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        settings.store_active_profile();
        let mut copy = settings.profiles[settings.active_profile].clone();
        copy.shortcut = None;
        settings.profiles.push(copy);
        let index = settings.profiles.len() - 1;
        settings.activate_profile(index);
        settings.clone()
    };
    save_settings(&settings);
    register_profile_hotkeys(app);
    update_ui(app, |ui| {
        ui.status = "New profile added. Its changes apply to it alone.".to_string();
    });
}

/// Remove the profile at `index`. The last profile stays. Removing the active one
/// selects the profile before it.
pub(crate) fn delete_profile(app: &Arc<AppState>, index: usize) {
    let (active, count) = {
        let settings = settings_snapshot(app);
        (settings.active_profile, settings.profiles.len())
    };
    if count < 2 || index >= count {
        return;
    }
    if index == active {
        if app.recording.load(Ordering::SeqCst) {
            update_ui(app, |ui| {
                ui.status = "Stop dictation before removing its profile.".to_string();
            });
            return;
        }
        select_profile(app, if index == 0 { 1 } else { index - 1 });
    }
    let (settings, name) = {
        let mut settings = app.settings.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let name = profile_labels(&settings).names[index].clone();
        settings.store_active_profile();
        settings.profiles.remove(index);
        if settings.active_profile > index {
            settings.active_profile -= 1;
        }
        (settings.clone(), name)
    };
    save_settings(&settings);
    register_profile_hotkeys(app);
    update_ui(app, |ui| {
        ui.status = format!("Profile removed: {name}.");
    });
}

/// Give the profile at `index` a shortcut, or remove it with None. A shortcut of
/// another profile is refused. Returns whether the shortcut was set.
pub(crate) fn set_profile_shortcut(app: &Arc<AppState>, index: usize, shortcut: Option<Shortcut>) -> bool {
    let settings = settings_snapshot(app);
    if let Some(shortcut) = shortcut {
        if let Some(owner) = settings
            .profiles
            .iter()
            .enumerate()
            .position(|(other, profile)| other != index && profile.shortcut == Some(shortcut))
        {
            let name = profile_labels(&settings).names[owner].clone();
            update_ui(app, |ui| {
                ui.status = format!("{} already belongs to {name}.", shortcut.label());
            });
            return false;
        }
    }
    let settings = {
        let mut settings = app.settings.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(profile) = settings.profiles.get_mut(index) else {
            return false;
        };
        profile.shortcut = shortcut;
        settings.clone()
    };
    save_settings(&settings);
    true
}

/// Hotkey ids of the profiles: the base plus the profile's index.
pub(crate) const PROFILE_HOTKEY_BASE: i32 = 100;

/// How many profile hotkeys are registered, so the next registration frees them all.
static REGISTERED_PROFILE_HOTKEYS: AtomicUsize = AtomicUsize::new(0);

/// Free all profile hotkeys, e.g. while a new shortcut is captured.
pub(crate) fn unregister_profile_hotkeys(app: &Arc<AppState>) {
    let hwnd = hwnd_from_app(app);
    if hwnd == null_mut() {
        return;
    }
    let count = REGISTERED_PROFILE_HOTKEYS.swap(0, Ordering::SeqCst);
    for index in 0..count {
        unsafe {
            UnregisterHotKey(hwnd, PROFILE_HOTKEY_BASE + index as i32);
        }
    }
}

/// (Re)register the shortcuts of all profiles. Returns the labels of those that
/// another app has taken.
pub(crate) fn register_profile_hotkeys(app: &Arc<AppState>) -> Vec<String> {
    unregister_profile_hotkeys(app);
    let hwnd = hwnd_from_app(app);
    if hwnd == null_mut() {
        return Vec::new();
    }
    let settings = settings_snapshot(app);
    let mut taken = Vec::new();
    for (index, profile) in settings.profiles.iter().enumerate() {
        let Some(shortcut) = profile.shortcut else {
            continue;
        };
        let registered = unsafe {
            RegisterHotKey(hwnd, PROFILE_HOTKEY_BASE + index as i32, shortcut.mods | MOD_NOREPEAT, shortcut.vk) != 0
        };
        if !registered {
            log_error(&format!(
                "Shortcut {} (mods=0x{:x}, vk=0x{:x}) is already taken by another app.",
                shortcut.label(),
                shortcut.mods,
                shortcut.vk
            ));
            taken.push(shortcut.label());
        }
    }
    REGISTERED_PROFILE_HOTKEYS.store(settings.profiles.len(), Ordering::SeqCst);
    taken
}

/// The profile of a WM_HOTKEY id, None for other hotkeys.
pub(crate) fn profile_of_hotkey(id: i32) -> Option<usize> {
    let count = REGISTERED_PROFILE_HOTKEYS.load(Ordering::SeqCst) as i32;
    (PROFILE_HOTKEY_BASE..PROFILE_HOTKEY_BASE + count)
        .contains(&id)
        .then(|| (id - PROFILE_HOTKEY_BASE) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(model: ModelChoice, language: &str) -> Profile {
        Profile { model, language: language.to_string(), ..Profile::default() }
    }

    fn names(profiles: &[Profile]) -> Vec<String> {
        profile_names(profiles, ModelChoice::traits)
    }

    #[test]
    fn names_add_the_language_for_multilingual_models_only() {
        let profiles = [
            profile(ModelChoice::UnifiedEnglish, "de"),
            profile(ModelChoice::UnifiedMultilingual, "de"),
            profile(ModelChoice::Multilingual, "pl"),
        ];
        assert_eq!(names(&profiles), ["Unified English", "Unified Multilingual · German", "Nemotron Multilingual · Auto-detect"]);
    }

    #[test]
    fn equal_names_get_the_first_differing_setting_or_a_number() {
        let mut paste = profile(ModelChoice::English, "auto");
        paste.output = OutputMode::Paste;
        let mut enter = profile(ModelChoice::English, "auto");
        enter.enter_stops_recording = true;
        let live = profile(ModelChoice::English, "auto");
        assert_eq!(
            names(&[live.clone(), paste.clone()]),
            ["Nemotron English · Type live", "Nemotron English · Paste on stop"]
        );
        assert_eq!(
            names(&[live.clone(), enter.clone()]),
            ["Nemotron English · Enter as usual", "Nemotron English · Enter stops"]
        );
        assert_eq!(names(&[live.clone(), live.clone(), live]), ["Nemotron English", "Nemotron English (2)", "Nemotron English (3)"]);
    }

    #[test]
    fn summaries_list_output_refining_enter_and_auto_stop() {
        let mut unified = profile(ModelChoice::UnifiedEnglish, "auto");
        unified.enter_stops_recording = true;
        assert_eq!(profile_summary(&unified, ModelChoice::UnifiedEnglish.traits()), "Paste on stop · Refine · Enter stops · Auto-stop 15 s");
        let mut nemotron = profile(ModelChoice::English, "auto");
        nemotron.silence_auto_stop_secs = 0;
        nemotron.also_copy_to_clipboard = true;
        assert_eq!(profile_summary(&nemotron, ModelChoice::English.traits()), "Type live + copy");
    }

    #[test]
    fn tags_come_from_the_language_and_get_a_digit_on_collision() {
        let profiles = [
            profile(ModelChoice::UnifiedEnglish, "de"),
            profile(ModelChoice::UnifiedMultilingual, "de"),
            profile(ModelChoice::English, "auto"),
            profile(ModelChoice::Multilingual, "auto"),
            profile(ModelChoice::Multilingual, "ja-JP"),
            profile(ModelChoice::UnifiedMultilingual, "de"),
        ];
        assert_eq!(profile_tags(&profiles, ModelChoice::traits), ["EN", "DE", "EN2", "AUT", "JA", "DE2"]);
    }

    #[test]
    fn old_settings_become_one_profile_with_the_old_shortcut() {
        let json = r#"{ "model": "unified-multilingual", "language": "de", "output": "clipboard", "hotkey_mods": 3, "hotkey_vk": 77 }"#;
        let mut settings: AppSettings = serde_json::from_str(json).unwrap();
        settings.ensure_profiles(&serde_json::from_str(json).unwrap());
        assert_eq!(settings.profiles.len(), 1);
        let first = &settings.profiles[0];
        assert_eq!((first.model, first.language.as_str(), first.output), (ModelChoice::UnifiedMultilingual, "de", OutputMode::Clipboard));
        assert_eq!(first.shortcut, Some(Shortcut { mods: 3, vk: 77 }));

        let mut fresh: AppSettings = serde_json::from_str("{}").unwrap();
        fresh.ensure_profiles(&serde_json::Value::Null);
        assert_eq!(fresh.profiles[0].shortcut, Some(Shortcut::DEFAULT));
    }

    #[test]
    fn the_active_profile_supplies_the_working_values() {
        let json = r#"{ "active_profile": 1, "profiles": [ { "model": "english" }, { "model": "multilingual", "language": "fr", "output": "paste" } ] }"#;
        let mut settings: AppSettings = serde_json::from_str(json).unwrap();
        settings.ensure_profiles(&serde_json::from_str(json).unwrap());
        assert_eq!((settings.model, settings.language.as_str(), settings.output), (ModelChoice::Multilingual, "fr", OutputMode::Paste));

        settings.output = OutputMode::Clipboard;
        settings.activate_profile(0);
        assert_eq!(settings.model, ModelChoice::English);
        assert_eq!(settings.profiles[1].output, OutputMode::Clipboard);

        // The working values are not written next to the profiles.
        let written = serde_json::to_value(&settings).unwrap();
        assert!(written.get("model").is_none() && written.get("hotkey_vk").is_none());
        assert_eq!(written["profiles"][1]["output"], "clipboard");
    }

    #[test]
    fn an_out_of_range_active_profile_is_clamped() {
        let json = r#"{ "active_profile": 7, "profiles": [ { "model": "english" } ] }"#;
        let mut settings: AppSettings = serde_json::from_str(json).unwrap();
        settings.ensure_profiles(&serde_json::from_str(json).unwrap());
        assert_eq!(settings.active_profile, 0);
    }
}

//! Speech models: finding, checking and loading Nemotron and Unified models, GPU
//! probing, languages, model switching and the `SpeechModel` the engine talks to.

use crate::*;

/// Unified streaming: 560 ms chunks with 0.56 s of audio after each chunk and 2.8 s
/// before it. The upstream default of 5.6 s before it was too slow on a mid-range
/// CPU (single chunks took longer than their 560 ms), 2.8 s needed about 40 % less
/// time at the same text quality (see the README).
const UNIFIED_STREAMING: UnifiedStreamingConfig = UnifiedStreamingConfig {
    left_context_secs: 2.8,
    chunk_secs: 0.56,
    right_context_secs: 0.56,
};

/// Switch the speech model: unload the current one (freeing its RAM) and, with
/// preloading on, load the new one in the background right away.
pub(crate) fn select_model(app: &Arc<AppState>, choice: ModelChoice) {
    if app.recording.load(Ordering::SeqCst) {
        update_ui(app, |ui| {
            ui.status = "Stop dictation before switching models.".to_string();
        });
        return;
    }
    if model_arriving(&downloads_snapshot(app), choice) {
        update_ui(app, |ui| {
            ui.status = format!("Wait until {} is downloaded.", choice.label());
        });
        return;
    }
    if !model_choice_available(&settings_snapshot(app), choice) {
        log_info(
            "Predefined needs NEMOTRON_MODEL_DIR or \"model_dir\" in config\\settings.json \
             (restart the app after setting it).",
        );
        update_ui(app, |ui| {
            ui.status = "No model folder is set for Predefined. See the log.".to_string();
        });
        return;
    }
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if settings.model == choice {
            return;
        }
        settings.model = choice;
        settings.clone()
    };
    save_settings(&settings);
    log_info(&format!("Speech model changed to {}", choice.label()));

    let _ = app.engine_tx.send(EngineCommand::Unload);
    if settings.preload_model {
        let _ = app.engine_tx.send(EngineCommand::Preload);
    }
    // A shown notice follows the new choice: gone once an installed model is selected.
    let notice = selected_model_notice(&settings);
    update_ui(app, |ui| {
        ui.status = if settings.preload_model {
            format!("Switching to {}...", choice.label())
        } else {
            format!("{} selected. Loads on first dictation.", choice.label())
        };
        if ui.model_notice.is_some() {
            ui.model_notice = notice;
        }
    });
}

/// Switch between GPU and CPU processing. The device is fixed when a model is
/// loaded, so this unloads it and (with preloading on) loads it again.
pub(crate) fn select_compute(app: &Arc<AppState>, choice: ComputeChoice) {
    if app.recording.load(Ordering::SeqCst) {
        update_ui(app, |ui| {
            ui.status = "Stop dictation before switching processing.".to_string();
        });
        return;
    }
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if settings.compute == choice {
            return;
        }
        settings.compute = choice;
        settings.clone()
    };
    save_settings(&settings);
    log_info(&format!("Processing changed to {}", choice.label()));

    let _ = app.engine_tx.send(EngineCommand::Unload);
    if settings.preload_model {
        let _ = app.engine_tx.send(EngineCommand::Preload);
    }
    update_ui(app, |ui| {
        ui.status = if settings.preload_model {
            format!("Reloading the model for processing: {}...", choice.label())
        } else {
            format!("Processing: {}. Applies on the next dictation.", choice.label())
        };
    });
}

/// What the selected model is. For Predefined it comes from the folder's files,
/// None when no usable folder is set.
pub(crate) fn selected_model_traits(settings: &AppSettings) -> Option<ModelTraits> {
    settings
        .model
        .traits()
        .or_else(|| predefined_model_traits(&settings.model_dir))
}

/// The language only matters for the multilingual models, so the Language
/// controls exist only for them. A Predefined folder that cannot be read keeps
/// them, the error shows up when it is loaded.
pub(crate) fn language_selectable(settings: &AppSettings) -> bool {
    selected_model_traits(settings).is_none_or(|traits| traits.multilingual)
}

/// Whether the selected model transcribes the whole dictation again on stop.
pub(crate) fn refines_on_stop(settings: &AppSettings) -> bool {
    settings.refine_on_stop && selected_model_traits(settings).is_some_and(ModelTraits::can_refine)
}

/// Set the spoken language of the multilingual models. Applied immediately to a
/// loaded model (no reload) and saved for future loads. A model that does not
/// offer it uses Auto-detect until another model is selected.
pub(crate) fn select_language(app: &Arc<AppState>, code: &'static str) {
    if app.recording.load(Ordering::SeqCst) {
        update_ui(app, |ui| {
            ui.status = "Stop dictation before changing the language.".to_string();
        });
        return;
    }
    let settings = {
        let mut settings = app
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !language_selectable(&settings) {
            drop(settings);
            update_ui(app, |ui| {
                ui.status = "The language applies to the multilingual models only.".to_string();
            });
            return;
        }
        if normalize_language(&settings.language) == code {
            return;
        }
        settings.language = code.to_string();
        settings.clone()
    };
    save_settings(&settings);
    let _ = app.engine_tx.send(EngineCommand::SetLanguage(code.to_string()));
    update_ui(app, |ui| {
        ui.status = format!("Language set to {}.", language_label(code));
    });
}

/// The texts for the application window after a failed model load.
pub(crate) struct ModelErrorStatus {
    /// The status line under the window title.
    pub(crate) status: String,
    /// The model state on the Dictation tab.
    pub(crate) model_status: String,
}

/// Tell the user why the model did not load. A model that is simply not
/// installed opens the Dictation tab with an annotation that explains what to do,
/// every other failure shows an error message with the details. Returns the
/// matching texts for the window.
pub(crate) fn report_model_error(app: &Arc<AppState>, err: &anyhow::Error) -> ModelErrorStatus {
    if let Some(missing) = err.downcast_ref::<ModelNotInstalled>() {
        log_info(&missing.to_string());
        let notice = model_notice_for(missing.choice);
        show_model_notice(app, notice);
        return notice.status();
    }

    let message = format!("{err:#}");
    log_error(&format!("Speech model failed to load: {message}"));
    notify_user(
        "Nemotron Bubble: speech model failed to load",
        &format!(
            "{message}\n\nYou can choose the speech model in the application window.\n\n\
             Log file: {}",
            log_path().display()
        ),
        MB_ICONERROR,
    );
    ModelErrorStatus {
        status: "The speech model failed to load. See the log.".to_string(),
        model_status: "Failed to load - see log.".to_string(),
    }
}

/// Why the selected speech model cannot be used, shown as an annotation over
/// the Dictation tab of the application window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModelNotice {
    /// No speech model is installed at all, e.g. on the first start.
    NoModel,
    /// The selected model is missing but another one is installed, e.g. after
    /// copying only the settings to another computer.
    SelectedMissing {
        selected: ModelChoice,
        installed: ModelChoice,
    },
}

impl ModelNotice {
    /// The status line and the Speech model detail line that go with the notice.
    pub(crate) fn status(self) -> ModelErrorStatus {
        let status = match self {
            ModelNotice::NoModel => "No speech model installed yet.".to_string(),
            ModelNotice::SelectedMissing { selected, .. } => {
                format!("{} is not installed.", selected.label())
            }
        };
        ModelErrorStatus {
            status,
            model_status: "Not installed.".to_string(),
        }
    }
}

/// The notice for a selected standard model `choice` that is not installed.
pub(crate) fn model_notice_for(choice: ModelChoice) -> ModelNotice {
    match installed_model_besides(choice) {
        Some(installed) => ModelNotice::SelectedMissing {
            selected: choice,
            installed,
        },
        None => ModelNotice::NoModel,
    }
}

/// The notice for the selected model, None when it can be used. Only the standard
/// models qualify, a Predefined folder is the user's own business and reports its
/// problems as errors.
pub(crate) fn selected_model_notice(settings: &AppSettings) -> Option<ModelNotice> {
    settings.model.folder_name()?;
    if find_model_dir(settings.model, &settings.model_dir).is_ok() {
        return None;
    }
    Some(model_notice_for(settings.model))
}

/// Show `notice` over the Dictation tab and open the application window there. Safe
/// to call from any thread, the window is opened by the UI thread.
pub(crate) fn show_model_notice(app: &Arc<AppState>, notice: ModelNotice) {
    let status = notice.status();
    update_ui(app, |ui| {
        ui.model_notice = Some(notice);
        ui.status = status.status;
        ui.model_status = status.model_status;
    });
    unsafe {
        let hwnd = hwnd_from_app(app);
        if hwnd != null_mut() {
            PostMessageW(hwnd, WM_SHOW_MODEL_NOTICE, 0, 0);
        }
    }
}

/// Remove the notice, e.g. when its ✕ was clicked or the problem is solved.
pub(crate) fn clear_model_notice(app: &Arc<AppState>) {
    if lock_ui(app).model_notice.is_some() {
        update_ui(app, |ui| ui.model_notice = None);
    }
}

/// Another standard model than `choice` that is installed, if there is one.
pub(crate) fn installed_model_besides(choice: ModelChoice) -> Option<ModelChoice> {
    ModelChoice::ALL
        .iter()
        .copied()
        .filter(|other| *other != choice && other.folder_name().is_some())
        .find(|other| find_model_dir(*other, "").is_ok())
}

/// The files of a standard model are in none of the searched folders. Kept as its
/// own type so `report_model_error` can tell it apart from real load failures.
#[derive(Debug)]
pub(crate) struct ModelNotInstalled {
    pub(crate) choice: ModelChoice,
    pub(crate) searched: Vec<PathBuf>,
}

impl std::fmt::Display for ModelNotInstalled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} is not installed. No model files in these folders:\n{}",
            self.choice.label(),
            self.searched
                .iter()
                .map(|path| format!("  - {}", path.display()))
                .collect::<Vec<_>>()
                .join("\n")
        )
    }
}

impl std::error::Error for ModelNotInstalled {}

/// The process-wide ONNX Runtime environment (parakeet-rs >= 0.4 requires one).
/// Created on first use and shared by every model load, e.g. when switching models.
pub(crate) fn ort_environment() -> Result<Environment> {
    static ENV: OnceCell<Environment> = OnceCell::new();
    ENV.get_or_try_init(|| parakeet_rs::ort::init().build())
        .cloned()
        .map_err(|err| anyhow!("failed to initialize ONNX Runtime: {err}"))
}

/// A loaded speech model of either family, with the operations a dictation needs.
pub(crate) enum SpeechModel {
    Nemotron(Nemotron),
    Unified { model: ParakeetUnified, multilingual: bool },
}

impl SpeechModel {
    pub(crate) fn traits(&self) -> ModelTraits {
        match self {
            SpeechModel::Nemotron(model) => ModelTraits {
                family: ModelFamily::Nemotron,
                multilingual: model.mode() == NemotronMode::Multilingual,
            },
            SpeechModel::Unified { multilingual, .. } => ModelTraits {
                family: ModelFamily::Unified,
                multilingual: *multilingual,
            },
        }
    }

    /// Samples per streaming chunk at 16 kHz, e.g. 8960 for 560 ms.
    pub(crate) fn chunk_samples(&self) -> usize {
        match self {
            SpeechModel::Nemotron(model) => model.chunk_samples(),
            SpeechModel::Unified { model, .. } => model.streaming_config().chunk_samples(),
        }
    }

    /// Forget the previous dictation.
    pub(crate) fn reset(&mut self) {
        match self {
            SpeechModel::Nemotron(model) => model.reset(),
            SpeechModel::Unified { model, .. } => model.reset(),
        }
    }

    /// Transcribe the next chunk and return the text it added.
    pub(crate) fn transcribe_chunk(&mut self, chunk: &[f32]) -> Result<String> {
        match self {
            SpeechModel::Nemotron(model) => model.transcribe_chunk(chunk),
            SpeechModel::Unified { model, .. } => model.transcribe_chunk(chunk),
        }
        .map_err(|err| anyhow!("{err}"))
    }

    /// The end of the stream: `rest` (less than a chunk), then whatever the model
    /// still holds back. Nemotron gets the rest padded with silence and
    /// `flush_passes` chunks of silence, Unified flushes its buffer. `on_text`
    /// receives the text this adds. Errors are ignored, because the text
    /// recognized so far is still worth keeping.
    pub(crate) fn finish_stream(&mut self, rest: &[f32], flush_passes: usize, mut on_text: impl FnMut(&str)) {
        let mut emit = |result: Result<String, parakeet_rs::Error>| {
            if let Ok(text) = result {
                if !text.is_empty() {
                    on_text(&text);
                }
            }
        };
        match self {
            SpeechModel::Nemotron(model) => {
                let chunk_size = model.chunk_samples();
                if !rest.is_empty() {
                    let mut padded = rest.to_vec();
                    padded.resize(chunk_size, 0.0);
                    emit(model.transcribe_chunk(&padded));
                }
                let silence = vec![0.0; chunk_size];
                for _ in 0..flush_passes {
                    emit(model.transcribe_chunk(&silence));
                }
            }
            SpeechModel::Unified { model, .. } => {
                if !rest.is_empty() {
                    emit(model.transcribe_chunk(rest));
                }
                emit(model.flush());
            }
        }
    }

    /// Everything the stream recognized since the last reset.
    pub(crate) fn transcript(&self) -> String {
        match self {
            SpeechModel::Nemotron(model) => model.get_transcript(),
            SpeechModel::Unified { model, .. } => model.get_transcript(),
        }
    }

    /// Transcribe a whole recording (16 kHz mono) in one pass. Only Unified models
    /// can, see `ModelTraits::can_refine`.
    pub(crate) fn refine(&mut self, audio: &[f32]) -> Result<String> {
        match self {
            SpeechModel::Nemotron(_) => Err(anyhow!("Nemotron models cannot refine")),
            SpeechModel::Unified { model, .. } => model
                .transcribe_samples(audio.to_vec(), NEMOTRON_SAMPLE_RATE as u32, 1, None)
                .map(|result| result.text)
                .map_err(|err| anyhow!("{err}")),
        }
    }
}

/// The state line below the Speech model heading, e.g. "Loaded, German · CPU". The
/// model's name is not in it, the highlighted row of the model list shows it.
pub(crate) fn model_status_label(model: &SpeechModel, language: &str, on_gpu: bool) -> String {
    let traits = model.traits();
    let device = if on_gpu { "GPU" } else { "CPU" };
    if traits.multilingual {
        let code = model_language(traits.family, language);
        format!("Loaded, {} · {device}", language_label(code))
    } else {
        format!("Loaded · {device}")
    }
}

/// Point a multilingual model at the saved `language` (a LANGUAGES code). A language
/// the model does not offer becomes "auto". Takes effect from the next audio chunk,
/// no reload needed. English models ignore it.
pub(crate) fn apply_language(model: &mut SpeechModel, language: &str) -> Result<()> {
    let traits = model.traits();
    if !traits.multilingual {
        return Ok(());
    }
    let code = model_language(traits.family, language);
    match model {
        SpeechModel::Nemotron(model) => model.set_target_lang(code),
        SpeechModel::Unified { model, .. } => model.set_target_lang(code),
    }
    .map_err(|err| anyhow!("failed to set language '{code}': {err}"))?;
    log_info(&format!("{} language: {} ({code})", traits.label(), language_label(code)));
    Ok(())
}

/// Check that DirectML can open a GPU, by registering it (with "fail if
/// unavailable") on a throwaway session builder. parakeet-rs itself registers
/// DirectML with a silent CPU fallback, so without this check "GPU" could quietly
/// run on the CPU.
pub(crate) fn probe_directml(environment: &Environment) -> Result<()> {
    use parakeet_rs::ort::ep::DirectML;
    use parakeet_rs::ort::session::Session;
    let builder = Session::builder(environment).map_err(|err| anyhow!("{err}"))?;
    builder
        .with_execution_providers([DirectML::default().build().error_on_failure()])
        .map_err(|err| anyhow!("{err}"))?;
    Ok(())
}

/// Load the model in `model_dir`, a model of `family`, on the GPU or the CPU.
pub(crate) fn load_with_device(model_dir: &Path, family: ModelFamily, on_gpu: bool) -> Result<SpeechModel> {
    let mut exec_config = ExecutionConfig::new().with_environment(ort_environment()?);
    if on_gpu {
        // DirectML requires memory patterns off and sequential execution.
        exec_config = exec_config
            .with_execution_provider(ExecutionProvider::DirectML)
            .with_custom_configure(|builder| {
                Ok(builder
                    .with_memory_pattern(false)?
                    .with_parallel_execution(false)?)
            });
    }
    let failed = |err: parakeet_rs::Error| anyhow!("failed to load {}: {err}", model_dir.display());
    Ok(match family {
        ModelFamily::Nemotron => SpeechModel::Nemotron(Nemotron::from_pretrained(model_dir, Some(exec_config)).map_err(failed)?),
        ModelFamily::Unified => {
            let mut model = ParakeetUnified::from_pretrained_with_streaming_config(model_dir, Some(exec_config), UNIFIED_STREAMING)
                .map_err(failed)?;
            // Only the multilingual model accepts a language. "auto" is its default
            // anyway, and the saved language is applied right after loading.
            let multilingual = model.set_target_lang("auto").is_ok();
            SpeechModel::Unified { model, multilingual }
        }
    })
}

/// A loaded model plus where it came from and where it runs.
pub(crate) struct LoadedModel {
    pub(crate) model: SpeechModel,
    pub(crate) dir: PathBuf,
    pub(crate) on_gpu: bool,
}

/// Load the selected speech model with the selected processing and language.
pub(crate) fn load_speech_model(settings: &AppSettings) -> Result<LoadedModel> {
    let choice = settings.model;
    let model_dir = find_model_dir(choice, &settings.model_dir)?;
    log_info(&format!(
        "Loading {} (processing: {}) from {}",
        choice.label(),
        settings.compute.label(),
        model_dir.display()
    ));
    check_model_files(&model_dir)?;
    // The files decide, so a folder with another model than its name says still loads.
    let traits = detect_model_traits(&model_dir)?;
    if choice.traits().is_some_and(|expected| expected != traits) {
        log_error(&format!(
            "{} was selected, but {} contains {}.",
            choice.label(),
            model_dir.display(),
            traits.label()
        ));
    }

    let started = Instant::now();
    let gpu_usable = match settings.compute {
        ComputeChoice::Cpu => false,
        ComputeChoice::Gpu => {
            probe_directml(&ort_environment()?).map_err(|err| {
                anyhow!(
                    "GPU processing was selected, but no usable GPU was found (DirectML: {err}).\n\n\
                     Choose Auto or CPU under Processing in the settings."
                )
            })?;
            true
        }
        ComputeChoice::Auto => match probe_directml(&ort_environment()?) {
            Ok(()) => true,
            Err(err) => {
                log_info(&format!("No usable GPU (DirectML: {err}); using the CPU."));
                false
            }
        },
    };
    let (mut model, on_gpu) = match load_with_device(&model_dir, traits.family, gpu_usable) {
        Ok(model) => (model, gpu_usable),
        Err(err) if gpu_usable && settings.compute == ComputeChoice::Auto => {
            log_error(&format!("Loading on the GPU failed, retrying on the CPU: {err:#}"));
            (load_with_device(&model_dir, traits.family, false)?, false)
        }
        Err(err) => return Err(err),
    };

    apply_language(&mut model, &settings.language)?;
    log_info(&format!(
        "{} loaded (on the {}) in {:.1}s",
        traits.label(),
        if on_gpu { "GPU via DirectML" } else { "CPU" },
        started.elapsed().as_secs_f32()
    ));

    Ok(LoadedModel {
        model,
        dir: model_dir,
        on_gpu,
    })
}

/// Catch the most common broken-download cases (missing weights file, or a file
/// left truncated by an interrupted download) with a readable message instead of
/// an opaque ONNX error.
pub(crate) fn check_model_files(model_dir: &Path) -> Result<()> {
    const MIN_SIZES: &[(&str, u64)] = &[
        ("encoder.onnx", 1_000_000),
        ("encoder.onnx.data", 2_000_000_000),
        ("decoder_joint.onnx", 10_000_000),
        ("tokenizer.model", 100_000),
    ];
    let mut problems = Vec::new();
    for (name, min) in MIN_SIZES {
        let path = model_dir.join(name);
        match fs::metadata(&path) {
            Ok(meta) => {
                log_info(&format!("  {name}: {} bytes", meta.len()));
                if meta.len() < *min {
                    problems.push(format!(
                        "{name} is only {} bytes, the download looks incomplete",
                        meta.len()
                    ));
                }
            }
            Err(_) => problems.push(format!("{name} is missing")),
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(
            "Model files in {} are not usable:\n  - {}\nDownload the model again on the Dictation tab of the application window.",
            model_dir.display(),
            problems.join("\n  - ")
        ))
    }
}

/// Tell the model in `model_dir` from its `encoder.onnx` (a few MB, the weights are
/// in `encoder.onnx.data`): Nemotron's encoder takes `processed_signal`, Unified's
/// takes `audio_signal`, and the multilingual models of both have a `prompt_index`.
pub(crate) fn detect_model_traits(model_dir: &Path) -> Result<ModelTraits> {
    let path = model_dir.join("encoder.onnx");
    let bytes = fs::read(&path).map_err(|err| anyhow!("cannot read {}: {err}", path.display()))?;
    let contains = |name: &[u8]| bytes.windows(name.len()).any(|window| window == name);
    let family = if contains(b"audio_signal") {
        ModelFamily::Unified
    } else if contains(b"processed_signal") {
        ModelFamily::Nemotron
    } else {
        bail!("{} is neither a Nemotron nor a Unified model", path.display());
    };
    Ok(ModelTraits {
        family,
        multilingual: contains(b"prompt_index"),
    })
}

/// What the Predefined folder holds, read once: the folders are fixed while the
/// app runs (see `model_choice_available`). None when no usable folder is set.
pub(crate) fn predefined_model_traits(configured_dir: &str) -> Option<ModelTraits> {
    static TRAITS: OnceCell<Option<ModelTraits>> = OnceCell::new();
    *TRAITS.get_or_init(|| {
        let dir = find_model_dir(ModelChoice::Predefined, configured_dir).ok()?;
        detect_model_traits(&dir)
            .inspect_err(|err| log_error(&format!("{err:#}")))
            .ok()
    })
}

/// The Predefined folders, in priority order: NEMOTRON_MODEL_DIR, then
/// `model_dir` from settings.json. Empty when neither is set.
pub(crate) fn predefined_model_dirs(configured_dir: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(path) = env::var("NEMOTRON_MODEL_DIR") {
        if !path.trim().is_empty() {
            dirs.push(PathBuf::from(path.trim()));
        }
    }
    if !configured_dir.trim().is_empty() {
        dirs.push(PathBuf::from(configured_dir.trim()));
    }
    dirs
}

/// Whether `choice` can be selected. Only Predefined can be unavailable: it
/// needs NEMOTRON_MODEL_DIR or `model_dir`. Both are fixed while the app runs
/// (settings are read once at startup, and a process keeps its environment), so
/// the UI can grey it out for the whole session.
pub(crate) fn model_choice_available(settings: &AppSettings, choice: ModelChoice) -> bool {
    choice != ModelChoice::Predefined || !predefined_model_dirs(&settings.model_dir).is_empty()
}

/// The model choice for a first start (or an unknown saved value): Predefined
/// when a predefined folder is set, otherwise the first installed model in list
/// order. Falls back to Nemotron English, whose error message then explains the download.
pub(crate) fn detect_model_choice(configured_dir: &str) -> ModelChoice {
    let choice = if !predefined_model_dirs(configured_dir).is_empty() {
        ModelChoice::Predefined
    } else {
        ModelChoice::ALL
            .into_iter()
            .filter(|choice| choice.folder_name().is_some())
            .find(|choice| find_model_dir(*choice, configured_dir).is_ok())
            .unwrap_or(ModelChoice::English)
    };
    log_info(&format!("No speech model chosen yet; selected {}", choice.label()));
    choice
}

pub(crate) fn has_model_files(dir: &Path) -> bool {
    dir.join("encoder.onnx").exists()
        && dir.join("decoder_joint.onnx").exists()
        && dir.join("tokenizer.model").exists()
}

pub(crate) fn find_model_dir(choice: ModelChoice, configured_dir: &str) -> Result<PathBuf> {
    let Some(folder_name) = choice.folder_name() else {
        // Predefined: only the configured folders, never the standard ones.
        let dirs = predefined_model_dirs(configured_dir);
        if dirs.is_empty() {
            return Err(anyhow!(
                "No predefined model folder is set.\n\nSet the NEMOTRON_MODEL_DIR environment \
                 variable or \"model_dir\" in {}, or choose another model on the Dictation tab.",
                settings_path().display()
            ));
        }
        return dirs.iter().find(|dir| has_model_files(dir)).cloned().ok_or_else(|| {
            anyhow!(
                "The predefined model folder does not contain the ONNX files of a speech model:\n{}",
                dirs.iter()
                    .map(|p| format!("  - {}", p.display()))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    };

    let mut candidates = Vec::<PathBuf>::new();
    let mut search_roots = Vec::<PathBuf>::new();
    if let Ok(cwd) = env::current_dir() {
        search_roots.push(cwd);
    }
    // Walk up from the executable so the model is found no matter the working
    // directory. This matters for "Start with Windows", where Windows launches us
    // with the working directory set to System32, and for the cargo layout, where
    // the exe sits in target\release\ but the model is in the project root.
    if let Ok(exe) = env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..5 {
            let Some(d) = dir else { break };
            search_roots.push(d.to_path_buf());
            dir = d.parent();
        }
    }
    for root in &search_roots {
        let candidate = root.join("models").join(folder_name);
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    if let Some(found) = candidates.iter().find(|dir| has_model_files(dir)) {
        return Ok(found.clone());
    }

    Err(anyhow::Error::new(ModelNotInstalled {
        choice,
        searched: candidates,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_installed_error_is_recognized_after_anyhow_wrapping() {
        let err = anyhow::Error::new(ModelNotInstalled {
            choice: ModelChoice::Multilingual,
            searched: vec![PathBuf::from(r"C:\app\models\nemotron_multi")],
        });
        let missing = err.downcast_ref::<ModelNotInstalled>().expect("typed error");
        assert_eq!(missing.choice, ModelChoice::Multilingual);
        assert!(err.to_string().contains(r"C:\app\models\nemotron_multi"));
    }

    #[test]
    fn notice_status_names_the_missing_model() {
        let notice = ModelNotice::SelectedMissing {
            selected: ModelChoice::Multilingual,
            installed: ModelChoice::English,
        };
        assert_eq!(notice.status().status, "Nemotron Multilingual is not installed.");
        assert_eq!(ModelNotice::NoModel.status().model_status, "Not installed.");
    }

    #[test]
    fn predefined_model_never_gets_a_notice() {
        let settings = AppSettings {
            model: ModelChoice::Predefined,
            ..AppSettings::default()
        };
        assert_eq!(selected_model_notice(&settings), None);
    }

    #[test]
    fn model_traits_come_from_the_encoder_inputs() {
        let folder = TestDir::new("model-traits");
        let detect = |bytes: &[u8]| {
            fs::write(folder.path().join("encoder.onnx"), bytes).unwrap();
            detect_model_traits(folder.path())
        };
        let traits = |family, multilingual| ModelTraits { family, multilingual };
        assert_eq!(detect(b"..processed_signal..").unwrap(), traits(ModelFamily::Nemotron, false));
        assert_eq!(detect(b"processed_signal prompt_index").unwrap(), traits(ModelFamily::Nemotron, true));
        assert_eq!(detect(b"..audio_signal..").unwrap(), traits(ModelFamily::Unified, false));
        assert_eq!(detect(b"audio_signal..prompt_index").unwrap(), traits(ModelFamily::Unified, true));
        assert!(detect(b"something else").is_err());
    }
}

//! The speech engine thread and recording control (start, stop, chunk timing).

use crate::*;

pub(crate) const NEMOTRON_SAMPLE_RATE: f64 = 16_000.0;

/// Length of the model's streaming chunk in milliseconds, e.g. 560 for the
/// default export. The chunk size itself comes from the model (`chunk_samples`),
/// because it depends on the latency profile the model was exported with.
pub(crate) fn chunk_duration_ms(model: &SpeechModel) -> f64 {
    model.chunk_samples() as f64 * 1000.0 / NEMOTRON_SAMPLE_RATE
}

#[derive(Clone, Debug)]
pub(crate) enum EngineCommand {
    Preload,
    /// Drop the loaded model (frees its RAM), e.g. after switching models.
    Unload,
    /// Set the spoken language of the multilingual models (a LANGUAGES code).
    SetLanguage(String),
    Start,
    Audio(Vec<f32>),
    Stop,
    Shutdown,
}

/// The audio side of one dictation, free of UI and output: collects 16 kHz
/// samples into the model's chunks, transcribes them, and on stop lets the model
/// finish its stream. Keeps the whole recording when it is refined or saved.
/// Tests feed recorded audio through it.
pub(crate) struct Dictation {
    buffer: Vec<f32>,
    /// The whole recording, only when `start` was asked to keep it.
    audio: Option<Vec<f32>>,
    // Inference time of the current dictation, logged on stop (GPU vs CPU check).
    chunk_time: Duration,
    chunk_count: u32,
}

/// The outcome of a finished dictation.
pub(crate) struct FinishedDictation {
    pub(crate) transcript: String,
    /// Chunks transcribed while recording. The rest and the flush on stop are not counted.
    pub(crate) chunk_count: u32,
    /// Average inference time per chunk. None when no full chunk was transcribed.
    pub(crate) ms_per_chunk: Option<f32>,
    /// The whole recording (16 kHz mono), when `start` was asked to keep it.
    pub(crate) audio: Option<Vec<f32>>,
}

impl Dictation {
    pub(crate) fn new() -> Self {
        Self {
            buffer: Vec::new(),
            audio: None,
            chunk_time: Duration::ZERO,
            chunk_count: 0,
        }
    }

    /// Starts a new dictation and resets the model's streaming state. `keep_audio`
    /// keeps the whole recording for refining or saving it on stop.
    pub(crate) fn start(&mut self, model: &mut SpeechModel, keep_audio: bool) {
        self.buffer.clear();
        self.audio = keep_audio.then(Vec::new);
        self.chunk_time = Duration::ZERO;
        self.chunk_count = 0;
        model.reset();
    }

    /// Adds 16 kHz samples and transcribes every complete chunk. `on_text`
    /// receives the new text of each chunk that produced some. Stops at the
    /// first error.
    pub(crate) fn push_audio(&mut self, model: &mut SpeechModel, samples: &[f32], mut on_text: impl FnMut(&str)) -> Result<()> {
        if let Some(audio) = self.audio.as_mut() {
            audio.extend_from_slice(samples);
        }
        let chunk_size = model.chunk_samples();
        self.buffer.extend_from_slice(samples);
        while self.buffer.len() >= chunk_size {
            let chunk: Vec<f32> = self.buffer.drain(..chunk_size).collect();
            let started = Instant::now();
            let result = model.transcribe_chunk(&chunk);
            self.chunk_time += started.elapsed();
            self.chunk_count += 1;
            let text = result?;
            if !text.is_empty() {
                on_text(&text);
            }
        }
        Ok(())
    }

    /// Lets the model finish its stream: the buffered rest and, for Nemotron,
    /// `flush_passes` chunks of silence, which let it emit its last words. `on_text`
    /// receives the text this adds.
    pub(crate) fn finish(&mut self, model: &mut SpeechModel, flush_passes: usize, on_text: impl FnMut(&str)) -> FinishedDictation {
        model.finish_stream(&self.buffer, flush_passes, on_text);
        self.buffer.clear();

        let finished = FinishedDictation {
            transcript: model.transcript(),
            chunk_count: self.chunk_count,
            ms_per_chunk: (self.chunk_count > 0)
                .then(|| self.chunk_time.as_secs_f32() * 1000.0 / self.chunk_count as f32),
            audio: self.audio.take(),
        };
        self.chunk_time = Duration::ZERO;
        self.chunk_count = 0;
        finished
    }
}

/// Load the selected model for a preload or a dictation and show what was loaded.
fn load_for_engine(app: &Arc<AppState>) -> Result<LoadedModel> {
    let settings = settings_snapshot(app);
    let loaded = load_speech_model(&settings)?;
    let label = model_status_label(&loaded.model, &settings.language, loaded.on_gpu);
    update_ui(app, |ui| ui.model_status = label);
    clear_model_notice(app);
    Ok(loaded)
}

/// The final text of a refining dictation: the whole recording transcribed again.
/// Falls back to the streamed `transcript` when refining fails or finds nothing.
fn refine_text(app: &Arc<AppState>, model: &mut SpeechModel, audio: &[f32], transcript: String) -> String {
    update_ui(app, |ui| {
        ui.refining = true;
        ui.status = "Refining the text...".to_string();
    });
    let started = Instant::now();
    match model.refine(audio) {
        Ok(refined) if !refined.trim().is_empty() => {
            log_info(&format!(
                "Refined {:.1} s of audio in {:.1} s",
                audio.len() as f64 / NEMOTRON_SAMPLE_RATE,
                started.elapsed().as_secs_f32()
            ));
            refined
        }
        Ok(_) => {
            log_info("Refining found no text, the streamed text is kept.");
            transcript
        }
        Err(err) => {
            log_error(&format!("Refining failed, the streamed text is kept: {err:#}"));
            transcript
        }
    }
}

/// Deliver the final text of a dictation as `output` says and return the status line.
fn deliver_text(app: &Arc<AppState>, settings: &AppSettings, output: OutputMode, text: &str) -> String {
    let copy = |done: &str| match set_clipboard_text(text, hwnd_from_app(app)) {
        Ok(()) => done.to_string(),
        Err(err) => {
            log_error(&format!("Clipboard failed: {err:#}"));
            format!("Clipboard failed: {err}")
        }
    };
    match output {
        OutputMode::Paste => {
            match paste_text_to_target(text, hwnd_from_app(app), target_hwnd_from_app(app), settings.paste_delay_ms) {
                Ok(()) => "Stopped. The text was pasted.".to_string(),
                Err(err) => {
                    log_error(&format!("Final paste failed: {err:#}"));
                    format!("Final paste failed: {err}")
                }
            }
        }
        OutputMode::Clipboard => copy("Stopped. The text was copied to the clipboard."),
        OutputMode::Live if settings.also_copy_to_clipboard => copy("Stopped. The text was typed live and copied."),
        OutputMode::Live => "Stopped. The text was typed live.".to_string(),
    }
}

pub(crate) fn run_engine(rx: Receiver<EngineCommand>, app: Arc<AppState>) {
    let mut model: Option<SpeechModel> = None;
    let mut model_path = PathBuf::new();
    let mut on_gpu = false;
    let mut active = false;
    let mut dictation = Dictation::new();
    // Decided when a dictation starts, so a change of the settings during it cannot
    // mix live typing and refining.
    let mut refining = false;
    let mut record_audio = false;
    // The settings of the running dictation. A profile shortcut pressed during it
    // selects another profile before this dictation is finished, so its output must
    // not follow the settings of the new profile.
    let mut dictation_settings = settings_snapshot(&app);
    // Set after a failed background preload so that unrelated settings toggles
    // (each of which re-sends Preload) don't pop the same error dialog again.
    // Cleared by a model switch (Unload); an explicit Start always retries.
    let mut preload_failed = false;

    loop {
        match rx.recv() {
            Ok(EngineCommand::Preload) => {
                if model.is_some() || preload_failed {
                    continue;
                }
                update_ui(&app, |ui| {
                    ui.status = "Loading the speech model...".to_string();
                    ui.model_status = "Loading...".to_string();
                });
                match load_for_engine(&app) {
                    Ok(loaded) => {
                        model = Some(loaded.model);
                        model_path = loaded.dir;
                        on_gpu = loaded.on_gpu;
                        let status = ready_status(&settings_snapshot(&app));
                        update_ui(&app, |ui| ui.status = status);
                    }
                    Err(err) => {
                        preload_failed = true;
                        let error_status = report_model_error(&app, &err);
                        update_ui(&app, |ui| {
                            ui.status = error_status.status;
                            ui.model_status = error_status.model_status;
                        });
                    }
                }
            }
            Ok(EngineCommand::Unload) => {
                active = false;
                preload_failed = false;
                if model.take().is_some() {
                    log_info(&format!("Unloaded the speech model from {}", model_path.display()));
                }
                update_ui(&app, |ui| {
                    ui.model_status = "Not loaded yet.".to_string();
                });
            }
            Ok(EngineCommand::SetLanguage(language)) => {
                // Nothing loaded: the saved setting is applied when the model loads.
                // English models ignore it.
                if let Some(loaded) = model.as_mut() {
                    match apply_language(loaded, &language) {
                        Ok(()) => {
                            let label = model_status_label(loaded, &language, on_gpu);
                            update_ui(&app, |ui| ui.model_status = label);
                        }
                        Err(err) => log_error(&format!("{err:#}")),
                    }
                }
            }
            Ok(EngineCommand::Start) => {
                if model.is_none() {
                    update_ui(&app, |ui| {
                        ui.status = "Loading the speech model...".to_string();
                        ui.model_status = "Loading...".to_string();
                    });
                    match load_for_engine(&app) {
                        Ok(loaded) => {
                            preload_failed = false;
                            model = Some(loaded.model);
                            model_path = loaded.dir;
                            on_gpu = loaded.on_gpu;
                        }
                        Err(err) => {
                            let error_status = report_model_error(&app, &err);
                            app.recording.store(false, Ordering::SeqCst);
                            update_ui(&app, |ui| {
                                ui.model_status = error_status.model_status;
                                ui.recording = false;
                                ui.status = error_status.status;
                            });
                            continue;
                        }
                    }
                }

                if let Some(model) = model.as_mut() {
                    let settings = settings_snapshot(&app);
                    refining = settings.refine_on_stop && model.traits().can_refine();
                    dictation_settings = settings.clone();
                    record_audio = settings.record_audio;
                    dictation.start(model, refining || record_audio);
                    active = true;
                    update_ui(&app, |ui| {
                        ui.recording = true;
                        ui.refining = false;
                        ui.status = "Listening...".to_string();
                        ui.ticker.clear();
                    });
                    play_start_sound(&app);
                }
            }
            Ok(EngineCommand::Audio(samples)) => {
                if !active {
                    continue;
                }
                let Some(model) = model.as_mut() else {
                    continue;
                };

                let settings = &dictation_settings;
                let result = dictation.push_audio(model, &samples, |text| {
                    let live_type = effective_output(settings, refining) == OutputMode::Live;
                    // Type the new words directly via Unicode keystrokes, so the
                    // clipboard stays untouched until the final stop.
                    let type_result = if live_type {
                        type_unicode_text(
                            text,
                            hwnd_from_app(&app),
                            target_hwnd_from_app(&app),
                            settings.paste_delay_ms,
                        )
                    } else {
                        Ok(())
                    };
                    update_ui(&app, |ui| {
                        // New words prove that the user is still speaking, even when the
                        // microphone is too quiet for the loudness check in `report_level`.
                        if !text.is_empty() {
                            ui.last_voice = Instant::now();
                        }
                        ui.ticker.push(text);
                        ui.status = if let Err(err) = type_result {
                            format!("Live typing failed: {err}")
                        } else if live_type {
                            "Listening... typing live.".to_string()
                        } else {
                            "Listening...".to_string()
                        };
                    });
                });
                if let Err(err) = result {
                    log_error(&format!("ASR error while transcribing: {err:#}"));
                    active = false;
                    app.recording.store(false, Ordering::SeqCst);
                    update_ui(&app, |ui| {
                        ui.recording = false;
                        ui.status = "Speech recognition failed. See the log.".to_string();
                    });
                }
            }
            Ok(EngineCommand::Stop) => {
                // `stop_recording` has cleared `app.recording` already. It may be set
                // again by now, for the next dictation of a profile switch.
                // Enter-to-stop wants a near-instant finish, so skip the extra
                // silence-flush passes (they only squeeze out a touch more tail).
                let fast = app.enter_pending.load(Ordering::SeqCst);
                if active {
                    active = false;
                    if let Some(model) = model.as_mut() {
                        let settings = &dictation_settings;
                        let output = effective_output(settings, refining);
                        let flush_passes = if fast { 0 } else { 3 };
                        let finished = dictation.finish(model, flush_passes, |text| {
                            if output == OutputMode::Live {
                                type_live_text(&app, text);
                            }
                            update_ui(&app, |ui| ui.ticker.push(text));
                        });

                        let stats = finished
                            .ms_per_chunk
                            .map(|ms_per_chunk| DictationStats { on_gpu, ms_per_chunk });
                        if let Some(stats) = &stats {
                            log_info(&format!(
                                "Dictation: {} chunks, {:.0} ms per {:.0} ms chunk on the {}",
                                finished.chunk_count,
                                stats.ms_per_chunk,
                                chunk_duration_ms(model),
                                if stats.on_gpu { "GPU" } else { "CPU" }
                            ));
                        }

                        let mut final_text = finished.transcript;
                        if let Some(audio) = &finished.audio {
                            if refining {
                                final_text = refine_text(&app, model, audio, final_text);
                            }
                            if record_audio {
                                save_dictation_audio(audio, &final_text);
                            }
                        }

                        let final_status = if final_text.trim().is_empty() {
                            "No speech detected.".to_string()
                        } else {
                            add_history(&app, final_text.clone(), stats);
                            deliver_text(&app, settings, output, &final_text)
                        };
                        update_ui(&app, |ui| {
                            ui.recording = app.recording.load(Ordering::SeqCst);
                            ui.refining = false;
                            ui.status = final_status;
                        });
                    }
                } else {
                    let status = ready_status(&settings_snapshot(&app));
                    update_ui(&app, |ui| {
                        ui.recording = app.recording.load(Ordering::SeqCst);
                        ui.status = status;
                    });
                }
                // If this stop was triggered by Enter, submit now that the full
                // transcript has been typed or pasted.
                if app.enter_pending.swap(false, Ordering::SeqCst) {
                    let _ = unsafe { send_enter() };
                }
            }
            Ok(EngineCommand::Shutdown) | Err(_) => break,
        }
    }
}

pub(crate) fn toggle_recording() {
    let Some(app) = APP.get() else {
        return;
    };

    if app.recording.load(Ordering::SeqCst) {
        stop_recording(app);
    } else {
        start_recording(app);
    }
}

pub(crate) fn start_recording(app: &Arc<AppState>) {
    if !ensure_audio_capture(app, true) {
        update_ui(app, |ui| {
            ui.recording = false;
            ui.status = "No microphone available. Connect one and try again.".to_string();
        });
        return;
    }
    remember_target_window(app);
    app.enter_pending.store(false, Ordering::SeqCst);
    // Start goes first, so the engine queues the microphone audio behind it and
    // keeps it while the model loads, instead of dropping it before the start.
    let _ = app.engine_tx.send(EngineCommand::Start);
    app.recording.store(true, Ordering::SeqCst);
    update_ui(app, |ui| {
        ui.recording = true;
        ui.visible = true;
        ui.status = "Starting...".to_string();
        ui.last_voice = Instant::now(); // reset the silence timer
    });
    unsafe {
        let hwnd = hwnd_from_app(app);
        // While recording, optionally let Enter end the session.
        if settings_snapshot(app).enter_stops_recording {
            register_enter_hotkey(hwnd);
        }
        if hwnd != null_mut() && settings_snapshot(app).show_floating_bubble {
            ShowWindow(hwnd, SW_SHOWNA);
        }
    }
}

pub(crate) fn remember_target_window(app: &Arc<AppState>) {
    unsafe {
        let foreground = GetForegroundWindow();
        let own = hwnd_from_app(app);
        if foreground != null_mut() && foreground != own {
            app.target_hwnd
                .store(foreground as isize, Ordering::SeqCst);
        }
    }
}

pub(crate) fn stop_recording(app: &Arc<AppState>) {
    app.recording.store(false, Ordering::SeqCst);
    unsafe {
        // Release the temporary Enter hotkey before the engine re-injects Enter.
        unregister_enter_hotkey(hwnd_from_app(app));
    }
    play_stop_sound(app);
    let _ = app.engine_tx.send(EngineCommand::Stop);
    update_ui(app, |ui| {
        ui.recording = false;
        ui.status = "Finalizing...".to_string();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Hello world, what a wonderful day." (16-bit PCM, mono, 24 kHz).
    const SAMPLE: &[u8] = include_bytes!("../tests/data/audio-test.wav");
    const SAMPLE_WORDS: [&str; 4] = ["hello", "world", "wonderful", "day"];

    /// Each model needs about 2.5 GB of RAM, so the model tests run one after another.
    static MODEL_LOCK: Mutex<()> = Mutex::new(());

    /// Loads a model on the CPU from the folder that NEMOTRON_TEST_MODELS points to.
    /// The app never reads that variable, and build-wsl.ps1 -Test -WithModels sets
    /// it for the test process only.
    fn load_test_model(choice: ModelChoice) -> SpeechModel {
        let models = env::var_os("NEMOTRON_TEST_MODELS").map(PathBuf::from).expect(
            "NEMOTRON_TEST_MODELS must point to a models folder with nemotron, nemotron_multi, \
             unified and unified_multi (build-wsl.ps1 -Test -WithModels sets it)",
        );
        let dir = models.join(choice.folder_name().expect("a standard model"));
        assert!(has_model_files(&dir), "no model files in {}", dir.display());
        let traits = choice.traits().expect("a standard model");
        assert_eq!(detect_model_traits(&dir).unwrap(), traits, "the files in {} are another model", dir.display());
        let model = load_with_device(&dir, traits.family, false).unwrap_or_else(|err| panic!("{err:#}"));
        assert_eq!(model.traits(), traits);
        // The README and CHANGELOG describe every model with 560 ms chunks.
        assert_eq!(chunk_duration_ms(&model), 560.0);
        model
    }

    /// What a dictation of the sample produced.
    struct DictatedSample {
        transcript: String,
        /// The text that would have been typed live.
        live: String,
        audio: Vec<f32>,
    }

    /// Feeds the sample through the app's path from the capture callback on:
    /// downmix, resampling to 16 kHz in 20 ms blocks and the dictation itself.
    fn dictate_sample(model: &mut SpeechModel) -> DictatedSample {
        let wav = read_wav(SAMPLE).expect("the sample is a valid WAV file");
        let mut resampler = LinearResampler::new(wav.sample_rate as f64, NEMOTRON_SAMPLE_RATE);
        let mut dictation = Dictation::new();
        let mut live = String::new();

        dictation.start(model, true);
        let block = wav.channels * wav.sample_rate as usize / 50;
        for samples in wav.samples.chunks(block) {
            let mono = downmix_to_mono(samples.iter().copied(), wav.channels);
            let mut resampled = Vec::new();
            resampler.push(&mono, &mut resampled);
            dictation
                .push_audio(model, &resampled, |text| live.push_str(text))
                .unwrap_or_else(|err| panic!("{err:#}"));
        }
        let finished = dictation.finish(model, 3, |text| live.push_str(text));
        assert!(finished.chunk_count > 0, "the sample is longer than one chunk");
        assert!(finished.ms_per_chunk.is_some());
        let audio = finished.audio.expect("the dictation kept its audio");
        DictatedSample {
            transcript: finished.transcript,
            live,
            audio,
        }
    }

    fn assert_words(text: &str) {
        let lowercase = text.to_lowercase();
        let words: Vec<&str> = lowercase
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        for expected in SAMPLE_WORDS {
            assert!(words.contains(&expected), "\"{expected}\" is missing in \"{text}\"");
        }
    }

    fn assert_recognized(dictated: &DictatedSample) {
        assert_words(&dictated.transcript);
        assert_eq!(dictated.live.trim(), dictated.transcript.trim(), "live text and final transcript differ");
    }

    #[test]
    #[ignore = "needs the speech models, run with build-wsl.ps1 -Test -WithModels"]
    fn english_model_recognizes_the_sample() {
        let _lock = MODEL_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut model = load_test_model(ModelChoice::English);

        let dictated = dictate_sample(&mut model);
        println!("Nemotron English: {}", dictated.transcript);
        assert_recognized(&dictated);
        assert!(model.refine(&dictated.audio).is_err(), "Nemotron cannot refine");

        // A second dictation starts from a clean state.
        assert_eq!(dictate_sample(&mut model).transcript, dictated.transcript);
    }

    #[test]
    #[ignore = "needs the speech models, run with build-wsl.ps1 -Test -WithModels"]
    fn multilingual_model_recognizes_the_sample() {
        let _lock = MODEL_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut model = load_test_model(ModelChoice::Multilingual);

        for language in ["auto", "en"] {
            apply_language(&mut model, language).unwrap_or_else(|err| panic!("{err:#}"));
            let dictated = dictate_sample(&mut model);
            println!("Nemotron Multilingual ({language}): {}", dictated.transcript);
            assert_recognized(&dictated);
        }
    }

    #[test]
    #[ignore = "needs the speech models, run with build-wsl.ps1 -Test -WithModels"]
    fn unified_english_model_streams_and_refines_the_sample() {
        let _lock = MODEL_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut model = load_test_model(ModelChoice::UnifiedEnglish);
        // The English model takes no language, which apply_language skips.
        apply_language(&mut model, "de").unwrap_or_else(|err| panic!("{err:#}"));

        let dictated = dictate_sample(&mut model);
        println!("Unified English: {}", dictated.transcript);
        assert_recognized(&dictated);
        let refined = model.refine(&dictated.audio).unwrap_or_else(|err| panic!("{err:#}"));
        println!("Unified English, refined: {refined}");
        assert_words(&refined);

        // Refining leaves no trace in the next dictation.
        assert_eq!(dictate_sample(&mut model).transcript, dictated.transcript);
    }

    #[test]
    #[ignore = "needs the speech models, run with build-wsl.ps1 -Test -WithModels"]
    fn unified_multilingual_model_streams_and_refines_the_sample() {
        let _lock = MODEL_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut model = load_test_model(ModelChoice::UnifiedMultilingual);

        // Japanese is not offered by Unified, so it falls back to Auto-detect.
        for language in ["auto", "en", "ja-JP"] {
            apply_language(&mut model, language).unwrap_or_else(|err| panic!("{err:#}"));
            let dictated = dictate_sample(&mut model);
            println!("Unified Multilingual ({language}): {}", dictated.transcript);
            assert_recognized(&dictated);
            let refined = model.refine(&dictated.audio).unwrap_or_else(|err| panic!("{err:#}"));
            println!("Unified Multilingual ({language}), refined: {refined}");
            assert_words(&refined);
        }
    }
}

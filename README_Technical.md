# Nemotron Bubble - Technical details

This file is for developers and power users. It describes how the app works, how the repository is organized, how to build and test it, and details of the model handling and the settings files. The end-user documentation is in the [README](README.md).

___

## How it works

Nemotron Bubble is a Rust app built directly on the Win32 API. There is no Electron and no web view. It ships as one exe with ONNX Runtime linked in, plus `DirectML.dll` for GPU processing. Microphone audio is captured with [`cpal`](https://crates.io/crates/cpal), streamed through a Nemotron or Unified ONNX model with [`parakeet-rs`](https://crates.io/crates/parakeet-rs), and injected into the focused window as Unicode keystrokes. The floating bubble is a **per-pixel-alpha layered window** drawn by a small software canvas with signed-distance anti-aliasing, so the pill, shadow, and waveform stay crisp and smooth.

### Source layout

| File | Content |
| --- | --- |
| `src/main.rs` | Startup, `--self-test`, the shared application state |
| `src/settings.rs` | Persisted options, their choice types, loading and saving, file locations |
| `src/history.rs` | Recent dictations and the state of the History list |
| `src/model.rs` | Finding, checking and loading the speech models, `SpeechModel` (one type for both families: streaming, finishing, refining), GPU probing, languages |
| `src/download.rs` | Model downloads from Hugging Face: update check, resume, SHA-256 verification |
| `src/update.rs` | App updates from GitHub: update check, download, verification, installation and restart |
| `src/engine.rs` | The speech engine thread (dictation, refining, delivering the text) and recording control |
| `src/audio.rs` | Microphone selection, capture and resampling to 16 kHz |
| `src/output.rs` | Pasting with Ctrl+V and typing with Unicode keystrokes |
| `src/clipboard.rs` | Copying text, saving and restoring the clipboard around a paste |
| `src/profile.rs` | Profiles: the data, generated names, tags and summaries, selecting, adding and removing, and the shortcut of each profile (registration and the start, stop and switch logic) |
| `src/hotkey.rs` | Shortcut labels, capturing a profile's shortcut (with the AltGr check) and the Enter hotkey while dictating |
| `src/sound.rs` | Start and stop sound cues |
| `src/diagnostics.rs` | Log file, crash logger, message boxes |
| `src/util.rs` | Small Win32 helpers |
| `src/assets.rs` | README art and exe icon export (`assets` feature only) |
| `src/ui/canvas.rs` | Drawing toolkit: canvas, anti-aliased shapes, text, fonts |
| `src/ui/theme.rs` | The color themes (*Classic*, *Monokai*). Every color the app draws is a role of the active `Theme`. A new theme is one more `Theme` constant plus an entry in `ThemeChoice` (`src/settings.rs`). |
| `src/ui/bubble.rs` | The floating bubble: drawing, animation, placement, dragging |
| `src/ui/application_window/mod.rs` | The application window frame: header, tab bar, placement, dispatch to the tabs |
| `src/ui/application_window/history_tab.rs` | The *History* tab |
| `src/ui/application_window/dictation_tab.rs` | The *Dictation* tab: processing, model list with downloads, model options, output, recording. Its lower rows depend on the selected model (`dictation_layout`). |
| `src/ui/application_window/model_notice.rs` | The note over the *Dictation* tab when the selected model is not installed |
| `src/ui/application_window/settings_tab.rs` | The *Settings* tab in four sections: *Input*, *Floating bubble*, *Feedback* and *App* |
| `src/ui/application_window/update_panel.rs` | The update panel over the card and the version pill in the footer |
| `src/ui/application_window/widgets.rs` | Controls shared by the tabs: toggles, buttons, segmented controls, scrollbar, section headings, and the row and section heights of the scrolling tabs |
| `src/ui/tray.rs` | Tray icon and tray menu |
| `src/ui/menu.rs` | Popup menus in the colors of the theme. They stay native Win32 menus, but every entry is owner-drawn. |
| `src/ui/window.rs` | Window class, message loop, message dispatch |

Every module starts with `use crate::*;`, so all items are available in every file.

___

## Build

Building from source needs the [Rust toolchain](https://rustup.rs) (MSVC).

```powershell
git clone https://github.com/LittleGitPhoenix/nemotron-bubble.git
cd nemotron-bubble

# Build the app
cargo build --release

# Run it
cargo run --release

# Regenerate the README art in docs\ (bubble.png, bubble-ticker.png, demo.gif, one image per tab of the application window, split diagonally into the Classic and Monokai themes: window-history.png, window-model.png, window-settings.png, and the update panel: window-update.png)
cargo run --release --features assets -- --render-assets docs

# Regenerate the exe icon (embedded by build.rs together with the version info)
cargo run --release --features assets -- --render-icon assets/nemotron-bubble.ico
```

### Tests

The unit tests live next to the code they test, in a `#[cfg(test)] mod tests` block at the end of each file. They cover the pure logic: settings and history files, language and choice values, model manifest checks and backups, hashing, downloading with resume and verification (against a local HTTP server), the app update manifest, unpacking and installing an update (including hostile archives and locked files), resampling, downmixing, the level meter, writing the log while another program locks it and the Win32 string helpers. The UI, the hotkey, the capture device and typing into other windows are not covered.

```powershell
cargo test
```

Four model tests feed the recording in `tests/data/audio-test.wav` ("Hello world, what a wonderful day.") through the same downmix, resampling and dictation code the app uses, once with each model, and check the recognized words. The Unified tests also refine the recording and check the refined text. They need all four models, so they are marked `#[ignore]`. Point `NEMOTRON_TEST_MODELS` at a `models` folder that contains `nemotron`, `nemotron_multi`, `unified` and `unified_multi`, for the test run only:

```powershell
$env:NEMOTRON_TEST_MODELS = "$PWD\target\release\models"
cargo test -- --include-ignored
Remove-Item Env:\NEMOTRON_TEST_MODELS
```

The app itself never reads `NEMOTRON_TEST_MODELS`.

When cross-compiling from Linux or WSL with [`cargo-xwin`](https://github.com/rust-cross/cargo-xwin), the test exe is a Windows program. cargo-xwin starts it through Wine by default. Inside WSL it can run directly on Windows instead:

```bash
CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER=env cargo xwin test --target x86_64-pc-windows-msvc
```

___

## Model handling

### Model location

| Choice | `"model"` in settings.json | Loads | Hugging Face folder |
| --- | --- | --- | --- |
| **Nemotron English** | `english` | `models\nemotron` | `nemotron-speech-streaming-en-0.6b` |
| **Nemotron Multilingual** | `multilingual` | `models\nemotron_multi` | `nemotron-3.5-asr-streaming-0.6b-onnx` |
| **Unified English** | `unified-english` | `models\unified` | `parakeet-unified-en-0.6b` |
| **Unified Multilingual** | `unified-multilingual` | `models\unified_multi` | `nemotron-labs-unified-asr-0.6b` |
| **Predefined folder** | `predefined` | the folder in `NEMOTRON_MODEL_DIR`, otherwise `"model_dir"` from `config\settings.json` | - |

The Hugging Face folders are in the repository [`altunenes/parakeet-rs`](https://huggingface.co/altunenes/parakeet-rs). A custom model folder can be set for the current session with `$env:NEMOTRON_MODEL_DIR = "C:\path\to\model"`. It may hold any of the four models. The app tells them apart by the inputs named in `encoder.onnx` (`processed_signal` for Nemotron, `audio_signal` for Unified, `prompt_index` for the multilingual ones), which also applies to the standard folders, so a folder with another model than its name says still loads.

`models\` is searched in the working directory, next to the exe and up to four parent folders. On first start the choice is detected: **Predefined** if one of its folders is set, otherwise the first installed model in the order of the list. Switching unloads the old model first. With *Preload the model* on, the new one loads right away.

When the selected standard model is not installed, the app shows no error. At startup, and when loading fails for that reason, it opens the application window on the *Dictation* tab with a note over it (`ModelNotice` in `src/model.rs`, drawn by `src/ui/application_window/model_notice.rs`). The tab is dimmed, the controls that help are ringed and marked with badges, and a callout below the downloads explains them. Only its ✕ closes it. It also disappears when a download starts or an installed model is selected. When the selected model is missing, the first model whose download finishes becomes the selected one. A **Predefined** folder without model files still reports an error.

### Nemotron and Unified

| | Nemotron | Unified |
| --- | --- | --- |
| Streaming | Cache-aware: each 560 ms chunk is processed once. | Buffered: each 560 ms chunk is processed with 2.8 s of audio before it and 0.56 s after it. The upstream default of 5.6 s before it was too slow on a mid-range CPU. |
| End of a dictation | The rest is padded to a chunk, then three chunks of silence let the model emit its last words (none when Enter stopped it). | The model flushes its buffer. |
| Refine on stop | - | With `refine_on_stop` the whole recording is transcribed again in one pass (`transcribe_samples`) and replaces the streamed text. On failure or an empty result the streamed text is kept. |
| Languages | `set_target_lang` with Nemotron's codes, e.g. `ja-JP` | `set_target_lang` with Unified's codes. `LANGUAGES` in `src/settings.rs` marks which family offers each language, and `model_language` maps a saved language the model does not offer to `auto`. |

While refining, live typing is impossible, so `effective_output` (`src/settings.rs`) turns the output *Live* into *Paste*. The engine decides this when a dictation starts, so a settings change during a dictation cannot mix both. During refining `UiState::refining` is set: the bubble shows an accent border and dot, the ticker shows a pulsing *Refining the text...* (`REFINING_TEXT` in `src/ui/bubble.rs`) instead of the words and holds the words for afterwards, the narrower waveform display shows a pulsing *Refining* (`REFINING_TEXT_SHORT`) over its dimmed bars, and the status line says the same.

### Pasting without losing the clipboard

`paste_text_to_target` (`src/output.rs`) leaves the clipboard as it found it:

1. `save_clipboard` copies every format that is a block of global memory. Apps that render on request (e.g. Excel) have to produce all of them at that point. Formats with GDI handles (bitmap, metafiles, palette), owner-display formats and private formats are left out. A saved `CF_DIB` brings the bitmap back, because Windows synthesizes `CF_BITMAP` from it.
2. `offer_paste_text` puts the text on the clipboard with **delayed rendering**: a null handle for `CF_UNICODETEXT`, which makes Windows send `WM_RENDERFORMAT` to the bubble window when an app reads it. If the app that opened the clipboard belongs to the target window's process (or opened it without a window), the engine thread is told that the target has read the text. A clipboard manager that reads first gets the text, but does not count as the target.
3. Ctrl+V is sent. The engine thread waits for the read for up to two seconds, then another 100 ms for apps that read in several steps. Restoring earlier would make the target paste the saved content.
4. `restore_clipboard` writes the saved formats back, unless another app has taken over the clipboard in the meantime.

The text and the restored content carry `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0 and `Clipboard Viewer Ignore`, so neither becomes a new entry in the Windows clipboard history or a clipboard manager. UWP apps paste from another process than their frame window, so for them the wait runs into the two seconds. *Clipboard* and *Also copy to clipboard* still copy with `set_clipboard_text` and show up in the history like any copy.

### Model measurements

> [!NOTE]
>
> The README sums up the measurements below under [Which model?](README.md#which-model).

The measurements were taken with a small separate program that feeds WAV files through `parakeet-rs` like the app does, on a mid-range 8-core desktop CPU without a dedicated graphics card, with the settings the app uses. Real recordings for such comparisons can be made with the developer setting `record_audio` (see below).

**Speed while dictating.** The audio is processed in chunks of 560 ms. A model keeps up as long as a chunk takes less than that.

| Model | Time per 560 ms chunk | Share of real time | First words after |
| --- | --- | --- | --- |
| Nemotron English | 136 ms | 24 % | 0.6 to 1.1 s |
| Nemotron Multilingual | 130 ms | 23 % | 0.6 to 1.1 s |
| Unified English | 224 ms | 40 % | 1.7 s |
| Unified Multilingual | 236 ms | 42 % | 1.7 s |

**Refine on stop** takes about 70 to 80 ms per second of speech: under a second for a 10 s dictation and about 5 s for a minute. While it runs, the bubble has an accent-colored border, the word ticker shows *Refining the text...*, the waveform display *Refining*, and the status line says the same.

**Accuracy on real speech** (German, one speaker, recorded with the app). Real errors are wrong or missing words. Differences in spelling only or a corrected grammar slip, are not counted.

| Recording | Nemotron Multilingual | Unified Multilingual, live | Unified Multilingual, refined |
| --- | --- | --- | --- |
| Short dictation, 20 s, 45 words | 3 errors | 4 errors | 1 error |
| News article read aloud, 65 s, about 150 words | about 20 errors, *2.100* became *two* | about 13 errors | about 9 errors, all numbers right |

**Numbers.** The Unified models wrote numbers as digits, live and refined. Nemotron Multilingual wrote them as words or lost them:

| Spoken | Nemotron Multilingual | Unified Multilingual |
| --- | --- | --- |
| 2.100 | *zwei* (two) | *2100* |
| 3.000 | *dreitausend* (three thousand) | *3000* |
| 23 | *drei und zwanzig* (three and twenty) | *23* |

**Accuracy on synthetic English speech** (Windows text-to-speech, 41 s). Every model made no error on clean speech. With strong background noise (the speech as loud as the noise) Nemotron Multilingual missed 5 % of the words, Unified Multilingual 1 % after refining.

**Why the Unified models use 2.8 s of context.** Upstream they look 5.6 s back. On the test CPU that needed about 350 to 410 ms per chunk, and single chunks took longer than their 560 ms, so the live text fell behind. With 2.8 s the text was as good and the time per chunk about 40 % lower.

These are few recordings of one voice and one CPU. Results depend on the voice, microphone, room and PC. Each history entry shows how long its chunks took, so the models are easy to compare on another machine.

### Downloads, updates and backups

Downloads come from Hugging Face. Each file is written as `<name>.part`, checked against the SHA-256 that Hugging Face publishes and then renamed. An interrupted `.part` is resumed with a `Range` request.

The version and the file hashes are kept in `model-info.json` inside each model folder. It stores the upstream date, the commit and the size, modification time and SHA-256 of each file, so an update check only hashes files that changed. Models downloaded by other means are hashed once on the first check (takes a few seconds).

Before an update replaces files, the installed version is kept as a backup folder next to it, e.g. `models\nemotron_2026-10-22`. Unchanged files are shared with the model folder via hard links (or copied where links fail), so a backup takes the size of the files that changed, usually about 2.5 GB. `model-info.json` is copied because it is rewritten in place. To go back, point *Predefined* at the backup folder or rename the folders. Backups are not deleted automatically.

### Processing measurements

Each entry in the recent dictations (and in `config\history.json`) records the device (`processing`, "CPU" or "GPU") and the average processing time per 560 ms audio chunk (`ms_per_chunk`). `--self-test` prints the same measurement.

___

## App updates

### Update check

The app looks for a new version in `updater.json`, the asset of the GitHub release `nemotron-bubble-Updater` (the layout of the Mandos updater). It is read on *Check now* on the *Settings* tab and, with *Check for updates automatically* on, 15 s after the start and then every hour. The setting is off by default, so the app only goes online when asked.

```json
{
  "generated": "2026-12-05T10:00:00Z",
  "projects": {
    "nemotron-bubble": {
      "version": "1.2.0",
      "release": "nemotron-bubble.1.2.0",
      "date": "2026-12-05",
      "changelog": "## 1.2.0 ...",
      "assets": { "win-x64": "https://github.com/LittleGitPhoenix/nemotron-bubble/releases/download/nemotron-bubble.1.2.0/nemotron-bubble.1.2.0.win-x64.tgz" },
      "sha256": { "win-x64": "<SHA-256 of the archive>" },
      "size": { "win-x64": 18886659 }
    }
  }
}
```

| Rule | Detail |
| --- | --- |
| Offered versions | Only a stable version newer than the running one. Pre-release versions are never offered, but someone running `1.2.0-beta.1` is offered `1.2.0`. |
| Download address | Must be a release asset of this repository. Anything else is refused. |
| Skipped version | *Skip this version* saves it as `skipped_update` in `config\settings.json`. Badges appear again only for a newer version. |
| Release notes | The `changelog` is not shown in the app. *Release notes on GitHub* opens the release page, where GitHub renders them. |

### Installation

*Update now* is refused while dictating or downloading a model. The archive is downloaded into `update\` next to the exe as `<name>.part`, resumed after an interruption, and checked against `size` and `sha256` (the download code of the models). It is unpacked into `update\<version>\`. It may only hold plain files, no folders.

Windows does not allow overwriting a running exe, but it allows renaming it. Every installed file the archive replaces is renamed to `<name>.old` (`<name>.old-2` and up while an older one is still locked), and the new file is moved in. A failure puts everything back. The exe keeps its current name. The app then quits and starts the new exe only after its window is gone, so the new instance can take over the shortcut and the tray icon. At startup the app deletes `*.old` files and everything in `update\` except a partial download of a newer version.

### Release workflow

`.github/workflows/release.yml` creates the release of a new version from `main`. For a stable version it also writes the version, release tag, CHANGELOG date and entry, download address, SHA-256 and size of the archive into `updater.json`. It downloads the current file, replaces the entry of this app and uploads it again. On the first stable release it creates `nemotron-bubble-Updater` as a pre-release, so it never becomes the "Latest" release. A version with a pre-release suffix becomes a GitHub pre-release and leaves `updater.json` unchanged. `tests/data/updater.json` is a file written by that step, and a unit test checks that the app understands it and that `release.yml` still uses the names the app reads. Regenerate the file when the step changes what it writes.

### Testing updates

`NEMOTRON_UPDATE_MANIFEST` makes the app read `updater.json` from a local file instead of GitHub, for example to offer a published release under a higher version number. The download address must still be a release of this repository, and the archive is still checked against its SHA-256. Set the variable only for the process under test.

```powershell
$env:NEMOTRON_UPDATE_MANIFEST = 'C:\temp\updater-test.json'
Start-Process .\nemotron-bubble.exe
Remove-Item Env:\NEMOTRON_UPDATE_MANIFEST
```

___

## Files and settings

### settings.json

`config\settings.json` can be edited by hand. It is read with or without a UTF-8 byte order mark (and as UTF-16 with one), so the encoding your editor saves with does not matter.

A few developer settings help with testing and are meant for developers only. They are off by default and have no control in the app, so they can only be switched on by editing this file:

| Key | Purpose | Default |
| --- | --- | --- |
| `record_audio` | Saves the audio of every dictation, as the speech model received it (16 kHz, mono, 16-bit), to `recordings\<date>_<time>.wav` next to the exe, with the transcript as `.txt` beside it. Correcting the `.txt` turns the pair into a reference for comparing speech models. The files stay on the PC. Nothing deletes them, so remove them yourself when they are no longer needed. Read at the start of each dictation. | `false` |

### Profiles

The dictation settings live in the list `profiles`, and `active_profile` is the index of the selected one. A profile has the keys `model`, `language`, `refine_on_stop`, `output`, `also_copy_to_clipboard`, `enter_stops_recording`, `silence_auto_stop_secs` and `shortcut` (`{ "mods": 3, "vk": 68 }` with the `MOD_*` flags and the virtual key of `RegisterHotKey`, or `null`).

In memory, `AppSettings` keeps the values of the selected profile in its flat fields of the same names, so the code that reads or changes a setting works on the selected profile without knowing about profiles. `save_settings` writes them back into the profile, and they are not written at the top level. A settings.json from 1.2.0 or earlier has them at the top level and no `profiles`. It becomes one profile with these values, and its `hotkey_mods` and `hotkey_vk` become that profile's shortcut.

Each profile with a shortcut registers its own hotkey (id `PROFILE_HOTKEY_BASE` plus the index). A shortcut pressed during the dictation of another profile sends *Stop*, then the model change (*Unload*, *Preload*) or the language, then *Start* to the engine thread, which handles them in order. A dictation keeps the settings it started with, so its text is delivered as its own profile says. *Start* goes to the engine before the microphone audio is let through, and the engine queue holds about 40 s of audio, so what is said while the new model loads waits in the queue and is transcribed once the model is ready.

### Start with Windows

The *Start with Windows* setting is the only thing the app writes outside its folder. It is the registry entry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\NemotronBubble`, which is off by default. The app removes it again when you turn that setting off, but only if it points to this copy of the exe, so trying out a second copy never unregisters the first one.

### Diagnostics

The log lines in `log\nemotron-bubble.log` also go to `OutputDebugString`, so [DebugView](https://learn.microsoft.com/sysinternals/downloads/debugview) shows them live (filter on `NemotronBubble`).

Another program may hold the log file open without sharing it. Opening the file is then retried for up to 200 ms. A line that still cannot be written goes to DebugView only, and the next line that reaches the file is preceded by an `ERROR` line that says how many lines were lost and why.

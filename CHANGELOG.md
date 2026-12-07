# Changelog

All notable changes to **Nemotron Bubble** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
___

## 1.3.0

📅 _2026-12-07_
✏️ _LittlePhoenix_

### Added

- Profiles. A profile holds the dictation settings (speech model, language, *Refine on stop*, output, *Also copy to clipboard*, *Enter stops recording*, *Auto-stop on silence*) and its own shortcut, so switching between e.g. English and German dictation is one key press. The new *Profiles* section at the top of the *Dictation* tab lists them. Exactly one profile is selected, and everything below the list belongs to it and changes it directly. The *+* next to the *Profiles* heading copies the selected profile, and the ✕ removes one (the last profile stays). Profiles are named after their model, plus the language for multilingual models, and get a short tag from their language (*EN*, *DE*, *AUT*). Microphone and processing are the same for all profiles.
- Each profile can have its own shortcut. It starts a dictation with that profile, stops its own dictation, and during the dictation of another profile it stops that dictation, delivers its text and starts again with the new profile. What is said while the new model loads is kept and transcribed once it is ready. Backspace in the shortcut capture removes a profile's shortcut, and a shortcut that already belongs to another profile is refused.
- A warning when a captured shortcut uses Ctrl + Alt with a key that types a character with AltGr on the current keyboard layout (e.g. Ctrl + Alt + Q types @ on a German keyboard), because the shortcut takes that character away.
- The floating bubble shows the tag of the selected profile in place of the status dot, gray while idle and in the recording color while dictating. Switching the profile briefly shows its language (*Waveform* display) or its name (*Ticker* display) in the bubble.
- A right-click on the floating bubble opens a menu with the profiles, *Start* or *Stop*, *Open window* and *Hide bubble*.

### Changed

- The *Global shortcut* is replaced by the shortcuts of the profiles. An existing `settings.json` becomes one profile with the current settings and the current shortcut. The dictation settings are now saved in `profiles` and the selected one in `active_profile`.
- The tray menu has a *Profile* submenu in place of *Speech model* and *Language*.
- While the text is refined, the bubble in the *Waveform* display now also shows a gently pulsing *Refining* over its dimmed bars. The wider *Ticker* display keeps showing *Refining the text...*.
- The section headings of the *Dictation* tab (*Profiles*, *Speech model*, *Options*, *Output*, *Recording*) and of the newly grouped *Settings* tab are semibold, and green in the *Monokai* theme, so they stand out from the rows below them.
- The *Settings* tab is grouped in five sections like the *Dictation* tab: *Microphone*, *App* (*Theme*, *Start with Windows*, *Check for updates automatically*, *Updates*), *Floating bubble* (*Show floating bubble*, *Bubble click opens window*, *Bubble display*, *Waveform animation*, *Bubble position*), *Feedback* (*Soft sound cues*, *Animate the tray icon*) and *Speech engine* (*Processing* and *Preload the model*, both moved here from the *Dictation* tab).

### Fixed

- Pasting the text on stop no longer replaces the content of the clipboard. This also applies when *Refine on stop* turns *Type live* into pasting. The content comes back as soon as the target app has read the pasted text, at the latest after two seconds. Text, formatted text, images and files copied in Explorer are restored. Content that apps only keep as drawing objects or in their own formats (e.g. Excel's copy mode with the marching ants, or Outlook attachments) is lost. Neither the pasted text nor the restored content shows up as a new entry in the Windows clipboard history.
- Lines could go missing from the log without a trace when another program held the log file open at that moment. The app now waits a moment for the file, and lines it still cannot write are counted and reported, with the reason, in the next line of the log.

### References

🔵 flate2 ~~1.1.9~~ → **1.1.11**  
🔵 serde_json ~~1.0.154~~ → **1.0.157**  
🔵 sha2 ~~0.11.2~~ → **0.11.3**  
🔵 ureq ~~3.5.2~~ → **3.6.0**  
🔵 windows-sys ~~0.61.2~~ → **0.101.0**  

___

## 1.2.0

📅 _2026-11-30_
✏️ _LittlePhoenix_

### Added

- A start and stop button on the floating bubble, left of the close button. Like the close button it only appears while the mouse is over the bubble. It shows a red dot while idle and a square while recording, and its tooltip names the action. It works regardless of *Bubble click opens window*.
- Color themes. The new setting *Theme* on the *Settings* tab offers *Classic*, the look so far, and *Monokai*. Changes to the theme are applied right away without a restart. It is saved as `theme` in `settings.json` (`classic` or `monokai`).
- While recording, the floating bubble has a border in the recording color of the theme.
- The new setting *Bubble display* on the *Settings* tab chooses what the floating bubble shows. *Waveform* is the bubble as before. *Ticker* makes the bubble wider (280 px instead of 120 px) and shows the recognized words while dictating, scrolling from right to left over the waveform, which is dimmed while text is shown. The words stay for two seconds after the dictation and then fade out. It is saved as `bubble_display` in `settings.json` (`waveform` or `ticker`).
- The developer setting `record_audio` (off by default, switched on only by editing `settings.json`) saves the audio of every dictation as a WAV file with its transcript in `recordings\` next to the exe, for comparing speech models on real recordings. The files stay on the PC.
- Two more speech models: *Unified English* (`parakeet-unified-en-0.6b`) and *Unified Multilingual* (`nemotron-labs-unified-asr-0.6b`, 25 European languages). They are downloaded into `models\unified` and `models\unified_multi` and saved as `unified-english` and `unified-multilingual` in `settings.json`. They stream with 2.8 seconds of context before each chunk instead of the upstream 5.6 s, which needs about 40 % less CPU at the comparable text quality.
- *Refine on stop* (on by default, `refine_on_stop` in `settings.json`). A Unified model transcribes the whole dictation again when it stops and that text is used. While refining, the bubble has a border and a status dot in the accent color, the ticker display shows a gently pulsing *Refining the text...* instead of the words and the status line says the same. Afterwards the ticker shows the words again for two seconds.
- The README helps to pick a model under *Which model?*. The measurements of speed and accuracy behind it are in README_Technical under *Model measurements*.

### Changed

- The *Model* tab is now the *Dictation* tab and scrolls. The speech models are one list, with the model's name at NVIDIA, an icon button for the download actions, the version and the download progress in each row, instead of a segmented control and a separate *Downloads* section. A model that is being downloaded for the first time cannot be selected until its download has finished. The options of the selected model follow the list, and those it does not have are left out. *Output* and *Recording* follow.
- Where the text goes is one choice under *Output* on the *Dictation* tab: *Type live*, *Paste on stop* or *Clipboard*, with *Also copy to clipboard* for live typing. It replaces the switches *Type live into cursor*, *Copy final to clipboard* and *Paste final on stop*, and no combination types the text twice any more. It is saved as `output` (`live`, `paste` or `clipboard`) and `also_copy_to_clipboard` in `settings.json`. Older files are converted: live typing stays live typing (a copy on stop stays as *Also copy to clipboard*, a paste next to it is dropped), otherwise pasting, otherwise copying. With all three switches off the text now goes to the clipboard.
- While *Refine on stop* is on, *Type live* is not available and the text is pasted on stop, because typed text cannot be replaced by the refined text.
- *Enter stops recording* and *Auto-stop on silence* moved from the *Settings* tab to the *Dictation* tab.
- The *Language* menu (on the *Dictation* tab and in the tray menu) lists the languages of the selected model. The language is still saved once for the app. A model that does not offer it uses *Auto-detect*, and the *Language* row says so.
- The models are named *Nemotron English*, *Nemotron Multilingual*, *Unified English*, *Unified Multilingual* and *Predefined folder* everywhere. The line under *Speech model* shows the state only, e.g. *Loaded, German · CPU*, because the list highlights the model.
- A *Predefined folder* may hold any of the four models. The app recognizes the model from its files.
- *Preload Nemotron* is called *Preload the model*.
- The scrollbars of the *History*, *Dictation* and *Settings* tabs can be dragged. A click on the track beside the thumb scrolls by one page.
- The application window is 12 px wider, so the scrollbar no longer touches the content next to it.

### Fixed

- The log line written after each dictation swapped the processing time and the chunk length ("560 ms per 130 ms chunk").

___

## 1.1.0

📅 _2026-11-28_
✏️ _LittlePhoenix_

### Added

- App updates from GitHub. **Check now** on the *Settings* tab looks for a new version, and the new setting *Check for updates automatically* (off by default, `check_updates_automatically` in `settings.json`) looks 15 s after the start and then every hour. Only stable versions are offered.
- An available version is announced by an always visible arrow badge on the top-left edge of the floating bubble, a pill with the new version in the footer of the application window, a dot on the tray icon, a second line in the tray tooltip and the entry *Update to x.y.z...* in the tray menu. Each of them opens the update panel.
- The update panel over the application window offers *Update now*, *Skip this version*, *Later* and a link to the release notes on GitHub. *Update now* downloads the release archive into `update\` next to the exe, resumes an interrupted download, checks it against the SHA-256 published with the release, replaces the exe and its files and restarts the app. Settings, history and models are kept. *Skip this version* hides the announcements until a newer version appears (`skipped_update` in `settings.json`).
- The release workflow keeps `updater.json` in the GitHub release `nemotron-bubble-Updater` up to date for every stable version. Versions with a pre-release suffix become GitHub pre-releases.

### Changed

- When no speech model is installed, the first model whose download finishes is selected automatically.
- On a first start without any model the application window opens automatically on the *Model* tab and a note over the dimmed tab explains what to do and marks the relevant controls in the background.
- If the application is started and the model selected in the settings is missing but the other one is installed the application window opens automatically on the *Model* tab and a note over the dimmed tab explains to either select the installed model or to download the selected one. This situation can happen if only settings are copied to another installation.
- *Auto-stop on silence* on the *Settings* tab is a drop-down instead of a switch. Besides *Off* it offers 10 s, 15 s (the default as before), 30 s, 1 min, 2 min and 5 min. It is saved as `silence_auto_stop_secs` in `settings.json`, with `0` for *Off*. An auto-stop switched off in an older `settings.json` stays off.
- The *Bubble position* is picked on a small picture of the screen with six clickable spots instead of a popup menu. The line below the setting names the current position.
- The popup menus (*Microphone*, *Auto-stop on silence*, *Language* and the tray menu with its submenus) are drawn in the dark colors of the application window instead of the light Windows style.

### Fixed

- *Auto-stop on silence* ended a dictation after 15 s although the user was speaking and the speech was transcribed, if the microphone level was low. Every recognized word now counts as speech as well.
- The waveform of the floating bubble stayed flat at a low microphone level. It now adapts to the background noise and the speech level of the microphone, so it looks the same at any input volume.

### References

⚪ flate2 **1.1.9**  
⚪ semver **1.0.28**  
⚪ tar **0.4.46**  

___

## 1.0.0

📅 _2026-11-27_
✏️ _LittlePhoenix_

### Added

- Choice of the speech model (*English*, *Multilingual*, *Predefined*) in the application window and the tray menu. On first start the installed model is selected automatically.
- Language selection for the multilingual model. Besides *Auto-detect*, the 15 languages NVIDIA rates as transcription-ready are offered. A change applies instantly without reloading the model.
- GPU processing via DirectML, which works with any DirectX 12 graphics adapter. The new *Processing* setting offers *CPU* (default), *GPU* and *Auto*.
- Each history entry records the device and the average processing time per 560 ms audio chunk.
- Six preset positions for the floating bubble (top or bottom, each left, center or right). The choice is saved in `settings.json`.
- Microphone selection on the *Settings* tab. *Windows default* follows the Windows default input device, and a change there is picked up at the next dictation start without restarting the app. A selected device that is not connected falls back to the Windows default until it is back.
- Model downloads on the *Model* tab, replacing the PowerShell download script. Downloads can be cancelled and resumed, and every file is verified with the SHA-256 published by Hugging Face. Each model shows the date of its upstream version, and *Check for updates* compares the installed files with Hugging Face on request. An update only downloads the files that changed and keeps the previous version in a backup folder such as `models\nemotron_2026-10-22`.
- A log file `log\nemotron-bubble.log` with startup, microphone, model loading and all errors. The same lines go to `OutputDebugString` for DebugView.
- A missing microphone is shown by the bubble (amber dot and a crossed-out microphone) and the tray icon (crossed out), and both give the reason in their tooltip. There is no message box at startup. The app checks every 3 seconds whether a microphone is back and picks it up on its own. Starting dictation without a microphone still shows a message.
- A message for a model that fails to load.
- The new `--self-test` parameter prints to the console and reports the device and the processing time per chunk.
- The version is shown in the application window, the tray menu and the file properties of the executable.
- An icon for the executable.
- Microphones that deliver samples in any integer format (8 to 64 bit) or as 64 bit floats are supported. Before, only 32 bit floats and 16 bit integers worked.
- A close button on the floating bubble. It appears on the bubble's top-right edge while the mouse is over the bubble and quits the app like *Quit* in the tray menu.
- A status line under the title of the application window shows the latest message, for example *Listening...*, *Settings saved.* or why a click had no effect. The app always produced these messages but never showed them. They name the configured shortcut instead of always *Ctrl+Space*.

### Changed

- The application window (formerly the settings window) is redesigned. It is about half as wide, splits into the tabs *History*, *Model* and *Settings*, and opens next to the bubble or the tray icon, depending on what was clicked. The close button is the Windows ✕.
- The setting `bubble_click_opens_settings` in `settings.json` is renamed to `bubble_click_opens_window`, shown as *Bubble click opens window*. The old name is still read.
- The history list is drawn by the app itself. Each entry has a copy icon and a smaller grey header line, and the list scrolls with the mouse wheel. A trash button replaces *Clear*, and *Copy Latest* is gone.
- The *Settings* tab scrolls with the mouse wheel and shows a scrollbar, so the window keeps its height.
- The app is portable. Settings, history and sounds are stored in `config\` and the logs in `log\` next to the exe instead of in `%APPDATA%`.
- The bubble keeps a 10 pixel margin to the screen edges and the taskbar and its shadow is smaller so it no longer overlaps the taskbar.
- The Space key is labelled *Space* in the shortcut instead of its localized Windows name.
- The source code is split from one 5,300-line `main.rs` into modules under `src/` and `src/ui/`. The behavior is unchanged.
- New defaults for inserting the text: *Type live into cursor* is on, *Copy final to clipboard* and *Paste final on stop* are off. The words appear at the cursor while speaking and the clipboard stays untouched. Existing `settings.json` files keep their values.
- *Start with Windows* is off by default, because a portable app that is only tried out should not register itself. Turning it off only removes the autostart entry if it points to this copy of the exe, so another copy in a different folder keeps its entry.

### Fixed

- The multilingual model crashed while loading, which left the app without speech recognition.
- With both models installed, the English model was always loaded and the multilingual one could not be chosen.
- The app quit silently when no microphone was available. It now shows a warning and retries when dictation starts.
- A `settings.json` that an editor saved with a byte order mark (UTF-8 or UTF-16) was rejected, so the app fell back to the default settings. Settings, history and `model-info.json` are now read with or without one.

### Removed

- `scripts/download-nemotron.ps1`. Models are downloaded on the *Model* tab.
- *Clear* in the tray menu. It only cleared a transcript that was never shown. The history is cleared with the trash button on the *History* tab.

### References

🔵 anyhow ~~1.0.102~~ → **1.0.105**  
🔵 cpal ~~0.15.3~~ → **0.18.2**  
🔵 crossbeam-channel ~~0.5.15~~ → **0.5.17**  
⚪ embed-resource **3.0.12**  
🔵 gif ~~0.13.3~~ → **0.14.2**  
🔵 parakeet-rs ~~0.3.6~~ → **0.4.4**  
🔵 png ~~0.17.16~~ → **0.18.1**  
🔵 serde ~~1.0.228~~ → **1.0.229**  
🔵 serde_json ~~1.0.150~~ → **1.0.154**  
⚪ sha2 **0.11.2**  
⚪ ureq **3.5.2**  
🔵 windows-sys ~~0.59.0~~ → **0.61.2**  
🔵 winreg ~~0.52.0~~ → **0.56.0**  
___

## 0.1.0

📅 _2026-06-27_
✏️ _snipemanmike_

Initial state of this fork, cloned from [snipemanmike/nemotron-bubble](https://github.com/snipemanmike/nemotron-bubble) at commit [`6ca5b21`](https://github.com/snipemanmike/nemotron-bubble/commit/6ca5b21) (*Make silence auto-stop an optional setting*).

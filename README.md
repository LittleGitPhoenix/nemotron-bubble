# Nemotron Bubble

**A tiny, beautiful push-to-talk dictation bubble for Windows.**

Press shortcut, speak, and your words appear at the cursor. Speech recognition runs **on-device** with NVIDIA's Nemotron and Unified models.

<img src="docs/demo.gif" width="460" alt="Nemotron Bubble live waveform" />

![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?logo=windows&logoColor=white) ![Built with Rust](https://img.shields.io/badge/built%20with-Rust-CE412B?logo=rust&logoColor=white) ![100% offline](https://img.shields.io/badge/100%25-offline-2ea44f) ![License: MIT](https://img.shields.io/badge/license-MIT-blue)

___

## Features

<details>
<summary>Show all features</summary>

| Feature | Description |
| --- | --- |
| **Push-to-talk** | A shortcut starts and stops dictation from any app. |
| **Profiles** | Save combinations of model, language, output and how a dictation ends, each with its own shortcut. Its shortcut selects a profile and starts dictating, even in the middle of another dictation. |
| **Types as you speak** | The words appear at the cursor while you speak. The clipboard stays untouched. |
| **Auto-stops on silence** | A forgotten recording does not run forever. It stops once neither sound nor words were detected for 15 s. The time can be changed. |
| **Private and offline** | The speech models run locally. No accounts, no telemetry. The app only goes online to download a model or to look for a new version, and only when you ask for it. |
| **Four speech models** | NVIDIA's Nemotron and Unified models, each in English and multilingual. [Measurements](#which-model) help you pick. For the multilingual ones, pick the spoken language or let the model detect it. |
| **Refine on stop** | The Unified models transcribe the whole dictation again when you stop, which gave clearly better text in the measurements. |
| **CPU or GPU** | Run the model on the processor or on any DirectX 12 graphics adapter. |
| **Live waveform bubble** | A smooth, anti-aliased floating mic meter in one of six preset screen positions. It can also be dragged anywhere. |
| **Word ticker** | Optionally the bubble also shows the recognized words, scrolling from right to left over the dimmed waveform. |
| **Tray mode** | Hide the bubble and watch the waveform pulse right in the taskbar tray instead. |
| **Recent dictations** | A scrollable history. The icon next to each entry copies it, and each entry shows how fast it was processed. |
| **Copy or paste on stop** | For apps where keystrokes trigger shortcuts, choose *Paste on stop* or *Clipboard* instead of live typing. |
| **Updates** | Shows when a new version is available and installs it with one click. Checks automatically every hour if you want. |
| **Portable** | Settings, history and logs live next to the exe. |
| **Themes** | *Classic* or *Monokai* colors for the bubble, the window, the menus and the tray icon, switched without a restart. |
| **Everything toggleable** | Start with Windows, soft sound cues, model preloading and more. |

</details>

___

## What's new in this fork

This is a fork of [snipemanmike/nemotron-bubble](https://github.com/snipemanmike/nemotron-bubble). It keeps the original idea of a tiny, private dictation bubble and builds on it with the following changes:

<details>
<summary>Show all changes</summary>

| Change | Description |
| --- | --- |
| **Redesigned application window** | A compact window with three tabs (*History*, *Dictation*, *Settings*) that opens right next to the bubble or the tray icon. Each history entry has a copy icon and shows how fast it was processed. |
| **Unified models with Refine on stop** | Besides the two Nemotron models, the app runs NVIDIA's Unified models in English and 25 European languages. They stream like Nemotron and transcribe the whole dictation again when you stop. On real German speech this roughly halved the recognition errors. See [Which model?](#which-model). |
| **Multilingual model fixed** | The multilingual Nemotron model crashed while loading and left the app without speech recognition. It now loads reliably and can be selected next to the English model. |
| **Bubble position presets** | Place the floating bubble in one of six positions (top or bottom, each left, center or right). The choice is saved. |
| **Microphone selection** | Choose the input device in the app instead of in the Windows settings. *Windows default* follows a change of the Windows default device without restarting the app. |
| **Model downloads in the app** | Download, resume and update every model on the *Dictation* tab instead of with a PowerShell script. Every file is verified with SHA-256, and the date of the model version is shown. |
| **GPU support** | Run the model on the GPU via DirectML, which works with any DirectX 12 graphics adapter, or stay on the CPU. *Auto* tries the GPU first. |
| **Language selection** | Tell the multilingual models which language you speak instead of letting them guess, which NVIDIA rates as more accurate than auto-detection. Each model lists only its own languages. |
| **Microphone status at a glance** | Without a microphone the app keeps running instead of quitting. The bubble shows an amber dot and a crossed-out microphone, the tray icon is crossed out, and both tell the reason on hover. A microphone that is connected later is picked up automatically. |
| **Start, stop and close from the bubble** | Two buttons appear on the bubble's top-right edge while the mouse is over it. The left one starts or stops the dictation, and the ✕ quits the app, so the tray menu is no longer the only way out. |
| **Word ticker in the bubble** | With *Bubble display* set to *Ticker*, a wider bubble shows the recognized words as they arrive, scrolling from right to left over the dimmed waveform. They stay for two seconds after the dictation and then fade out. Combined with *Paste on stop* instead of live typing, you see what was understood while the text reaches the app only once at the end. |
| **App updates** | The app tells you when a new version is on GitHub: an arrow on the bubble, a dot on the tray icon and the new version next to its own. One click downloads, verifies and installs it and restarts the app. A version can be skipped. Checking is manual or every hour, as you like. |
| **Clear error feedback** | A model that fails to load shows a message instead of the app silently quitting. A log file and `--self-test` help to find the cause. |
| **Portable** | Settings, history and logs are stored next to the exe instead of in `%APPDATA%`. |
| **App icon and version** | The exe has its own icon, and the version is shown in the application window, the tray menu and the file properties. |

</details>

___

## Requirements

- **Windows 10 or 11** (64-bit).
- A **microphone**.
- **About 2.5 GB free disk** per speech model (downloaded once, from the app).
- **~3 GB of free RAM** while dictating, because the model runs entirely in memory.

> [!NOTE]
>
> Every speech model has ~0.6B parameters and uses roughly **2.5 to 3 GB of RAM** while loaded. Only the selected model is loaded. With *Preload the model* enabled (default) that memory is held so the first dictation is instant. Turn it off to keep RAM free when idle. The model then loads on first use instead.

___

## Quick start

Download a prebuilt binary from the [Releases](https://github.com/LittleGitPhoenix/nemotron-bubble/releases) page and extract it into a folder of your choice.

On the first start no speech model is installed yet. The application window opens on the *Dictation* tab and a note explains what to do: click **Download** next to any of the models (about 2.5 GB each). [Which model?](#which-model) helps you choose. The app downloads the files from Hugging Face into `models\` next to the exe, verifies them, selects the first downloaded model and loads it.

The same note appears when the selected model is missing, for example after copying only the `config\` folder to another computer. It then offers to select the installed model or to download the missing one.

___



## The application window

The main interface consists of three tabs to keep it compact. Click the bubble or the tray icon to open it. It appears next to whatever you clicked. The line under the title shows the latest status message, for example *Listening...* or why a click had no effect.

> [!NOTE]
>
> The ✕ at the top right hides the window again and the app keeps running in the tray. The profiles and processing are also in the tray icon's right-click menu, the profiles also in the bubble's.

<table>
  <tr>
    <th width="33%"><a href="#history">History</a></th>
    <th width="33%"><a href="#dictation">Dictation</a></th>
    <th width="33%"><a href="#settings">Settings</a></th>
  </tr>
  <tr>
    <td><img src="docs/window-history.png" width="260" alt="History tab" /></td>
    <td><img src="docs/window-model.png" width="260" alt="Dictation tab" /></td>
    <td><img src="docs/window-settings.png" width="260" alt="Settings tab" /></td>
  </tr>
</table>



### History

Recent dictations, newest first. The icon in front of each entry copies its text to the clipboard. The grey line above the text shows when it was dictated, on which device (CPU or GPU) it was processed, and the processing time per audio chunk. The list scrolls with the mouse wheel or the scrollbar. The trash bin clears the whole history.



### Dictation

Everything about a dictation: the profiles, which model, its options, where the text goes and how a dictation ends. Everything below the profiles belongs to the selected profile. The tab scrolls with the mouse wheel or the scrollbar.



#### Profiles

A profile holds the speech model, the [options](#options), the [output](#output) and how a dictation [ends](#recording). One profile is always selected, and every change on this tab changes it right away. There is nothing to save.

Each row shows:

| Part | Meaning |
| --- | --- |
| Tag | The language of the profile, e.g. *EN*, *DE* or *AUT* for auto-detection. Two profiles with the same language get a digit, e.g. *EN2*. The bubble shows the tag of the selected profile. |
| Name | Generated from the model and, for the multilingual models, the language, e.g. *Unified Multilingual · German*. Two profiles with the same name get the first setting that differs appended, identical copies a number. |
| Summary | The output, refining, *Enter stops* and the auto-stop time. |
| Shortcut | Click it and press the keys (Ctrl / Alt / Shift / Win + key). **Backspace** removes the shortcut, **Esc** keeps the old one. A shortcut of another profile is refused. |
| ✕ | Removes the profile. The last profile cannot be removed. |

The **+** at the right of the *Profiles* heading adds a copy of the selected profile without a shortcut and selects it. Change it from there.

A profile's shortcut does everything at once:

| When | The shortcut |
| --- | --- |
| No dictation runs | selects the profile and starts dictating. |
| Its own dictation runs | stops it. |
| The dictation of another profile runs | stops it and delivers its text, then selects this profile and starts dictating again. |

When the profile needs another model, the model is loaded first. What you say meanwhile is kept and transcribed once the model is ready. The bubble names the new profile for a moment: its language in the narrow bubble, its full name in the ticker bubble.

> [!TIP]
>
> On many keyboard layouts, Windows treats Ctrl + Alt as AltGr. A shortcut like Ctrl + Alt + Q then replaces a character such as `@`. The status line warns about that when you set such a shortcut.



#### Speech model

Pick the model of the selected profile in the list under **Speech model**. Each row shows the model's name at NVIDIA in color below the app's name, how the model works, its languages and whether it is downloaded. A model can be selected once its download has finished:

| Model | Hugging Face | Works | Languages |
| --- | --- | --- | --- |
| **Nemotron English** | [nvidia/nemotron-speech-streaming-en-0.6b](https://huggingface.co/nvidia/nemotron-speech-streaming-en-0.6b) | live | English |
| **Nemotron Multilingual** | [nvidia/nemotron-3.5-asr-streaming-0.6b](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) | live | 40, of which the app offers the 15 NVIDIA rates transcription-ready |
| **Unified English** | [nvidia/parakeet-unified-en-0.6b](https://huggingface.co/nvidia/parakeet-unified-en-0.6b) | live, then refined on stop | English |
| **Unified Multilingual** | [nvidia/nemotron-labs-unified-asr-0.6b](https://huggingface.co/nvidia/nemotron-labs-unified-asr-0.6b) | live, then refined on stop | 25 European languages |
| **Predefined folder** | - | - | a model folder of your own (see [README_Technical.md](README_Technical.md#model-location)) |

> [!NOTE]
>
> The app downloads the ONNX exports of these models from [altunenes/parakeet-rs](https://huggingface.co/altunenes/parakeet-rs).



#### Which model?

| Model | Pick it when |
| --- | --- |
| **Nemotron English** | You dictate in English and want the lowest CPU load and the quickest words. |
| **Nemotron Multilingual** | You need Arabic, Hindi, Japanese, Korean, Turkish or Vietnamese, which only this model offers, or your PC is slow. |
| **Unified English** | You dictate in English and want the best text. |
| **Unified Multilingual** | You dictate in a European language. It gave clearly the best German text. |

The Nemotron models process each piece of audio once, which makes them cheap and quick. The Unified models also look at the audio around each piece, which costs more CPU while you speak, and with *Refine on stop* they transcribe the whole recording again when you stop. In the measurements this gave clearly fewer errors, and the Unified models wrote numbers as digits (*2100*, *3000*, *23*) where Nemotron wrote them as words or got them wrong. The details are in [README_Technical.md](README_Technical.md#model-measurements).



#### Downloads and updates

The button at the right of a model row is an icon. The line next to it names the state.

| Element | Meaning |
| --- | --- |
| **Download** (arrow down) / **Resume** (play) | Downloads a model. A cancelled or interrupted download resumes where it stopped. Every file is checked against the SHA-256 that Hugging Face publishes before it is used. **Cancel** (✕) stops a running download. **Retry** (circular arrow) repeats a failed one. |
| **Version** | The date of the last upstream change of the model files, e.g. *2026-10-22*. Hugging Face has no version numbers for these exports. |
| **Check for updates** | Asks Hugging Face for the current files and compares them with yours. The app never contacts Hugging Face on its own. |
| **Update** (two arrows in a circle) | Downloads only the files that changed and swaps them in. A loaded model is reloaded afterwards. The previous version is kept as a backup folder next to it, e.g. `models\nemotron_2026-10-22`. Delete backups by hand when they are no longer needed. |



#### Options

The options below the list belong to the selected model. Options it does not have are left out.

| Option | Meaning | Default |
| --- | --- | --- |
| **Language** | Multilingual models only. By default they infer the spoken language themselves. If you know it, set it here. NVIDIA's documentation says this is more accurate. The language is a hint. It does not translate, and speech in another language is still written in that language. The choice applies instantly, without reloading the model. The list shows the selected model's languages. | Auto-detect |
| **Refine on stop** | Unified models only. Transcribes the whole dictation again when you stop and uses that text. Live typing is not possible then, see [Output](#output). | On |

The language is saved per profile, not per model. If you pick a language the selected model does not offer, for example Polish and then Nemotron Multilingual, that model uses *Auto-detect* and the row says so. Switching back to a model that offers it restores it.

| Model | Languages |
| --- | --- |
| Nemotron Multilingual | Arabic, Dutch, English, French, German, Hindi, Italian, Japanese, Korean, Portuguese, Russian, Spanish, Turkish, Ukrainian, Vietnamese |
| Unified Multilingual | Bulgarian, Croatian, Czech, Danish, Dutch, English, Estonian, Finnish, French, German, Greek, Hungarian, Italian, Latvian, Lithuanian, Maltese, Polish, Portuguese, Romanian, Russian, Slovak, Slovenian, Spanish, Swedish, Ukrainian |



#### Output

Where the text goes:

| Choice | Meaning |
| --- | --- |
| **Type live** (default) | Types the words at the cursor while you speak. The clipboard stays untouched. **Also copy to clipboard** additionally copies the whole text when you stop. |
| **Paste on stop** | Pastes the whole text once when you stop. For apps where keystrokes trigger shortcuts. What you had copied before is back on the clipboard afterwards. |
| **Clipboard** | Copies the whole text when you stop. Nothing is typed. |

Typed text cannot be replaced by the refined one, so *Type live* is not available while *Refine on stop* is on. The text is pasted on stop instead, and *Type live* comes back when you turn refining off or select a Nemotron model. Combined with the [word ticker](#settings), you still see the words while you speak.



#### Recording

| Setting | Meaning | Default |
| --- | --- | --- |
| **Enter stops recording** | Pressing Enter finishes the dictation and submits the text. | Off |
| **Auto-stop on silence** | Stops the dictation once neither sound nor words were detected for this long: 10 s, 15 s, 30 s, 1 min, 2 min or 5 min. Each sound and each recognized word starts the time again. *Off* lets you pause freely. | 15 s |



### Settings

The settings are grouped in five sections. They apply to every profile. The tab scrolls with the mouse wheel or the scrollbar.

#### Microphone

| Setting | Meaning | Default |
| --- | --- | --- |
| `Microphone` | The input device. *Windows default* follows the Windows sound settings, even while the app runs. | Windows default |

#### App

| Setting | Meaning | Default |
| --- | --- | --- |
| `Theme` | The colors of the bubble, the application window, the menus and the tray icon: *Classic* (blue-gray with a blue accent) or *Monokai*. A change applies right away. | Classic |
| `Start with Windows` | Starts the app after sign-in. | Off |
| `Check for updates automatically` | Looks for a new version on GitHub 15 s after the start and then every hour. Off: only *Check now* looks. | Off |
| `Updates` | The update state, e.g. *Up to date, checked 14:02.* **Check now** looks right away. With a new version available, a click on the state opens the [update panel](#updates). | - |

#### Floating bubble

| Setting | Meaning | Default |
| --- | --- | --- |
| `Show floating bubble` | Off keeps the app in the tray only. | On |
| `Bubble click opens window` | Off makes a click on the bubble start and stop the dictation instead. | On |
| `Bubble display` | What the bubble shows: *Waveform* (the live microphone level) or *Ticker* (a wider bubble with the recognized words scrolling over the dimmed waveform). | Waveform |
| `Waveform animation` | Shows the live microphone level in the bubble while recording. | On |
| `Bubble position` | One of six presets: top or bottom, each left, center or right. Click the spot on the small picture of the screen. | Bottom right |

With *Bubble display* set to *Ticker*, the bubble is wider and the recognized words scroll through it while you speak:

<img src="docs/bubble-ticker.png" width="300" alt="The bubble with the Ticker display" />

#### Feedback

| Setting | Meaning | Default |
| --- | --- | --- |
| `Soft sound cues` | Short, quiet chimes at start and stop. | On |
| `Animate the tray icon` | Lets the tray icon pulse while you speak. | On |

#### Speech engine

| Setting | Meaning | Default |
| --- | --- | --- |
| `Processing` | Where the model runs: *CPU* (the processor), *GPU* (DirectML, which works with any DirectX 12 graphics adapter including integrated ones) or *Auto* (the GPU if possible, otherwise the CPU). Switching reloads the model. Also in the tray menu. | CPU |
| `Preload the model` | The model of the selected profile is loaded at startup and kept in memory, so the first dictation starts right away. Turn it off to keep about 2.5 GB of RAM free while you are not dictating. The model then loads when you start the first dictation. | On |

The line under *Speech model* on the *Dictation* tab shows the device in use. Each entry on the *History* tab shows the device and the processing time, so you can compare both on your machine. An integrated GPU is not necessarily faster than the CPU.

### Updates

New versions are published as GitHub releases. Click **Check now** on the *Settings* tab, or turn on *Check for updates automatically*. When a newer version is found, it is announced in three places:

| Where | What you see |
| --- | --- |
| Floating bubble | A blue badge with an arrow on its top-left edge, always visible. Its tooltip names the version. |
| Application window | A blue pill with the new version next to *Version* at the bottom right. |
| Tray | A blue dot on the icon, a second line in its tooltip and the entry **Update to x.y.z...** in the menu. |

Clicking any of them opens the update panel:

<img src="docs/window-update.png" width="300" alt="The update panel" />

| Button | Meaning |
| --- | --- |
| **Update now** | Downloads the new version, checks it against its SHA-256, installs it and restarts the app. Settings, history and models stay. Not possible while dictating or downloading a model. |
| **Skip this version** | Hides the announcements until an even newer version appears. A skipped version can still be installed from the panel. |
| **Later** | Closes the panel. The announcements stay. |
| **Release notes on GitHub** | Opens the release page in the browser. |



### Tray menu

Right-click the tray icon to open it.

| Entry | Meaning |
| --- | --- |
| Version | The installed version, for information only. |
| **Update to x.y.z...** | Only while a new version is available. Opens the [update panel](#updates). |
| **Start** / **Stop** | Starts or stops the dictation with the selected profile. |
| **Show / Hide Bubble** | Hides or shows the floating bubble until the next start. The *Show floating bubble* setting stays unchanged. |
| **Profile: ...** ▸ | The profiles with their tags and shortcuts, the selected one checked. Picking one selects it, as on the [*Dictation*](#profiles) tab. Locked while dictating. |
| **Processing** ▸ | CPU, GPU or Auto, as on the [*Settings*](#speech-engine) tab. |
| **Quit** | Quits the app. |



### Bubble menu

Right-click the floating bubble to open it. The chip at the left of the bubble shows the tag of the selected profile, gray while idle and red while dictating.

| Entry | Meaning |
| --- | --- |
| Profiles | The profiles with their tags and shortcuts, the selected one checked. Picking one selects it. Locked while dictating. |
| **Start** / **Stop** | Starts or stops the dictation with the selected profile. |
| **Open window** | Opens the application window next to the bubble. |
| **Hide bubble** | Hides the bubble until the next start, like *Show / Hide Bubble* in the tray menu. |

___

## Portable layout

The app keeps all its files next to the exe, so the folder can be copied or deleted as a whole:

```
nemotron-bubble.exe
DirectML.dll
config\    settings.json, history.json, sounds\
log\       nemotron-bubble.log, crash.log
models\    nemotron\, nemotron_multi\, unified\, unified_multi\ (the downloaded ones)
update\    only while an update is downloaded or installed
recordings\  only with the developer setting record_audio, off by default (see README_Technical.md)
```

The folder must be writable, so don't put it under `C:\Program Files`. The only thing outside it is the *Start with Windows* entry in the registry, which is off by default and removed again when you turn the setting off.

___

## Troubleshooting

| Topic | What to do |
| --- | --- |
| **Log file** | `log\nemotron-bubble.log` (next to the exe) records startup, microphone, model loading (folder, file sizes, mode, load time) and every error. |
| **Self-test** | Run `nemotron-bubble.exe --self-test` from a terminal. It loads the model, runs a few chunks, and prints the device, the processing time per chunk, or the full error. |
| **No microphone** | The app keeps running. The bubble shows a crossed-out microphone and the tray icon is crossed out, and both tell the reason on hover. The microphone is picked up automatically once it is connected. Starting dictation without one shows a warning. |
| **Update fails** | The update panel shows the reason in red, and the log has the details. A failed update keeps the installed version. **Retry** resumes an interrupted download. |
| **Model fails to load** | A dialog shows the reason. An interrupted download is the usual cause: `encoder.onnx.data` must be about 2.5 GB. On the *Dictation* tab, click **Check for updates**. A damaged file shows up as *Update available*, and **Update** downloads it again. |

___

## For developers

How the app works, the source layout, building from source, the tests and more details on models and settings files are described in [README_Technical.md](README_Technical.md).

___

## Credits

- Speech recognition via [parakeet-rs](https://crates.io/crates/parakeet-rs) and NVIDIA's Nemotron and Unified speech models.
- Model weights hosted on Hugging Face.

___

## License

MIT, see [LICENSE](./LICENSE).

___

## Authors

- **snipemanmike**: _v0.1_
- **LittlePhoenix** with Claude: _v1.0 - v1.2_

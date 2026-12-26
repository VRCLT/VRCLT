# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Release artifacts are attached to [GitHub Releases](https://github.com/VRCLT/VRCLT/releases)
as a Windows x64 executable and a ZIP, each with its SHA-256 checksum.

## [2.2.3] - 2026-12-26

- Clicking the tray icon opens the console again after it was closed to the tray. A hidden window draws no frames, and the request to show it waited for the next frame, so neither mouse button did anything. The click now wakes the console the same way hotkeys and the headset menu do. A console minimized to the taskbar is restored too.
- Right-clicking the tray icon opens a menu with **Open** and **Quit** in the interface language. **Quit** is the same as the button in the console: it ends the session and installs a downloaded update.

## [2.2.2] - 2026-12-11

- Soniox translated voice starts while a long sentence is still being spoken. Soniox translates clause by clause, but its voice does not begin a short text until the text has ended, and VRCLT ended the text only with the sentence. A clause that ends in punctuation is now spoken as soon as its translation is final, and the next clause is synthesized in the meantime. With a 12-second sentence of four clauses (synthesized Korean speech translated to Japanese) the voice started 3.5 seconds sooner and finished 4.4 seconds sooner. A single short sentence is unchanged. Each clause is synthesized on its own, so the intonation starts again at each clause.
- A Soniox voice text no longer stays open until the sentence ends. Soniox drops a text that stays open for about five seconds without speaking any of it; VRCLT now ends a text 0.15 seconds after a clause, and after 2 seconds at the latest.
- The GPU speech filter (Nemotron RE-USE) delays audio by 0.7 to 1 second instead of about 1 second. It waited a fixed 384 ms for the GPU's answer to each block; the wait now follows how long recent answers took, between 128 and 384 ms, and changes only where the sound is too quiet to open the gate. On our development PC the delay went from 0.94 to 0.70 seconds with an otherwise idle GPU. It was not tested while a game loaded the GPU; the wait grows again when answers slow down.
- The Soniox region is chosen next to the Soniox API key under **Connections**. It was under the advanced options, where it was easy to miss.
- A Soniox key that the service refuses stops the session with a note to check the region instead of reconnecting without end. Soniox answers a key from another region's project the same way as a wrong key.

## [2.2.1] - 2026-12-05

- The end of your own sentence is no longer dropped while someone else is speaking. The echo guard, which keeps game audio in the microphone from being translated, discarded every microphone frame below its barge-in level for 1.2 seconds after other speech, including the quiet syllables and endings of your own words. Once your voice has opened a turn, quieter sound now passes for one second after your last clearly audible frame.
- Captions and names in scripts outside the bundled fonts are drawn with Windows fonts instead of empty boxes: Segoe UI (Arabic, Hebrew, Greek, Cyrillic, Armenian, Georgian, Vietnamese), Leelawadee UI (Thai, Lao, Khmer), Nirmala UI (the Indic scripts and Sinhala), Myanmar Text and Ebrima (Ethiopic). There is still no text shaping: Arabic and Hebrew letters are unjoined and run left to right, and some Indic and Burmese combinations appear separated.

## [2.2.0] - 2026-12-04

- Gemini uses **Gemini 4 Live Translate** (`gemini-4-live-translate`). With the same sentence the first translated words arrived about 1.9 seconds after speech began, against about 3.4 seconds with Gemini 3.5 Live Translate. Gemini 3.5 stays selectable under **Connections → Caption engine and advanced options**. Settings saved by earlier versions move to Gemini 4 once (`config_version` records it), and a later choice of 3.5 is kept. Cantonese still uses the conversational Gemini model.
- Gemini finishes each sentence without waiting for the next one. The service translates only while audio keeps arriving, so the last words of the translated voice and captions were held back until you spoke again. VRCLT now keeps sending silence until the translation has gone quiet, typically a few seconds longer per sentence; a paid key is billed for that audio.
- Every engine hears the end of speech 0.25 seconds sooner: the silence that follows speech is sent at once instead of after a pause in the stream.
- Soniox translated voice starts sooner. One connection serves every sentence of a session instead of a new one per sentence; in our measurement the first sound of a sentence came after 0.4 to 0.6 seconds instead of about 1.2.
- The VRChat chatbox is handed the newest translation whenever it sends; the text could be up to 0.3 seconds old before.
- The desktop caption window shows new text as soon as it arrives instead of on its next 0.1-second check.
- Added a Soniox region setting (`soniox.region`: United States, `eu`, `jp` or `in`) for keys issued by a regional Soniox project. Measured on our development PC in East Asia, opening a connection took about 0.67 seconds to the United States and 0.22 seconds to Japan. A full session through a regional key was not tested.
- Added **Finalize sentences sooner** for Soniox (`soniox.quick_endpoints`, off by default), which applies the low-latency endpoint settings Soniox suggests. Sentences became final 0.2 to 0.3 seconds sooner in tests with synthesized speech; long speech is split into more sentences.
- Hotkeys and avatar OSC controls wake a console hidden in the tray the same way the headset menu does.
- Removed about 300 lines of duplicated interface code. Behavior and the rendered headset panels are unchanged.

## [2.1.1] - 2026-11-30

- Chinese text is drawn with one font. It used to take about a third of its characters from a fallback font, so words mixed two typefaces and bold headings mixed two weights in the console, the caption windows and the headset panels. Chinese now uses Microsoft YaHei from Windows, and a Chinese caption, device name or language name stays even under any interface language.

## [2.1.0] - 2026-11-26

- VRCLT checks for stable Windows releases on startup and every six hours. It verifies the download and installs it in place on normal exit, including portable installations.
- The console's **Updates** button shows download progress, lets you disable automatic updates, and can restart immediately when a release is ready. Closing to the tray keeps the session running.
- Users on 2.0.0 or earlier need to download 2.1.0 once to start receiving automatic updates.

## [2.0.0] - 2026-11-26

- Rebuilt the Windows app in Rust. The native console combines microphone translation, incoming captions, device selection and setup checks.
- Restored Soniox voice recording and cloning, separate subtitle engines, translated audio monitoring, volume controls, VRChat text mode and OSC controls.
- Added optional CPU and GPU speech filters. Soniox automatically identifies the spoken language and groups captions by speaker.
- Renewed the desktop caption window, SteamVR dashboard, wrist controls and adjustable headset caption panel. SteamVR can start the app automatically and repeated launches reuse the running console.
- Route the original microphone to the detected VB-CABLE in text mode or when outgoing translation is off, including subtitle-only sessions.
- Switched Windows CI, packaging and releases to Cargo. Both downloads contain the same native executable and use the existing settings file.

## [1.1.0] - 2026-11-24

### Added

- Separate engines for your voice and for subtitles. The Dashboard's Full view
  has **Translation engine** and **Subtitle engine** pickers, and Settings has
  **Subtitle engine** (`inbound.provider`; empty means the same engine as
  translation). For example, Gemini can translate your voice while Soniox
  writes speaker-labeled subtitles. Each engine needs its own API key and bills
  separately. The setup check names the engine whose key is missing, and the
  Dashboard refuses an engine that has no key yet. The Simple view keeps one
  engine for both.
- Soniox voice cloning. In Settings, **Soniox voice** has a **Clone voice…**
  button. It creates a cloned voice from a microphone recording or an audio
  file (up to 2 minutes and 35 MB), lists the cloned voices of your Soniox
  project, and deletes them. For a recording, the **New voice** tab shows about
  a minute of text to read aloud, in the UI language. **Use this voice** puts
  the voice's ID into `soniox.voice`, and translated speech then uses that
  voice in every target language. The sample is uploaded to and stored by
  Soniox.
- A folder build next to the single executable. `vrclt-v<version>-windows-x64.zip`
  holds a `vrclt` folder; extract it and run `vrclt\vrclt.exe`. The single
  executable unpacks about 390 MB to `%TEMP%` on every start, and the folder
  skips that: loading the whole app took about 0.8 seconds from the folder and
  about 6.9 seconds from the single file on a development PC. Both hold the
  same code and use the same settings.

### Changed

- Soniox speech recognition defaults to `stt-rt-v6`. A saved configuration
  that names `stt-rt-v5` moves to `stt-rt-v6` when it loads: Soniox removes v5
  on 2026-12-15 and routes it to v6. The endpoint sensitivity of `-0.3` applies
  to v6 as it did to v5.
- Gemini's Cantonese fallback uses `gemini-3.8-live` in place of the legacy
  `gemini-3.1-flash-live-preview`. The translation model,
  `gemini-3.5-live-translate-preview`, is unchanged.
- Gemini talks to the Live API over a WebSocket directly, like the other
  engines, instead of through the `google-genai` SDK. Translation, the
  glossary, and the Cantonese fallback behave as before. The app's own modules
  load in about 0.8 seconds instead of 1.9.

### Fixed

- A Soniox cloned voice that was deleted, failed processing, or was never
  prepared for the speech model stops translation with a message that says so.
  It used to reconnect without end.

## [1.0.1] - 2026-10-17

### Added

- The `VRCLT_NO_UPDATE_CHECK` environment variable skips the automatic update
  check at startup; **Check for updates** still works.

### Changed

- The Dashboard shows the PC subtitle size, **Move subtitles**, **Reset
  subtitle pos**, and the UI language in both the Simple and Full views, right
  below the language cards. They used to be folded away at the bottom of the
  Full view only. The window close action stays in the Full view.
- The project moved to [github.com/VRCLT/VRCLT](https://github.com/VRCLT/VRCLT).
  The update check, links, and website use the new address; GitHub redirects
  the old one, so 1.0.0 still finds new releases.
- User guides moved from the README to the
  [wiki](https://github.com/VRCLT/VRCLT/wiki), including step-by-step API key
  guides for Gemini, Qwen, OpenAI, and Soniox. The Qwen guide uses the `ws-`
  workspace ID shown by the current Model Studio console.

### Fixed

- The Simple view shows VRChat's **Text only** switch again; 1.0.0 had moved it
  to the Full view.
- At a width of 780 px the Full view no longer scrolls sideways: the audio
  device columns stack when they do not fit.

## [1.0.0] - 2026-10-17

### Added

- A **Setup check** panel at the top of the Dashboard. It checks the API key,
  VB-Cable, the translated voice output, the microphone, the Windows default
  playback device, and VRChat's microphone and OSC settings, and explains how
  to fix each item. It folds to one line when everything is ready.
- **Auto setup**: routes the translated voice to `CABLE Input`, replaces a
  missing or virtual microphone with a real one (preferring the microphone
  VRChat used), and, while VRChat is closed, sets VRChat's VR and desktop
  microphone to `CABLE Output` and turns on VRChat's OSC. Previous VRChat
  values are written to the log.
- **Install VB-Cable**: downloads the official, unmodified VB-CABLE driver pack
  from VB-Audio, requires VB-Audio's code signature, and opens VB-Audio's own
  setup; devices are reread and Auto setup follows. The dialog names the
  origin (`www.vb-cable.com`) and VB-CABLE's donationware model. When Windows
  only brings up the CABLE devices after a restart, the setup check says so
  instead of offering a reinstall, and Auto setup finishes on the next start.
- Auto setup lists what it will change and asks first when started from its
  button, and an **Undo** button restores the previous VRCLT and VRChat values.
- Installing VB-Cable shows a progress window for every step; the result, and
  a needed restart, appear in their own window.
- **Find my mic**: listens to every real microphone at once and selects the one
  that reacts most while the user speaks. Stream-open clicks and single spikes
  are ignored.
- The SteamVR Dashboard's Audio page has **Find my mic** too: speak, and the
  microphone that reacts most is applied.
- A **Simple / Full** view switch. New installs start in Simple: the setup
  check (one line once everything is ready), the app choice
  (VRChat/Discord/custom), runtime restart, translation and subtitle toggles,
  their languages, your microphone with Find my mic, a mic level bar, and
  the live subtitles. Voice output, the engine, and other options are in
  Full. Configurations saved before this version keep the full view
  (`ui.easy_mode`).
- The audio section shows the signal path (your mic → VRCLT → `CABLE Input` ⇒
  `CABLE Output` → the game's mic), and empty device fields name the system
  default device they follow.
- Qwen sessions log responses the server ends early, failed source
  transcriptions, and overlapping translated audio, with `cut=` and
  `overlap=` counts in the 15-second statistics.

### Changed

- The window opens no larger than the screen's work area. Previously it always
  opened at 1040×820, which put the bottom of the Dashboard and the Settings
  save button under the taskbar on smaller or scaled screens.
- The subtitle and app options moved above the live subtitle preview, group
  titles are no longer clipped, and long setup text wraps without being cut.
- Dashboard labels say "My mic" and "Translated voice to" instead of
  "Mic input" and "Voice output".
- The READMEs in all four languages open with an overview, screenshots of the
  Dashboard, setup check and VR panels, and a four-step quick start.
  `scripts/make_screenshots.py` regenerates the screenshots.
- Microphone pickers (Dashboard, Settings, SteamVR Dashboard) no longer offer
  the cable's recording side (`CABLE Output`), which would only feed the
  translated voice back. A microphone already set to it is still shown.

## [0.20.0] - 2026-10-12

### Added

- Qwen3.8 LiveTranslate (`qwen3.8-livetranslate-flash-realtime`). Sessions use
  the 3.8 protocol: `output_modalities`, `audio.input.turn_detection` set to
  `speaker_detection`, and incremental `.delta` transcript events per item. The
  spoken language is detected automatically.
- Qwen 3.8 speaker separation. Speaker IDs are linked to each utterance's
  original and translated text and shown with the same speaker labels as Soniox
  in the PC preview, desktop overlay, and VR overlay. The Dashboard shows the
  speaker-separation badge for Qwen 3.8.
- A Settings tooltip for `qwen.model` describing the Qwen 3.8 and 3.5
  differences, plus local mock-WebSocket regression coverage for both models.

### Changed

- New configurations default `qwen.model` to
  `qwen3.8-livetranslate-flash-realtime`. Saved configurations keep their
  current model; `qwen3.5-livetranslate-flash-realtime` remains supported with
  unchanged behavior.
- With Qwen 3.8, the My/Their spoken-language pickers are hidden on the PC
  Dashboard and disabled on the SteamVR Dashboard because the model detects the
  language itself. Qwen 3.5 still requires them.
- With Qwen 3.8, a subtitle line is not ended at the end of a translation
  response while the next utterance is already being transcribed, so that
  utterance's original text stays with its translation.
- Soniox speech recognition and translated voice send the API key in the
  WebSocket upgrade `Authorization: Bearer` header instead of the start message.
  Soniox refuses start-message keys after 2027-01-15, so earlier vrclt versions
  stop connecting to Soniox from that date.
- README files in all four languages, Settings tooltips, and
  `config.example.yaml` describe Qwen 3.8 as the default and limit the
  spoken-language requirement to Qwen 3.5.

## [0.19.1] - 2026-09-09

### Changed

- SteamVR Dashboard controls are grouped into Live, Audio, and Layout & app
  pages. Translation, subtitles, languages, and connection status stay together;
  device selection and panel positioning have dedicated pages.
- The wrist menu uses a shorter, compact panel. Its Live page groups translation,
  subtitles, output/subtitle languages, separate Voice/Text choices, and runtime
  restart. Settings contains UI language, subtitle size, panel movement/reset,
  and Soniox speaker-context retention. Gaze/grip interactions remain available.
- The wrist panel has a shorter shape and a default width of 14 cm. Existing
  saved widths are preserved and remain adjustable in Settings.
- Both VR panels show Soniox's speaker-context switch and effective silence
  timeout. The SteamVR Dashboard offers spoken-language controls for Qwen and
  optional Soniox recognition hints; the wrist menu selects translation output
  and subtitle languages. Speaker diarization remains enabled regardless of the
  context switch.
- English, Korean, Japanese, and Chinese README instructions describe the VR
  controls and use the v0.19.1 release filenames.

### Fixed

- Wrist widths below 16 cm now apply instead of being silently enlarged.
- Wrist mode selection waits for completion and stays synchronized when a
  runtime restart is already in progress or a mode change fails.
- Desktop Dashboard buttons and language fields retain clear spacing when the
  window is resized. The Soniox silence timeout stays on one line.

## [0.19.0] - 2026-09-08

### Added

- Soniox as a fourth translation engine for both microphone translation and
  inbound subtitles: `provider: soniox`, `soniox.api_key` or `SONIOX_API_KEY`,
  `stt-rt-v5` speech recognition/translation, and optional `tts-rt-v2` translated
  voice. Stock voice `Daniel` is the default; existing custom/cloned voice IDs
  are accepted without automatically cloning microphone speech. Spoken-language
  settings provide optional hints; text-only pipelines do not open TTS sessions.
- Soniox settings, backend supported-language validation, API-key setup guidance, and
  local mock-WebSocket regression coverage. Paid live Soniox calls have not
  been verified.
- Soniox speaker diarization keeps interleaved original/translated fragments
  associated with their speaker. Subtitle metadata and speaker labels reach the
  PC preview, desktop overlay, and VR overlay; legacy subtitle snapshots remain
  compatible. Speaker numbers are local to each recognition session.
- `soniox.keep_speaker_context` defaults to `true`, retaining recognition sessions
  through short pauses and disconnecting after 60 seconds of silence via the new
  `soniox.speaker_context_idle_sec` setting (adjustable from 5 to 600 seconds).
  A synchronized checkbox and effective silence timeout appear on the Soniox
  Dashboard. Turning it off uses `audio.mic_idle_disconnect_sec` instead (15
  seconds by default). A visible billing note explains the tradeoff: Soniox
  [bills the full connected stream, including silence](https://soniox.com/docs/stt/rt/connection-keepalive).
  Speaker diarization stays enabled with either choice; reconnecting starts a
  new speaker context. Existing saved choices are preserved.

### Changed

- Dashboard groups the main translation, subtitle, language, and audio controls,
  shows the active engine with a settings shortcut, and moves language-list
  editing plus display/app options into expandable sections.
- Settings gain category navigation and show fields for the selected engine,
  with search available across the relevant settings.
- Localized Soniox setup guides cover account signup, US-project API keys,
  billing balance, app and language settings, and first-use troubleshooting.
- Soniox uses more conservative turn boundaries to reduce premature
  finalization: up to 3,000 ms endpoint delay, v5 endpoint sensitivity
  `-0.3`, and up to 4 seconds of end-of-turn silence padding. Different speaker IDs
  returned by Soniox remain separate; live speaker accuracy has not been verified.
- Log bursts update the Qt document once per poll. Returning to the tab reads
  at most 256 KiB, keeps 2,000 recent lines, and bounds incomplete lines to 64 KiB.
- Reconnect delays await the stop event using a monotonic timeout, eliminating
  200 ms polling and waking immediately when the runtime stops.

### Fixed

- An unavailable optional monitor output no longer aborts microphone
  translation; primary voice output continues. Failed required audio startup
  releases already-started capture, players, and pipeline workers.
- CLI `--help` and `-h` exit after showing usage instead of accidentally
  starting microphone capture and the runtime. Unknown SteamVR launch arguments
  remain tolerated.
- Log rotation is detected by file identity even when the new file is larger
  than the previous read offset. Filtered results now expire with their history
  window, and a newly created log replaces the missing-file placeholder.

## [0.18.1] - 2026-08-24

### Fixed

- **Raw microphone passthrough could sound robotic or repeatedly cut out.**
  The Pico input and VB-Cable output are independently clocked devices, but
  passthrough previously ran with no jitter cushion and ignored PortAudio's
  output-underflow signal.  Passthrough now starts with a 40 ms cushion,
  rebuilds that cushion after starvation/underflow, and opens the output at
  its endpoint-default rate with an in-process resampler when needed.  TTS and
  inbound playback retain their existing buffering behavior.
- Microphone callback status/gaps and passthrough queue/underflow/write timing
  are summarized in the normal INFO log so another device-specific failure is
  distinguishable from a network or VRChat problem.

## [0.18.0] - 2026-08-24

### Fixed

- **The microphone was always opened at 48 kHz**, whatever rate the device
  actually runs at, which pushed a sample-rate conversion into the driver. On
  hardware with an unusual rate — a 30 kHz headset-link mic, for instance — that
  conversion against a fixed 10 ms block produced audible chopping. The stream
  is now opened at the device's own rate and resampled here instead; the
  passthrough still leaves at 48 kHz, so nothing downstream changes. Devices
  already running at 48 kHz behave exactly as before.

## [0.17.0] - 2026-08-11

### Added

- **OpenAI realtime translation engine.** `provider: openai` runs both pipelines
  on OpenAI's dedicated `/v1/realtime/translations` endpoint with
  `gpt-realtime-translate` — speech-to-speech, returning translated audio and
  transcript deltas while the source audio is still arriving.
  - The ASR that produces the original-language line inside the same session
    is chosen per pipeline, since the two sides display it differently:
    `openai.transcribe_model` (default `gpt-realtime-whisper`) feeds the
    outbound chatbox, which prints the source above the translation, while
    `openai.inbound_transcribe_model` (default empty) leaves subtitles
    translation-only. Each is billed per minute on top of the translation.
  - `openai.noise_reduction` picks server-side input noise reduction:
    `near_field` (headset), `far_field` (room mic), or empty to disable.
  - The API key comes from Settings or the `OPENAI_API_KEY` environment
    variable, and the first-run setup banner links to the OpenAI key page.
  - Known limits of this model: **13 output languages**
    (`en es pt fr ja ru zh de ko hi id vi it`), one target language per session
    (changing it reconnects), plain `zh` only, no glossary or voice selection
    (the voice adapts to the speaker), and no barge-in.
  - The spoken-language settings are ignored — this model always auto-detects
    across its 70+ input languages, like Gemini and unlike Qwen.
- **Cross-platform groundwork.** Every OS difference now lives in
  `vrclt/platform_support.py`, so the rest of the app is platform-free. Windows
  behavior is unchanged; macOS and Linux get their own audio host API, user-data
  location, and process naming, and Win32-only extras report themselves
  unavailable instead of raising.
  - Audio devices resolve through a per-platform host API order (WASAPI →
    DirectSound → MME on Windows, Core Audio on macOS, PulseAudio → ALSA → JACK
    on Linux) instead of being pinned to WASAPI.
  - Config, logs, and the downloaded Silero VAD model move to the platform's
    per-user data directory (`%LOCALAPPDATA%\vrclt` on Windows, unchanged).
  - The default loopback device hint follows the platform: VB-Cable
    (`CABLE Input`) on Windows, BlackHole on macOS.
  - Global hotkeys, the audio-session process picker, and SteamVR registration
    are gated behind capability checks rather than `os.name` tests.
- **Capture diagnostics.** The inbound capture used to log two lines in its
  whole lifetime, so a capture that broke after starting left no trace at all.
  It now reports the scope and format it actually got on start
  (`process-scoped`/`SYSTEM-WIDE`, `format=48000Hz/2ch/32bit`), a summary every
  15 seconds (`calls`, seconds of audio, VAD pass rate, queue depth, dropped
  chunks, errors), and a one-time warning when audio stops arriving for a
  minute. Conversion failures log the first few in full and are counted after
  that instead of flooding the log.
- The periodic memory diagnostics line now carries the change since the last
  tick, the OS handle count, and whether the VR renderer is running — enough to
  tell a native heap leak from a handle leak without another build.
- Smoke tests for the platform layer and for the OpenAI session, the latter
  driving a mock realtime endpoint that asserts the auth header, session
  configuration, 24 kHz audio, transcript deltas, and the close handshake.

### Fixed

- **Inbound capture could silently record the whole desktop.** The ProcTap
  library answers a failed per-process activation by opening a system-wide
  loopback on the default output device — every application, plus vrclt's own
  translated voice — and reports success either way. Nothing surfaced it, so
  affected users saw all system audio subtitled in every app mode.
  - vrclt now verifies that the capture it got is genuinely process-scoped and
    refuses the fallback by default, logging `process-scoped` or `SYSTEM-WIDE`
    on every tap start.
  - Set `inbound.allow_system_audio: true` to accept whole-desktop capture
    where per-process capture is unavailable. Note that this also breaks the
    echo-proofing, since the translated voice is re-captured.
  - The reproducible trigger is ProcTap's Windows build gate, which no Windows
    10 build can pass (WASAPI process loopback requires build 20348+), but six
    other failure paths can trigger the same fallback on Windows 11.

- **The chatbox reset itself during long conversations.** Rolling-bubble
  sentences expired on absolute age, so a sentence 15 seconds old vanished
  mid-conversation and the bubble appeared to restart. Entries now expire on a
  gap in the conversation: while talking continues the bubble only rolls by
  length, and a real pause still clears it.

### Changed

- The engine comparison table and configuration reference in all four READMEs
  now cover three engines.

## [0.16.0]

### Added

- Custom app mode: capture any application, chosen from the processes that
  currently hold a Windows audio session, with the ones playing sound listed
  first. The capture-process picker was reworked around the same list.

### Fixed

- Memory-leak paths on runtime stop and restart, with a periodic diagnostics
  line (RSS, VMS, threads, GC objects, listener counts) written to the log for
  leak hunting.

## [0.15.0]

### Added

- Log tab: follow-tail, level filter, search, and an open-folder button.
- Settings tab: schema-driven field specs, numeric widgets with validation and
  defaults, plus a search filter that preserves scroll and focus position.
- VR panels: a language grid picker on both the wrist and dashboard panels,
  hover and pressed button states, restart progress feedback, a subtitle armed
  indicator, and two-corner overlay resizing with hover.
- Application icon and a version-stamped window title.
- Offscreen smoke suite covering the Qt UI, settings form, log panel, and VR
  renders.

### Changed

- Qt UI internals: registry-based retranslation, state-driven QSS instead of
  per-refresh inline stylesheets, a split dashboard builder, shared color
  tokens in `ui/theme.py`, and a declarative VR button table.

## [0.14.0]

### Added

- **Qwen3.5 LiveTranslate engine** (Alibaba Cloud Model Studio / DashScope) as
  an alternative to Gemini for regions without Google access, including
  workspace-scoped endpoints (`qwen.workspace_id` / `qwen.base_url`),
  server-side voice cloning, provider and source-language pickers in Settings,
  the dashboard, and the SteamVR panel.
- Sentence-streaming chatbox output (`osc.stream_sentences`, on by default).

### Fixed

- Qwen turn boundaries: client-side gates strip the silence the server's VAD
  needs, so pauses are reconstructed in real time instead of committing turns
  manually.

### Changed

- Provider-neutral `session_base` extracted so neither engine imports the other.

## [0.13.0]

### Changed

- Subtitle overlay and wrist UI reworked for pointer handling and settings
  management.

## [0.12.0]

### Changed

- Audio device management improvements and README updates.

## [0.11.0]

### Added

- SteamVR dashboard settings panel.
- Registration as a SteamVR startup app, with an auto-launch toggle.

### Fixed

- VR overlays stay alive across runtime restarts (no more wrist-menu blink).

---

Entries for 0.16.0 and earlier were reconstructed from commit history after the
fact and are less granular than 0.17.0. Versions before 0.11.0 are not covered
here; see the commit log and the GitHub Releases page.

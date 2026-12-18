<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-dark.svg">
  <img src="docs/brand/logo-light.svg" width="280" alt="VRCLT">
</picture>

**Live two-way voice translation for VRChat and Discord**

[![Release](https://img.shields.io/github/v/release/VRCLT/VRCLT?label=release&color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/VRCLT/VRCLT/total?color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases)
[![Build](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea8e6)](LICENSE)
[![Windows x64](https://img.shields.io/badge/Windows-x64-2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Stars](https://img.shields.io/github/stars/VRCLT/VRCLT?style=flat&color=2ea8e6)](https://github.com/VRCLT/VRCLT/stargazers)

[![Download for Windows](https://img.shields.io/badge/Download%20for%20Windows-x64%20EXE%20%2F%20ZIP-192C3D?style=for-the-badge)](https://github.com/VRCLT/VRCLT/releases/latest)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh.md)

[Website](https://vrclt.github.io/) · [Guides](https://github.com/VRCLT/VRCLT/wiki) · [Release notes](https://github.com/VRCLT/VRCLT/releases/latest) · [Changelog](CHANGELOG.md)

![VRCLT console](docs/images/native-console-en.png)

</div>

# VRCLT

Live translation for VRChat and Discord on Windows. Speak into your microphone, read what other people say, and control both directions from a single native console.

## What it does

- **Your voice in their language.** Speak into the microphone and the translation goes out as a voice through VB-CABLE and as text in the VRChat chatbox.
- **Their words as captions.** What other people say appears as translated captions in the console, in a click-through desktop window and inside SteamVR.
- **Controls inside the headset.** A wrist menu and a SteamVR dashboard change languages and settings without taking the headset off.
- **A replaceable speech chain.** Voice Kit handles short-phrase speech recognition and optional speech synthesis; translation is handled by NVIDIA NIM or MyMemory.
- **Updates itself.** New stable releases are installed when you quit.

## Translation chain

| Component | Role | Free allowance / notes |
| --- | --- | --- |
| [Voice Kit API](https://ttsapi.ru/account) | Speech recognition and translated speech synthesis | Free plan: 150 minutes of recognition and 5,000 TTS characters per month; no streaming on Free. |
| [NVIDIA NIM](https://build.nvidia.com/qwen/qwen4-35b-a3b) | Text translation (recommended) | Hosted Developer endpoint offers free prototyping access; quotas and model access vary. It is not a production SLA. |
| [MyMemory](https://mymemory.translated.net/doc/usagelimits.php) | Text translation / fallback | No key; 5,000 characters/day anonymous, or 50,000/day with a valid email address. Quality varies by language pair. |

The default chain is **Voice Kit STT → NVIDIA NIM translation → TTS Auto**. You can choose MyMemory without a key or select NVIDIA with MyMemory as an automatic fallback. For synthesis, select Voice Kit, NVIDIA Magpie, or Auto. Auto tries Voice Kit first and can fall back to Magpie on a Voice Kit TTS error when an NVIDIA key is configured and the target language is supported. Voice Kit's free plan does not include streaming, so the app waits for a pause and sends each spoken phrase as a short audio file. Expect more latency than the old realtime engines.

Voice Kit lists TTS languages "ru", "en", "zh", "ja", "ko", "de", "es", "fr" and "it". The optional NVIDIA Magpie TTS route adds "en-US", "es-US", "fr-FR", "de-DE", "zh-CN", "vi-VN", "it-IT", "hi-IN", "ja-JP", "ko-KR", "ar-AR" and "pt-BR". In **Auto** mode Voice Kit is preferred for Russian; Magpie is used for additional languages when your NVIDIA hosted endpoint has access. Hosted availability and free quota depend on your NVIDIA account and are not guaranteed.

## Quick start

1. Close the previous version and run the Windows x64 EXE. The ZIP contains the same executable at `vrclt/vrclt.exe`. Both read your existing settings and keys from `%LOCALAPPDATA%\vrclt\config.yaml`.
2. Open **Connections** and enter your **Voice Kit API key**. In the translation section, choose **NVIDIA NIM** and enter its key, choose **NVIDIA + MyMemory fallback**, or use **MyMemory** without a key.
3. Select your microphone, the app to caption, source/target languages and a Voice Kit voice. The **Setup checklist** shows the detected devices and opens **Auto setup**. Select **Start** to translate.

From 2.1, VRCLT downloads stable updates and installs them when you quit. Open **Updates** at the bottom of the console to check manually, restart immediately or turn automatic updates off.

If Windows reports a missing VCRUNTIME or MSVCP DLL, install the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

## Voice and text

Text mode sends microphone translations to the VRChat chatbox through OSC. With VB-CABLE connected, your original microphone continues through the cable in text mode and while **Translate my voice** is off. Incoming captions and text mode work without VB-CABLE. For translated voice, select CABLE Input as the output and CABLE Output in the receiving app. The console can also play your translated voice through your headphones and adjust its volume.

## Captions and SteamVR

Show the original above a translation, change the font size or clear the conversation. The desktop caption window supports click-through. In SteamVR, look at your wrist to open the controls, grab a panel to move it, or drag a lower corner of the caption panel to resize it. Manage automatic startup under **SteamVR Settings → Startup / Shutdown → Choose Startup Overlay Apps**.

![SteamVR](docs/images/native-steamvr-dashboard-en.png)

## Audio options

For additional noise reduction, choose DeepFilterNet3 (CPU) or optional Nemotron RE-USE (GPU) per input. The GPU model downloads on first use. Speech capture and voice activity detection remain local; cloud recognition and synthesis operate on phrase-sized audio segments.

## Build

Windows x64 builds use Rust stable MSVC, Visual Studio C++ tools, CMake and libclang.

```powershell
./scripts/build_native.ps1 -Test
./scripts/package_release.ps1 -SkipBuild
```

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/VRCLT/VRCLT/issues). For code, open a pull request into `main`: CI checks formatting with `cargo fmt --all --check` and runs the Windows test build. The [development guide](https://github.com/VRCLT/VRCLT/wiki/Development) and [docs/RELEASING.md](docs/RELEASING.md) describe the setup and the release flow.

## License

[MIT](LICENSE). Third-party notices are in [licenses](licenses). VRCLT is an independent project and is not affiliated with VRChat, Discord or Valve.

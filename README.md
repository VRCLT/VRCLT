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
- **Signs and menus in the headset.** VRCLT finds text in the SteamVR view, translates it and hangs the translation in the same place. It runs on this PC.
- **Free models on this PC.** Speech recognition and translation can run locally without a key, or through your own Ollama or LM Studio server.
- **Four online engines, your own key.** Soniox, Gemini 4 Live Translate, Qwen LiveTranslate or GPT (OpenAI Realtime). The app is free; the provider you choose bills the translation.
- **Updates itself.** New stable releases are installed when you quit.

## Translation engines

| Engine | Good for | API key |
| --- | --- | --- |
| This PC | Free text translation and captions, nothing sent out | Not needed |
| Soniox | Speaker-labeled captions and a voice cloned from your own | [console.soniox.com](https://console.soniox.com/) |
| Gemini 4 Live Translate | Starting within the free tier | [aistudio.google.com](https://aistudio.google.com/apikey) |
| Qwen LiveTranslate | Alibaba Cloud Model Studio accounts | [alibabacloud.com](https://www.alibabacloud.com/product/modelstudio) |
| GPT (OpenAI Realtime) | OpenAI accounts | [platform.openai.com](https://platform.openai.com/api-keys) |

## Quick start

1. Close the previous version and run the Windows x64 EXE. The ZIP contains the same executable at `vrclt/vrclt.exe`. Both read your existing settings and keys from `%LOCALAPPDATA%\vrclt\config.yaml`.
2. Open **Engines**, choose who translates each direction, and enter your provider API key or download the models for **This PC**. We recommend **Soniox** for speaker-labeled conversations and **Gemini 4 Live Translate** for its free tier. **Qwen** and **GPT (OpenAI Realtime)** are also available. Each provider sets its rates and limits.
3. Select your microphone, the app to caption and the target languages. The **Setup checklist** shows the detected devices and opens **Auto setup**. Select **Start** to translate.

From 2.1, VRCLT downloads stable updates and installs them when you quit. Open **Updates** at the bottom of the console to check manually, restart immediately or turn automatic updates off.

If Windows reports a missing VCRUNTIME or MSVCP DLL, install the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).

## Voice and text

Text mode sends microphone translations to the VRChat chatbox through OSC. With VB-CABLE connected, your original microphone continues through the cable in text mode and while **Translate my voice** is off. Incoming captions and text mode work without VB-CABLE. For translated voice, select CABLE Input as the output and CABLE Output in the receiving app. The console can also play your translated voice through your headphones and adjust its volume.

## Captions and SteamVR

Show the original above a translation, change the font size or clear the conversation. The desktop caption window supports click-through. In SteamVR, look at your wrist to open the controls, grab a panel to move it, or drag a lower corner of the caption panel to resize it. Manage automatic startup under **SteamVR Settings → Startup / Shutdown → Choose Startup Overlay Apps**.

![SteamVR](docs/images/native-steamvr-dashboard-en.png)

## Screen translation

Turn on **Screen translation** in the console, on the wrist menu or on the SteamVR dashboard, then choose **Read the view** or press `Ctrl+Alt+R`. Translations cover the original or sit below it, and go away after a while or when you move with the stick. **Always** keeps reading what comes into view. The first use downloads the text recognition and translation models.

## Models on this PC

**Engines** lists the models with their sizes. Hy-MT3 and PLaMo 3 Translate translate, Qwen3-ASR recognizes speech, and llama.cpp runs them on the CPU unless you choose the graphics card. The engine on this PC speaks your translation with a voice installed in Windows, or with Qwen3-TTS on your graphics card (about 2 GB of its memory for the 1.7B model, ten languages). **Qwen3-TTS 1.7B Base** speaks in your own voice after you record about ten seconds; the recording stays on this PC. Register only your own voice. Without a voice for the language it sends text only. **GPT-6 Luna**, **DeepSeek V4.1 Flash** and **Gemma 4 26B** translate online with one OpenRouter key (GPT-6 Luna also takes an OpenAI key): they are paid, and the recognized text is sent to that service. Add voices under Windows **Settings → Time & language → Speech**. PLaMo is free for personal and non-commercial use and asks you to accept its terms first. **Own server** takes any OpenAI-compatible address.

## Audio options

For additional noise reduction, choose DeepFilterNet3 (CPU) or optional Nemotron RE-USE (GPU) per input. The GPU model downloads on first use. Soniox also supports recording a voice sample and choosing a saved voice.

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

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-dark.svg">
  <img src="docs/brand/logo-light.svg" width="280" alt="VRCLT">
</picture>

**面向 VRChat 和 Discord 的实时双向语音翻译**

[![Release](https://img.shields.io/github/v/release/VRCLT/VRCLT?label=release&color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/VRCLT/VRCLT/total?color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases)
[![Build](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea8e6)](LICENSE)
[![Windows x64](https://img.shields.io/badge/Windows-x64-2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Stars](https://img.shields.io/github/stars/VRCLT/VRCLT?style=flat&color=2ea8e6)](https://github.com/VRCLT/VRCLT/stargazers)

[![下载 Windows 版](https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD%20Windows%20%E7%89%88-x64%20EXE%20%2F%20ZIP-192C3D?style=for-the-badge)](https://github.com/VRCLT/VRCLT/releases/latest)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh.md)

[网站](https://vrclt.github.io/) · [指南](https://github.com/VRCLT/VRCLT/wiki) · [发行说明](https://github.com/VRCLT/VRCLT/releases/latest) · [更新日志](CHANGELOG.md)

![VRCLT 控制台](docs/images/native-console-zh.png)

</div>

# VRCLT

适用于 VRChat 和 Discord 的 Windows 实时翻译应用。在同一个原生窗口中控制自己的语音翻译和对方发言的字幕。

## 功能

- **把我的话变成对方的语言。** 对着麦克风说话，译文会通过 VB-CABLE 以语音发出，并以文字显示在 VRChat 聊天框中。
- **把对方的话变成字幕。** 对方说的话会以翻译字幕显示在控制台、可点击穿透的桌面窗口和 SteamVR 中。
- **在头显里操作。** 通过手腕菜单和 SteamVR 仪表板，不用摘下头显就能切换语言和设置。
- **四个引擎，使用自己的密钥。** 可选 Soniox、Gemini 4 Live Translate、Qwen LiveTranslate 或 GPT (OpenAI Realtime)。应用免费，翻译费用由所选服务收取。
- **自动更新。** 新的正式版会在退出应用时安装。

## 翻译引擎

| 引擎 | 适合 | API 密钥 |
| --- | --- | --- |
| Soniox | 区分说话人的字幕，以及用自己声音生成的语音 | [console.soniox.com](https://console.soniox.com/) |
| Gemini 4 Live Translate | 从免费额度开始 | [aistudio.google.com](https://aistudio.google.com/apikey) |
| Qwen LiveTranslate | 阿里云百炼账号 | [alibabacloud.com](https://www.alibabacloud.com/product/modelstudio) |
| GPT (OpenAI Realtime) | OpenAI 账号 | [platform.openai.com](https://platform.openai.com/api-keys) |

## 快速开始

1. 退出旧版后运行 Windows x64 的 EXE。如果下载 ZIP，请解压并运行 `vrclt/vrclt.exe`。两种方式都会读取 `%LOCALAPPDATA%\vrclt\config.yaml` 中已有的设置和 API 密钥。
2. 打开连接设置，选择翻译引擎并输入 API 密钥。需要区分说话人时推荐 **Soniox**，想从免费额度开始可选 **Gemini 4 Live Translate**。也支持 **Qwen** 和 **GPT (OpenAI Realtime)**。费用和额度以各服务为准。
3. 选择麦克风、需要字幕的应用和目标语言。在设置检查清单中确认连接，按需使用自动设置，然后开始翻译。

从 2.1 起，VRCLT 会提前下载正式版，在退出应用时安装。点击控制台底部的 **更新** 可手动检查、立即重启或关闭自动更新。

如果 Windows 提示缺少 VCRUNTIME 或 MSVCP DLL，请安装 [Microsoft Visual C++ x64 运行库](https://aka.ms/vs/17/release/vc_redist.x64.exe)。

## 语音与文字

文字模式通过 OSC 向 VRChat 聊天框发送译文。连接 VB-CABLE 后，在文字模式或关闭自己的语音翻译时，麦克风原声仍会通过虚拟线缆传输。 文字模式和对方的字幕无需安装 VB-CABLE。发送翻译语音时，将输出设为 CABLE Input，在通话应用中选择 CABLE Output 作为麦克风。你也可以用耳机监听译音并调节音量。

## 字幕与 SteamVR

可显示原文、调整字号或清空对话。桌面字幕支持点击穿透。在 SteamVR 中看向手腕即可打开菜单，用握把移动面板，拖动字幕板下角即可调整大小。可在 SteamVR 的启动设置中切换自动启动。

![SteamVR](docs/images/native-steamvr-dashboard-zh.png)

## 音频选项

可为每个输入分别启用 DeepFilterNet3 (CPU) 或 Nemotron RE-USE (GPU) 来降低背景音。GPU 模型在首次使用时下载。使用 Soniox 时，还可以朗读示例文本来录制并保存自己的声音。

## 构建

在 Windows x64 上使用 Rust stable MSVC、Visual Studio C++ 工具、CMake 和 libclang。

```powershell
./scripts/build_native.ps1 -Test
./scripts/package_release.ps1 -SkipBuild
```

## 参与贡献

欢迎在 [Issues](https://github.com/VRCLT/VRCLT/issues) 提交问题和建议。代码请向 `main` 发起拉取请求，CI 会运行 `cargo fmt --all --check` 和 Windows 测试构建。开发环境和发布流程见[开发指南](https://github.com/VRCLT/VRCLT/wiki/%E5%BC%80%E5%8F%91%E6%8C%87%E5%8D%97)和 [docs/RELEASING.md](docs/RELEASING.md)。

## 许可证

[MIT](LICENSE)。第三方声明见 [licenses](licenses)。VRCLT 是独立项目，与 VRChat、Discord、Valve 没有合作关系。

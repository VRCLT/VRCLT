<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-dark.svg">
  <img src="docs/brand/logo-light.svg" width="280" alt="VRCLT">
</picture>

**VRChat と Discord のためのリアルタイム双方向音声翻訳**

[![Release](https://img.shields.io/github/v/release/VRCLT/VRCLT?label=release&color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/VRCLT/VRCLT/total?color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases)
[![Build](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea8e6)](LICENSE)
[![Windows x64](https://img.shields.io/badge/Windows-x64-2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Stars](https://img.shields.io/github/stars/VRCLT/VRCLT?style=flat&color=2ea8e6)](https://github.com/VRCLT/VRCLT/stargazers)

[![Windows 版をダウンロード](https://img.shields.io/badge/Windows%20%E7%89%88%E3%82%92%E3%83%80%E3%82%A6%E3%83%B3%E3%83%AD%E3%83%BC%E3%83%89-x64%20EXE%20%2F%20ZIP-192C3D?style=for-the-badge)](https://github.com/VRCLT/VRCLT/releases/latest)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh.md)

[ウェブサイト](https://vrclt.github.io/) · [ガイド](https://github.com/VRCLT/VRCLT/wiki) · [リリースノート](https://github.com/VRCLT/VRCLT/releases/latest) · [変更履歴](CHANGELOG.md)

![VRCLT コンソール](docs/images/native-console-ja.png)

</div>

# VRCLT

VRChat と Discord 向けの Windows 用リアルタイム通訳アプリです。自分の声の翻訳と相手の字幕をひとつのネイティブ画面で操作できます。

## できること

- **自分の声を相手の言語で。** マイクに話すと、翻訳が VB-CABLE 経由の音声として、また VRChat のチャットボックスの文字として相手に届きます。
- **相手の言葉を字幕で。** 相手の発話が、コンソール、クリックを通すデスクトップウィンドウ、SteamVR の中に翻訳字幕として表示されます。
- **ヘッドセットの中で操作。** リストメニューと SteamVR ダッシュボードで、ヘッドセットを外さずに言語や設定を変更できます。
- **4 つのエンジン、キーは自分のもの。** Soniox、Gemini 4 Live Translate、Qwen LiveTranslate、GPT (OpenAI Realtime) から選べます。アプリは無料で、翻訳の料金は選んだサービスから請求されます。
- **自動更新。** 新しい正式版はアプリの終了時にインストールされます。

## 翻訳エンジン

| エンジン | 向いている用途 | API キー |
| --- | --- | --- |
| Soniox | 話者を区別した字幕、自分の声から作った音声 | [console.soniox.com](https://console.soniox.com/) |
| Gemini 4 Live Translate | 無料枠で始める | [aistudio.google.com](https://aistudio.google.com/apikey) |
| Qwen LiveTranslate | Alibaba Cloud Model Studio のアカウント | [alibabacloud.com](https://www.alibabacloud.com/product/modelstudio) |
| GPT (OpenAI Realtime) | OpenAI のアカウント | [platform.openai.com](https://platform.openai.com/api-keys) |

## 使い始める

1. 旧版を終了して Windows x64 用 EXE を起動します。ZIP の場合は展開して `vrclt/vrclt.exe` を起動します。どちらも `%LOCALAPPDATA%\vrclt\config.yaml` にある設定と API キーを引き継ぎます。
2. 接続設定で翻訳エンジンを選び、API キーを入力します。話者を区別する会話には **Soniox**、無料枠で始めるには **Gemini 4 Live Translate** がおすすめです。**Qwen** と **GPT (OpenAI Realtime)** も選べます。料金と利用枠は各サービスでご確認ください。
3. マイク、字幕の対象アプリ、翻訳先の言語を選びます。設定チェックリストで接続を確認し、必要に応じて自動設定を使ってから通訳を開始します。

2.1 以降は新しい正式版をダウンロードし、アプリの終了時にインストールします。コンソール下部の **更新** で手動確認、すぐに再起動、自動更新の切り替えができます。

VCRUNTIME または MSVCP の DLL が見つからない場合は [Microsoft Visual C++ x64 ランタイム](https://aka.ms/vs/17/release/vc_redist.x64.exe)をインストールしてください。

## 音声とテキスト

テキストモードは翻訳文を OSC で VRChat のチャットボックスに送ります。VB-CABLE を接続している場合、テキストモードでも自分の声の翻訳をオフにしたときも、元の音声をケーブルに流します。 テキストと相手の字幕には VB-CABLE は不要です。翻訳音声を送る場合は出力を CABLE Input、通話アプリのマイクを CABLE Output にします。ヘッドホンで翻訳音声を確認し、音量を調整できます。

## 字幕と SteamVR

原文表示、文字サイズの変更、履歴の消去に対応しています。デスクトップ字幕はクリックを透過します。VR では手首を見るとメニューが表示されます。グリップでパネルを移動し、字幕板の下隅をトリガーでドラッグしてサイズを変更できます。SteamVR の起動設定で自動起動を切り替えられます。

![SteamVR](docs/images/native-steamvr-dashboard-ja.png)

## 音声オプション

入力ごとに DeepFilterNet3 (CPU) または Nemotron RE-USE (GPU) で背景音を抑えられます。GPU モデルは初回にダウンロードされます。Soniox では例文を録音して自分の音声を登録できます。

## ビルド

Windows x64、Rust stable MSVC、Visual Studio C++ ツール、CMake、libclang を使用します。

```powershell
./scripts/build_native.ps1 -Test
./scripts/package_release.ps1 -SkipBuild
```

## コントリビュート

不具合の報告や提案は [Issues](https://github.com/VRCLT/VRCLT/issues) へお寄せください。コードは `main` へのプルリクエストで受け付けており、CI が `cargo fmt --all --check` と Windows のテストビルドを実行します。開発環境とリリース手順は[開発ガイド](https://github.com/VRCLT/VRCLT/wiki/%E9%96%8B%E7%99%BA%E3%82%AC%E3%82%A4%E3%83%89)と [docs/RELEASING.md](docs/RELEASING.md) にあります。

## ライセンス

[MIT](LICENSE)。サードパーティの表記は [licenses](licenses) にあります。VRCLT は独立したプロジェクトであり、VRChat、Discord、Valve とは提携していません。

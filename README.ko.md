<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-dark.svg">
  <img src="docs/brand/logo-light.svg" width="280" alt="VRCLT">
</picture>

**VRChat과 Discord를 위한 실시간 양방향 음성 번역**

[![Release](https://img.shields.io/github/v/release/VRCLT/VRCLT?label=release&color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/VRCLT/VRCLT/total?color=2ea8e6)](https://github.com/VRCLT/VRCLT/releases)
[![Build](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/VRCLT/VRCLT/actions/workflows/build.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea8e6)](LICENSE)
[![Windows x64](https://img.shields.io/badge/Windows-x64-2ea8e6)](https://github.com/VRCLT/VRCLT/releases/latest)
[![Stars](https://img.shields.io/github/stars/VRCLT/VRCLT?style=flat&color=2ea8e6)](https://github.com/VRCLT/VRCLT/stargazers)

[![Windows용 다운로드](https://img.shields.io/badge/Windows%EC%9A%A9%20%EB%8B%A4%EC%9A%B4%EB%A1%9C%EB%93%9C-x64%20EXE%20%2F%20ZIP-192C3D?style=for-the-badge)](https://github.com/VRCLT/VRCLT/releases/latest)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh.md)

[웹사이트](https://vrclt.github.io/) · [사용 안내](https://github.com/VRCLT/VRCLT/wiki) · [릴리스 노트](https://github.com/VRCLT/VRCLT/releases/latest) · [변경 기록](CHANGELOG.md)

![VRCLT 통역 콘솔](docs/images/native-console-ko.png)

</div>

# VRCLT

내 말은 상대의 언어로 보내고, 상대방이 하는 말은 자막으로 읽을 수 있습니다. Windows용 통역 콘솔 한 화면에서 VRChat과 Discord의 양방향 통역을 조작합니다.

## 할 수 있는 일

- **내 말은 상대의 언어로.** 마이크에 말하면 번역이 VB-CABLE을 거쳐 목소리로 나가고, VRChat 챗박스에는 글자로 뜹니다.
- **상대의 말은 자막으로.** 상대가 하는 말이 콘솔, 클릭이 통과하는 데스크톱 창, SteamVR 안에 번역 자막으로 나타납니다.
- **헤드셋 안에서 조작.** 손목 메뉴와 SteamVR 대시보드에서 헤드셋을 벗지 않고 언어와 설정을 바꿉니다.
- **엔진 네 가지, 키는 내 것으로.** Soniox, Gemini 4 Live Translate, Qwen LiveTranslate, GPT (OpenAI Realtime) 중에서 고릅니다. 앱은 무료이고 번역 요금은 고른 서비스가 청구합니다.
- **자동 업데이트.** 새 정식 버전은 앱을 종료할 때 설치됩니다.

## 번역 엔진

| 엔진 | 이럴 때 | API 키 |
| --- | --- | --- |
| Soniox | 화자를 구분한 자막, 내 목소리로 만든 음성 | [console.soniox.com](https://console.soniox.com/) |
| Gemini 4 Live Translate | 무료 등급으로 시작 | [aistudio.google.com](https://aistudio.google.com/apikey) |
| Qwen LiveTranslate | Alibaba Cloud Model Studio 계정 | [alibabacloud.com](https://www.alibabacloud.com/product/modelstudio) |
| GPT (OpenAI Realtime) | OpenAI 계정 | [platform.openai.com](https://platform.openai.com/api-keys) |

## 빠른 시작

1. 기존 VRCLT를 종료하고 Windows x64 실행 파일을 여세요. ZIP을 받았다면 압축을 풀고 `vrclt/vrclt.exe`를 실행하세요. 두 파일 모두 `%LOCALAPPDATA%\vrclt\config.yaml`에서 기존 설정과 API 키를 읽습니다.
2. **연결 설정**에서 번역 엔진을 선택하고 API 키를 입력하세요. 화자를 구분하는 대화에는 **Soniox**를 가장 추천합니다. 무료로 시작하려면 **Gemini 4 Live Translate**를 선택하세요. **Qwen**과 **GPT (OpenAI Realtime)**도 지원합니다. 요금과 사용 한도는 서비스별로 다릅니다.
3. 내 마이크, 자막을 받을 앱, 번역할 언어를 고르세요. 상단 **설정 체크리스트**에서 연결을 확인하거나 **자동 설정**을 연 뒤 **통역 시작**을 누르세요.

2.1부터는 새 버전을 미리 내려받아 앱을 종료할 때 설치합니다. 콘솔 하단 **업데이트**에서 수동으로 확인하거나, 바로 재시작하거나, 자동 업데이트를 끌 수 있습니다.

Windows에서 VCRUNTIME 또는 MSVCP DLL이 없다고 나오면 [Microsoft Visual C++ x64 런타임](https://aka.ms/vs/17/release/vc_redist.x64.exe)을 설치하세요.

## 음성과 텍스트

텍스트 모드는 내 말의 번역문을 OSC로 VRChat 채팅창에 보냅니다. VB-CABLE이 연결돼 있으면 텍스트 모드이거나 **내 말 번역**을 꺼도 원래 목소리는 케이블로 계속 전달됩니다. 텍스트 모드와 상대방 자막은 VB-CABLE 없이도 쓸 수 있습니다. 번역 음성을 보낼 때는 출력 장치를 CABLE Input으로, 상대 앱의 마이크를 CABLE Output으로 선택하세요. 내 헤드폰으로 번역 음성을 들으면서 음량도 조절할 수 있습니다.

## 자막과 SteamVR

원문 표시, 글자 크기, 대화 지우기를 지원합니다. PC 자막 창은 클릭이 통과합니다. SteamVR에서는 손목을 보면 메뉴가 나타납니다. 패널을 그립으로 잡아 옮기거나 자막판 아래 모서리를 트리거로 끌어 크기를 조절하세요. 자동 시작은 **SteamVR 설정 → 시작/종료 → 시작 오버레이 앱 선택**에서 바꿀 수 있습니다.

![SteamVR](docs/images/native-steamvr-dashboard-ko.png)

## 음성 설정

배경음이 섞일 때는 입력별로 DeepFilterNet3(CPU) 또는 Nemotron RE-USE(GPU)를 켤 수 있습니다. GPU 모델은 처음 선택하면 내려받습니다. Soniox에서는 준비된 대사를 녹음해 내 목소리를 만들고 저장한 음성을 선택할 수 있습니다.

## 빌드

Windows x64에서 Rust stable MSVC, Visual Studio C++ 빌드 도구, CMake, libclang을 사용합니다.

```powershell
./scripts/build_native.ps1 -Test
./scripts/package_release.ps1 -SkipBuild
```

## 기여하기

버그 제보와 제안은 [Issues](https://github.com/VRCLT/VRCLT/issues)로 보내 주세요. 코드는 `main`으로 풀 리퀘스트를 열면 CI가 `cargo fmt --all --check`와 Windows 테스트 빌드를 돌립니다. 개발 환경과 릴리스 절차는 [개발 가이드](https://github.com/VRCLT/VRCLT/wiki/%EA%B0%9C%EB%B0%9C-%EA%B0%80%EC%9D%B4%EB%93%9C)와 [docs/RELEASING.md](docs/RELEASING.md)에 있습니다.

## 라이선스

[MIT](LICENSE). 서드파티 고지는 [licenses](licenses)에 있습니다. VRCLT는 독립 프로젝트이며 VRChat, Discord, Valve와 제휴 관계가 아닙니다.

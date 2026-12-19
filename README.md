<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-dark.svg">
  <img src="docs/brand/logo-light.svg" width="280" alt="VRCLT">
</picture>

**Перевод голоса для VRChat и Discord**

[![Сборка](https://img.shields.io/github/actions/workflow/status/hellpr1ck/VRCLT_RU/build.yml?branch=main&label=build)](https://github.com/hellpr1ck/VRCLT_RU/actions)
[![Лицензия MIT](https://img.shields.io/badge/license-MIT-2ea8e6)](LICENSE)
[![Windows x64](https://img.shields.io/badge/Windows-x64-2ea8e6)](https://github.com/hellpr1ck/VRCLT_RU/releases)

[Скачать для Windows](https://github.com/hellpr1ck/VRCLT_RU/releases/latest) · [Инструкции](https://github.com/hellpr1ck/VRCLT_RU/wiki) · [Изменения](CHANGELOG.md)

![Консоль VRCLT](docs/images/native-console-en.png)

</div>

# VRCLT

Программа для двустороннего перевода речи в VRChat и Discord. Переведённая речь воспроизводится на выбранном Windows-аудиоустройстве (в том числе Voicemeeter), а текст может отправляться в VRChat OSC Chatbox. Речь собеседников выводится русскими субтитрами на компьютере и в SteamVR. Сессия перевода запускается вручную кнопкой **Начать**.

## Подключения

| Сервис | Назначение | Бесплатный режим |
|---|---|---|
| [Voice Kit](https://ttsapi.ru/account) | Распознавание речи и TTS | 150 минут STT и 5 000 символов TTS в месяц; без потоковой обработки |
| [SimplyTranslate AI](https://simplytranslate.ai/api-docs/) | Перевод текста | Бесплатный анонимный REST API без ключа; заявлено до 100 запросов/минуту и до 5 000 символов на запрос |
| [Google Translate](https://github.com/hua1995116/google-translate-open-api) | Перевод текста | Неофициальный веб-интерфейс без ключа; Google может ограничивать автоматические запросы |
| [Reverso](https://www.reverso.net/text-translation) | Перевод текста | Неофициальный публичный endpoint без ключа; доступность и формат могут меняться |
| [MyMemory](https://mymemory.translated.net/doc/usagelimits.php) | Дополнительный перевод | Без ключа, до 5 000 символов в сутки анонимно |

**Рекомендуемая облачная связка:** Voice Kit → SimplyTranslate AI → RHVoice. Google Translate и Reverso доступны как альтернативные переводчики без ключа. Их интеграции используют неофициальные веб-endpoint и могут ограничиваться или меняться без уведомления. При ошибке Voice Kit распознавание пробует Vosk; MyMemory сохраняет прежний резервный переход на локальный Argos, а новые переводчики сообщают собственную ошибку вместо незаметной подмены результата.


## Полностью локальный режим

Для работы без отправки аудио и текста в облачные сервисы выберите:

- **STT:** Vosk Small — локальное распознавание русского или английского. Модель загружается один раз: 40–45 МБ на диске и около 300 МБ ОЗУ на каждый активный язык.
- **Перевод:** Argos Translate — автономный перевод. Нужны Python-пакет `argostranslate` и модели для выбранной пары языков. Для двустороннего RU/EN установи обе пары:
- **TTS:** RHVoice — локальная озвучка через Windows SAPI5. Нужно установить RHVoice и голоса нужных языков.

Для установки в PowerShell:
```powershell
python -m pip install argostranslate
argospm update
argospm install translate-ru_en
argospm install translate-en_ru
```

После установки моделей и голосов эта связка работает без сетевых запросов и не требует GPU. Vosk пока поддерживает в приложении только русский и английский; доступность перевода Argos зависит от установленных языковых пар.

## Быстрый запуск

1. Откройте **Подключения** и выберите STT, переводчик и озвучку.
2. Выберите бесплатный переводчик без ключа (SimplyTranslate AI, Google Translate или Reverso). Для полностью локального режима заранее установите Vosk, Argos и RHVoice/голоса. Ключ Voice Kit нужен только для облачного распознавания/озвучки.
3. Выберите свой русский микрофон и Windows-устройство вывода TTS. Для Voicemeeter выберите его виртуальный Input/endpoint, затем настройте Voicemeeter и микрофон VRChat/Discord вручную.
4. Выберите приложение для субтитров. Моя речь всегда распознаётся как русская и переводится на выбранный язык; речь игроков определяется автоматически онлайн (локальный резерв по умолчанию использует английский) и всегда переводится на русский.
5. Нажмите **Начать**. После запуска приложения сессия не стартует сама.

VB-CABLE не устанавливается и не требуется для переведённого TTS. Устройство вывода можно выбрать вручную; текстовый режим/OSC Chatbox остаются отдельными возможностями.

## VR-интерфейс

В SteamVR доступны панель управления, меню на запястье и субтитры поверх игры. Панели можно перемещать и изменять их размер. Перевод также поддерживает отправку текста через VRChat OSC Chatbox.

## Шумоподавление

Дополнительно можно включить DeepFilterNet3 на CPU. По умолчанию обработка речи не требует отдельной тяжёлой модели на GPU.

## Сборка

Нужны Rust stable MSVC, Visual Studio C++ Build Tools, CMake и libclang.

```powershell
./scripts/build_native.ps1 -Test
./scripts/package_release.ps1 -SkipBuild
```

## Лицензия

[MIT](LICENSE). Лицензии сторонних компонентов находятся в [licenses](licenses). VRCLT — независимый проект, не связанный с VRChat, Discord или Valve.

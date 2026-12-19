#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
}
impl Lang {
    pub const CODES: [&str; 2] = ["ru", "en"];
    pub fn code(self) -> &'static str {
        match self { Self::Ru => "ru", Self::En => "en" }
    }
    pub fn new(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") { Self::En } else { Self::Ru }
    }
    pub fn t<'a>(self, _old_ru: &'a str, en: &'a str, _ja: &'a str, _zh: &'a str) -> &'a str {
        match self {
            Self::En => en,
            Self::Ru => russian(en).unwrap_or(en),
        }
    }
    pub fn apply_changes(self) -> &'static str { self.t("Применить", "Apply changes", "", "") }
    pub fn find_mic(self) -> &'static str { self.t("Найти микрофон", "Find my microphone", "", "") }
    pub fn interface_language(self) -> &'static str { self.t("Язык интерфейса", "Interface language", "", "") }
    pub fn voice_output(self) -> &'static str { self.t("Озвучка", "Voice output", "", "") }
    pub fn voice_volume(self) -> &'static str { self.t("Громкость озвучки", "Voice volume", "", "") }
    pub fn monitor(self) -> &'static str { self.t("Слушать перевод", "Hear my translation", "", "") }
    pub fn monitor_off(self) -> &'static str { self.t("Выкл.", "Off", "", "") }
    pub fn text_only_audio_hint(self) -> &'static str { self.t("Исходный микрофон → VB-CABLE", "Original microphone → VB-CABLE", "", "") }
    pub fn step(self, i: usize) -> &'static str {
        match i {
            0 => self.t("Приложение", "Application", "", ""),
            1 => self.t("Подключения", "Connections", "", ""),
            _ => self.t("Аудиоустройства", "Audio devices", "", ""),
        }
    }
    pub fn speech_filter(self) -> &'static str { self.t("Подавлять фоновый шум", "Reduce background audio", "", "") }
    pub fn original_audio(self) -> &'static str { self.t("Исходный звук", "Original audio (default)", "", "") }
    pub fn out(self) -> &'static str { self.t("Переводить мою речь", "Translate my voice", "", "") }
    pub fn incoming(self) -> &'static str { self.t("Субтитры собеседников", "Caption other speakers", "", "") }
    pub fn key_needed(self) -> &'static str { self.t("Введите ключ API.", "Enter an API key for the selected engine.", "", "") }
    pub fn start(self) -> &'static str { self.t("Начать перевод", "Start translation", "", "") }
    pub fn input(self) -> &'static str { self.t("Мой микрофон", "My microphone", "", "") }
    pub fn output(self) -> &'static str { self.t("Вывод переведённой речи", "Translated voice output", "", "") }
    pub fn auto_mic(self) -> &'static str { self.t("Автовыбор микрофона", "Automatic microphone", "", "") }
    pub fn default_device(self) -> &'static str { self.t("По умолчанию", "System default", "", "") }
}
fn russian<'a>(en: &'a str) -> Option<&'a str> {
    Some(match en {
        "Another app" => "Другое приложение",
        "API keys" => "Ключи API",
        "App" => "Приложение",
        "Application" => "Приложение",
        "Apply changes" => "Применить",
        "Audio devices" => "Аудиоустройства",
        "Audio source" => "Источник звука",
        "Auto setup" => "Автонастройка",
        "Auto-check" => "Автопроверка",
        "Automatic microphone" => "Автовыбор микрофона",
        "Automatic updates" => "Автообновление",
        "Back" => "Назад",
        "Check audio devices to use voice mode." => "Проверь аудиоустройства для голосового режима.",
        "Enable both CABLE Input and CABLE Output in Sound settings." => "Включи CABLE Input и CABLE Output в настройках звука.",
        "Install VB-Audio Cable to use voice mode." => "Для голосового режима установи VB-Audio Cable.",
        "Translation" => "Перевод",
        "Voice mode is available." => "Голосовой режим доступен.",
        "Voice setup" => "Настройка голоса",
        "Cancel" => "Отмена",
        "Caption language" => "Язык субтитров",
        "Caption other speakers" => "Субтитры собеседников",
        "Caption panel" => "Панель субтитров",
        "Caption settings" => "Настройки субтитров",
        "Captions" => "Субтитры",
        "Captions use audio from the app you select." => "Субтитры распознают звук выбранного приложения.",
        "Changes applied." => "Изменения применены.",
        "Changes to apply" => "Изменения для применения",
        "Check and download" => "Проверить и скачать",
        "Checking" => "Проверка",
        "Checking devices…" => "Проверка устройств…",
        "Checking for updates…" => "Проверка обновлений…",
        "Choose a capture target by executable name" => "Выберите приложение по имени EXE.",
        "Choose the microphone and where the translated voice should play." => "Выберите микрофон и устройство вывода перевода.",
        "Clear conversation" => "Очистить диалог",
        "Click-through overlay" => "Оверлей с кликами насквозь",
        "Close" => "Закрыть",
        "Close VRChat and recheck to modify its settings." => "Закройте VRChat и повторите проверку, чтобы изменить настройки.",
        "Close the dashboard and hold grip to move the wrist menu." => "Закройте панель и удерживайте Grip, чтобы переместить меню на запястье.",
        "Close the dashboard. Hold grip to move or drag a lower corner to resize." => "Закройте панель. Удерживайте Grip для перемещения или тяните за угол для изменения размера.",
        "Configured" => "Настроено",
        "Connected" => "Подключено",
        "Connecting" => "Подключение",
        "Connections" => "Подключения",
        "Console" => "Консоль",
        "Console font" => "Шрифт консоли",
        "Conversation" => "Диалог",
        "Could not open input." => "Не удалось открыть входное устройство.",
        "Couldn't complete the update." => "Не удалось завершить обновление.",
        "Custom" => "Пользовательское",
        "Detect incoming speech" => "Распознавать входящую речь",
        "Device settings changed. Review auto setup again." => "Устройства изменились. Повторите автонастройку.",
        "Disabled" => "Выключено",
        "Display language" => "Язык интерфейса",
        "Done" => "Готово",
        "Downloads new versions and installs them when you quit VRCLT. Translation continues in the system tray." => "Скачивает обновления и устанавливает их после выхода. VRCLT продолжает работать в трее.",
        "Drag inside the window to move it or drag an edge to resize it." => "Перетаскивайте окно за центр для перемещения или за край для изменения размера.",
        "Enable VRChat OSC" => "Включить VRChat OSC",
        "Enabled" => "Включено",
        "End session and restart now" => "Завершить сеанс и перезапустить",
        "Engine API key" => "Ключ API движка",
        "Enter an API key for the selected engine." => "Введите ключ выбранного сервиса.",
        "Enter the app’s executable name." => "Введите имя EXE-файла приложения.",
        "Executable name" => "Имя EXE",
        "Find my mic by speaking" => "Найти микрофон голосом",
        "Find my microphone" => "Найти микрофон",
        "For VB-Cable, select CABLE Input here and CABLE Output as the microphone in your chat app." => "Для VB-CABLE выберите здесь CABLE Input, а в игре — CABLE Output как микрофон.",
        "Found" => "Найдено",
        "Free REST speech-to-text / text-to-speech · SimplyTranslate AI, Google Translate or Reverso" => "Бесплатные STT/TTS · перевод через SimplyTranslate AI, Google Translate или Reverso",
        "Key required" => "Нужен ключ",
        "Me" => "Я",
        "Get VB-Cable ↗" => "Скачать VB-CABLE ↗",
        "Grip to move" => "Grip — перемещение",
        "Grip to move / drag a corner to resize" => "Grip — перемещение / угол — размер",
        "Hear my translation" => "Слушать мой перевод",
        "Height" => "Высота",
        "Install VB-Cable" => "Установить VB-CABLE",
        "Install and restart now" => "Установить и перезапустить",
        "Interface language" => "Язык интерфейса",
        "Listening" => "Прослушивание",
        "Maximize / restore" => "Развернуть / восстановить",
        "Mic unavailable / retry" => "Микрофон недоступен / повторить",
        "Microphone" => "Микрофон",
        "Minimize" => "Свернуть",
        "Missing key" => "Нет ключа",
        "My microphone" => "Мой микрофон",
        "My target language" => "Мой язык перевода",
        "My voice" => "Мой голос",
        "Needs setup" => "Требуется настройка",
        "No app selected" => "Приложение не выбрано",
        "No automatic changes available." => "Нет изменений для автоматического применения.",
        "No conversation to display" => "Нет диалога",
        "No microphones found." => "Микрофоны не найдены.",
        "No speech / try again" => "Речь не обнаружена / повторите",
        "Not in use" => "Не используется",
        "OSC chatbox" => "Чат VRChat (OSC)",
        "Off" => "Выкл.",
        "Official download" => "Официальная загрузка",
        "On" => "Вкл.",
        "Open connection settings" => "Открыть настройки подключений",
        "Open sound settings" => "Открыть настройки звука",
        "Opening device" => "Открытие устройства",
        "Optional" => "Необязательно",
        "Original audio (default)" => "Исходный звук",
        "Original microphone output" => "Вывод исходного микрофона",
        "Original microphone to VB-CABLE" => "Исходный микрофон → VB-CABLE",
        "Original microphone → VB-CABLE" => "Исходный микрофон → VB-CABLE",
        "Original speech and its translation will appear here." => "Здесь появятся исходная речь и перевод.",
        "Output and captions" => "Вывод и субтитры",
        "Overlay font" => "Шрифт оверлея",
        "Overlay text" => "Текст оверлея",
        "Overlay window" => "Окно оверлея",
        "Panel placement" => "Положение панели",
        "Panel width" => "Ширина панели",
        "Play translated incoming voice" => "Озвучивать перевод собеседников",
        "Port busy" => "Порт занят",
        "Preparing update" => "Подготовка обновления",
        "Previous settings restored." => "Предыдущие настройки восстановлены.",
        "Quit" => "Выход",
        "Reading devices" => "Чтение устройств",
        "Ready" => "Готово",
        "Receiving" => "Приём",
        "Recheck" => "Повторить проверку",
        "Reconnecting" => "Переподключение",
        "Reduce background audio" => "Подавлять фоновый шум",
        "Refresh devices" => "Обновить устройства",
        "Reset" => "Сбросить",
        "Reset position and size" => "Сбросить положение и размер",
        "Restart" => "Перезапустить",
        "Run VB-Audio installer" => "Запустить установщик VB-Audio",
        "Run VRChat once to create its settings." => "Один раз запустите VRChat для создания настроек.",
        "Running" => "Работает",
        "Save and start" => "Сохранить и запустить",
        "Save settings" => "Сохранить настройки",
        "Select at least one direction." => "Выберите хотя бы одно направление.",
        "Select device" => "Выбрать устройство",
        "Send as" => "Отправлять как",
        "Session running" => "Сеанс запущен",
        "Set VR and desktop microphones to CABLE Output." => "Выберите CABLE Output как микрофон в VR и Windows.",
        "Set up key" => "Настроить ключ",
        "Settings" => "Настройки",
        "Setup check" => "Проверка настройки",
        "Setup checklist" => "Список проверки",
        "Show original" => "Показывать оригинал",
        "Show original text" => "Показывать исходный текст",
        "Show original text in captions" => "Показывать оригинал в субтитрах",
        "Show the original above the translation." => "Показывать оригинал над переводом.",
        "Show translation ON/OFF in the VRChat chatbox" => "Показывать статус перевода в чате VRChat",
        "Size and position" => "Размер и положение",
        "Speak now / cancel search" => "Говорите / отменить поиск",
        "Speak to see which microphone responds." => "Скажите что-нибудь, чтобы проверить микрофон.",
        "Standby" => "Ожидание",
        "Start translation" => "Начать перевод",
        "Start translation to see original speech and translations here." => "Запустите перевод, чтобы увидеть исходную речь и перевод.",
        "Stop session" => "Остановить сеанс",
        "Stopped" => "Остановлено",
        "System default" => "По умолчанию",
        "Text only" => "Только текст",
        "Text translation and incoming captions work without the cable." => "Перевод текста и входящие субтитры работают без VB-CABLE.",
        "The original audio of your microphone passes through VB-CABLE." => "Исходный звук микрофона проходит через VB-CABLE.",
        "The original microphone → VB-CABLE" => "Исходный микрофон → VB-CABLE",
        "The selected target app provides the audio for subtitles." => "Звук для субтитров берётся из выбранного приложения.",
        "The translated voice is sent through VB-CABLE." => "Переведённая речь передаётся через VB-CABLE.",
        "The voice output can be disabled." => "Озвучку можно отключить.",
        "The voice mode needs VB-CABLE." => "Для голосового режима нужен VB-CABLE.",
        "The voice output is sent to your selected device." => "Переведённая речь выводится на выбранное устройство.",
        "The voice output is played here." => "Перевод воспроизводится здесь.",
        "The voice volume is applied to output." => "Громкость применяется к озвучке.",
        "Their captions" => "Субтитры собеседников",
        "This is a sample caption." => "Пример субтитров.",
        "Translate into" => "Переводить на",
        "Translate my voice" => "Переводить мою речь",
        "Translate voice and read captions in calls" => "Переводить голос и выводить субтитры",
        "Translated voice" => "Переведённая речь",
        "Translated voice output" => "Вывод переведённой речи",
        "Translation OFF (text output stopped)" => "Перевод ВЫКЛ (текст не отправляется)",
        "Translation OFF (voice passthrough)" => "Перевод ВЫКЛ (передаётся оригинал)",
        "Translation ON" => "Перевод ВКЛ",
        "Translation console" => "Консоль перевода",
        "Translation engine" => "Движок перевода",
        "Translation language" => "Язык перевода",
        "Unavailable" => "Недоступно",
        "Undo" => "Отменить",
        "Unknown" => "Неизвестно",
        "Updates" => "Обновления",
        "Use microphone" => "Использовать микрофон",
        "VB-Audio download page" => "Страница загрузки VB-Audio",
        "VRChat mic" => "Микрофон VRChat",
        "Voice engine" => "Голосовой движок",
        "Voice mode setup" => "Настройка голосового режима",
        "Voice output" => "Озвучка",
        "Voice translation, captions and OSC chatbox" => "Перевод голоса, субтитры и чат OSC",
        "Voice volume" => "Громкость озвучки",
        "Waiting for app" => "Ожидание приложения",
        "Width" => "Ширина",
        "Windows output" => "Вывод Windows",
        "Wrist menu" => "Меню на запястье",
        "You're up to date." => "Установлена последняя версия.",
        "ready to install" => "готово к установке",
        "← Console" => "← Консоль",
        "자막 표시 예시입니다." => "Пример отображения субтитров.",
        _ => return None,
    })
}
pub fn engine_name(p: &str) -> &'static str {
    match p {
        "voicekit" => "Voice Kit",
        "simplytranslate" => "SimplyTranslate AI",
        "google" => "Google Translate",
        "reverso" => "Reverso",
        "vosk" => "Vosk",
        "argos" => "Argos Translate",
        "mymemory" => "MyMemory",
        _ => "Локальный / облачный сервис",
    }
}
/// `s`, or `empty` when `s` has nothing in it.
pub fn or<'a>(s: &'a str, empty: &'a str) -> &'a str {
    if s.is_empty() { empty } else { s }
}
pub fn interface_lang_name(s: &str) -> &'static str {
    match s {
        "en" => "English",
        _ => "Русский",
    }
}
pub fn lang_name(s: &str) -> &str {
    match s {
        "ru" => "Русский",
        "en" => "Английский",
        "zh-Hans" => "Китайский (упрощённый)",
        "zh-Hant" => "Китайский (традиционный)",
        "zh" => "Китайский",
        "yue" => "Кантонский",
        _ => LANGUAGES.iter().find(|v| v.0 == s).map_or(s, |v| v.1),
    }
}
include!("languages.rs");
include!("languages_en.rs");

pub fn lang_name_for(code: &str, language: Lang) -> &str {
    let list = if language == Lang::En {
        LANGUAGES_EN
    } else {
        LANGUAGES
    };
    match code {
        "ru" if language == Lang::En => "Russian",
        "en" if language == Lang::En => "English",
        _ => list.iter().find(|entry| entry.0 == code).map_or(code, |entry| entry.1),
    }
}

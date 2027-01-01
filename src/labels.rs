#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    Ko,
    En,
    Ja,
    Zh,
}
impl Lang {
    pub const CODES: [&str; 4] = ["ko", "en", "ja", "zh"];
    pub fn code(self) -> &'static str {
        Self::CODES[self as usize]
    }
    pub fn apply_changes(self) -> &'static str {
        self.t("변경 적용", "Apply changes", "変更を適用", "应用更改")
    }
    pub fn find_mic(self) -> &'static str {
        self.t(
            "내 마이크 찾기",
            "Find my microphone",
            "マイクを探す",
            "查找麦克风",
        )
    }
    pub fn interface_language(self) -> &'static str {
        self.t("화면 언어", "Interface language", "表示言語", "界面语言")
    }
    pub fn voice_output(self) -> &'static str {
        self.t(
            "번역 음성 출력",
            "Voice output",
            "翻訳音声出力",
            "翻译语音输出",
        )
    }
    pub fn voice_volume(self) -> &'static str {
        self.t("번역 음량", "Voice volume", "翻訳音量", "翻译音量")
    }
    pub fn monitor(self) -> &'static str {
        self.t(
            "내 번역 듣기",
            "Hear my translation",
            "自分の翻訳を聴く",
            "监听我的译音",
        )
    }
    pub fn monitor_off(self) -> &'static str {
        self.t("끄기", "Off", "オフ", "关闭")
    }
    pub fn no_local_voice(self) -> &'static str {
        self.t(
            "Windows에 이 언어의 음성이 없어 글로만 보냅니다. 음성을 추가한 뒤 다시 찾아 주세요.",
            "Windows has no voice for this language, so your words go out as text only. Add one, then search again.",
            "Windows にこの言語の音声がないため、文字だけで送ります。音声を追加してから、もう一度検索してください。",
            "Windows 中没有该语言的语音，因此只发送文字。请添加语音后重新查找。",
        )
    }
    /// What carries the translated voice into the chat app's microphone.
    pub fn cable(self) -> &'static str {
        if cfg!(windows) {
            "VB-CABLE"
        } else {
            self.t(
                "가상 마이크",
                "Virtual microphone",
                "仮想マイク",
                "虚拟麦克风",
            )
        }
    }
    /// Windows needs a driver from VB-Audio. Linux can add the devices by itself.
    pub fn add_cable(self) -> &'static str {
        if cfg!(windows) {
            self.t(
                "VB-Cable 설치",
                "Install VB-Cable",
                "VB-Cable を導入",
                "安装 VB-Cable",
            )
        } else {
            self.t(
                "가상 마이크 추가",
                "Add virtual microphone",
                "仮想マイクを追加",
                "添加虚拟麦克风",
            )
        }
    }
    pub fn original_to_cable(self) -> &'static str {
        if cfg!(windows) {
            self.t(
                "VB-CABLE로 원래 목소리 전달",
                "Original microphone to VB-CABLE",
                "元の音声を VB-CABLE へ送信",
                "原声传至 VB-CABLE",
            )
        } else {
            self.t(
                "가상 마이크로 원래 목소리 전달",
                "Original voice to the virtual microphone",
                "元の音声を仮想マイクへ送信",
                "原声传至虚拟麦克风",
            )
        }
    }
    pub fn text_only_audio_hint(self) -> &'static str {
        if !cfg!(windows) {
            return self.t(
                "마이크 원음은 가상 마이크로 전달됩니다.",
                "Your original voice goes to the virtual microphone.",
                "マイクの原音を仮想マイクへ送信します。",
                "麦克风原声传至虚拟麦克风。",
            );
        }
        self.t(
            "마이크 원음은 VB-CABLE로 전달됩니다.",
            "Original microphone → VB-CABLE",
            "マイクの原音を VB-CABLE へ送信します。",
            "麦克风原声传至 VB-CABLE。",
        )
    }
    pub fn new(code: &str) -> Self {
        match code {
            "ko" => Self::Ko,
            "ja" => Self::Ja,
            "zh" => Self::Zh,
            _ => Self::En,
        }
    }
    pub fn t<'a>(self, ko: &'a str, en: &'a str, ja: &'a str, zh: &'a str) -> &'a str {
        match self {
            Self::Ko => ko,
            Self::En => en,
            Self::Ja => ja,
            Self::Zh => zh,
        }
    }
    pub fn step(self, i: usize) -> &'static str {
        match i {
            0 => self.t("대상 앱", "Application", "対象アプリ", "目标应用"),
            1 => self.t(
                "번역 엔진",
                "Translation engine",
                "翻訳エンジン",
                "翻译引擎",
            ),
            _ => self.t("오디오 장치", "Audio devices", "音声デバイス", "音频设备"),
        }
    }
    pub fn seen_text(self) -> &'static str {
        self.t("화면 번역", "Screen translation", "画面翻訳", "屏幕翻译")
    }
    pub fn read_now(self) -> &'static str {
        self.t(
            "지금 화면 읽기",
            "Read the view",
            "今の画面を読む",
            "读取当前画面",
        )
    }
    pub fn own_server(self) -> &'static str {
        self.t("직접 연결", "Own server", "直接接続", "自定义服务器")
    }
    pub fn server_needed(self) -> &'static str {
        self.t(
            "직접 연결할 서버의 주소와 모델 이름을 입력해 주세요.",
            "Enter the address and model name of your server.",
            "接続するサーバーのアドレスとモデル名を入力してください。",
            "请填写要连接的服务器地址和模型名称。",
        )
    }
    pub fn download(self) -> &'static str {
        self.t("내려받기", "Download", "ダウンロード", "下载")
    }
    pub fn engines(self) -> &'static str {
        self.t("엔진", "Engines", "エンジン", "引擎")
    }
    pub fn speech_filter(self) -> &'static str {
        self.t(
            "배경음 줄이기",
            "Reduce background audio",
            "背景音を抑える",
            "抑制背景音",
        )
    }
    pub fn original_audio(self) -> &'static str {
        self.t(
            "원음 (기본)",
            "Original audio (default)",
            "原音（標準）",
            "原声（默认）",
        )
    }
    pub fn out(self) -> &'static str {
        self.t(
            "내 말 번역",
            "Translate my voice",
            "自分の声を翻訳",
            "翻译我的语音",
        )
    }
    pub fn incoming(self) -> &'static str {
        self.t(
            "상대방 자막",
            "Caption other speakers",
            "相手の字幕",
            "对方字幕",
        )
    }
    pub fn key_needed(self) -> &'static str {
        self.t(
            "선택한 엔진의 API 키를 입력하세요.",
            "Enter an API key for the selected engine.",
            "選択したエンジンの API キーを入力してください。",
            "请输入所选引擎的 API 密钥。",
        )
    }
    /// Shown when Soniox refuses a key: the wrong region gets the same answer as a wrong key.
    pub fn soniox_region_check(self) -> &'static str {
        self.t(
            "키가 맞다면 Soniox 지역이 키를 발급한 프로젝트와 같은지 확인하세요.",
            "If the key is right, check that the Soniox region matches the project that issued it.",
            "キーが正しい場合は、Soniox のリージョンがキーを発行したプロジェクトと同じか確認してください。",
            "如果密钥无误，请确认 Soniox 区域与签发密钥的项目一致。",
        )
    }
    pub fn start(self) -> &'static str {
        self.t("통역 시작", "Start translation", "通訳を開始", "开始翻译")
    }
    pub fn input(self) -> &'static str {
        self.t("내 마이크", "My microphone", "自分のマイク", "我的麦克风")
    }
    pub fn output(self) -> &'static str {
        self.t(
            "번역 음성 출력",
            "Translated voice output",
            "翻訳音声の出力先",
            "翻译语音输出",
        )
    }
    pub fn auto_mic(self) -> &'static str {
        self.t(
            "자동 마이크 선택",
            "Automatic microphone",
            "マイクを自動選択",
            "自动选择麦克风",
        )
    }
    pub fn default_device(self) -> &'static str {
        self.t(
            "시스템 기본 장치",
            "System default",
            "システム既定",
            "系统默认",
        )
    }
}
/// Names for places where the engine on this PC stands beside the online ones.
pub fn engine_label(p: &str, l: Lang) -> &'static str {
    match p {
        "local" => l.t("내 PC", "This PC", "この PC", "本机"),
        "gemini" => "Gemini",
        "qwen" => "Qwen",
        "openai" => "GPT",
        _ => "Soniox",
    }
}
pub fn engine_name(p: &str) -> &'static str {
    match p {
        "soniox" => "Soniox",
        "gemini" => "Gemini Live Translate",
        "openai" => "GPT Realtime (OpenAI)",
        "local" => "Local",
        _ => "Qwen LiveTranslate",
    }
}
/// `s`, or `empty` when `s` has nothing in it.
pub fn or<'a>(s: &'a str, empty: &'a str) -> &'a str {
    if s.is_empty() { empty } else { s }
}
pub fn lang_name(s: &str) -> &str {
    match s {
        "ko" => "한국어",
        "en" => "English",
        "ja" => "日本語",
        "zh-Hans" => "简体中文",
        "zh-Hant" => "繁體中文",
        "zh" => "中文",
        "es" => "Español",
        "fr" => "Français",
        "de" => "Deutsch",
        "ru" => "Русский",
        "pt-BR" => "Português (BR)",
        "it" => "Italiano",
        "yue" => "粵語",
        _ => LANGUAGES.iter().find(|v| v.0 == s).map_or(s, |v| v.1),
    }
}
include!("languages.rs");

use crate::labels::{Lang, or};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    env, fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const ENGINES: [&str; 1] = ["voicekit"];
#[derive(Clone)]
pub struct Config {
    pub data: Value,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            data: serde_yaml_ng::from_str(include_str!("../config.example.yaml"))
                .expect("bundled defaults"),
        }
    }
}
fn merge(base: &mut Value, patch: Value) {
    if let (Some(a), Value::Object(b)) = (base.as_object_mut(), &patch) {
        for (key, value) in b {
            merge(a.entry(key).or_insert(Value::Null), value.clone());
        }
    } else {
        *base = patch;
    }
}
impl Config {
    pub fn voice_volume(&self) -> i32 {
        (self.n("/outbound/tts_gain", 1.).clamp(0., 2.) * 100.).round() as i32
    }
    pub fn nemotron_path(inbound: bool) -> &'static str {
        if inbound {
            "/inbound/nemotron_reuse"
        } else {
            "/outbound/nemotron_reuse"
        }
    }
    pub fn speech_filter_path(inbound: bool) -> &'static str {
        if inbound {
            "/inbound/speech_filter"
        } else {
            "/outbound/speech_filter"
        }
    }
    pub fn target_path(inbound: bool) -> &'static str {
        if inbound {
            "/inbound/target_language"
        } else {
            "/outbound/target_language"
        }
    }
    pub fn switch_path(inbound: bool) -> &'static str {
        if inbound {
            "/dashboard/subtitles_on"
        } else {
            "/dashboard/translation_on"
        }
    }
    /// The interface language: the saved one, or else the system's.
    pub fn lang(&self, locale: &str) -> Lang {
        Lang::new(or(self.s("/ui/lang"), locale))
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut cfg = Self::default();
        let contents = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(cfg),
            Err(e) => return Err(e.into()),
        };
        let saved: Value = serde_yaml_ng::from_str(&contents).map_err(|e| {
            let line = e.location().map(|l| l.line()).unwrap_or(1);
            anyhow::anyhow!("Invalid YAML (line {line})")
        })?;
        if !saved.is_object() {
            bail!("Expected a YAML mapping");
        }
        let version = saved["config_version"].as_u64().unwrap_or(0);
        for key in cfg.data.as_object().unwrap().keys() {
            if cfg.data[key].is_object() && saved.get(key).is_some_and(|v| !v.is_object()) {
                bail!("Invalid settings section: {key}");
            }
        }
        merge(&mut cfg.data, saved.clone());
        let mode = cfg.s("/app/mode").to_owned();
        if mode == "vrc_text" {
            cfg.data["app"]["mode"] = "vrchat".into();
            cfg.data["outbound"]["text_only"] = true.into();
        } else if mode != "vrchat" {
            let merged = cfg.clone();
            cfg.profile(&mode);
            merge(&mut cfg.data, saved);
            if !cfg.data["app"]["profiles"][&mode].is_object() {
                cfg = merged;
            }
        }
        // Version 2 switches to the free phrase-based API chain and removes old credentials.
        if version < 2 {
            if !ENGINES.contains(&cfg.s("/provider")) {
                cfg.data["provider"] = "voicekit".into();
            }
            if !cfg.s("/inbound/provider").is_empty()
                && !ENGINES.contains(&cfg.s("/inbound/provider"))
            {
                cfg.data["inbound"]["provider"] = "".into();
            }
        }
        if version < 2 {
            // Previous streaming defaults retained up to 2.5 seconds after speech.
            // Phrase-based uploads need a shorter tail; preserve explicit user tuning.
            if (cfg.n("/audio/voice_hangover_sec", 2.5) - 2.5).abs() < f64::EPSILON {
                cfg.data["audio"]["voice_hangover_sec"] = 0.8.into();
            }
            // Remove legacy credentials and provider-specific model settings after migration.
            if let Some(root) = cfg.data.as_object_mut() {
                for key in ["api_key", "model", "qwen", "openai", "soniox"] {
                    root.remove(key);
                }
            }
        }
        cfg.data["config_version"] = 2.into();
        if let Some(lines) = cfg.data["outbound"]["glossary"].as_array() {
            let terms = lines
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            cfg.data["outbound"]["glossary"] = terms.into();
        }
        Ok(cfg)
    }
    pub fn path() -> PathBuf {
        if let Some(path) = env::var_os("VRCLT_CONFIG").filter(|s| !s.is_empty()) {
            return path.into();
        }
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
            .join("vrclt/config.yaml")
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(serde_yaml_ng::to_string(&self.data)?.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)
            .context("Could not replace configuration")?;
        Ok(())
    }
    pub fn profile(&mut self, mode: &str) {
        let p = self.data["app"]["profiles"][mode].clone();
        if !p.is_object() {
            return;
        }
        self.data["app"]["mode"] = mode.into();
        for (key, section, dest) in [
            ("process", "inbound", "process"),
            ("ui_mode", "ui", "mode"),
            ("voice_output", "outbound", "voice_output"),
            ("chatbox", "outbound", "chatbox"),
            (
                "passthrough_while_translating",
                "outbound",
                "passthrough_while_translating",
            ),
            ("osc_control", "control", "enabled"),
            ("vr_overlay", "overlay", "enabled"),
            ("wrist_ui", "wrist_ui", "enabled"),
        ] {
            if let Some(v) = p.get(key).filter(|v| v.as_str() != Some("")) {
                self.data[section][dest] = v.clone();
            }
        }
        if mode != "vrchat" {
            self.data["outbound"]["text_only"] = false.into();
        }
    }
    pub fn s(&self, path: &str) -> &str {
        self.data
            .pointer(path)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
    }
    pub fn b(&self, path: &str) -> bool {
        self.data
            .pointer(path)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
    pub fn n(&self, path: &str, default: f64) -> f64 {
        self.data
            .pointer(path)
            .and_then(|v| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()))
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }
    pub fn translation_active(&self, inbound: bool) -> bool {
        if inbound {
            self.b("/inbound/enabled") && self.b("/dashboard/subtitles_on")
        } else {
            self.b("/outbound/enabled") && self.b("/dashboard/translation_on")
        }
    }
    pub fn engine(&self, _inbound: bool) -> &str {
        // Only the modular Voice Kit pipeline is currently exposed in the UI.
        "voicekit"
    }
    /// The free phrase-based pipeline does not assign persistent speaker identities.
    pub fn speaker_ids(&self, _engine: &str) -> bool {
        false
    }
    pub fn voicekit_tts_supports(language: &str) -> bool {
        matches!(
            language
                .trim()
                .to_ascii_lowercase()
                .split(['-', '_'])
                .next()
                .unwrap_or(""),
            "ru" | "en" | "zh" | "ja" | "ko" | "de" | "es" | "fr" | "it"
        )
    }
    pub fn nvidia_magpie_locale(language: &str) -> Option<&'static str> {
        match language.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" => Some("en-US"),
            "es" | "es-us" => Some("es-US"),
            "fr" | "fr-fr" => Some("fr-FR"),
            "de" | "de-de" => Some("de-DE"),
            "zh" | "zh-hans" | "zh-cn" => Some("zh-CN"),
            "vi" | "vi-vn" => Some("vi-VN"),
            "it" | "it-it" => Some("it-IT"),
            "hi" | "hi-in" => Some("hi-IN"),
            "ja" | "ja-jp" => Some("ja-JP"),
            "ko" | "ko-kr" => Some("ko-KR"),
            "ar" | "ar-ar" => Some("ar-AR"),
            "pt" | "pt-br" => Some("pt-BR"),
            _ => None,
        }
    }
    pub fn needs_nvidia_tts(&self, inbound: bool) -> bool {
        match self.s("/tts/provider") {
            "voicekit" => false,
            "nvidia_magpie" => true,
            _ => {
                let target = self.s(Self::target_path(inbound));
                !Self::voicekit_tts_supports(target)
                    && Self::nvidia_magpie_locale(target).is_some()
            }
        }
    }
    pub fn key_path(p: &str) -> String {
        format!("/{p}/api_key")
    }
    pub fn key(&self, p: &str) -> String {
        let saved = self.s(&Self::key_path(p));
        if !saved.is_empty() {
            return saved.into();
        }
        let variable = match p {
            "voicekit" => "VOICEKIT_API_KEY",
            "nvidia" => "NVIDIA_API_KEY",
            _ => return String::new(),
        };
        env::var(variable).unwrap_or_default().trim().into()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_engines_and_preserves_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.yml");
        fs::write(
            &path,
            "app:\n  mode: discord\nprovider: soniox\ninbound:\n  provider: openai\noutbound:\n  glossary: ['VR=VR', '駅=Station']\nfuture:\n  values: [1, 2]\n",
        )
        .unwrap();

        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.s("/app/mode"), "discord");
        assert_eq!(cfg.s("/provider"), "voicekit");
        assert_eq!(cfg.s("/inbound/provider"), "");
        assert_eq!(cfg.engine(false), "voicekit");
        assert_eq!(cfg.engine(true), "voicekit");
        assert_eq!(cfg.s("/outbound/glossary"), "VR=VR\n駅=Station");

        cfg.save(&path).unwrap();
        let saved = Config::load(&path).unwrap();
        assert_eq!(saved.data["future"]["values"][1], 2);
        assert_eq!(saved.data["config_version"].as_u64(), Some(2));
    }

    #[test]
    fn routes_tts_by_supported_language() {
        assert!(Config::voicekit_tts_supports("ru"));
        assert!(Config::voicekit_tts_supports("ja-JP"));
        assert!(!Config::voicekit_tts_supports("vi"));
        assert_eq!(Config::nvidia_magpie_locale("vi"), Some("vi-VN"));
        assert_eq!(Config::nvidia_magpie_locale("pt-BR"), Some("pt-BR"));
        assert_eq!(Config::nvidia_magpie_locale("ru"), None);

        let mut cfg = Config::default();
        cfg.data["tts"]["provider"] = "auto".into();
        cfg.data["outbound"]["target_language"] = "ru".into();
        assert!(!cfg.needs_nvidia_tts(false));
        cfg.data["outbound"]["target_language"] = "vi".into();
        assert!(cfg.needs_nvidia_tts(false));
        cfg.data["tts"]["provider"] = "voicekit".into();
        assert!(!cfg.needs_nvidia_tts(false));
        cfg.data["tts"]["provider"] = "nvidia_magpie".into();
        assert!(cfg.needs_nvidia_tts(false));
    }

    #[test]
    fn keeps_voicekit_settings_and_translator_selection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.yml");
        fs::write(
            &path,
            "config_version: 2\nprovider: voicekit\ntranslation:\n  provider: mymemory\nvoicekit:\n  api_key: test-key\n  voice: preset_anna\n",
        )
        .unwrap();
        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.engine(false), "voicekit");
        assert_eq!(cfg.s("/translation/provider"), "mymemory");
        assert_eq!(cfg.key("voicekit"), "test-key");
        assert_eq!(cfg.s("/voicekit/voice"), "preset_anna");
    }
}

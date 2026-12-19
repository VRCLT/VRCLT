use crate::labels::{Lang, or};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    env, fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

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
    /// Russian is the default interface language; English is the only alternative.
    pub fn lang(&self, _locale: &str) -> Lang {
        Lang::new(or(self.s("/ui/lang"), "ru"))
    }
    pub fn source_path(inbound: bool) -> &'static str {
        if inbound { "/inbound/source_language" } else { "/outbound/source_language" }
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
            bail!("Ожидался объект настроек YAML");
        }
        let version = saved["config_version"].as_u64().unwrap_or(0);
        for key in cfg.data.as_object().unwrap().keys() {
            if cfg.data[key].is_object() && saved.get(key).is_some_and(|v| !v.is_object()) {
                bail!("Неверный раздел настроек: {key}");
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
        // Version 4 removes obsolete engines and introduces separate STT,
        // translation and TTS selectors. Older Voice Kit/MyMemory preferences survive.
        if version < 4 {
            if cfg.s("/translation/provider").starts_with("nvidia") {
                cfg.data["translation"]["provider"] = "google".into();
            }
            if !["google", "mymemory", "argos"]
                .contains(&cfg.s("/translation/provider"))
            {
                cfg.data["translation"]["provider"] = "google".into();
            }
            if !["voicekit", "vosk"].contains(&cfg.s("/stt/provider")) {
                cfg.data["stt"]["provider"] = "voicekit".into();
            }
            cfg.data["tts"]["provider"] = "rhvoice".into();
            if cfg.s("/ui/lang") != "en" {
                cfg.data["ui"]["lang"] = "ru".into();
            }
            let local_stt = cfg.s("/stt/provider") == "vosk";
            // The user's microphone input is always Russian. Player audio uses
            // automatic detection online and English as the local Vosk fallback.
            let outbound_source = "ru".to_owned();
            let inbound_source = if local_stt { "en".to_owned() } else { "auto".to_owned() };
            let outbound_target = if cfg.s("/outbound/target_language").is_empty() {
                "en".to_owned()
            } else { cfg.s("/outbound/target_language").to_owned() };
            let inbound_target = if cfg.s("/inbound/target_language").is_empty() {
                "ru".to_owned()
            } else { cfg.s("/inbound/target_language").to_owned() };
            cfg.data["outbound"]["source_language"] = outbound_source.into();
            cfg.data["inbound"]["source_language"] = inbound_source.into();
            cfg.data["outbound"]["target_language"] = outbound_target.into();
            cfg.data["inbound"]["target_language"] = inbound_target.into();

            if let Some(root) = cfg.data.as_object_mut() {
                for key in ["provider", "nvidia", "api_key", "qwen", "openai", "soniox", "model"] {
                    root.remove(key);
                }
            }
            if let Some(inbound) = cfg.data["inbound"].as_object_mut() {
                inbound.remove("provider");
            }
            for section in ["outbound", "inbound"] {
                if let Some(settings) = cfg.data[section].as_object_mut() {
                    settings.remove("nemotron_reuse");
                }
            }
            if let Some(translation) = cfg.data["translation"].as_object_mut() {
                translation.remove("mymemory_email");
            }
        }
        // Enforce the fixed language direction even for already migrated v4 configs.
        cfg.data["outbound"]["source_language"] = "ru".into();
        cfg.data["inbound"]["target_language"] = "ru".into();
        if cfg.s("/stt/provider") == "vosk" || cfg.s("/translation/provider") == "argos" {
            cfg.data["inbound"]["source_language"] = "en".into();
        } else {
            cfg.data["inbound"]["source_language"] = "auto".into();
        }
        // v5 removes VB-CABLE as the default output route. Clear legacy CABLE Input
        // so users can choose their Voicemeeter endpoint or the Windows default.
        if version < 5 && cfg.s("/outbound/tts_device").to_ascii_lowercase().starts_with("cable input") {
            cfg.data["outbound"]["tts_device"] = "".into();
        }
        // Version 7 drops SimplyTranslate AI and Reverso because their
        // anonymous endpoints reject third-party clients. Google Translate
        // is the new migration target for those stored selections.
        if version < 6
            && matches!(cfg.s("/translation/provider"), "gigachat" | "gigachat_fallback")
        {
            cfg.data["translation"]["provider"] = "google".into();
        }
        if matches!(cfg.s("/translation/provider"), "simplytranslate" | "reverso")
            || !["google", "mymemory", "argos"].contains(&cfg.s("/translation/provider"))
        {
            cfg.data["translation"]["provider"] = "google".into();
        }
        if let Some(root) = cfg.data.as_object_mut() {
            root.remove("gigachat");
        }
        cfg.data["config_version"] = 7.into();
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
            .context("Не удалось сохранить файл настроек")?;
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
    pub fn engine(&self, _inbound: bool) -> &str { "voicekit" }
    pub fn rhvoice_tts_supports(language: &str) -> bool {
        let normalized = language.trim().to_ascii_lowercase().replace('_', "-");
        if normalized == "pt-pt" {
            return false;
        }
        matches!(
            normalized.split('-').next().unwrap_or(""),
            "ru" | "en" | "pt" | "uk" | "pl" | "ka" | "tt" | "ky" | "eo" | "mk" | "sq"
        )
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
        assert!(cfg.data.get("provider").is_none());
        assert_eq!(cfg.s("/inbound/provider"), "");
        assert_eq!(cfg.engine(false), "voicekit");
        assert_eq!(cfg.engine(true), "voicekit");
        assert_eq!(cfg.s("/outbound/glossary"), "VR=VR\n駅=Station");

        cfg.save(&path).unwrap();
        let saved = Config::load(&path).unwrap();
        assert_eq!(saved.data["future"]["values"][1], 2);
        assert_eq!(saved.data["config_version"].as_u64(), Some(7));
    }

    #[test]
    fn migrates_removed_providers_to_google_and_removes_legacy_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.yml");
        fs::write(
            &path,
            "config_version: 5\ntranslation:\n  provider: gigachat_fallback\ngigachat:\n  api_key: obsolete-secret\n",
        )
        .unwrap();

        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.s("/translation/provider"), "google");
        assert!(cfg.data.get("gigachat").is_none());
        assert!(cfg.key("gigachat").is_empty());
        assert_eq!(cfg.data["config_version"].as_u64(), Some(7));
    }

    #[test]
    fn migrates_simplytranslate_and_reverso_configs_to_google() {
        for removed_provider in ["simplytranslate", "reverso"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.yml");
            fs::write(
                &path,
                format!("config_version: 6\ntranslation:\n  provider: {removed_provider}\n"),
            )
            .unwrap();

            let cfg = Config::load(&path).unwrap();
            assert_eq!(cfg.s("/translation/provider"), "google");
            assert_eq!(cfg.data["config_version"].as_u64(), Some(7));
        }
    }

    #[test]
    fn keeps_cloud_and_offline_provider_choices() {
        let mut cfg = Config::default();
        assert_eq!(cfg.lang("en-US"), Lang::Ru);
        assert!(Config::voicekit_tts_supports("ru"));
        assert!(!Config::voicekit_tts_supports("vi"));
        assert_eq!(cfg.engine(false), "voicekit");
        cfg.data["stt"]["provider"] = "vosk".into();
        cfg.data["translation"]["provider"] = "argos".into();
        cfg.data["tts"]["provider"] = "rhvoice".into();
        assert_eq!(cfg.s("/stt/provider"), "vosk");
        assert_eq!(cfg.s("/translation/provider"), "argos");
        assert_eq!(cfg.s("/tts/provider"), "rhvoice");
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

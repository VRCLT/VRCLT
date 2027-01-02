use crate::labels::{Lang, or};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    env, fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const ENGINES: [&str; 5] = ["gemini", "qwen", "openai", "soniox", "local"];
/// Selectable Gemini translation models, newest (the default) first.
pub const GEMINI_MODELS: [(&str, &str); 2] = [
    ("gemini-4-live-translate", "4 Live Translate"),
    ("gemini-3.5-live-translate-preview", "3.5 Live Translate"),
];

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
        let current = cfg.data["config_version"].clone();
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
        if cfg.s("/soniox/model") == "stt-rt-v5" {
            cfg.data["soniox"]["model"] = "stt-rt-v6".into();
        }
        // Settings saved before 2.2 always carry the old default model, so move them
        // to the current one once. Choosing the older model afterwards is kept.
        if version < 1 && cfg.s("/model") == GEMINI_MODELS[1].0 {
            cfg.data["model"] = GEMINI_MODELS[0].0.into();
        }
        cfg.data["config_version"] = current;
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
    pub fn engine(&self, inbound: bool) -> &str {
        let p = self.s("/inbound/provider");
        if inbound && ENGINES.contains(&p) {
            return p;
        }
        let p = self.s("/provider");
        if ENGINES.contains(&p) { p } else { "gemini" }
    }
    /// Whether a direction runs on this PC, without an API key.
    pub fn is_local(&self, inbound: bool) -> bool {
        self.engine(inbound) == "local"
    }
    /// Whether an engine can start: its key is entered, or its models are here.
    pub fn engine_ready(&self, p: &str) -> bool {
        if p == "local" {
            crate::local::missing(self, true).is_none()
        } else {
            !self.key(p).is_empty()
        }
    }
    pub fn supports_target(&self, inbound: bool, code: &str) -> bool {
        match self.engine(inbound) {
            "local" => crate::local::supports_target(self.translator(), code),
            p => crate::provider::supports_target(p, code),
        }
    }
    /// Gives one direction another engine; the other direction keeps the one it has.
    pub fn set_engine(&mut self, inbound: bool, p: &str) {
        let incoming = if inbound { p } else { self.engine(true) }.to_owned();
        if !inbound {
            self.data["provider"] = p.into();
        }
        self.data["inbound"]["provider"] = incoming.into();
    }
    /// My words go out as text only: chosen, or because this PC has no
    /// voice in that language for the local engine.
    pub fn text_only(&self) -> bool {
        self.b("/outbound/text_only") || self.lacks_voice()
    }
    /// The local engine translates my words into a language no voice here speaks.
    pub fn lacks_voice(&self) -> bool {
        let target = self.s(Self::target_path(false));
        self.is_local(false)
            && crate::local::voice::voice_for(target).is_none()
            && !crate::local::speaker::speaks(self, target)
    }
    /// Where the local models are kept.
    pub fn models_dir(&self) -> PathBuf {
        match self.s("/local/folder") {
            "" => PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
                .join("vrclt/models"),
            folder => folder.into(),
        }
    }
    /// The model that translates text on this PC, `custom` for the user's own server,
    /// or one that is online.
    pub fn translator(&self) -> &str {
        let id = self.s("/local/translator");
        if id == crate::local::CUSTOM
            || crate::local::online(id).is_some()
            || crate::local::translators().any(|m| m.id == id)
        {
            id
        } else {
            "hy-mt3-1.8b"
        }
    }
    /// The key of the online translators, or else the one entered for OpenAI.
    pub fn online_key(&self) -> String {
        match self.s("/local/luna_key") {
            "" => self.key("openai"),
            key => key.into(),
        }
    }
    /// The model that speaks translations on this PC, or `windows` for its installed voices.
    pub fn local_voice(&self) -> &str {
        match self.s("/local/voice") {
            id @ ("qwen3-tts-0.6b" | "qwen3-tts-1.7b" | crate::local::clone::MINE) => id,
            _ => "windows",
        }
    }
    pub fn recognizer(&self) -> &str {
        match self.s("/local/speech") {
            id @ "qwen3-asr-1.7b" => id,
            _ => "qwen3-asr-0.6b",
        }
    }
    /// A Soniox host such as `stt-rt` in the region the key belongs to.
    pub fn soniox_host(&self, service: &str) -> String {
        match self.s("/soniox/region") {
            region @ ("eu" | "jp" | "in") => format!("{service}.{region}.soniox.com"),
            _ => format!("{service}.soniox.com"),
        }
    }
    /// The selected Gemini model as shown to the user; an unlisted id is shown as is.
    pub fn gemini_model(&self) -> &str {
        let model = self.s("/model");
        GEMINI_MODELS
            .iter()
            .find(|m| m.0 == model)
            .map_or(model, |m| m.1)
    }
    pub fn speaker_ids(&self, engine: &str) -> bool {
        match engine {
            "soniox" => true,
            "qwen" => self
                .s("/qwen/model")
                .to_ascii_lowercase()
                .split_once("qwen")
                .and_then(|(_, m)| m.split_once("-livetranslate"))
                .and_then(|(version, _)| version.split_once('.'))
                .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
                .is_some_and(|version| version >= (3, 8)),
            _ => false,
        }
    }
    pub fn key_path(p: &str) -> String {
        if p == "gemini" {
            "/api_key".into()
        } else {
            format!("/{p}/api_key")
        }
    }
    pub fn key(&self, p: &str) -> String {
        if p == "local" {
            return String::new();
        }
        let saved = self.s(&Self::key_path(p));
        if !saved.is_empty() {
            return saved.into();
        }
        env::var(match p {
            "openai" => "OPENAI_API_KEY",
            "soniox" => "SONIOX_API_KEY",
            "qwen" => "DASHSCOPE_API_KEY",
            _ => "GEMINI_API_KEY",
        })
        .unwrap_or_default()
        .trim()
        .into()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_direction_changes_engines_alone() {
        let mut cfg = Config::default();
        assert_eq!((cfg.engine(false), cfg.engine(true)), ("gemini", "gemini"));
        cfg.set_engine(false, "local");
        assert_eq!((cfg.engine(false), cfg.engine(true)), ("local", "gemini"));
        assert!(cfg.text_only() && !cfg.b("/outbound/text_only"));
        cfg.set_engine(true, "soniox");
        assert_eq!((cfg.engine(false), cfg.engine(true)), ("local", "soniox"));
    }
    #[test]
    fn migrates_and_preserves_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.yml");
        fs::write(
            &path,
            "app:\n  mode: discord\nsoniox:\n  model: stt-rt-v5\noutbound:\n  glossary: ['VR=브이알', ' 駅=역 ']\nfuture:\n  values: [1, 2]\n",
        )
        .unwrap();
        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.s("/inbound/process"), "Discord.exe");
        assert!(!cfg.b("/outbound/chatbox"));
        assert_eq!(cfg.s("/soniox/model"), "stt-rt-v6");
        assert_eq!(cfg.s("/outbound/glossary"), "VR=브이알\n駅=역");
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().data["future"]["values"][1], 2);
        // The model saved by earlier versions moves to the current one exactly once.
        fs::write(&path, "model: gemini-3.5-live-translate-preview\n").unwrap();
        let mut cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.s("/model"), "gemini-4-live-translate");
        assert_eq!(cfg.gemini_model(), "4 Live Translate");
        cfg.data["model"] = GEMINI_MODELS[1].0.into();
        cfg.save(&path).unwrap();
        assert_eq!(
            Config::load(&path).unwrap().gemini_model(),
            "3.5 Live Translate"
        );
        fs::write(&path, "model: models/custom\n").unwrap();
        assert_eq!(Config::load(&path).unwrap().gemini_model(), "models/custom");
        fs::write(&path, "[").unwrap();
        assert!(Config::load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[");
    }
}

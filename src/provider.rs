mod batch;

use crate::{
    config::Config,
    runtime::{Lane, Phase},
};
use std::sync::Arc;

/// The phrase-based pipeline delegates language handling to the configured translation service.
/// TTS language support is validated by Voice Kit at synthesis time.
pub fn supports_target(_provider: &str, _code: &str) -> bool {
    true
}

/// Returns true for authentication or access failures that are not fixed by reconnecting.
pub fn key_rejected(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    [
        "401",
        "403",
        "api key",
        "invalid key",
        "unauthorized",
        "unauthenticated",
        "forbidden",
        "quota_exceeded",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

pub async fn supervise(cfg: Config, lane: Arc<Lane>, speak: bool) {
    let needs_voicekit = cfg.s("/stt/provider") != "vosk"
        || (speak && cfg.s("/tts/provider") == "voicekit");
    if needs_voicekit && cfg.key("voicekit").is_empty() {
        *lane.issue.lock() = "Не заполнен ключ Voice Kit".into();
        lane.phase(Phase::Stopped);
        return;
    }
    if cfg.s("/translation/provider") == "gigachat" && cfg.key("gigachat").is_empty() {
        *lane.issue.lock() = "Не заполнен ключ GigaChat".into();
        lane.phase(Phase::Stopped);
        return;
    }
    batch::supervise(cfg, lane, speak).await;
}

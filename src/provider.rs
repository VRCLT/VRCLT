use crate::{
    config::Config,
    runtime::{CaptionEvent, Lane, Phase},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpStream,
    sync::mpsc,
    time::{MissedTickBehavior, interval, timeout},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
const GEMINI: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
fn message(v: Value) -> Message {
    Message::text(v.to_string())
}
fn lang<'a>(p: &str, code: &'a str) -> &'a str {
    if p == "gemini" {
        return code;
    }
    match (p, code) {
        ("qwen" | "soniox", "fil") => "tl",
        ("qwen", "no") => "nb",
        ("soniox", "nb") => "no",
        _ => code.split('-').next().unwrap_or(code),
    }
}
/// The languages Soniox recognises. It refuses a session that hints at any other.
const SONIOX_HEARS: &str = "af sq ar az eu be bn bs bg ca zh hr cs da nl en et fi fr gl de el gu he hi hu id it ja kn kk ko lv lt mk ms ml mr no fa pl pt pa ro ru sr sk sl es sw sv tl ta te th tr uk ur vi cy";
/// Languages the people in the room probably speak: the one I am translated into for
/// them, mine, and the usual ones around VRChat. Without any, unclear Japanese is
/// easily taken for Hindi or Greek. Others are still recognised.
fn likely_languages(c: &Config) -> Vec<&str> {
    let mut hints = Vec::new();
    for code in [target(c, "soniox", false), target(c, "soniox", true)]
        .into_iter()
        .chain(["ja", "ko", "en", "zh"])
    {
        let code = if code == "yue" { "zh" } else { code };
        if !hints.contains(&code) && SONIOX_HEARS.split(' ').any(|known| known == code) {
            hints.push(code);
        }
    }
    hints
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
pub fn supports_target(provider: &str, code: &str) -> bool {
    provider != "openai"
        || matches!(
            lang(provider, code),
            "en" | "es"
                | "pt"
                | "fr"
                | "ja"
                | "ru"
                | "zh"
                | "de"
                | "ko"
                | "hi"
                | "id"
                | "vi"
                | "it"
        )
}
fn target<'a>(c: &'a Config, p: &str, i: bool) -> &'a str {
    lang(
        p,
        c.s(if i {
            "/inbound/target_language"
        } else {
            "/outbound/target_language"
        }),
    )
}
fn endpoint(c: &Config, p: &str) -> Result<String> {
    match p {
        "openai" => Ok(format!(
            "wss://api.openai.com/v1/realtime/translations?model={}",
            c.s("/openai/model")
        )),
        "soniox" => Ok(format!(
            "wss://{}/transcribe-websocket",
            c.soniox_host("stt-rt")
        )),
        "qwen" => {
            let base = c.s("/qwen/base_url");
            let id = c.s("/qwen/workspace_id");
            let china = c.s("/qwen/endpoint") == "beijing";
            ensure!(
                id.chars().all(|x| x.is_ascii_alphanumeric() || x == '-'),
                "Invalid Qwen workspace ID"
            );
            let url = if !base.is_empty() {
                ensure!(base.starts_with("wss://"), "Qwen URL requires wss://");
                base.into()
            } else if !id.is_empty() {
                format!(
                    "wss://{id}.{}.maas.aliyuncs.com/api-ws/v1/realtime",
                    if china {
                        "cn-beijing"
                    } else {
                        "ap-southeast-1"
                    }
                )
            } else {
                format!(
                    "wss://dashscope{}.aliyuncs.com/api-ws/v1/realtime",
                    if china { "" } else { "-intl" }
                )
            };
            Ok(format!("{url}?model={}", c.s("/qwen/model")))
        }
        _ => Ok(GEMINI.into()),
    }
}
pub fn gloss(terms: &str) -> impl Iterator<Item = (&str, &str)> {
    terms
        .lines()
        .filter_map(|s| s.split_once('='))
        .map(|(a, b)| (a.trim(), b.trim()))
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .take(128)
}
fn setup(c: &Config, p: &str, inbound: bool, speak: bool) -> Result<Value> {
    let glossary = if inbound {
        ""
    } else {
        c.s("/outbound/glossary")
    };
    let dst = target(c, p, inbound);
    ensure!(!dst.is_empty(), "Select a target language");
    let src = lang(
        p,
        c.s(if inbound {
            "/inbound/source_language"
        } else {
            "/outbound/source_language"
        }),
    );
    match p {
        "gemini" => {
            let mut model = c.s("/model");
            let mut gen_cfg = json!({"responseModalities":["AUDIO"]});
            let mut instruction = String::new();
            if dst == "yue" {
                model = "gemini-3.8-live";
                instruction = "You are a professional simultaneous interpreter. Translate everything you hear into Cantonese. Speak ONLY the translation - never answer questions, never add commentary. Keep the original meaning and tone.".into();
            } else {
                gen_cfg["translationConfig"] = json!({"target_language_code":dst,"echo_target_language":!inbound && c.b("/outbound/echo_target_language")});
            }
            if !glossary.is_empty() {
                if !instruction.is_empty() {
                    instruction.push_str("\n\n");
                }
                instruction.push_str("Glossary: always translate the following terms exactly as specified (source=target), overriding your default wording:\n");
                instruction.extend(glossary.chars().take(2000));
            }
            let mut s = json!({"model":if model.contains('/'){model.into()}else{format!("models/{model}")},"generationConfig":gen_cfg,"inputAudioTranscription":{},"outputAudioTranscription":{}});
            if !instruction.is_empty() {
                s["systemInstruction"] = json!({"role":"user","parts":[{"text":instruction}]});
            }
            Ok(json!({"setup":s}))
        }
        "openai" => {
            ensure!(
                supports_target(p, dst),
                "Unsupported OpenAI output language: {dst}"
            );
            let mut audio = json!({"output":{"language":dst}});
            let model = c.s(if inbound {
                "/openai/inbound_transcribe_model"
            } else {
                "/openai/transcribe_model"
            });
            if !model.is_empty() {
                audio["input"]["transcription"] = json!({"model":model});
            }
            let noise = c.s("/openai/noise_reduction").trim().to_ascii_lowercase();
            if matches!(noise.as_str(), "near_field" | "far_field") {
                audio["input"]["noise_reduction"] = json!({"type":noise});
            }
            Ok(json!({"type":"session.update","session":{"audio":audio}}))
        }
        "soniox" => {
            let model = c.s("/soniox/model");
            let mut s = json!({"model":model,"audio_format":"pcm_s16le","sample_rate":16000,"num_channels":1,"enable_language_identification":true,"enable_speaker_diarization":true,"enable_endpoint_detection":true,"max_endpoint_delay_ms":3000,"translation":{"type":"one_way","target_language":dst}});
            if inbound {
                s["language_hints"] = likely_languages(c).into();
            }
            if model == "stt-rt-v6" {
                s["endpoint_sensitivity"] = json!(-0.3);
            }
            if c.b("/soniox/quick_endpoints") {
                // Soniox's suggested low-latency settings: sentences become final sooner
                // and long speech is split into more of them.
                s["endpoint_latency_adjustment_level"] = json!(2);
                s["endpoint_sensitivity"] = json!(0.3);
                s["max_endpoint_delay_ms"] = json!(1500);
            }
            let terms: Vec<_> = gloss(glossary)
                .map(|(a, b)| json!({"source":a,"target":b}))
                .collect();
            if !terms.is_empty() {
                s["context"] = json!({"translation_terms":terms});
            }
            Ok(s)
        }
        _ => {
            let old = c.s("/qwen/model").contains("3.5");
            let audio=speak&&"zh en ar de fr es pt id it ko ru th vi ja tr hi ms nl ur nb sv da he fi pl is cs tl fa".split_whitespace().any(|l|l==dst);
            let modalities = if audio {
                json!(["text", "audio"])
            } else {
                json!(["text"])
            };
            let mut s = json!({"translation":{"language":dst}});
            if old {
                s["modalities"] = modalities;
                s["input_audio_format"] = "pcm".into();
                s["input_audio_transcription"] = json!({"model":"qwen3-asr-flash-realtime"});
                if !src.is_empty() {
                    s["input_audio_transcription"]["language"] = src.into();
                }
                if audio {
                    s["output_audio_format"] = "pcm".into();
                }
            } else {
                s["output_modalities"] = modalities;
                s["audio"] = json!({"input":{"turn_detection":{"type":"speaker_detection"}}});
            }
            if audio {
                let clone = c.s("/qwen/voice_clone");
                let voice = c.s("/qwen/voice");
                if matches!(clone, "once" | "always") || !voice.is_empty() {
                    let on = matches!(clone, "once" | "always");
                    s["voice"] = if on { "default" } else { voice }.into();
                    s["enable_voice_clone"] = true.into();
                    s["voice_clone_options"] = json!({"frequency":if on{clone}else{"never"}});
                }
            }
            let phrases: serde_json::Map<_, _> = gloss(glossary)
                .map(|(a, b)| (a.into(), Value::from(b)))
                .collect();
            if !phrases.is_empty() {
                s["translation"]["corpus"] = json!({"phrases":phrases});
            }
            Ok(json!({"type":"session.update","session":s}))
        }
    }
}
async fn connect(url: &str, p: &str, key: &str) -> Result<Socket> {
    let mut r = url.into_client_request()?;
    if p == "gemini" {
        r.headers_mut().insert(
            "x-goog-api-key",
            key.parse().context("Invalid API key characters")?,
        );
    } else {
        r.headers_mut().insert(
            "Authorization",
            format!("Bearer {key}")
                .parse()
                .context("Invalid API key characters")?,
        );
    }
    Ok(timeout(Duration::from_secs(10), connect_async(r)).await??.0)
}
fn audio_packet(p: &str, pcm: Vec<u8>) -> Message {
    if p == "soniox" {
        return Message::binary(pcm);
    }
    let data = STANDARD.encode(pcm);
    message(if p == "gemini" {
        json!({"realtime_input":{"audio":{"data":data,"mimeType":"audio/pcm;rate=16000"}}})
    } else {
        json!({"type":if p=="openai"{"session.input_audio_buffer.append"}else{"input_audio_buffer.append"},"audio":data})
    })
}
fn event(msg: Message) -> Result<Option<Value>> {
    match msg {
        Message::Text(s) => Ok(Some(serde_json::from_str(&s)?)),
        Message::Binary(b) => Ok(Some(serde_json::from_slice(&b)?)),
        Message::Close(Some(c)) => bail!("{} {}", c.code, c.reason),
        Message::Close(None) => bail!("Connection closed"),
        _ => Ok(None),
    }
}
fn check_event(v: &Value) -> Result<()> {
    let code = &v["error_code"];
    if v["type"] == "error"
        || (!code.is_null() && code != 0 && code != "0")
        || v["error"].is_object()
    {
        let detail = v["error"]["message"]
            .as_str()
            .or(v["error_message"].as_str())
            .or(v["error"]["code"].as_str())
            .unwrap_or("Service rejected the request");
        bail!("{}", detail.chars().take(240).collect::<String>());
    }
    Ok(())
}
/// Whether the service refused the key, so that connecting again cannot help.
/// Soniox answers this way to a key from another region's project too.
pub fn key_rejected(detail: &str) -> bool {
    let lower = detail.to_lowercase();
    [
        "401",
        "403",
        "api key not valid",
        "invalid api key",
        "incorrect api key",
        "unauthenticated",
        "invalidapikey",
    ]
    .iter()
    .any(|s| lower.contains(s))
}
pub async fn supervise(cfg: Config, lane: Arc<Lane>, speak: bool) {
    if cfg.is_local(lane.inbound) {
        return crate::local::supervise(cfg, lane, speak).await;
    }
    let p = cfg.engine(lane.inbound);
    let key = cfg.key(p);
    let mut backoff = 1;
    let mut sent_voice = None;
    let (url, frame) =
        match endpoint(&cfg, p).and_then(|url| Ok((url, setup(&cfg, p, lane.inbound, speak)?))) {
            Ok(v) => v,
            Err(e) => {
                *lane.issue.lock() = e.to_string();
                lane.phase(Phase::Stopped);
                return;
            }
        };
    loop {
        lane.phase(Phase::Listening);
        while !lane
            .last_voice
            .lock()
            .is_some_and(|v| Some(v) > sent_voice && v.elapsed() < Duration::from_secs(2))
        {
            lane.wake.notified().await;
        }
        lane.phase(Phase::Connecting);
        lane.input.keep_latest(lane.rate * 2);
        let session = async {
            let mut ws = connect(&url, p, &key).await?;
            ws.send(message(frame.clone())).await?;
            if p != "soniox" {
                timeout(Duration::from_secs(10), async {
                    while let Some(msg) = ws.next().await {
                        if let Some(v) = event(msg?)? {
                            check_event(&v)?;
                            if v.get("setupComplete").is_some()
                                || matches!(text(&v, "type"), "session.updated" | "session.created")
                            {
                                return Ok(());
                            }
                        }
                    }
                    bail!("Disconnected during setup")
                })
                .await??;
            }
            lane.issue.lock().clear();
            lane.phase(Phase::Live);
            let (tx, rx) = mpsc::channel(128);
            let run = stream(&cfg, p, &lane, speak, &mut ws, tx, &mut sent_voice);
            if speak && p == "soniox" {
                let tts = format!("wss://{}/tts-websocket", cfg.soniox_host("tts-rt"));
                let speech_output = speech(&cfg, &lane, &key, rx, &tts);
                tokio::pin!(speech_output);
                tokio::select! {
                    result = run => {
                        result?;
                        timeout(Duration::from_secs(8),speech_output).await??;
                        Ok(())
                    }
                    result = &mut speech_output => result
                }
            } else {
                run.await
            }
        }
        .await;
        lane.finish();
        match session {
            Ok(()) => {
                backoff = 1;
            }
            Err(e) => {
                let detail = if key.is_empty() {
                    e.to_string()
                } else {
                    e.to_string().replace(&key, "[redacted]")
                };
                *lane.issue.lock() = detail.chars().take(250).collect();
                lane.note(format!("engine stopped: {}", lane.issue.lock()));
                if key_rejected(&detail) {
                    lane.phase(Phase::Stopped);
                    return;
                }
                lane.phase(Phase::Retry);
                tokio::time::sleep(Duration::from_secs(backoff)).await;
                backoff = (backoff * 2).min(30);
            }
        }
    }
}
// Soniox timestamps refer to the PCM actually sent, including our endpoint
// padding. Wall clock time also includes handshake delays and idle keepalives.
#[derive(Default)]
struct SentAudio {
    samples: u64,
    audible: VecDeque<(u64, u64)>,
}
impl SentAudio {
    fn record(&mut self, pcm: &[u8]) {
        for frame in pcm.chunks(512) {
            let start = self.samples / 16; // 16 kHz mono, milliseconds
            self.samples += (frame.len() / 2) as u64;
            let end = self.samples.div_ceil(16);
            let count = frame.len() / 2;
            let energy: i64 = frame
                .chunks_exact(2)
                .map(|b| {
                    let v = i64::from(i16::from_le_bytes([b[0], b[1]]));
                    v * v
                })
                .sum();
            // Only reject near-digital silence here. Voice detection runs on capture.
            if count == 0 || energy < 16 * 16 * count as i64 {
                continue;
            }
            if let Some(last) = self.audible.back_mut()
                && start <= last.1 + 80
            {
                last.1 = end;
            } else {
                self.audible.push_back((start, end));
                if self.audible.len() > 512 {
                    self.audible.pop_front();
                }
            }
        }
    }
    fn overlaps(&self, start: u64, end: u64) -> bool {
        self.audible
            .iter()
            .rev()
            .any(|&(a, b)| a <= end.saturating_add(80) && start <= b.saturating_add(80))
    }
}
/// Notices a recogniser that writes one word over and over ("うん。うん。うん。") whatever
/// is being said. It stays like that until its session ends.
#[derive(Default)]
struct Loop {
    /// Characters recognised so far.
    heard: usize,
    word: String,
    words: VecDeque<String>,
}
impl Loop {
    const SEEN: usize = 14;
    const SAME: usize = 12;
    fn hear(&mut self, text: &str) {
        for c in text.chars() {
            self.heard += 1;
            if !crate::captions::ends_word(c) {
                self.word.push(c);
                continue;
            }
            let word = std::mem::take(&mut self.word);
            let word = word.trim();
            if !word.is_empty() {
                self.words.push_back(word.to_lowercase());
                if self.words.len() > Self::SEEN {
                    self.words.pop_front();
                }
            }
        }
    }
    fn stuck(&self) -> bool {
        self.words.back().is_some_and(|last| {
            self.words.iter().filter(|word| *word == last).count() >= Self::SAME
        })
    }
}
#[derive(Default)]
struct Turn {
    heard: Loop,
    // Qwen interleaves source and translated items. Retain bounded per-item state.
    items: VecDeque<(String, String)>,
    speakers: VecDeque<(String, String)>,
    source_of: VecDeque<(String, String)>,
    speaker_ids: bool,
    pending: Vec<(String, String)>,
    recent_batches: VecDeque<u64>,
    recent_source: VecDeque<u64>,
    audio: Option<SentAudio>,
    last_seq: u64,
    tts_open: bool,
}
fn remember(v: &mut VecDeque<(String, String)>, id: &str, s: String) {
    if let Some(e) = v.iter_mut().find(|e| e.0 == id) {
        e.1 = s;
    } else {
        v.push_back((id.into(), s));
        if v.len() > 64 {
            v.pop_front();
        }
    }
}
fn lookup<'a>(v: &'a VecDeque<(String, String)>, id: &str) -> &'a str {
    v.iter()
        .find(|e| e.0 == id)
        .map(|e| e.1.as_str())
        .unwrap_or("")
}
impl Turn {
    fn update(
        &mut self,
        p: &str,
        v: &Value,
        l: &Lane,
        speak: bool,
        tts: &mpsc::Sender<Option<String>>,
    ) -> Result<bool> {
        check_event(v)?;
        if p == "gemini" {
            let sc = &v["serverContent"];
            l.fragment(true, text(&sc["inputTranscription"], "text"), "");
            l.fragment(false, text(&sc["outputTranscription"], "text"), "");
            if speak {
                for part in sc["modelTurn"]["parts"].as_array().into_iter().flatten() {
                    self.audio(l, text(&part["inlineData"], "data"))?;
                }
            }
            if sc["interrupted"] == true {
                l.interrupt();
            }
            if sc["turnComplete"] == true {
                l.finish();
            }
            return Ok(v.get("goAway").is_some());
        }
        if p == "soniox" {
            if let Some(seq) = v["seq"].as_u64() {
                if seq <= self.last_seq {
                    return Ok(false);
                }
                self.last_seq = seq;
            }
            let mut replayed_finals = false;
            if let Some(tokens) = v["tokens"].as_array()
                && tokens.iter().any(|t| {
                    t["is_final"] == true && t["start_ms"].is_number() && t["end_ms"].is_number()
                })
            {
                use std::hash::{Hash, Hasher};
                // Only recognize a replay when its finalized tokens include an audio position.
                let mut hash = std::hash::DefaultHasher::new();
                for t in tokens.iter().filter(|t| t["is_final"] == true) {
                    for key in [
                        "start_ms",
                        "end_ms",
                        "text",
                        "speaker",
                        "language",
                        "source_language",
                        "translation_status",
                    ] {
                        t[key].hash(&mut hash);
                    }
                }
                let id = hash.finish();
                if self.recent_batches.contains(&id) {
                    replayed_finals = true;
                } else {
                    self.recent_batches.push_back(id);
                    if self.recent_batches.len() > 64 {
                        self.recent_batches.pop_front();
                    }
                }
            }
            let mut confirmed = Vec::new();
            let mut drafts = Vec::new();
            let mut draft_sources = Vec::new();
            for t in v["tokens"].as_array().into_iter().flatten() {
                let stable = t["is_final"] == true;
                if (stable && replayed_finals) || (!stable && (!l.inbound || v["finished"] == true))
                {
                    continue;
                }
                let s = text(t, "text");
                if matches!(s, "<end>" | "<fin>") {
                    if !stable {
                        continue;
                    }
                    self.pending.clear();
                    drafts.clear();
                    draft_sources.clear();
                    confirmed.push(CaptionEvent::End);
                    if self.tts_open {
                        tts.try_send(None)?;
                        self.tts_open = false;
                    }
                    continue;
                }
                if s.is_empty() || s.starts_with('<') && s.ends_with('>') {
                    continue;
                }
                let src = t["translation_status"] != "translation";
                let language = text(t, if src { "language" } else { "source_language" });
                let mut who = match &t["speaker"] {
                    Value::String(s) => s.trim().to_string(),
                    Value::Number(n) => n.to_string(),
                    _ => String::new(),
                };
                if src {
                    if !stable && (!t["start_ms"].is_u64() || !t["end_ms"].is_u64()) {
                        continue;
                    }
                    if let (Some(start), Some(end)) = (t["start_ms"].as_u64(), t["end_ms"].as_u64())
                    {
                        use std::hash::{Hash, Hasher};
                        if self
                            .audio
                            .as_ref()
                            .is_some_and(|audio| !audio.overlaps(start, end))
                        {
                            continue;
                        }
                        let mut hash = std::hash::DefaultHasher::new();
                        (start, end, &who, language, s).hash(&mut hash);
                        let id = hash.finish();
                        if self.recent_source.contains(&id) {
                            continue;
                        }
                        if stable {
                            self.recent_source.push_back(id);
                            if self.recent_source.len() > 512 {
                                self.recent_source.pop_front();
                            }
                        }
                    }
                    let pair = (who.clone(), language.to_owned());
                    let sources = if stable {
                        &mut self.pending
                    } else {
                        &mut draft_sources
                    };
                    if !sources.contains(&pair) && sources.len() < 64 {
                        sources.push(pair);
                    }
                    if stable {
                        self.heard.hear(s);
                    }
                } else if !self
                    .pending
                    .iter()
                    .chain(draft_sources.iter().filter(|_| !stable))
                    .any(|(speaker, lang)| {
                        (language.is_empty() || lang.is_empty() || lang == language)
                            && (who.is_empty() || speaker.is_empty() || speaker == &who)
                    })
                {
                    // Translation has no timestamps of its own. Without a matching
                    // source in this segment it must not start a caption or TTS.
                    continue;
                } else if who.is_empty() {
                    let mut matching = self
                        .pending
                        .iter()
                        .chain(draft_sources.iter().filter(|_| !stable))
                        .filter(|(_, lang)| {
                            language.is_empty() || lang.is_empty() || lang == language
                        });
                    if let Some((first, _)) = matching.next()
                        && matching.all(|(other, _)| other == first)
                    {
                        who.clone_from(first);
                    }
                }
                let event = CaptionEvent::Text {
                    source: src,
                    expects_translation: t["translation_status"] == "original",
                    text: s,
                    speaker: who,
                    language,
                };
                if stable {
                    confirmed.push(event);
                } else {
                    drafts.push(event);
                }
                if stable && !src && speak {
                    tts.try_send(Some(s.into()))?;
                    self.tts_open = true;
                }
            }
            if v["tokens"].is_array() || v["finished"] == true {
                l.soniox_response(confirmed, drafts);
            }
            // A new session listens afresh. What is said meanwhile waits in the queue.
            return Ok(v["finished"] == true || self.heard.stuck());
        }
        let kind = text(v, "type");
        let id = text(v, "item_id");
        match kind {
            "session.input_transcript.delta" => l.fragment(true, text(v, "delta"), ""),
            "session.output_transcript.delta" => l.fragment(false, text(v, "delta"), ""),
            "session.output_audio.delta" | "response.audio.delta" if speak => {
                let audio = ["delta", "audio", "data"]
                    .iter()
                    .map(|key| text(v, key))
                    .find(|s| !s.is_empty())
                    .unwrap_or("");
                self.audio(l, audio)?
            }
            "input_audio_buffer.speech_started" if self.speaker_ids => {
                let s = &v["speaker_id"];
                if !id.is_empty() && !s.is_null() {
                    remember(
                        &mut self.speakers,
                        id,
                        s.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| s.to_string()),
                    );
                }
            }
            "conversation.item.created" if self.speaker_ids && v["item"]["role"] == "assistant" => {
                let source = text(v, "previous_item_id");
                let target = text(&v["item"], "id");
                if !source.is_empty() && !target.is_empty() {
                    remember(&mut self.source_of, target, source.into());
                }
            }
            "response.done" if p != "qwen" => l.finish(),
            "session.finished" | "session.closed" => return Ok(true),
            k if k.starts_with("conversation.item.input_audio_transcription.")
                || k.starts_with("response.audio_transcript.")
                || k.starts_with("response.text.") =>
            {
                let src = k.starts_with("conversation");
                let key = format!("{}{id}", if src { "s" } else { "t" });
                let previous = lookup(&self.items, &key);
                let field = ["delta", "transcript", "text"]
                    .iter()
                    .find_map(|&f| v[f].as_str())
                    .unwrap_or("");
                let delta = if self.speaker_ids && k.ends_with(".delta") && !id.is_empty() {
                    field
                } else if self.speaker_ids
                    && id.is_empty()
                    && (k.ends_with(".done") || k.ends_with(".completed"))
                {
                    ""
                } else if let Some(suffix) = field.strip_prefix(previous) {
                    suffix
                } else if !k.ends_with(".done")
                    && !k.ends_with(".completed")
                    && !previous.starts_with(field)
                {
                    field
                } else {
                    ""
                };
                let accumulated = format!("{previous}{delta}");
                let source_id = if src { id } else { lookup(&self.source_of, id) };
                l.fragment(src, delta, lookup(&self.speakers, source_id));
                remember(&mut self.items, &key, accumulated);
                if id.is_empty() && (k.ends_with(".completed") || k.ends_with(".done")) {
                    remember(&mut self.items, &key, String::new());
                }
            }
            _ => {}
        }
        Ok(false)
    }
    fn audio(&self, l: &Lane, s: &str) -> Result<()> {
        if !s.is_empty() {
            l.play(&STANDARD.decode(s)?);
        }
        Ok(())
    }
}
/// Whether a tick without speech is filled with silence. Speech that has ended is
/// padded at once, so the service hears the pause without a hole in the stream. An
/// empty tick in the middle of speech is a capture hiccup and gets a moment to recover.
fn pads_now(voice_age: Option<Duration>, turn_end: Duration, since_audio: Duration) -> bool {
    voice_age.is_none_or(|age| age > turn_end) || since_audio >= Duration::from_millis(250)
}
/// What one connection was given and answered, noted when it ends for whatever reason.
struct Tally<'a> {
    lane: &'a Lane,
    speech: Duration,
    answers: usize,
    heard: usize,
}
impl Drop for Tally<'_> {
    fn drop(&mut self) {
        self.lane.note(format!(
            "connection closed after {:.1} s of audio, {} answers, {} characters heard",
            self.speech.as_secs_f64(),
            self.answers,
            self.heard
        ));
    }
}
/// Soniox answers about once a second while it is given audio, even noise. After this much
/// without a word from it, the connection is dead even if it still looks open.
const UNANSWERED: Duration = Duration::from_secs(10);
async fn stream(
    c: &Config,
    p: &str,
    l: &Lane,
    speak: bool,
    ws: &mut Socket,
    tts: mpsc::Sender<Option<String>>,
    sent_voice: &mut Option<Instant>,
) -> Result<()> {
    let duration =
        Duration::from_millis(c.n("/audio/send_interval_ms", 50.).clamp(16., 200.) as u64);
    let mut tick = interval(duration);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let idle = if p == "soniox" && c.b("/soniox/keep_speaker_context") {
        let saved = c.n("/soniox/speaker_context_idle_sec", 60.);
        if saved > 0. { saved } else { 60. }
    } else {
        c.n("/audio/mic_idle_disconnect_sec", 15.)
    };
    let finalize = Duration::from_secs_f64(
        c.n(
            if l.inbound {
                "/audio/subtitle_finalize_silence_sec"
            } else {
                "/audio/finalize_silence_sec"
            },
            1.,
        )
        .clamp(0.2, 10.),
    );
    let mut turn = Turn {
        speaker_ids: c.speaker_ids(p),
        audio: (p == "soniox").then(SentAudio::default),
        ..Default::default()
    };
    let turn_end = Duration::from_secs_f64(
        if l.inbound {
            c.n("/audio/inbound_turn_end_silence_sec", 0.35)
        } else {
            c.n("/audio/turn_end_silence_sec", 0.55)
        }
        .clamp(duration.as_secs_f64(), 60.),
    );
    let max_padding = Duration::from_millis(if p == "soniox" { 4000 } else { 2500 });
    let mut last_send = Instant::now();
    let mut last_real = last_send;
    let mut first_audio = true;
    let mut padding_left = Duration::ZERO;
    let mut gemini_turn_open = false;
    let mut tally = Tally {
        lane: l,
        speech: Duration::ZERO,
        answers: 0,
        heard: 0,
    };
    // Audio sent since the last answer.
    let mut unanswered = Duration::ZERO;
    let silence = audio_packet(
        p,
        vec![0; (l.rate as f64 * duration.as_secs_f64()) as usize * 2],
    );
    loop {
        tokio::select! {
            entry = ws.next() => {
                let msg = entry.ok_or_else(|| anyhow!("Connection ended"))??;
                let Some(v) = event(msg)? else { continue };
                unanswered = Duration::ZERO;
                tally.answers += 1;
                let kind = text(&v, "type");
                if kind == "error" && text(&v["error"], "message").contains("still processing") {
                    continue;
                }
                // Gemini translates on the clock of the audio it receives: when the input
                // stops, the rest of the sentence waits for the next one. Keep the silence
                // going until the translation itself has gone quiet.
                if gemini_turn_open
                    && !text(&v["serverContent"]["outputTranscription"], "text").is_empty()
                    && last_real.elapsed() < Duration::from_secs(20)
                {
                    padding_left = max_padding;
                }
                if p == "gemini" && v["serverContent"]["turnComplete"] == true {
                    gemini_turn_open = false;
                    padding_left = Duration::ZERO;
                }
                let done = turn.update(p, &v, l, speak, &tts)?;
                tally.heard = turn.heard.heard;
                if done {
                    if turn.heard.stuck() {
                        l.note("the same word over and over, starting again");
                    }
                    return Ok(());
                }
            }
            _ = tick.tick() => {
                let pcm = l.input.drain();
                let voice = *l.last_voice.lock();
                let real = !pcm.is_empty() && (first_audio || voice.is_some_and(|v| v.elapsed() <= turn_end || Some(v) > *sent_voice));
                let packet = if real {
                    let length = Duration::from_secs_f64(pcm.len() as f64 / 2. / l.rate as f64);
                    tally.speech += length;
                    unanswered += length;
                    ensure!(p != "soniox" || unanswered < UNANSWERED, "Soniox stopped answering");
                    if let Some(audio) = &mut turn.audio { audio.record(&pcm); }
                    last_real = Instant::now();
                    first_audio = false;
                    padding_left = max_padding;
                    gemini_turn_open = p == "gemini";
                    Some(audio_packet(p, pcm))
                } else if !padding_left.is_zero()
                    && pads_now(voice.map(|v| v.elapsed()), turn_end, last_real.elapsed())
                {
                    padding_left = padding_left.saturating_sub(duration);
                    if let (Some(audio), Message::Binary(bytes)) = (&mut turn.audio, &silence) {
                        audio.samples += (bytes.len() / 2) as u64;
                    }
                    Some(silence.clone())
                } else if gemini_turn_open && padding_left.is_zero() {
                    gemini_turn_open = false;
                    Some(message(json!({"realtime_input":{"audioStreamEnd":true}})))
                } else if p == "soniox" && last_send.elapsed() >= Duration::from_secs(5) {
                    Some(message(json!({"type": "keepalive"})))
                } else {
                    None
                };
                if let Some(packet) = packet {
                    timeout(Duration::from_secs(5), ws.send(packet)).await??;
                    last_send = Instant::now();
                    if real { *sent_voice = voice; }
                }
                if p == "soniox" {
                    l.publish_partial();
                } else {
                    l.finish_translated(finalize);
                }
                if idle <= 0. || voice.unwrap_or(last_real).elapsed().as_secs_f64() < idle.clamp(duration.as_secs_f64(), 3600.) {
                    continue;
                }
                let close = match p {
                    "soniox" => Message::text(""),
                    "qwen" => message(json!({"type": "session.finish"})),
                    "openai" => message(json!({"type": "session.close"})),
                    _ => message(json!({"realtime_input": {"audioStreamEnd": true}})),
                };
                timeout(Duration::from_secs(5), ws.send(close)).await??;
                let drain = async {
                    while let Some(m) = ws.next().await {
                        let Some(v) = event(m?)? else { continue };
                        if turn.update(p, &v, l, speak, &tts)? || v["serverContent"]["turnComplete"] == true {
                            break;
                        }
                    }
                    Ok::<_, anyhow::Error>(())
                };
                // Final transcripts can arrive during the provider's close handshake.
                let _ = timeout(Duration::from_secs(3), drain).await;
                return Ok(());
            }
        }
    }
}
/// How long a clause waits for more text before it is spoken. The tokens of one answer
/// arrive together, and a sentence that ends right after its clause stays in one piece.
const CLAUSE_HOLD: Duration = Duration::from_millis(150);
/// Soniox gives up on a text that stays open for about five seconds and says none of it.
const OPEN_TEXT_LIMIT: Duration = Duration::from_secs(2);
/// Soniox takes five texts at a time on one connection.
const VOICE_TEXTS: usize = 5;
/// Whether the translation so far ends where a speaker would pause.
fn ends_clause(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || "\"'”’」』）)".contains(c))
        .ends_with([
            '、', '。', '，', '．', ',', '.', '!', '?', '！', '？', '…', '،', '؟', '।',
        ])
}
/// One text handed to the voice. Texts are heard in the order they were opened.
struct Spoken {
    id: String,
    audio: Vec<u8>,
    ended: bool,
    done: bool,
}
async fn speech(
    c: &Config,
    l: &Lane,
    key: &str,
    mut rx: mpsc::Receiver<Option<String>>,
    url: &str,
) -> Result<()> {
    // Connecting takes longer than the first audio does, so one connection is opened
    // ahead of the first sentence and serves every sentence of the session.
    let mut ws = connect(url, "soniox", key).await.ok();
    // Soniox starts on a short text only once the text has ended. Each clause is
    // therefore a text of its own, so the voice starts while the sentence goes on.
    let mut spoken = VecDeque::<Spoken>::new();
    // The text still being written: its id, what it says so far and when it ends.
    let mut open = None::<(String, String, Instant)>;
    let mut opened = 0u64;
    let mut input = true;
    let (mut sent, mut heard) = (Instant::now(), Instant::now());
    while input || !spoken.is_empty() {
        let wake = match &open {
            Some((.., end)) => *end,
            // The service closes a connection that stays silent for about 40 seconds.
            None if spoken.is_empty() => sent + Duration::from_secs(20),
            None => heard + Duration::from_secs(30),
        };
        let end_text = tokio::select! {
            biased;
            part = rx.recv(), if input && (open.is_some() || spoken.len() < VOICE_TEXTS) => {
                match part {
                    // A text cannot begin with a space or a bracket alone.
                    Some(Some(text)) if open.is_some() || text.chars().any(char::is_alphanumeric) => {
                        if ws.is_none() {
                            ws = Some(connect(url, "soniox", key).await?);
                        }
                        let socket = ws.as_mut().unwrap();
                        if open.is_none() {
                            opened += 1;
                            let id = format!("vrclt-{opened}");
                            socket.send(message(json!({
                                "model": c.s("/soniox/tts_model"), "language": target(c, "soniox", l.inbound),
                                "voice": c.s("/soniox/voice"), "audio_format": "pcm_s16le",
                                "sample_rate": 24000, "stream_id": id
                            })))
                            .await?;
                            if spoken.is_empty() {
                                heard = Instant::now();
                            }
                            spoken.push_back(Spoken { id: id.clone(), audio: Vec::new(), ended: false, done: false });
                            open = Some((id, String::new(), Instant::now()));
                        }
                        let (id, said, end) = open.as_mut().unwrap();
                        socket.send(message(json!({"stream_id": id, "text": text, "text_end": false}))).await?;
                        said.push_str(&text);
                        sent = Instant::now();
                        *end = sent + if ends_clause(said) { CLAUSE_HOLD } else { OPEN_TEXT_LIMIT };
                        false
                    }
                    Some(Some(_)) => false,
                    Some(None) => true,
                    None => {
                        input = false;
                        true
                    }
                }
            }
            _ = tokio::time::sleep_until(wake.into()) => {
                if open.is_none() {
                    ensure!(spoken.is_empty(), "Soniox TTS stopped answering");
                    if let Some(socket) = &mut ws
                        && socket.send(message(json!({"keep_alive": true}))).await.is_err()
                    {
                        ws = None;
                    }
                    sent = Instant::now();
                }
                open.is_some()
            }
            entry = async {
                match &mut ws {
                    Some(socket) => socket.next().await,
                    None => std::future::pending().await,
                }
            } => {
                match entry {
                    Some(Ok(m)) if !m.is_close() => {
                        if let Some(v) = event(m)? {
                            check_event(&v)?;
                            heard = Instant::now();
                            if let Some(text) = spoken.iter_mut().find(|text| v["stream_id"] == text.id) {
                                if let Some(audio) = v["audio"].as_str() {
                                    text.audio.extend(STANDARD.decode(audio)?);
                                }
                                text.ended |= v["audio_end"] == true;
                                if v["terminated"] == true {
                                    ensure!(text.ended, "Incomplete Soniox audio");
                                    text.done = true;
                                }
                            }
                            // Audio of a later text waits until the earlier ones are complete.
                            while let Some(first) = spoken.front_mut() {
                                let aligned = first.audio.len() & !1;
                                l.play(&first.audio[..aligned]);
                                first.audio.drain(..aligned);
                                if !first.done {
                                    break;
                                }
                                ensure!(first.audio.is_empty(), "Incomplete Soniox audio");
                                spoken.pop_front();
                            }
                        }
                    }
                    _ if spoken.is_empty() => {
                        ws = connect(url, "soniox", key).await.ok();
                        sent = Instant::now();
                    }
                    _ => bail!("Soniox TTS disconnected"),
                }
                false
            }
        };
        if end_text
            && let Some((id, ..)) = open.take()
            && let Some(socket) = &mut ws
        {
            socket
                .send(message(
                    json!({"stream_id": id, "text": "", "text_end": true}),
                ))
                .await?;
            sent = Instant::now();
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vr_revises_only_the_live_suffix_and_prioritizes_the_latest_translation() {
        use crate::{captions::recent, labels::Lang};
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let (tx, mut rx) = mpsc::channel(16);
        let mut turn = Turn::default();
        let mut feed = |tokens: Vec<Value>| {
            turn.update("soniox", &json!({"tokens": tokens}), &lane, false, &tx)
                .unwrap();
        };
        let source = |word, who, start: u32| json!({"text":word,"speaker":who,"language":"ja","translation_status":"original","is_final":true,"start_ms":start,"end_ms":start+50});
        let korean = |word, stable| json!({"text":word,"speaker":"1","source_language":"ja","translation_status":"translation","is_final":stable});
        let rows = |show| recent(&lane, Lang::Ko, 3, 7., show);
        feed(vec![
            source("こんにちは", "1", 0),
            source(&"long ".repeat(200), "2", 100),
        ]);
        assert!(rows(false).is_empty());
        feed(vec![korean("안녕", false)]);
        assert_eq!(rows(false).last().unwrap().body, "안녕");
        assert_eq!(rows(true).last().unwrap().body, "안녕");
        assert!(lane.captions.lock().pending[0].caption.text.is_empty());
        feed(vec![korean("안녕하세요", false)]);
        assert_eq!(rows(false).last().unwrap().body, "안녕하세요");
        feed(vec![korean("안녕", true), korean("하십니까", false)]);
        assert_eq!(rows(false).last().unwrap().body, "안녕하십니까");
        feed(vec![]);
        assert_eq!(rows(false).last().unwrap().body, "안녕");
        feed(vec![
            korean("하세요", true),
            json!({"is_final":true,"text":"<end>"}),
        ]);
        assert_eq!(rows(false).last().unwrap().body, "안녕하세요");
        assert_eq!(lane.captions.lock().history[0].caption.text, "안녕하세요");
        assert!(rx.try_recv().is_err());
        lane.captions.lock().history[0].body_changed = Instant::now() - Duration::from_secs(8);
        assert!(rows(false).is_empty());
        feed(vec![
            json!({"text":"여기요","language":"ko","translation_status":"none","speaker":"2","is_final":true}),
        ]);
        assert_eq!(rows(false).last().unwrap().body, "여기요");
    }

    #[test]
    fn captions_follow_source_order_and_do_not_guess_speakers() {
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let (tx, _rx) = mpsc::channel(4);
        let mut turn = Turn::default();
        for (source, who, words) in [
            (true, "1", "a"),
            (true, "2", "b"),
            (true, "1", "c"),
            (false, "2", "둘"),
            (false, "1", "하나"),
        ] {
            turn.update("soniox",&json!({"tokens":[{"text":words, "speaker":who, "is_final":true, "translation_status":if source {"original"} else {"translation"}}]}),&lane,false,&tx).unwrap();
        }
        // A translation from speaker 1 with no intervening translation speaker is still the same turn.
        turn.update("soniox",&json!({"tokens":[{"text":"?", "is_final":true, "translation_status":"translation"},{"text":"셋","speaker":1,"is_final":true,"translation_status":"translation"},{"text":"<end>","is_final":true}]}),&lane,false,&tx).unwrap();
        let t = lane.captions.lock();
        let actual: Vec<_> = t
            .history
            .iter()
            .map(|p| (&*p.caption.speaker, &*p.caption.source, &*p.caption.text))
            .collect();
        assert_eq!(
            actual,
            [
                ("1", "a", "하나"),
                ("2", "b", "둘"),
                ("1", "c", "셋"),
                ("", "", "?")
            ]
        );
    }
    #[test]
    fn shows_only_engine_supplied_speaker_ids() {
        let mut cfg = Config::default();
        assert!(cfg.speaker_ids("soniox") && cfg.speaker_ids("qwen"));
        assert!(!cfg.speaker_ids("gemini") && !cfg.speaker_ids("openai"));
        cfg.data["qwen"]["model"] = "qwen3.5-livetranslate-flash-realtime".into();
        assert!(!cfg.speaker_ids("qwen"));
        let (tx, _rx) = mpsc::channel(4);
        for (p, enabled) in [
            ("qwen", true),
            ("qwen", false),
            ("openai", false),
            ("gemini", false),
        ] {
            let lane = Lane::new(true, 16000, true, Default::default(), None);
            let mut turn = Turn {
                speaker_ids: enabled,
                ..Default::default()
            };
            for event in [
                json!({"type":"conversation.item.created","previous_item_id":"src","item":{"role":"assistant","id":"dst"}}),
                json!({"type":"input_audio_buffer.speech_started","item_id":"src","speaker_id":2}),
                if p == "gemini" {
                    json!({"serverContent":{"outputTranscription":{"text":"안녕하세요","speaker":2},"turnComplete":true}})
                } else {
                    json!({"type":"response.text.delta","item_id":"dst","delta":"안녕하세요"})
                },
            ] {
                turn.update(p, &event, &lane, false, &tx).unwrap();
            }
            lane.finish();
            let lines = crate::captions::recent(&lane, crate::labels::Lang::Ko, 3, 7., false);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].label, if enabled { "화자 2" } else { "" });
            assert_eq!(lines[0].body, "안녕하세요");
        }
    }
    #[tokio::test]
    async fn four_engines_stream_pcm_and_transcripts_over_local_websockets() {
        for provider in ["soniox", "gemini", "qwen", "openai"] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("ws://{}", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                let (tcp, _) = listener.accept().await.unwrap();
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                let packet = ws.next().await.unwrap().unwrap();
                let pcm = if provider == "soniox" {
                    packet.into_data().to_vec()
                } else {
                    let v = event(packet).unwrap().unwrap();
                    STANDARD
                        .decode(if provider == "gemini" {
                            text(&v["realtime_input"]["audio"], "data")
                        } else {
                            text(&v, "audio")
                        })
                        .unwrap()
                };
                assert_eq!(pcm, [3, 4, 5, 6]);
                let frames = match provider {
                    "gemini" => vec![
                        json!({"serverContent":{"inputTranscription":{"text":"hello"},"outputTranscription":{"text":"안녕"},"modelTurn":{"parts":[{"inlineData":{"data":"AQI="}}]},"turnComplete":true}}),
                        json!({"goAway":{}}),
                    ],
                    "soniox" => vec![
                        json!({"tokens":[{"is_final":false,"text":"draft"},{"is_final":true,"text":"hello","speaker":"1"},{"is_final":true,"translation_status":"translation","text":"안녕"},{"is_final":true,"text":"<end>"}],"finished":true}),
                    ],
                    "openai" => vec![
                        json!({"type":"session.input_transcript.delta","delta":"hello"}),
                        json!({"type":"session.output_transcript.delta","delta":"안녕"}),
                        json!({"type":"session.output_audio.delta","delta":"AQI="}),
                        json!({"type":"session.closed"}),
                    ],
                    _ => vec![
                        json!({"type":"conversation.item.input_audio_transcription.delta","delta":"hello","item_id":"a"}),
                        json!({"type":"response.text.delta","delta":"안녕","item_id":"b"}),
                        json!({"type":"response.text.done","text":"안녕","item_id":"b"}),
                        json!({"type":"response.audio.delta","delta":"AQI="}),
                        json!({"type":"response.done"}),
                        json!({"type":"session.finished"}),
                    ],
                };
                for v in frames {
                    ws.send(message(v)).await.unwrap();
                }
                // Stay connected until the client has read the frames and left.
                while ws.next().await.is_some_and(|m| m.is_ok()) {}
            });
            let c = Config::default();
            let lane = Lane::new(false, 16000, true, Default::default(), None);
            let mut socket = connect(&url, provider, "fixture").await.unwrap();
            lane.input.push(&[3, 4, 5, 6]);
            let (tx, mut rx) = mpsc::channel(8);
            timeout(
                Duration::from_secs(2),
                stream(&c, provider, &lane, true, &mut socket, tx, &mut None),
            )
            .await
            .unwrap()
            .unwrap();
            lane.finish();
            drop(socket);
            server.await.unwrap();
            let saved = lane.captions.lock();
            assert_eq!(saved.history.len(), 1, "{provider}");
            let cap = &saved.history[0].caption;
            assert_eq!((&*cap.source, &*cap.text), ("hello", "안녕"));
            if provider == "soniox" {
                assert_eq!(cap.speaker, "1");
                assert_eq!(rx.try_recv().unwrap().as_deref(), Some("안녕"));
                assert_eq!(rx.try_recv().unwrap(), None);
            } else {
                assert_eq!(lane.tts.drain(), [1, 2]);
            }
        }
    }
    #[tokio::test]
    async fn a_connection_that_stops_answering_is_given_up() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            while ws.next().await.is_some_and(|m| m.is_ok()) {}
        });
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let mut socket = connect(&url, "soniox", "fixture").await.unwrap();
        let (tx, _rx) = mpsc::channel(8);
        let config = Config::default();
        let mut sent = None;
        let run = stream(&config, "soniox", &lane, false, &mut socket, tx, &mut sent);
        let talk = async {
            loop {
                *lane.last_voice.lock() = Some(Instant::now());
                lane.input.push(&[1; 16000 * 2]);
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
        };
        let ended = tokio::select! {
            result = timeout(Duration::from_secs(5), run) => result.expect("must give up"),
            _ = talk => unreachable!(),
        };
        assert!(ended.unwrap_err().to_string().contains("stopped answering"));
    }
    #[tokio::test]
    async fn soniox_speech_reuses_one_connection_and_plays_sentences_in_the_order_spoken() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            // Only one connection is ever accepted: a sentence that reconnected would
            // wait here until the test times out.
            let (s, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(s).await.unwrap();
            let mut ended = Vec::new();
            while ended.len() < 2 {
                let v = event(ws.next().await.unwrap().unwrap()).unwrap().unwrap();
                if v["text_end"] == true {
                    ended.push(text(&v, "stream_id").to_owned());
                }
            }
            assert_eq!(ended, ["vrclt-1", "vrclt-2"]);
            // The second sentence is answered first, in packets of odd sizes.
            for (id, bytes) in [(&ended[1], [3, 4]), (&ended[0], [1, 2])] {
                for v in [
                    json!({"stream_id":id,"audio":STANDARD.encode([bytes[0]])}),
                    json!({"stream_id":id,"audio":STANDARD.encode([bytes[1]]),"audio_end":true}),
                    json!({"stream_id":id,"terminated":true}),
                ] {
                    ws.send(message(v)).await.unwrap();
                }
            }
            while ws.next().await.is_some_and(|m| m.is_ok()) {}
        });
        let lane = Lane::new(false, 16000, true, Default::default(), None);
        let (tx, rx) = mpsc::channel(8);
        // "Oh." could be spoken on its own, but the rest of its sentence is right behind it.
        for part in [Some("Oh."), Some(" really?"), None, Some("again"), None] {
            tx.send(part.map(String::from)).await.unwrap();
        }
        drop(tx);
        timeout(
            Duration::from_secs(3),
            speech(&Config::default(), &lane, "fixture", rx, &url),
        )
        .await
        .unwrap()
        .unwrap();
        server.await.unwrap();
        assert_eq!(lane.tts.drain(), [1, 2, 3, 4]);
    }
    #[tokio::test]
    async fn soniox_speaks_a_clause_while_its_sentence_goes_on() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        // Answers each text once it has ended, and returns the texts it was given.
        let server = tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(s).await.unwrap();
            let (mut texts, mut writing) = (Vec::new(), String::new());
            while let Some(Ok(m)) = ws.next().await {
                let Ok(Some(v)) = event(m) else { continue };
                writing.push_str(text(&v, "text"));
                if v["text_end"] == true {
                    texts.push(std::mem::take(&mut writing));
                    let (id, n) = (&v["stream_id"], texts.len() as u8);
                    for v in [
                        json!({"stream_id":id,"audio":STANDARD.encode([n, n]),"audio_end":true}),
                        json!({"stream_id":id,"terminated":true}),
                    ] {
                        ws.send(message(v)).await.unwrap();
                    }
                }
            }
            texts
        });
        let lane = Lane::new(false, 16000, true, Default::default(), None);
        let (tx, rx) = mpsc::channel(8);
        let cfg = Config::default();
        let voice = speech(&cfg, &lane, "fixture", rx, &url);
        let talk = async {
            // A space alone does not start a text, and the clause is heard although
            // the sentence has not ended.
            for part in [" ", "It is quiet,"] {
                tx.send(Some(part.into())).await.unwrap();
            }
            while lane.tts.drain() != [1, 1] {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            for part in [Some(" could you"), Some(" repeat that?"), None] {
                tx.send(part.map(String::from)).await.unwrap();
            }
            drop(tx);
        };
        let (voice, ()) = timeout(Duration::from_secs(5), async { tokio::join!(voice, talk) })
            .await
            .unwrap();
        voice.unwrap();
        assert_eq!(lane.tts.drain(), [2, 2]);
        assert_eq!(
            server.await.unwrap(),
            ["It is quiet,", " could you repeat that?"]
        );
        assert!(ends_clause("そうですね。」 ") && ends_clause("네,") && !ends_clause("3.5"));
    }
    #[tokio::test]
    async fn gemini_keeps_feeding_silence_while_the_translation_is_still_arriving() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let lane = Lane::new(false, 16000, true, Default::default(), None);
        let server = async {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            let started = Instant::now();
            let mut fragments = 0;
            // The speech is one packet long, so plain padding would end the stream after
            // 2.5 seconds. Fragments at 1 and 2 seconds must hold it open well past that.
            while started.elapsed() < Duration::from_millis(3400) {
                if let Ok(Some(packet)) = timeout(Duration::from_millis(50), ws.next()).await {
                    let v = event(packet.unwrap()).unwrap().unwrap();
                    assert!(
                        v["realtime_input"]["audioStreamEnd"].is_null(),
                        "the stream ended while the translation was still arriving"
                    );
                }
                if fragments < 2 && started.elapsed() >= Duration::from_secs(fragments + 1) {
                    fragments += 1;
                    let text = json!({"serverContent":{"outputTranscription":{"text":"조각"}}});
                    ws.send(message(text)).await.unwrap();
                }
            }
            ws.send(message(json!({"goAway":{}}))).await.unwrap();
            // Hanging up first would reset the connection under the packet the client
            // is sending, so wait until the client has read the notice and left.
            while ws.next().await.is_some_and(|m| m.is_ok()) {}
        };
        let client = async {
            let mut c = Config::default();
            c.data["audio"]["turn_end_silence_sec"] = 0.05.into();
            let mut ws = connect(&endpoint, "gemini", "fixture").await.unwrap();
            *lane.last_voice.lock() = Some(Instant::now());
            lane.input.push(&[1, 2]);
            let (tx, _rx) = mpsc::channel(4);
            stream(&c, "gemini", &lane, false, &mut ws, tx, &mut None)
                .await
                .unwrap();
        };
        timeout(Duration::from_secs(6), async {
            tokio::join!(server, client);
        })
        .await
        .unwrap();
        assert_eq!(lane.captions.lock().pending[0].caption.text, "조각조각");
    }
    #[test]
    fn ended_speech_is_padded_at_once_and_a_capture_hiccup_waits() {
        let (ms, turn_end) = (Duration::from_millis, Duration::from_millis(350));
        assert!(pads_now(Some(ms(400)), turn_end, ms(50)));
        assert!(pads_now(None, turn_end, ms(0)));
        assert!(!pads_now(Some(ms(100)), turn_end, ms(100)));
        assert!(pads_now(Some(ms(100)), turn_end, ms(250)));
    }
    #[test]
    fn soniox_matches_delayed_translations_to_spoken_languages_and_accepts_real_repetitions() {
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let (tx, _rx) = mpsc::channel(16);
        let mut turn = Turn::default();
        let sources = json!({"tokens":[
            {"is_final":true,"text":"はい","language":"ja","speaker":"1","start_ms":10,"end_ms":350},
            {"is_final":true,"text":"好的","language":"zh","speaker":"1","start_ms":400,"end_ms":680}
        ]});
        for frame in [
            &sources,
            &sources,
            &json!({"tokens":[
                {"is_final":true,"text":"네","translation_status":"translation","source_language":"ja"},
                {"is_final":true,"text":"좋아요","translation_status":"translation","source_language":"zh"},
                {"is_final":true,"text":"<end>"}
            ]}),
            &json!({"tokens":[
                {"is_final":true,"text":"はい","language":"ja","speaker":"1","start_ms":901,"end_ms":1200},
                {"is_final":true,"text":"네","translation_status":"translation","source_language":"ja"},
                {"is_final":true,"text":"<end>"}
            ]}),
        ] {
            turn.update("soniox", frame, &lane, false, &tx).unwrap();
        }
        let t = lane.captions.lock();
        let rows = t
            .history
            .iter()
            .map(|r| (r.caption.source.as_str(), r.caption.text.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(rows, [("はい", "네"), ("好的", "좋아요"), ("はい", "네")]);
    }
    #[test]
    fn soniox_drops_silent_and_replayed_turns_before_caption_and_voice_output() {
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let (tx, mut rx) = mpsc::channel(16);
        let mut audio = SentAudio::default();
        let audible = 300_i16.to_le_bytes().repeat(8000);
        audio.record(&audible);
        audio.samples += 16_000 * 3;
        audio.record(&audible);
        let mut turn = Turn {
            audio: Some(audio),
            ..Default::default()
        };
        let source = |s, start, end, confidence| {
            json!({"is_final":true, "text":s,
            "language":"ja","speaker":"1","start_ms":start,"end_ms":end,"confidence":confidence})
        };
        let translated = |s| json!({"is_final":true,"translation_status":"translation","source_language":"ja","text":s});
        let end = json!({"is_final":true,"text":"<end>"});
        for tokens in [
            vec![
                source("出張", 10, 450, 0.9),
                translated("출장"),
                end.clone(),
            ],
            vec![source("出張", 10, 450, 0.8)],
            vec![translated("출장"), end.clone()],
            vec![
                source("ええ", 1500, 1800, 0.95),
                translated("음"),
                end.clone(),
            ],
            vec![translated("출장"), end.clone()],
            vec![source("出張", 3540, 3920, 0.9), translated("출장"), end],
        ] {
            turn.update("soniox", &json!({"tokens":tokens}), &lane, true, &tx)
                .unwrap();
        }
        let rows = lane.captions.lock();
        assert_eq!(rows.history.len(), 2);
        assert!(
            rows.history
                .iter()
                .all(|r| r.caption.source == "出張" && r.caption.text == "출장")
        );
        for _ in 0..2 {
            assert_eq!(rx.try_recv().unwrap().as_deref(), Some("출장"));
            assert_eq!(rx.try_recv().unwrap(), None);
        }
        assert!(rx.try_recv().is_err());
    }
    #[tokio::test]
    async fn silence_after_turn_cutoff_emits_padding_and_no_buffered_noise() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let server = async {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            assert_eq!(
                ws.next().await.unwrap().unwrap().into_data().as_ref(),
                &[1, 2]
            );
            tokio::time::sleep(Duration::from_millis(120)).await;
            lane.input.push(&[77, 77]);
            // Everything after the speech is padding, including what is sent after the
            // noise above was captured.
            let until = Instant::now() + Duration::from_millis(200);
            let mut padding = 0;
            while Instant::now() < until {
                if let Ok(next) = timeout(Duration::from_millis(50), ws.next()).await {
                    let next = next.unwrap().unwrap();
                    assert!(next.is_binary() && next.into_data().iter().all(|&n| n == 0));
                    padding += 1;
                }
            }
            assert!(padding > 0);
            ws.send(message(json!({"finished":true}))).await.unwrap();
            // Stay connected until the client has read that and left.
            while ws.next().await.is_some_and(|m| m.is_ok()) {}
        };
        let client = async {
            let mut c = Config::default();
            c.data["audio"]["inbound_turn_end_silence_sec"] = 0.05.into();
            c.data["audio"]["turn_end_silence_sec"] = 2.0.into();
            let mut ws = connect(&endpoint, "soniox", "fixture").await.unwrap();
            *lane.last_voice.lock() = Some(Instant::now());
            lane.input.push(&[1, 2]);
            let (tx, _rx) = mpsc::channel(4);
            stream(&c, "soniox", &lane, false, &mut ws, tx, &mut None)
                .await
                .unwrap();
        };
        timeout(Duration::from_secs(3), async {
            tokio::join!(server, client);
        })
        .await
        .unwrap();
    }
    #[test]
    fn listening_expects_the_languages_around_me() {
        let mut c = Config::default();
        c.data["inbound"]["source_language"] = "en".into();
        let mut hints = |mine: &str, theirs: &str| {
            c.data["inbound"]["target_language"] = mine.into();
            c.data["outbound"]["target_language"] = theirs.into();
            setup(&c, "soniox", true, false).unwrap()["language_hints"].clone()
        };
        assert_eq!(hints("ko", "ja"), json!(["ja", "ko", "en", "zh"]));
        assert_eq!(hints("ko", "zh-Hant"), json!(["zh", "ko", "ja", "en"]));
        assert_eq!(
            hints("fr", "fil"),
            json!(["tl", "fr", "ja", "ko", "en", "zh"])
        );
        // Soniox refuses the whole session over a language it does not know.
        assert_eq!(hints("ko", "yue"), json!(["zh", "ko", "ja", "en"]));
        assert_eq!(hints("ko", "zu"), json!(["ko", "ja", "en", "zh"]));
    }
    #[test]
    fn a_recogniser_stuck_on_one_word_is_started_again() {
        // Feeds each word as its own final tokens, the way Soniox sends them, and
        // returns after how many of them the session was given up.
        let given_up = |words: &[&str]| {
            let lane = Lane::new(true, 16000, true, Default::default(), None);
            let (tx, _rx) = mpsc::channel(4);
            let mut turn = Turn::default();
            words.iter().position(|word| {
                let tokens: Vec<_> = word
                    .chars()
                    .map(|c| json!({"text":c.to_string(),"speaker":"1","language":"ja","translation_status":"original","is_final":true}))
                    .collect();
                turn.update("soniox", &json!({"tokens":tokens}), &lane, false, &tx)
                    .unwrap()
            })
        };
        let after =
            |start: &[&'static str], word: &'static str| given_up(&[start, &[word; 30]].concat());
        assert_eq!(after(&[], "うん。"), Some(11));
        assert_eq!(after(&["僕好きかも。", "甘い。"], "うん。"), Some(13));
        assert_eq!(after(&[], "हाँ।"), Some(11));
        // The slips between the repeats, as on the reported screenshot.
        let slips = [
            "うん。",
            "うん。",
            "うん。",
            "うん。",
            "うん。",
            "うん。",
            "ん。",
            "。",
        ];
        assert!(given_up(&slips.repeat(4)).is_some());
        // Eager agreement and laughter are not a fault.
        assert_eq!(given_up(&["はい。"; 9]), None);
        assert_eq!(
            given_up(&["はははははははははははははははは。", "うん。"]),
            None
        );
        assert_eq!(
            given_up(&["うん。", "そう。", "うん。", "甘い。"].repeat(10)),
            None
        );
    }
    #[test]
    fn engine_protocols() {
        let mut c = Config::default();
        c.data["inbound"]["source_language"] = "en".into();
        c.data["outbound"]["source_language"] = "ko".into();
        for inbound in [false, true] {
            let opts = setup(&c, "soniox", inbound, false).unwrap();
            assert_eq!(opts.get("language_hints").is_some(), inbound);
            assert_eq!(opts["enable_language_identification"], true);
            assert_eq!(opts["endpoint_sensitivity"], -0.3);
            assert!(opts.get("endpoint_latency_adjustment_level").is_none());
        }
        assert!(
            endpoint(&c, "soniox")
                .unwrap()
                .starts_with("wss://stt-rt.soniox.com/")
        );
        c.data["soniox"]["region"] = "jp".into();
        c.data["soniox"]["quick_endpoints"] = true.into();
        assert!(
            endpoint(&c, "soniox")
                .unwrap()
                .starts_with("wss://stt-rt.jp.soniox.com/")
        );
        assert_eq!(c.soniox_host("api"), "api.jp.soniox.com");
        let quick = setup(&c, "soniox", false, false).unwrap();
        assert_eq!(quick["endpoint_latency_adjustment_level"], 2);
        assert_eq!(quick["max_endpoint_delay_ms"], 1500);
        c.data["soniox"]["region"] = "moon".into();
        assert_eq!(c.soniox_host("api"), "api.soniox.com");
        // Soniox's answer to a key from another region's project stops the session.
        let refused = check_event(
            &json!({"error_code":401,"error_type":"unauthenticated","error_message":"Incorrect API key provided. You can get an API key at https://console.soniox.com"}),
        );
        assert!(key_rejected(&refused.unwrap_err().to_string()));
        assert!(!key_rejected("Connection reset without closing handshake"));
        c.data["soniox"]["quick_endpoints"] = false.into();
        let gemini = setup(&c, "gemini", false, true).unwrap();
        assert_eq!(gemini["setup"]["model"], "models/gemini-4-live-translate");
        assert_eq!(
            gemini["setup"]["generationConfig"]["translationConfig"]["target_language_code"],
            "ja"
        );
        // Cantonese is outside the translation models, so it uses the conversational one.
        c.data["outbound"]["target_language"] = "yue".into();
        let cantonese = setup(&c, "gemini", false, true).unwrap();
        assert_eq!(cantonese["setup"]["model"], "models/gemini-3.8-live");
        assert!(cantonese["setup"]["generationConfig"]["translationConfig"].is_null());
        c.data["outbound"]["target_language"] = "ja".into();
        assert_eq!(
            setup(&c, "soniox", true, false).unwrap()["enable_speaker_diarization"],
            true
        );
        assert_eq!(
            setup(&c, "openai", false, true).unwrap()["session"]["audio"]["output"]["language"],
            "ja"
        );
        assert_eq!(
            setup(&c, "qwen", false, true).unwrap()["session"]["audio"]["input"]["turn_detection"]
                ["type"],
            "speaker_detection"
        );
        assert!(matches!(
            audio_packet("soniox", vec![0; 8]),
            Message::Binary(_)
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "Uses a paid Soniox session with a synthetic 48 kHz Japanese/Chinese/Japanese fixture (VRCLT_MIXED_PCM)"]
    async fn live_soniox_mixed_speech_and_silence() -> Result<()> {
        let mut cfg = Config::load(&Config::path())?;
        if std::env::var_os("VRCLT_TEST_ORIGINAL").is_some() {
            cfg.data["inbound"]["speech_filter"] = false.into();
        }
        ensure!(
            cfg.engine(true) == "soniox" && target(&cfg, "soniox", true) == "ko",
            "Test expects Soniox Korean captions"
        );
        let bytes = std::fs::read(
            std::env::var_os("VRCLT_MIXED_PCM").context("Missing synthetic fixture")?,
        )?;
        let lane = Arc::new(Lane::new(true, 16000, true, Default::default(), None));
        use std::sync::atomic::Ordering::Relaxed;
        lane.speech_filter
            .store(cfg.b("/inbound/speech_filter"), Relaxed);
        let gpu = cfg.b("/inbound/speech_filter")
            && cfg.b("/inbound/nemotron_reuse")
            && std::env::var_os("VRCLT_TEST_CPU_ONLY").is_none();
        lane.nemotron.store(gpu, Relaxed);
        let session = tokio::spawn(supervise(cfg.clone(), lane.clone(), false));
        let input = lane.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let echo = Default::default();
            let mut feed = crate::audio::frame_processor(&cfg, &input, &echo)?;
            if input.speech_filter.load(Relaxed) && input.nemotron.load(Relaxed) {
                let until = Instant::now() + Duration::from_secs(180);
                while !matches!(
                    *input.gpu_filter.lock(),
                    crate::audio::reuse::Status::Active
                ) {
                    if let crate::audio::reuse::Status::Fallback(reason) = &*input.gpu_filter.lock()
                    {
                        bail!("GPU fallback: {reason}");
                    }
                    ensure!(Instant::now() < until, "GPU not ready");
                    feed(&mut [0; 768])?;
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
            ensure!(
                input.last_voice.lock().is_none(),
                "Silence activated capture"
            );
            let mut next = Instant::now();
            let start = next;
            let mut times = [
                ("사과", None, None),
                ("회의", None, None),
                ("우산", None, None),
            ];
            let (mut gpu_blocks, mut cpu_assist_blocks) = (0, 0);
            for chunk in bytes.chunks(1536) {
                let mut frame = [0; 768];
                for (s, b) in frame.iter_mut().zip(chunk.chunks_exact(2)) {
                    *s = i16::from_le_bytes([b[0], b[1]]);
                }
                feed(&mut frame)?;
                let vr = crate::captions::recent(&input, crate::labels::Lang::Ko, 3, 7., false);
                let t = input.captions.lock();
                for (word, preview, confirmed) in &mut times {
                    if preview.is_none() && vr.iter().any(|r| r.body.contains(*word)) {
                        *preview = Some(start.elapsed().as_millis());
                    }
                    if confirmed.is_none()
                        && (t.pending.iter().any(|p| p.caption.text.contains(*word))
                            || t.history.iter().any(|r| r.caption.text.contains(*word)))
                    {
                        *confirmed = Some(start.elapsed().as_millis());
                    }
                }
                drop(t);
                if frame.iter().any(|v| v.unsigned_abs() > 400) {
                    match &*input.gpu_filter.lock() {
                        crate::audio::reuse::Status::Active => gpu_blocks += 1,
                        crate::audio::reuse::Status::Assisted => cpu_assist_blocks += 1,
                        _ => {}
                    }
                }
                next += Duration::from_millis(16);
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
            if gpu {
                println!("Audible 16 ms frames: GPU {gpu_blocks}, CPU assist {cpu_assist_blocks}");
            }
            println!("Synthetic VR / confirmed token arrival (ms from fixture start): {times:?}");
            Ok(())
        })
        .await??;
        session.abort();
        let _ = session.await;
        let issue = lane.issue.lock().clone();
        ensure!(issue.is_empty(), "Soniox session failed: {issue}");
        let t = lane.captions.lock();
        let rows = t
            .history
            .iter()
            .map(|r| (&r.caption.source, &r.caption.text))
            .collect::<Vec<_>>();
        println!("Synthetic conversation: {rows:?}");
        for word in ["사과", "회의", "우산"] {
            ensure!(
                rows.iter().filter(|(_, dst)| dst.contains(word)).count() == 1,
                "Expected one translation for {word}"
            );
        }
        let noisy = std::env::var_os("VRCLT_TEST_NOISY_REPETITION").is_some();
        if noisy {
            ensure!(
                rows.iter()
                    .filter(|(src, dst)| src.contains("출장") || dst.contains("출장"))
                    .count()
                    == 2,
                "Expected both spoken instances of 출장"
            );
        }
        ensure!(
            t.pending.is_empty() && rows.len() == if noisy { 5 } else { 3 },
            "Extra or pending utterances after silence"
        );
        ensure!(
            *lane.phase.lock() == Phase::Listening,
            "Session did not return to idle"
        );
        Ok(())
    }
    /// Speaks a recording into a real session and prints when each caption change and the
    /// translated voice arrive, so end-of-sentence handling can be timed per engine.
    #[tokio::test]
    #[ignore = "Uses a real session with the saved key: VRCLT_LIVE_PCM (mono speech at 16 kHz, 24 kHz for openai), optional VRCLT_LIVE_ENGINE, _MODEL, _TARGET, _SENTENCES, _LISTEN_SEC"]
    async fn live_session_delivers_the_whole_translation() -> Result<()> {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
        let pcm = std::fs::read(std::env::var_os("VRCLT_LIVE_PCM").context("Missing speech")?)?;
        let mut cfg = Config::load(&Config::path())?;
        let engine = var("VRCLT_LIVE_ENGINE", "gemini");
        let rate = if engine == "openai" { 24000 } else { 16000 };
        cfg.data["provider"] = engine.into();
        cfg.data["outbound"]["target_language"] = var("VRCLT_LIVE_TARGET", "ko").into();
        cfg.data["outbound"]["glossary"] = "".into();
        if let Ok(model) = std::env::var("VRCLT_LIVE_MODEL") {
            cfg.data["model"] = model.into();
        }
        let listen = Duration::from_secs_f64(var("VRCLT_LIVE_LISTEN_SEC", "9").parse()?);
        let lane = Arc::new(Lane::new(false, rate, true, Default::default(), None));
        let session = tokio::spawn(supervise(cfg, lane.clone(), true));
        for sentence in 1..=var("VRCLT_LIVE_SENTENCES", "1").parse::<u32>()? {
            let start = Instant::now();
            let frames = pcm.chunks(rate * 32 / 1000);
            let spoken = start + Duration::from_millis(16) * frames.len() as u32;
            // Seconds after the speech ended; negative while it is still being spoken.
            let at = |t: Instant| {
                t.checked_duration_since(spoken).map_or_else(
                    || -spoken.duration_since(t).as_secs_f64(),
                    |d| d.as_secs_f64(),
                )
            };
            let (mut shown, mut first_voice) = (String::new(), None);
            // The translated voice plays at its own pace from the moment it arrives.
            let (mut played_until, mut waited) = (None::<Instant>, Duration::ZERO);
            let mut observe = || {
                let now = Instant::now();
                let t = lane.captions.lock();
                let rows = t.history.iter().map(|r| &r.caption);
                let text: String = rows
                    .chain(t.pending.iter().map(|r| &r.caption))
                    .map(|c| c.text.as_str())
                    .collect();
                drop(t);
                if text != shown {
                    println!("sentence {sentence} {:+.2}s: {text}", at(now));
                    shown = text;
                }
                let audio = lane.tts.drain();
                if audio.is_empty() {
                    return;
                }
                first_voice.get_or_insert(now);
                if let Some(end) = played_until
                    && now > end
                {
                    waited += now - end;
                }
                let from = played_until.filter(|&end| end > now).unwrap_or(now);
                played_until = Some(from + Duration::from_secs_f64(audio.len() as f64 / 48000.));
            };
            for (i, frame) in frames.enumerate() {
                *lane.last_voice.lock() = Some(Instant::now());
                lane.input.push(frame);
                lane.wake.notify_one();
                observe();
                let next = start + Duration::from_millis(16) * (i as u32 + 1);
                tokio::time::sleep_until(next.into()).await;
            }
            while spoken.elapsed() < listen {
                tokio::time::sleep(Duration::from_millis(20)).await;
                observe();
            }
            println!(
                "sentence {sentence}: translated voice plays from {:+.2?}s to {:+.2?}s after the speech ended, with {:.2}s of waiting in between",
                first_voice.map(at),
                played_until.map(at),
                waited.as_secs_f64()
            );
        }
        session.abort();
        let issue = lane.issue.lock().clone();
        ensure!(issue.is_empty(), "Session failed: {issue}");
        ensure!(
            !lane.captions.lock().history.is_empty(),
            "No finished caption"
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "Uses a paid Soniox session: one word 20 times, then speech (VRCLT_LIVE_PCM, 16 kHz mono)"]
    async fn live_listening_goes_on_after_a_repeated_word() -> Result<()> {
        let pcm = std::fs::read(std::env::var_os("VRCLT_LIVE_PCM").context("Missing speech")?)?;
        let cfg = Config::load(&Config::path())?;
        ensure!(cfg.engine(true) == "soniox", "Test expects Soniox captions");
        let lane = Arc::new(Lane::new(true, 16000, true, Default::default(), None));
        let session = tokio::spawn(supervise(cfg, lane.clone(), false));
        let start = Instant::now();
        let (mut sessions, mut live) = (0, false);
        for (i, frame) in pcm.chunks(512).enumerate() {
            *lane.last_voice.lock() = Some(Instant::now());
            lane.input.push(frame);
            lane.wake.notify_one();
            tokio::time::sleep_until((start + Duration::from_millis(16) * (i as u32 + 1)).into())
                .await;
            let now = *lane.phase.lock() == Phase::Live;
            if now && !live {
                sessions += 1;
                println!("{:.1}s: session {sessions}", start.elapsed().as_secs_f64());
            }
            live = now;
        }
        tokio::time::sleep(Duration::from_secs(6)).await;
        session.abort();
        for row in crate::captions::recent(&lane, crate::labels::Lang::Ko, 9, 60., true) {
            println!("shown: {row:?}");
        }
        for row in &lane.captions.lock().history {
            println!("{} -> {}", row.caption.source, row.caption.text);
        }
        ensure!(lane.issue.lock().is_empty(), "Session failed");
        ensure!(
            sessions > 1,
            "The repeated word did not start a new session"
        );
        Ok(())
    }
}

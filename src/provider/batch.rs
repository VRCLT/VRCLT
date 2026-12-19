use crate::{
    config::Config,
    runtime::{Lane, Phase},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use parking_lot::Mutex;
use reqwest::{Client, multipart};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, OnceLock, Weak},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

const VOICE_KIT: &str = "https://ttsapi.ru";
const MYMEMORY: &str = "https://api.mymemory.translated.net/get";
const SIMPLYTRANSLATE: &str = "https://api.simplytranslate.ai/translate";
const GOOGLE_TRANSLATE: &str = "https://translate.googleapis.com/translate_a/single";
const REVERSO_TRANSLATE: &str = "https://api.reverso.net/translate/v1/translation";
const SAMPLE_RATE: u32 = 16_000;
const OUTPUT_RATE: u32 = 24_000;
const MAX_UTTERANCE_SECONDS: usize = 20;
const END_SILENCE: Duration = Duration::from_millis(300);
static ARGOS_WORKER: OnceLock<Mutex<Weak<Mutex<ArgosWorker>>>> = OnceLock::new();

struct ArgosWorker {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl ArgosWorker {
    fn start() -> Result<Self> {
        const SCRIPT: &str = include_str!("argos_worker.py");
        let mut last_error = String::new();

        for (program, launcher) in [("python", false), ("py", true)] {
            let mut command = Command::new(program);
            if launcher {
                command.args(["-3", "-u", "-c", SCRIPT]);
            } else {
                command.args(["-u", "-c", SCRIPT]);
            }
            let child = match command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .env("PYTHONIOENCODING", "utf-8")
                .spawn()
            {
                Ok(child) => child,
                Err(error) => {
                    last_error = error.to_string();
                    continue;
                }
            };

            match Self::from_child(child) {
                Ok(worker) => return Ok(worker),
                Err(error) => last_error = format!("{error:#}"),
            }
        }

        bail!(
            "Не удалось запустить Argos Translate. Установи Python и пакет `argostranslate`: {last_error}"
        )
    }

    fn from_child(mut child: Child) -> Result<Self> {
        let (Some(input), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Python не открыл каналы локального переводчика");
        };
        let mut output = BufReader::new(stdout);
        let mut line = String::new();
        let bytes = match output.read_line(&mut line) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.into());
            }
        };
        if bytes == 0 {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Python завершился до запуска Argos Translate");
        }
        let ready: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error).context("Argos вернул некорректный ответ запуска");
            }
        };
        if !ready["ready"].as_bool().unwrap_or(false) {
            let detail = ready["error"]
                .as_str()
                .unwrap_or("Модуль argostranslate не найден")
                .to_owned();
            let _ = child.kill();
            let _ = child.wait();
            bail!("Argos: {detail}");
        }
        Ok(Self {
            child,
            input,
            output,
        })
    }

    fn translate(&mut self, source: &str, target: &str, text: &str) -> Result<String> {
        let request = json!({
            "source": source,
            "target": target,
            "text": text
        });
        serde_json::to_writer(&mut self.input, &request)?;
        self.input.write_all(b"\n")?;
        self.input.flush()?;

        let mut line = String::new();
        ensure!(
            self.output.read_line(&mut line)? > 0,
            "Локальный обработчик Argos остановился"
        );
        let response: Value =
            serde_json::from_str(&line).context("Argos вернул некорректный ответ")?;
        if !response["ok"].as_bool().unwrap_or(false) {
            let detail = response["error"].as_str().unwrap_or("Неизвестная ошибка");
            bail!("Argos: {detail}");
        }
        let translated = response["text"].as_str().unwrap_or("").trim().to_owned();
        ensure!(!translated.is_empty(), "Argos не вернул перевод");
        Ok(translated)
    }
}

impl Drop for ArgosWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn shared_argos_worker() -> Result<Arc<Mutex<ArgosWorker>>> {
    let cache = ARGOS_WORKER.get_or_init(|| Mutex::new(Weak::new()));
    let mut cached = cache.lock();
    if let Some(worker) = cached.upgrade() {
        return Ok(worker);
    }
    let worker = Arc::new(Mutex::new(ArgosWorker::start()?));
    *cached = Arc::downgrade(&worker);
    Ok(worker)
}

pub(super) async fn supervise(cfg: Config, lane: Arc<Lane>, speak: bool) {
    let stt_provider = cfg.s("/stt/provider");
    let tts_provider = cfg.s("/tts/provider");
    let needs_voicekit = stt_provider != "vosk" || (speak && tts_provider == "voicekit");
    let key = cfg.key("voicekit");
    if needs_voicekit && key.is_empty() {
        *lane.issue.lock() = "Не заполнен ключ Voice Kit".into();
        lane.phase(Phase::Stopped);
        return;
    }

    let local_asr = if stt_provider == "vosk" {
        let language = cfg.s(Config::source_path(lane.inbound)).to_owned();
        if language.is_empty() || language == "auto" {
            *lane.issue.lock() = "Для Vosk укажи исходный язык: русский или английский".into();
            lane.phase(Phase::Stopped);
            return;
        }
        lane.phase(Phase::Connecting);
        match crate::audio::local_asr::LocalAsr::install(&language).await {
            Ok(_) => match tokio::task::spawn_blocking(move || {
                crate::audio::local_asr::LocalAsr::open(&language)
            }).await {
                Ok(Ok(asr)) => Some(Arc::new(asr)),
                Ok(Err(error)) => {
                    *lane.issue.lock() = format!("Vosk: {error:#}");
                    lane.phase(Phase::Stopped);
                    return;
                }
                Err(error) => {
                    *lane.issue.lock() = format!("Vosk: {error}");
                    lane.phase(Phase::Stopped);
                    return;
                }
            },
            Err(error) => {
                *lane.issue.lock() = format!("Не удалось установить Vosk: {error:#}");
                lane.phase(Phase::Stopped);
                return;
            }
        }
    } else {
        // Prepare the RU/EN Vosk model opportunistically for cloud-STT failover.
        // Failure to initialize this optional backup must not stop Voice Kit.
        let language = if lane.inbound { "en" } else { "ru" }.to_owned();
        match crate::audio::local_asr::LocalAsr::install(&language).await {
            Ok(_) => match tokio::task::spawn_blocking(move || {
                crate::audio::local_asr::LocalAsr::open(&language)
            }).await {
                Ok(Ok(asr)) => Some(Arc::new(asr)),
                _ => None,
            },
            Err(_) => None,
        }
    };

    let local_argos = if cfg.s("/translation/provider") == "argos" {
        lane.phase(Phase::Connecting);
        match tokio::task::spawn_blocking(shared_argos_worker).await {
            Ok(Ok(worker)) => Some(worker),
            Ok(Err(error)) => {
                *lane.issue.lock() = format!("Argos: {error:#}");
                lane.phase(Phase::Stopped);
                return;
            }
            Err(error) => {
                *lane.issue.lock() = format!("Argos: {error}");
                lane.phase(Phase::Stopped);
                return;
            }
        }
    } else {
        None
    };

    let client = match Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(45))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            *lane.issue.lock() = format!("HTTP client: {error}");
            lane.phase(Phase::Stopped);
            return;
        }
    };

    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(6);
    let worker_cfg = cfg.clone();
    let worker_lane = lane.clone();
    let worker_client = client.clone();
    let worker_asr = local_asr.clone();
    let worker_argos = local_argos.clone();
    // A JoinSet owns the phrase worker. If the route is stopped and this future is
    // aborted, dropping the set also aborts any in-flight HTTP request.
    let mut workers = tokio::task::JoinSet::new();
    workers.spawn(async move {
        while let Some(pcm) = rx.recv().await {
            if !worker_lane.alive() {
                break;
            }
            worker_lane.phase(Phase::Connecting);
            match process_utterance(
                &worker_client,
                &worker_cfg,
                &worker_lane,
                &key,
                &pcm,
                speak,
                worker_asr.clone(),
                worker_argos.clone(),
            )
            .await
            {
                Ok(()) => {
                    worker_lane.issue.lock().clear();
                    worker_lane.finish();
                }
                Err(error) => {
                    let detail = format!("{error:#}");
                    *worker_lane.issue.lock() = detail.chars().take(240).collect();
                    worker_lane.finish();
                }
            }
            worker_lane.phase(Phase::Listening);
        }
    });

    let mut utterance = Vec::<u8>::with_capacity(SAMPLE_RATE as usize * 2 * 8);
    let mut last_audio = Instant::now();
    // Local capture already appends its configured VAD hangover to the queue.
    // Wait only briefly after that audio tail has drained before submitting a phrase.
    lane.phase(Phase::Listening);

    while lane.alive() {
        let incoming = lane.input.drain();
        if !incoming.is_empty() {
            utterance.extend_from_slice(&incoming);
            last_audio = Instant::now();
        }

        let silence_elapsed = last_audio.elapsed();
        let has_enough_audio = utterance.len() >= SAMPLE_RATE as usize * 2 / 4;
        let silence_done = silence_elapsed >= END_SILENCE;
        let hard_limit = utterance.len()
            >= SAMPLE_RATE as usize * 2 * MAX_UTTERANCE_SECONDS;

        if has_enough_audio && (silence_done || hard_limit) {
            let phrase = std::mem::take(&mut utterance);
            if let Err(error) = tx.try_send(phrase) {
                let message = match error {
                    mpsc::error::TrySendError::Full(_) => {
                        "Очередь обработки переполнена: фраза пропущена, чтобы не задерживать захват звука"
                    }
                    mpsc::error::TrySendError::Closed(_) => "Обработчик фраз остановлен",
                };
                *lane.issue.lock() = message.into();
            }
            last_audio = Instant::now();
        } else if !has_enough_audio && silence_done {
            utterance.clear();
        }

        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    if utterance.len() >= SAMPLE_RATE as usize * 2 / 4 {
        let _ = tx.try_send(utterance);
    }
    drop(tx);
    workers.abort_all();
}

async fn process_utterance(
    client: &Client,
    cfg: &Config,
    lane: &Lane,
    voicekit_key: &str,
    pcm: &[u8],
    speak: bool,
    local_asr: Option<Arc<crate::audio::local_asr::LocalAsr>>,
    local_argos: Option<Arc<Mutex<ArgosWorker>>>,
) -> Result<()> {
    let (original, source_language) = if cfg.s("/stt/provider") == "vosk" {
        let asr = local_asr.context("Локальная модель Vosk не загружена")?;
        let audio = pcm.to_vec();
        let text = tokio::task::spawn_blocking(move || asr.transcribe(&audio)).await??;
        (text, cfg.s(Config::source_path(lane.inbound)).to_owned())
    } else {
        let wav = pcm16_wav(pcm, SAMPLE_RATE);
        let part = multipart::Part::bytes(wav)
            .file_name("utterance.wav")
            .mime_str("audio/wav")?;
        let mut form = multipart::Form::new().part("audio", part);
        let requested_language = cfg.s(Config::source_path(lane.inbound));
        if !requested_language.is_empty() && requested_language != "auto" {
            form = form.text("language", language_code(requested_language));
        }
        let online = async {
            let response = client
                .post(format!("{VOICE_KIT}/v1/transcribe/sync"))
                .header("X-Api-Key", voicekit_key)
                .multipart(form)
                .send()
                .await
                .context("Запрос распознавания Voice Kit не выполнен")?;
            let transcription = json_response(response, "Распознавание Voice Kit").await?;
            let original = first_string(&transcription, &["transcript", "text"])
                .or_else(|| {
                    transcription["segments"].as_array().map(|segments| {
                        segments.iter()
                            .filter_map(|segment| segment["text"].as_str())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                })
                .unwrap_or_default()
                .trim()
                .to_owned();
            ensure!(!original.is_empty(), "Voice Kit вернул пустую расшифровку");
            let source_language = first_string(
                &transcription,
                &["language", "language_code", "source_language", "detected_language"],
            ).or_else(|| {
                transcription["segments"].as_array().and_then(|segments| {
                    segments.iter().find_map(|segment| first_string(segment, &["language", "language_code"]))
                })
            }).or_else(|| {
                let configured = cfg.s(Config::source_path(lane.inbound));
                (!configured.is_empty() && configured != "auto").then(|| configured.to_owned())
            }).unwrap_or_else(|| "auto".into());
            Ok::<_, anyhow::Error>((original, source_language))
        }.await;
        match online {
            Ok(result) => result,
            Err(primary) => {
                if let Some(asr) = local_asr.clone() {
                    let audio = pcm.to_vec();
                    let fallback = tokio::task::spawn_blocking(move || asr.transcribe(&audio)).await??;
                    if fallback.trim().is_empty() {
                        return Err(anyhow!("Voice Kit failed ({primary:#}); Vosk fallback returned empty text"));
                    }
                    let source = if lane.inbound { "en" } else { "ru" };
                    (fallback, source.to_owned())
                } else {
                    return Err(primary);
                }
            }
        }
    };

    if original.is_empty() {
        return Ok(());
    }

    let target_language = cfg.s(Config::target_path(lane.inbound));
    ensure!(!target_language.is_empty(), "Выберите язык перевода");

    // If recognition confirms that the utterance is already in its destination
    // language, discard it before translation and TTS (do not echo it back).
    if same_language(&source_language, target_language) {
        return Ok(());
    }

    let translated = translate(
        client,
        cfg,
        &original,
        &source_language,
        target_language,
        local_argos,
    ).await?;
    ensure!(!translated.trim().is_empty(), "Сервис перевода вернул пустой результат");
    ensure!(
        normalized_text(&original) != normalized_text(translated.trim()),
        "Перевод совпал с оригиналом; оригинальная фраза не будет показана или озвучена как перевод"
    );

    lane.language_fragment(true, &original, "", &source_language);
    lane.language_fragment(false, translated.trim(), "", &source_language);

    if speak {
        let audio = match synthesize(
            client,
            cfg,
            voicekit_key,
            translated.trim(),
            target_language,
        )
        .await {
            Ok(audio) => audio,
            Err(primary) if cfg.s("/tts/provider") == "voicekit" => {
                synthesize_rhvoice(translated.trim(), target_language)
                    .await
                    .map_err(|fallback| anyhow!(
                        "Voice Kit TTS failed ({primary}); RHVoice fallback failed ({fallback})"
                    ))?
            }
            Err(error) => return Err(error),
        };
        if !audio.is_empty() {
            lane.play(&audio);
        }
    }
    Ok(())
}

async fn translate(
    client: &Client,
    cfg: &Config,
    text: &str,
    source: &str,
    target: &str,
    local_argos: Option<Arc<Mutex<ArgosWorker>>>,
) -> Result<String> {
    match cfg.s("/translation/provider") {
        // Keep the legacy MyMemory option available, including its established
        // local Argos fallback. The three new providers report their own errors
        // rather than silently switching translation engines.
        "mymemory" => match translate_mymemory(client, text, source, target).await {
            Ok(result) => Ok(result),
            Err(primary) => translate_local_argos_fallback(local_argos, text, source, target)
                .await
                .map_err(|fallback| anyhow!("MyMemory failed ({primary}); Argos fallback failed ({fallback})")),
        },
        "argos" => translate_argos(local_argos, text, source, target).await,
        "simplytranslate" => translate_simplytranslate(client, text, source, target).await,
        "google" => translate_google(client, text, source, target).await,
        "reverso" => translate_reverso(client, text, source, target).await,
        provider => bail!("Неизвестный переводчик: {provider}"),
    }
}

async fn translate_local_argos_fallback(
    worker: Option<Arc<Mutex<ArgosWorker>>>,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let worker = match worker {
        Some(worker) => worker,
        None => tokio::task::spawn_blocking(shared_argos_worker).await??,
    };
    // "auto" is only used for incoming cloud-detected speech. The local backup
    // uses the configured default source language (English) for Argos RU/EN pairs.
    let local_source = if source.trim().eq_ignore_ascii_case("auto") {
        "en"
    } else {
        source
    };
    translate_argos(Some(worker), text, local_source, target).await
}

async fn translate_simplytranslate(
    client: &Client,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let from = simply_language_code(source);
    let to = simply_language_code(target);
    ensure!(!to.is_empty(), "Выберите язык перевода");

    let response = client
        .post(SIMPLYTRANSLATE)
        .timeout(Duration::from_secs(20))
        .json(&json!({
            "text": text,
            "from": from,
            "to": to
        }))
        .send()
        .await
        .context("Запрос SimplyTranslate AI не выполнен")?;
    let value = json_response(response, "SimplyTranslate AI").await?;
    simply_translation_text(&value)
}

async fn translate_google(
    client: &Client,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let from = google_language_code(source);
    let to = google_language_code(target);
    ensure!(!to.is_empty(), "Выберите язык перевода");

    let response = client
        .get(GOOGLE_TRANSLATE)
        .timeout(Duration::from_secs(20))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36",
        )
        .query(&[
            ("client", "gtx"),
            ("sl", from.as_str()),
            ("tl", to.as_str()),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .await
        .context("Запрос Google Translate не выполнен")?;
    let value = json_response(response, "Google Translate").await?;
    google_translation_text(&value)
}

async fn translate_reverso(
    client: &Client,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let from = reverso_language_code(source);
    let to = reverso_language_code(target);
    ensure!(!to.is_empty(), "Выберите язык перевода");

    let response = client
        .post(REVERSO_TRANSLATE)
        .timeout(Duration::from_secs(20))
        .header("User-Agent", "Mozilla/5.0")
        .header("Origin", "https://www.reverso.net")
        .header("Referer", "https://www.reverso.net/")
        .json(&json!({
            "input": text,
            "from": from,
            "to": to,
            "format": "text",
            "options": {
                "sentenceSplitter": false,
                "origin": "translation.web",
                "contextResults": false,
                "languageDetection": true
            }
        }))
        .send()
        .await
        .context("Запрос Reverso не выполнен")?;
    let value = json_response(response, "Reverso").await?;
    reverso_translation_text(&value)
}

fn simply_translation_text(value: &Value) -> Result<String> {
    let translated = first_string(value, &["result", "translation", "text"])
        .context("SimplyTranslate AI не вернул перевод")?;
    Ok(translated)
}

fn reverso_translation_text(value: &Value) -> Result<String> {
    let translated = value["translation"]
        .as_array()
        .and_then(|items| items.first())
        .and_then(Value::as_str)
        .or_else(|| value["translation"].as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .context("Reverso не вернул перевод")?;
    Ok(translated.to_owned())
}

fn simply_language_code(language: &str) -> String {
    match language.trim().to_ascii_lowercase().as_str() {
        "" => "auto".into(),
        "zh-hans" | "zh-cn" => "zh-cn".into(),
        "zh-hant" | "zh-tw" => "zh-tw".into(),
        _ => language_code(language),
    }
}

fn google_language_code(language: &str) -> String {
    match language.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => "auto".into(),
        "zh-hans" | "zh-cn" => "zh-CN".into(),
        "zh-hant" | "zh-tw" => "zh-TW".into(),
        "pt-br" => "pt".into(),
        _ => language_code(language),
    }
}

fn reverso_language_code(language: &str) -> String {
    let normalized = language.trim().to_ascii_lowercase();
    match normalized.split(['-', '_']).next().unwrap_or("") {
        "ar" => "ara",
        "de" => "ger",
        "en" => "eng",
        "es" => "spa",
        "fr" => "fra",
        "it" => "ita",
        "ja" => "jpn",
        "ko" => "kor",
        "nl" => "dut",
        "pl" => "pol",
        "pt" => "por",
        "ru" => "rus",
        "zh" => "chi",
        "uk" => "ukr",
        "tr" => "tur",
        "sv" => "swe",
        "fi" => "fin",
        "cs" => "cze",
        "da" => "dan",
        "no" => "nor",
        "el" => "gre",
        "he" => "heb",
        "hu" => "hun",
        "ro" => "rum",
        "sk" => "slo",
        "bg" => "bul",
        "hr" => "hrv",
        "sr" => "srp",
        "auto" | "" => "eng",
        other => other,
    }
    .to_owned()
}

fn google_translation_text(value: &Value) -> Result<String> {
    let segments = value[0]
        .as_array()
        .context("Google Translate вернул неожиданный формат ответа")?;
    let translated = segments
        .iter()
        .filter_map(|segment| segment.get(0).and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("")
        .trim()
        .to_owned();
    ensure!(!translated.is_empty(), "Google Translate не вернул перевод");
    Ok(translated)
}

async fn translate_argos(
    worker: Option<Arc<Mutex<ArgosWorker>>>,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let worker = worker.context("Локальный обработчик Argos не запущен")?;
    let from = language_code(source);
    let to = language_code(target);
    ensure!(
        !from.is_empty() && from != "auto" && !to.is_empty(),
        "Для Argos укажи исходный язык и язык перевода"
    );
    if from == to {
        return Ok(text.to_owned());
    }
    let text = text.to_owned();
    tokio::task::spawn_blocking(move || worker.lock().translate(&from, &to, &text)).await?
}

async fn translate_mymemory(
    client: &Client,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let from = if source.is_empty() || source == "auto" {
        "autodetect".to_owned()
    } else {
        language_code(source)
    };
    let to = language_code(target);
    ensure!(!to.is_empty(), "Выберите язык перевода");
    if from == to {
        return Ok(text.to_owned());
    }

    let pieces = split_utf8(text, 450);
    let mut translated = Vec::with_capacity(pieces.len());
    let langpair = format!("{from}|{to}");
    for piece in pieces {
        let response = client
            .get(MYMEMORY)
            .query(&[("q", piece.as_str()), ("langpair", langpair.as_str())])
            .send()
            .await
            .context("Запрос MyMemory не выполнен")?;
        let value = json_response(response, "Перевод MyMemory").await?;
        let status = value["responseStatus"]
            .as_i64()
            .or_else(|| value["responseStatus"].as_str()?.parse().ok())
            .unwrap_or(200);
        if status != 200 {
            let detail = value["responseDetails"].as_str().unwrap_or("Translation rejected");
            bail!("MyMemory: {}", detail.chars().take(180).collect::<String>());
        }
        let result = value["responseData"]["translatedText"]
            .as_str()
            .unwrap_or("")
            .trim();
        ensure!(!result.is_empty(), "MyMemory не вернул перевод");
        translated.push(result.to_owned());
    }
    Ok(translated.join(" "))
}

async fn synthesize(
    client: &Client,
    cfg: &Config,
    voicekit_key: &str,
    text: &str,
    language: &str,
) -> Result<Vec<u8>> {
    match cfg.s("/tts/provider") {
        "rhvoice" => {
            ensure!(
                Config::rhvoice_tts_supports(language),
                "RHVoice не поддерживает язык {language}; выбери Voice Kit или отключи озвучку"
            );
            synthesize_rhvoice(text, language).await
        }
        _ => synthesize_voicekit(client, cfg, voicekit_key, text, language).await,
    }
}

async fn synthesize_voicekit(
    client: &Client,
    cfg: &Config,
    key: &str,
    text: &str,
    language: &str,
) -> Result<Vec<u8>> {
    ensure!(
        Config::voicekit_tts_supports(language),
        "Voice Kit TTS does not support target language {language}"
    );
    let voice = cfg.s("/voicekit/voice");
    let voice = if voice.is_empty() { "preset_anna" } else { voice };
    let response = client
        .post(format!("{VOICE_KIT}/v1/synthesize"))
        .header("X-Api-Key", key)
        .json(&json!({
            "text": text.chars().take(5000).collect::<String>(),
            "voice": voice,
            "format": "wav",
            "sample_rate": OUTPUT_RATE,
            "language": language_code(language)
        }))
        .send()
        .await
        .context("Запрос озвучки Voice Kit не выполнен")?;
    let audio = response_bytes(response, "Озвучка Voice Kit").await?;
    wav_to_pcm24k(&audio)
}
async fn synthesize_rhvoice(text: &str, language: &str) -> Result<Vec<u8>> {
    let locale = match language_code(language).as_str() {
        "ru" => "ru",
        "en" => "en",
        "pt" => "pt",
        "uk" => "uk",
        "pl" => "pl",
        "ka" => "ka",
        "tt" => "tt",
        "ky" => "ky",
        "eo" => "eo",
        "mk" => "mk",
        "sq" => "sq",
        _ => bail!("RHVoice не поддерживает язык {language}"),
    };
    let text = text.to_owned();
    let audio = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        let dir = tempfile::tempdir()?;
        let text_path = dir.path().join("speech.txt");
        let wav_path = dir.path().join("speech.wav");
        fs::write(&text_path, text)?;

        let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$culture = $env:VRCLT_TTS_CULTURE
$v = $s.GetInstalledVoices() | Where-Object {
    $_.VoiceInfo.Culture.Name.StartsWith($culture, [System.StringComparison]::OrdinalIgnoreCase) -and
    ($_.VoiceInfo.Name -match 'RHVoice|Bdl' -or $_.VoiceInfo.Description -match 'RHVoice')
} | Select-Object -First 1
if ($null -eq $v) { throw "Не найден голос RHVoice для языка $culture. Установи голос RHVoice." }
$s.SelectVoice($v.VoiceInfo.Name)
$s.SetOutputToWaveFile($env:VRCLT_TTS_WAV)
$phrase = [System.IO.File]::ReadAllText($env:VRCLT_TTS_TEXT, [System.Text.Encoding]::UTF8)
$s.Speak($phrase)
$s.Dispose()
"#;
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("VRCLT_TTS_CULTURE", locale)
            .env("VRCLT_TTS_TEXT", &text_path)
            .env("VRCLT_TTS_WAV", &wav_path)
            .output()
            .context("Не удалось запустить Windows SAPI")?;
        ensure!(
            status.status.success(),
            "RHVoice/SAPI: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        );
        let wav = fs::read(&wav_path).context("RHVoice не создал WAV-файл")?;
        wav_to_pcm24k(&wav)
    }).await??;
    Ok(audio)
}

async fn json_response(response: reqwest::Response, service: &str) -> Result<Value> {
    let status = response.status();
    let body = response.bytes().await?;
    if !status.is_success() {
        let detail = String::from_utf8_lossy(&body);
        bail!("{service} HTTP {status}: {}", detail.chars().take(220).collect::<String>());
    }
    serde_json::from_slice(&body).with_context(|| format!("{service} returned invalid JSON"))
}

async fn response_bytes(response: reqwest::Response, service: &str) -> Result<Vec<u8>> {
    let status = response.status();
    let body = response.bytes().await?;
    if !status.is_success() {
        let detail = String::from_utf8_lossy(&body);
        bail!("{service} HTTP {status}: {}", detail.chars().take(220).collect::<String>());
    }
    ensure!(!body.is_empty(), "{service}: сервер не вернул аудио");
    Ok(body.to_vec())
}

fn first_string(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value[*key].as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn language_code(language: &str) -> String {
    let normalized = language.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "zh-hans" | "zh-hant" | "zh-cn" | "zh-tw" => "zh".into(),
        "pt-br" | "pt-pt" => "pt".into(),
        "fil" => "tl".into(),
        _ => normalized.split(['-', '_']).next().unwrap_or("").to_owned(),
    }
}

fn normalized_text(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn same_language(source: &str, target: &str) -> bool {
    let canonical = |language: &str| {
        let value = language.trim().to_ascii_lowercase();
        match value.as_str() {
            "russian" | "русский" | "русский язык" => "ru".to_owned(),
            "english" | "английский" | "английский язык" => "en".to_owned(),
            _ => language_code(&value),
        }
    };
    let from = canonical(source);
    let to = canonical(target);
    !from.is_empty() && from != "auto" && from == to
}

fn split_utf8(text: &str, max_bytes: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for word in text.split_inclusive(char::is_whitespace) {
        if current.len() + word.len() > max_bytes && !current.is_empty() {
            pieces.push(std::mem::take(&mut current));
        }
        if word.len() > max_bytes {
            if !current.is_empty() {
                pieces.push(std::mem::take(&mut current));
            }
            let mut part = String::new();
            for ch in word.chars() {
                if part.len() + ch.len_utf8() > max_bytes {
                    pieces.push(std::mem::take(&mut part));
                }
                part.push(ch);
            }
            if !part.is_empty() {
                current.push_str(&part);
            }
        } else {
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

fn pcm16_wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let data_len = (pcm.len() & !1) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&pcm[..data_len as usize]);
    wav
}

fn wav_to_pcm24k(wav: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        wav.len() >= 44 && &wav[..4] == b"RIFF" && &wav[8..12] == b"WAVE",
        "Voice Kit вернул неподдерживаемый WAV"
    );
    let mut pos = 12;
    let (mut encoding, mut channels, mut sample_rate, mut bits) = (0_u16, 0_u16, 0_u32, 0_u16);
    let mut data = None;
    while pos + 8 <= wav.len() {
        let id = &wav[pos..pos + 4];
        let size = u32::from_le_bytes(wav[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let start = pos + 8;
        let end = start.saturating_add(size).min(wav.len());
        if end > wav.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            encoding = u16::from_le_bytes(wav[start..start + 2].try_into().unwrap());
            channels = u16::from_le_bytes(wav[start + 2..start + 4].try_into().unwrap());
            sample_rate = u32::from_le_bytes(wav[start + 4..start + 8].try_into().unwrap());
            bits = u16::from_le_bytes(wav[start + 14..start + 16].try_into().unwrap());
        } else if id == b"data" {
            data = Some(&wav[start..end]);
        }
        pos = end + (size & 1);
    }
    ensure!(channels > 0 && sample_rate > 0, "В WAV отсутствует блок формата");
    ensure!(
        encoding == 1 && bits == 16,
        "Поддерживается только 16-битный PCM WAV"
    );
    let source = data.context("В WAV отсутствуют аудиоданные")?;
    let samples: Vec<i16> = source
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let mono: Vec<i16> = if channels == 1 {
        samples
    } else {
        samples
            .chunks_exact(channels as usize)
            .map(|frame| {
                (frame.iter().map(|sample| i32::from(*sample)).sum::<i32>()
                    / i32::from(channels)) as i16
            })
            .collect()
    };
    if sample_rate == OUTPUT_RATE {
        let mut out = Vec::with_capacity(mono.len() * 2);
        for sample in mono {
            out.extend_from_slice(&sample.to_le_bytes());
        }
        return Ok(out);
    }

    let output_len = ((mono.len() as u64 * u64::from(OUTPUT_RATE))
        / u64::from(sample_rate)) as usize;
    ensure!(output_len > 0, "Voice Kit не вернул аудиоданные");
    let mut out = Vec::with_capacity(output_len * 2);
    for index in 0..output_len {
        let position = index as f64 * f64::from(sample_rate) / f64::from(OUTPUT_RATE);
        let left = position.floor() as usize;
        let right = (left + 1).min(mono.len().saturating_sub(1));
        let fraction = (position - left as f64) as f32;
        let a = *mono.get(left).unwrap_or(&0) as f32;
        let b = *mono.get(right).unwrap_or(&0) as f32;
        let value = (a + (b - a) * fraction).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_translation_is_suppressed_even_when_language_detection_is_unknown() {
        assert_eq!(normalized_text("Hello, WORLD!"), normalized_text("hello world"));
        assert_ne!(normalized_text("Hello"), normalized_text("Привет"));
    }

    #[test]
    fn same_language_is_skipped_for_codes_and_detected_language_names() {
        assert!(same_language("ru-RU", "ru"));
        assert!(same_language("Russian", "ru"));
        assert!(same_language("Русский язык", "ru"));
        assert!(same_language("English", "en"));
        assert!(!same_language("auto", "ru"));
        assert!(!same_language("en", "ru"));
    }

    #[test]
    fn wav_header_has_expected_pcm_format() {
        let pcm = [1_i16, -2, 300].map(i16::to_le_bytes).concat();
        let wav = pcm16_wav(&pcm, SAMPLE_RATE);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), SAMPLE_RATE);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        assert_eq!(wav_to_pcm24k(&pcm16_wav(&pcm, OUTPUT_RATE)).unwrap(), pcm);
    }

    #[test]
    fn parses_google_translation_segments() {
        let response = serde_json::json!([
            [["Hey ", "Hello ", null, null, 1], ["bro!", "friend!", null, null, 1]],
            null,
            "en"
        ]);
        assert_eq!(google_translation_text(&response).unwrap(), "Hey bro!");
    }

    #[test]
    fn parses_simplytranslate_and_reverso_responses() {
        let simply = serde_json::json!({"result":"Привет, бро!"});
        let reverso = serde_json::json!({"translation":["Привет, бро!"]});
        assert_eq!(simply_translation_text(&simply).unwrap(), "Привет, бро!");
        assert_eq!(reverso_translation_text(&reverso).unwrap(), "Привет, бро!");
    }

    #[test]
    fn maps_reverso_language_codes() {
        assert_eq!(reverso_language_code("en-US"), "eng");
        assert_eq!(reverso_language_code("ru"), "rus");
        assert_eq!(reverso_language_code("de-DE"), "ger");
        assert_eq!(reverso_language_code("auto"), "eng");
    }

    #[test]
    fn keeps_chinese_variants_for_google_and_simplytranslate() {
        assert_eq!(google_language_code("zh-Hant"), "zh-TW");
        assert_eq!(simply_language_code("zh-Hans"), "zh-cn");
    }

    #[test]
    fn mymemory_chunks_never_split_utf8_codepoints() {
        let source = "я".repeat(300);
        let chunks = split_utf8(&source, 450);
        assert!(chunks.iter().all(|chunk| chunk.len() <= 450));
        assert_eq!(chunks.concat(), source);
    }
}

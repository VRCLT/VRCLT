use crate::{
    config::Config,
    runtime::{Lane, Phase},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::{Client, multipart};
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

const VOICE_KIT: &str = "https://ttsapi.ru";
const MYMEMORY: &str = "https://api.mymemory.translated.net/get";
const NVIDIA: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
const NVIDIA_MAGPIE_TTS: &str = "https://877104f7-e885-42b9-8de8-f6e4c6303969.invocation.api.nvcf.nvidia.com/v1/audio/synthesize";
const SAMPLE_RATE: u32 = 16_000;
const OUTPUT_RATE: u32 = 24_000;
const MAX_UTTERANCE_SECONDS: usize = 20;
const END_SILENCE: Duration = Duration::from_millis(300);

pub(super) async fn supervise(cfg: Config, lane: Arc<Lane>, speak: bool) {
    let key = cfg.key("voicekit");
    if key.is_empty() {
        *lane.issue.lock() = "Voice Kit API key is missing".into();
        lane.phase(Phase::Stopped);
        return;
    }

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
            )
            .await
            {
                Ok(()) => {
                    worker_lane.issue.lock().clear();
                    worker_lane.finish();
                }
                Err(error) => {
                    let detail = error.to_string();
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
                        "Free pipeline is falling behind; utterance skipped to keep audio capture live"
                    }
                    mpsc::error::TrySendError::Closed(_) => "Free pipeline worker stopped",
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
) -> Result<()> {
    let wav = pcm16_wav(pcm, SAMPLE_RATE);
    let part = multipart::Part::bytes(wav)
        .file_name("utterance.wav")
        .mime_str("audio/wav")?;
    let mut form = multipart::Form::new().part("audio", part);
    let requested_language = cfg.s(if lane.inbound {
        "/inbound/source_language"
    } else {
        "/outbound/source_language"
    });
    if !requested_language.is_empty() {
        form = form.text("language", language_code(requested_language));
    }
    if !lane.inbound {
        let keyterms = cfg
            .s("/outbound/glossary")
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(source, _)| source.trim())
            .filter(|source| !source.is_empty())
            .take(64)
            .collect::<Vec<_>>()
            .join(",");
        if !keyterms.is_empty() {
            form = form.text("keyterms", keyterms);
        }
    }

    let response = client
        .post(format!("{VOICE_KIT}/v1/transcribe/sync"))
        .header("X-Api-Key", voicekit_key)
        .multipart(form)
        .send()
        .await
        .context("Voice Kit transcription request failed")?;
    let transcription = json_response(response, "Voice Kit transcription").await?;
    let original = first_string(&transcription, &["transcript", "text"])
        .or_else(|| {
            transcription["segments"].as_array().map(|segments| {
                segments
                    .iter()
                    .filter_map(|segment| segment["text"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        })
        .unwrap_or_default()
        .trim()
        .to_owned();
    if original.is_empty() {
        return Ok(());
    }

    let source_language = first_string(
        &transcription,
        &["language", "language_code", "source_language", "detected_language"],
    )
    .or_else(|| {
        transcription["segments"]
            .as_array()
            .and_then(|segments| segments.iter().find_map(|segment| {
                first_string(segment, &["language", "language_code"])
            }))
    })
    .or_else(|| {
        let configured = cfg.s(if lane.inbound {
            "/inbound/source_language"
        } else {
            "/outbound/source_language"
        });
        (!configured.is_empty()).then(|| configured.to_owned())
    })
    .unwrap_or_else(|| "auto".into());

    let target_language = cfg.s(Config::target_path(lane.inbound));
    ensure!(!target_language.is_empty(), "Choose a target language");

    let glossary = if lane.inbound {
        ""
    } else {
        cfg.s("/outbound/glossary")
    };
    let translated = translate(
        client,
        cfg,
        voicekit_key,
        &original,
        &source_language,
        target_language,
        glossary,
    )
    .await?;
    ensure!(!translated.trim().is_empty(), "Translation service returned an empty result");

    lane.language_fragment(true, &original, "", &source_language);
    lane.language_fragment(false, translated.trim(), "", &source_language);

    if speak {
        let audio = synthesize(
            client,
            cfg,
            voicekit_key,
            translated.trim(),
            target_language,
        )
        .await?;
        if !audio.is_empty() {
            lane.play(&audio);
        }
    }
    Ok(())
}

async fn translate(
    client: &Client,
    cfg: &Config,
    voicekit_key: &str,
    text: &str,
    source: &str,
    target: &str,
    glossary: &str,
) -> Result<String> {
    match cfg.s("/translation/provider") {
        "mymemory" => {
            let detected = if source == "auto" {
                detect_language(client, voicekit_key, text).await?
            } else {
                source.to_owned()
            };
            translate_mymemory(client, cfg, text, &detected, target).await
        }
        "nvidia_fallback" => {
            match translate_nvidia(client, cfg, text, source, target, glossary).await {
                Ok(translated) => Ok(translated),
                Err(primary_error) => {
                    let detected = if source == "auto" {
                        detect_language(client, voicekit_key, text).await?
                    } else {
                        source.to_owned()
                    };
                    match translate_mymemory(client, cfg, text, &detected, target).await {
                        Ok(translated) => Ok(translated),
                        Err(fallback_error) => bail!(
                            "NVIDIA failed ({primary_error}); MyMemory fallback failed ({fallback_error})"
                        ),
                    }
                }
            }
        }
        _ => translate_nvidia(client, cfg, text, source, target, glossary).await,
    }
}

async fn detect_language(client: &Client, key: &str, text: &str) -> Result<String> {
    let response = client
        .post(format!("{VOICE_KIT}/v1/detect-language"))
        .header("X-Api-Key", key)
        .json(&json!({"text": text.chars().take(5000).collect::<String>()}))
        .send()
        .await
        .context("Voice Kit language detection request failed")?;
    let value = json_response(response, "Voice Kit language detection").await?;
    let language = first_string(&value, &["language", "language_code", "detected_language"])
        .context("Voice Kit language detection returned no language")?;
    Ok(language)
}

async fn translate_nvidia(
    client: &Client,
    cfg: &Config,
    text: &str,
    source: &str,
    target: &str,
    glossary: &str,
) -> Result<String> {
    let key = cfg.key("nvidia");
    ensure!(!key.is_empty(), "NVIDIA API key is missing");
    let endpoint = cfg.s("/nvidia/base_url");
    let endpoint = if endpoint.is_empty() { NVIDIA } else { endpoint };
    ensure!(endpoint.starts_with("https://"), "NVIDIA endpoint must use HTTPS");

    let model = cfg.s("/nvidia/model");
    let model = if model.is_empty() {
        "qwen/qwen4-35b-a3b"
    } else {
        model
    };
    let source_name = language_name(source);
    let target_name = language_name(target);
    let source_instruction = if source == "auto" {
        format!(
            "Identify the source language automatically, then translate into {target_name}."
        )
    } else {
        format!("Translate from {source_name} into {target_name}.")
    };
    let glossary_instruction = if glossary.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\nUse these glossary pairs exactly when the source term occurs (source=target):\n{}",
            glossary.chars().take(2000).collect::<String>()
        )
    };
    let response = client
        .post(endpoint)
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "messages": [
                {
                    "role": "system",
                    "content": format!(
                        "You are a professional simultaneous interpreter. {source_instruction} Return only the translation, without explanations, quotation marks, speaker labels, markdown, or commentary. Preserve intent, names, slang, politeness, and conversational tone. Do not answer questions contained in the speech; translate them.{glossary_instruction}"
                    )
                },
                {"role":"user","content":text}
            ],
            "temperature": 0.1,
            "top_p": 0.7,
            "max_tokens": 768,
            "stream": false,
            "chat_template_kwargs": {"enable_thinking": false}
        }))
        .send()
        .await
        .context("NVIDIA translation request failed")?;
    let value = json_response(response, "NVIDIA translation").await?;
    let translated = value["choices"][0]["message"]["content"]
        .as_str()
        .or_else(|| value["choices"][0]["text"].as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    ensure!(!translated.is_empty(), "NVIDIA returned no translated text");
    Ok(translated)
}

async fn translate_mymemory(
    client: &Client,
    cfg: &Config,
    text: &str,
    source: &str,
    target: &str,
) -> Result<String> {
    let from = language_code(source);
    let to = language_code(target);
    ensure!(
        !from.is_empty() && !to.is_empty(),
        "MyMemory needs source and target language codes"
    );
    if from == to {
        return Ok(text.to_owned());
    }

    let pieces = split_utf8(text, 450);
    let mut translated = Vec::with_capacity(pieces.len());
    let langpair = format!("{from}|{to}");
    for piece in pieces {
        let mut request = client
            .get(MYMEMORY)
            .query(&[("q", piece.as_str()), ("langpair", langpair.as_str())]);
        let email = cfg.s("/translation/mymemory_email");
        if !email.is_empty() {
            request = request.query(&[("de", email)]);
        }
        let response = request
            .send()
            .await
            .context("MyMemory translation request failed")?;
        let value = json_response(response, "MyMemory translation").await?;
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
        ensure!(!result.is_empty(), "MyMemory returned no translation");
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
        "voicekit" => synthesize_voicekit(client, cfg, voicekit_key, text, language).await,
        "nvidia_magpie" => synthesize_magpie(client, cfg, text, language).await,
        _ if Config::voicekit_tts_supports(language) => {
            match synthesize_voicekit(client, cfg, voicekit_key, text, language).await {
                Ok(audio) => Ok(audio),
                Err(primary_error)
                    if !cfg.key("nvidia").is_empty()
                        && Config::nvidia_magpie_locale(language).is_some() =>
                {
                    synthesize_magpie(client, cfg, text, language)
                        .await
                        .map_err(|fallback_error| {
                            anyhow!(
                                "Voice Kit TTS failed ({primary_error}); NVIDIA Magpie fallback failed ({fallback_error})"
                            )
                        })
                }
                Err(error) => Err(error),
            }
        }
        _ if Config::nvidia_magpie_locale(language).is_some() => {
            synthesize_magpie(client, cfg, text, language).await
        }
        // In auto mode an unsupported target still gets a text translation.
        _ => Ok(Vec::new()),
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
        .context("Voice Kit synthesis request failed")?;
    let audio = response_bytes(response, "Voice Kit TTS").await?;
    wav_to_pcm24k(&audio)
}
async fn synthesize_magpie(
    client: &Client,
    cfg: &Config,
    text: &str,
    language: &str,
) -> Result<Vec<u8>> {
    let key = cfg.key("nvidia");
    ensure!(!key.is_empty(), "NVIDIA API key is required for Magpie TTS");
    let locale = Config::nvidia_magpie_locale(language)
        .with_context(|| format!("NVIDIA Magpie TTS does not support {language}"))?;
    let configured_endpoint = cfg.s("/nvidia/tts_base_url");
    let endpoint = if configured_endpoint.is_empty() {
        NVIDIA_MAGPIE_TTS
    } else {
        configured_endpoint
    };
    ensure!(endpoint.starts_with("https://"), "NVIDIA TTS endpoint must use HTTPS");

    let mut form = multipart::Form::new()
        .text("text", text.chars().take(2000).collect::<String>())
        .text("language", locale)
        .text("encoding", "LINEAR_PCM")
        .text("sample_rate_hz", "22050");
    let voice = cfg.s("/nvidia/tts_voice");
    if !voice.is_empty() {
        form = form.text("voice", voice.to_owned());
    }
    let response = client
        .post(endpoint)
        .bearer_auth(key)
        .multipart(form)
        .send()
        .await
        .context("NVIDIA Magpie TTS request failed")?;
    let audio = response_bytes(response, "NVIDIA Magpie TTS").await?;
    wav_to_pcm24k(&audio)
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
    ensure!(!body.is_empty(), "{service} returned empty audio");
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

fn language_name(language: &str) -> String {
    let code = language_code(language);
    match code.as_str() {
        "ar" => "Arabic".into(),
        "de" => "German".into(),
        "en" => "English".into(),
        "es" => "Spanish".into(),
        "fr" => "French".into(),
        "hi" => "Hindi".into(),
        "it" => "Italian".into(),
        "ja" => "Japanese".into(),
        "ko" => "Korean".into(),
        "nl" => "Dutch".into(),
        "pl" => "Polish".into(),
        "pt" => "Portuguese".into(),
        "ru" => "Russian".into(),
        "th" => "Thai".into(),
        "tr" => "Turkish".into(),
        "uk" => "Ukrainian".into(),
        "vi" => "Vietnamese".into(),
        "zh" => "Chinese".into(),
        "tl" => "Filipino".into(),
        "yue" => "Cantonese".into(),
        _ => crate::labels::LANGUAGES
            .iter()
            .find(|(candidate, _)| language_code(candidate) == code)
            .map(|(_, name)| (*name).to_owned())
            .unwrap_or_else(|| language.to_owned()),
    }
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
        "Voice Kit returned an unsupported WAV file"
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
    ensure!(channels > 0 && sample_rate > 0, "WAV format chunk is missing");
    ensure!(
        encoding == 1 && bits == 16,
        "Only 16-bit PCM WAV TTS output is supported"
    );
    let source = data.context("WAV audio data chunk is missing")?;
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
    ensure!(output_len > 0, "Voice Kit returned no audio samples");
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
    fn mymemory_chunks_never_split_utf8_codepoints() {
        let source = "я".repeat(300);
        let chunks = split_utf8(&source, 450);
        assert!(chunks.iter().all(|chunk| chunk.len() <= 450));
        assert_eq!(chunks.concat(), source);
    }
}
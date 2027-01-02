//! Speaks translations in the user's own voice, from a short recording that stays on
//! this PC: the Base model of Qwen3-TTS, run by llama.cpp.
use super::{CLIENT, endpoint, lane::loudest, speaker::language, speaker::longest, store::Role};
use crate::config::Config;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::json;
use std::path::Path;

pub const MINE: &str = "qwen3-tts-mine";
/// The model makes this many pieces of sound a second.
const FRAMES: f64 = 12.5;

/// Whether there is a recording of the user's voice.
pub fn recorded(cfg: &Config) -> bool {
    let file = cfg.s("/local/my_voice");
    !file.is_empty() && Path::new(file).is_file()
}
/// A recorded WAV brought to a steady level, or `None` if nobody can be heard in it.
pub fn leveled(mut wav: Vec<u8>) -> Option<Vec<u8>> {
    let pcm = wav.get_mut(44..)?;
    if loudest(pcm) < 100. {
        return None;
    }
    let sample = |b: &[u8]| i16::from_le_bytes([b[0], b[1]]);
    let peak = pcm
        .chunks_exact(2)
        .map(|b| sample(b).unsigned_abs())
        .max()?;
    let gain = 23_000. / f32::from(peak.max(1));
    for b in pcm.chunks_exact_mut(2) {
        let louder = (f32::from(sample(b)) * gain) as i16;
        b.copy_from_slice(&louder.to_le_bytes());
    }
    Some(wav)
}

/// Speaks `text` as 24 kHz mono 16-bit PCM. Without text it only loads the model,
/// which takes long the first time on a graphics card.
pub async fn speak(
    cfg: &Config,
    text: &str,
    code: &str,
    play: &mut (dyn FnMut(&[u8]) + Send),
) -> Result<()> {
    let warming = text.trim().is_empty();
    let text = if warming { "OK." } else { text };
    let recording =
        std::fs::read(cfg.s("/local/my_voice")).context("Your voice is not registered yet")?;
    let to = endpoint(cfg, Role::Voice).await?;
    let mut answer = CLIENT
        .post(format!("{}/audio/speech", to.url))
        .bearer_auth(&to.key)
        .json(&json!({
            "model": to.model,
            "input": text,
            "lang": language(code).context("The local voice does not speak this language")?,
            "speaker_ref_b64": STANDARD.encode(recording),
            "response_format": "pcm",
            "stream_format": "audio",
            "n_predict": (longest(text) * FRAMES).ceil() as u32,
        }))
        .send()
        .await
        .map_err(|e| e.without_url())?;
    let status = answer.status();
    if !status.is_success() {
        let detail: String = answer.text().await?.chars().take(160).collect();
        bail!("The local voice could not speak: {status} {detail}");
    }
    let kind = answer.headers().get("content-type");
    ensure!(
        kind.and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("rate=24000")),
        "The local voice sent an unknown sound"
    );
    // A sample may be split between two parts.
    let mut rest = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|e| e.without_url())? {
        rest.extend_from_slice(&part);
        let whole = rest.len() & !1;
        if !warming {
            play(&rest[..whole]);
        }
        rest.drain(..whole);
    }
    Ok(())
}

/// Plays speech on the default output of Windows, and waits for its end.
pub fn play(pcm: &[u8]) -> Result<()> {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT};
    let wav = super::wav(pcm, 24_000);
    // SAFETY: the sound is played before this returns, so the buffer outlives it.
    let played = unsafe {
        PlaySoundW(
            wav.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_NODEFAULT,
        )
    };
    ensure!(played != 0, "Windows could not play the sample");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_leveled_and_silence_is_refused() {
        let wav = |level: i16| super::super::wav(&level.to_le_bytes().repeat(48_000), 48_000);
        assert_eq!(leveled(wav(5)), None);
        assert_eq!(leveled(vec![]), None);
        let out = leveled(wav(-1_000)).unwrap();
        assert_eq!(out[..44], wav(0)[..44]);
        assert_eq!(out[44..46], (-23_000i16).to_le_bytes());
    }

    #[test]
    fn my_voice_speaks_only_once_it_is_registered() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.data["local"]["folder"] = dir.path().to_str().unwrap().into();
        cfg.data["local"]["voice"] = MINE.into();
        assert_eq!(cfg.local_voice(), MINE);
        for m in [MINE, "llama.cpp"] {
            let m = super::super::model(m).unwrap();
            for f in m.files {
                let path = dir.path().join(f.path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::File::create(path)
                    .unwrap()
                    .set_len(f.size)
                    .unwrap();
            }
            std::fs::create_dir_all(m.directory(dir.path())).unwrap();
        }
        std::fs::write(dir.path().join("runtime/llama-b13800/llama-server.exe"), "").unwrap();
        let speaks = |cfg: &Config| super::super::speaker::speaks(cfg, "ja");
        assert!(!recorded(&cfg) && !speaks(&cfg));
        let file = dir.path().join("my-voice.wav");
        cfg.data["local"]["my_voice"] = file.to_str().unwrap().into();
        assert!(!speaks(&cfg));
        std::fs::write(&file, "x").unwrap();
        assert!(recorded(&cfg) && speaks(&cfg));
        assert!(!super::super::speaker::speaks(&cfg, "th"));
    }
}

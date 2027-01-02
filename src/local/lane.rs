//! A conversation direction on the local models: speech to words to translation.
use super::{LUNA_NAME, Missing, missing, model, speaker, transcribe, translate, voice};
use crate::{
    audio::rms,
    config::Config,
    runtime::{Lane, Phase, same_words},
};
use anyhow::Result;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    time::{MissedTickBehavior, interval},
};

/// Bytes of 16 kHz mono 16-bit audio in a second.
const SECOND: usize = 32_000;
/// A speaker who does not pause is cut here, so the caption does not wait forever.
const LONGEST: usize = SECOND * 12;
/// Shorter sounds are coughs and clicks; the recogniser would invent words for them.
const SHORTEST: usize = SECOND * 3 / 10;
/// The loudest moment of a segment has to reach this level. Noise that opened the
/// gate leaves almost nothing after the voice filter, and the recogniser writes
/// "嗯。" for silence instead of leaving it empty.
const FAINTEST: f32 = 60.;

/// The level of the loudest 20 ms.
pub(super) fn loudest(pcm: &[u8]) -> f32 {
    pcm.chunks(SECOND / 50)
        .map(|part| {
            let samples: Vec<i16> = part
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            rms(&samples)
        })
        .fold(0., f32::max)
}

/// Collects the audio of one stretch of speech.
#[derive(Default)]
struct Segment(Vec<u8>);
impl Segment {
    /// Adds what was captured and returns the segment once its speaker has paused.
    fn take(&mut self, pcm: &[u8], paused: bool) -> Option<Vec<u8>> {
        self.0.extend(pcm);
        if self.0.len() < LONGEST && !(paused && !self.0.is_empty()) {
            return None;
        }
        let segment = std::mem::take(&mut self.0);
        (segment.len() >= SHORTEST && loudest(&segment) >= FAINTEST).then_some(segment)
    }
}

/// Whether the transcript is only "嗯。". The recogniser writes it, with full confidence,
/// for laughter, music and murmurs that the voice filter turned into something like a
/// voice, so it says nothing about what was spoken. Replies such as うん or 응 stay.
fn nothing_said(words: &str) -> bool {
    words
        .chars()
        .all(|c| c == '嗯' || c.is_whitespace() || "。，、！？….,!?".contains(c))
}

/// Whether the words are already in the target language, as far as their script tells:
/// Korean and Japanese have their own. Asked to translate those, a model rewords them.
fn already_in(words: &str, code: &str) -> bool {
    let (mut letters, mut hangul, mut kana, mut han) = (0, 0, 0, 0);
    for c in words.chars().filter(|c| c.is_alphabetic()) {
        letters += 1;
        match c {
            '가'..='힣' | 'ㄱ'..='ㆎ' => hangul += 1,
            'ぁ'..='ヿ' => kana += 1,
            '一'..='鿿' | '々' => han += 1,
            _ => {}
        }
    }
    match code {
        // A Korean syllable is worth two or three Latin letters, as in "VRChat 들어와".
        "ko" => hangul > 0 && kana == 0 && hangul * 3 >= letters,
        "ja" => kana > 0 && hangul == 0 && (kana + han) * 3 >= letters,
        _ => false,
    }
}

pub async fn supervise(cfg: Config, lane: Arc<Lane>, speak: bool) {
    if let Some(gap) = missing(&cfg, true) {
        *lane.issue.lock() = match gap {
            Missing::Model(id) => {
                format!("{} is not downloaded yet", model(id).map_or(id, |m| m.name))
            }
            Missing::Address => "Enter the address and model of your server".into(),
            Missing::Key => format!("Enter a key for {LUNA_NAME}"),
        };
        lane.phase(Phase::Stopped);
        return;
    }
    let pause = Duration::from_secs_f64(
        if lane.inbound {
            cfg.n("/audio/inbound_turn_end_silence_sec", 0.35)
        } else {
            cfg.n("/audio/turn_end_silence_sec", 0.55)
        }
        .clamp(0.1, 5.),
    );
    // Speech goes on while the last sentence is being worked on. A few sentences may
    // wait; when even those are full the oldest words are the ones already on screen.
    let (tx, rx) = mpsc::channel(6);
    tokio::select! {
        () = listen(&lane, pause, tx) => {}
        () = answer(&cfg, &lane, rx, speak) => {}
    }
}

async fn listen(lane: &Lane, pause: Duration, tx: mpsc::Sender<Vec<u8>>) {
    let mut tick = interval(Duration::from_millis(40));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut segment = Segment::default();
    loop {
        tick.tick().await;
        let paused = lane.last_voice.lock().is_none_or(|v| v.elapsed() > pause);
        if let Some(speech) = segment.take(&lane.input.drain(), paused) {
            // Dropping a sentence beats captions that fall further and further behind.
            let _ = tx.try_send(speech);
        }
    }
}

/// Who reads the translations aloud.
enum Speaker {
    Model,
    Windows(voice::Voice),
}
impl Speaker {
    fn choose(cfg: &Config, target: &str) -> Option<Self> {
        if speaker::speaks(cfg, target) {
            return Some(Self::Model);
        }
        voice::voice_for(target).map(Self::Windows)
    }
    async fn say(&self, cfg: &Config, lane: &Lane, text: &str, target: &str) -> Result<()> {
        let text = &speaker::spoken(text);
        if !text.chars().any(char::is_alphanumeric) {
            return Ok(());
        }
        match self {
            Self::Model => speaker::speak(cfg, text, target, &mut |pcm| lane.play(pcm)).await,
            Self::Windows(voice) => {
                let (voice, text) = (voice.clone(), text.to_owned());
                let pcm = tokio::task::spawn_blocking(move || voice::synthesize(&voice, &text));
                lane.play(&pcm.await??);
                Ok(())
            }
        }
    }
}

async fn answer(cfg: &Config, lane: &Lane, mut speech: mpsc::Receiver<Vec<u8>>, speak: bool) {
    let target = cfg.s(Config::target_path(lane.inbound)).to_owned();
    let speaker = speak.then(|| Speaker::choose(cfg, &target)).flatten();
    let echo = !lane.inbound && cfg.b("/outbound/echo_target_language");
    // Load the models before the first words instead of after them.
    lane.phase(Phase::Connecting);
    let silence = vec![0; SECOND / 2];
    let voice = async {
        match &speaker {
            Some(Speaker::Model) => speaker::speak(cfg, "", &target, &mut |_| ()).await,
            _ => Ok(()),
        }
    };
    let (heard, written, voice) = tokio::join!(
        transcribe(cfg, &silence),
        translate(cfg, "OK", &target),
        voice
    );
    let mut failed = heard.and(written).and(voice.map(|()| String::new())).err();
    loop {
        match failed.take() {
            None => {
                lane.issue.lock().clear();
                lane.phase(Phase::Live);
            }
            Some(e) => {
                *lane.issue.lock() = format!("{e:#}").chars().take(250).collect();
                lane.phase(Phase::Retry);
            }
        }
        let Some(pcm) = speech.recv().await else {
            return;
        };
        let started = Instant::now();
        let result = async {
            let words = transcribe(cfg, &pcm).await?;
            if nothing_said(&words) {
                return Ok(());
            }
            lane.fragment(true, &words, "");
            lane.publish_partial();
            let translated = if already_in(&words, &target) {
                words.clone()
            } else {
                translate(cfg, &words, &target).await?
            };
            lane.fragment(false, &translated, "");
            // The words should be readable while the voice is still being made.
            lane.finish();
            if let Some(speaker) = &speaker
                && (echo || !same_words(&words, &translated))
            {
                speaker.say(cfg, lane, &translated, &target).await?;
            }
            anyhow::Ok(())
        }
        .await;
        lane.finish();
        failed = result.err();
        if failed.is_some() && started.elapsed() < Duration::from_secs(1) {
            // A server that refuses at once should not be asked in a tight loop.
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: i16, bytes: usize) -> Vec<u8> {
        level.to_le_bytes().repeat(bytes / 2)
    }

    #[test]
    fn a_lone_hum_is_not_a_caption_but_replies_are() {
        for words in ["", "嗯。", "嗯嗯。", "嗯，嗯。"] {
            assert!(nothing_said(words), "{words}");
        }
        for words in ["うん。", "응.", "Yeah.", "嗯，好的。", "对。"] {
            assert!(!nothing_said(words), "{words}");
        }
    }

    #[test]
    fn words_in_the_target_language_are_left_alone() {
        for (words, code) in [
            ("VRChat 들어와.", "ko"),
            ("ㅋㅋㅋ", "ko"),
            ("今日は楽しかった。", "ja"),
        ] {
            assert!(already_in(words, code), "{words}");
        }
        for (words, code) in [
            ("今日は楽しかった。", "ko"),
            ("안녕은 こんにちは예요", "ja"),
            ("今天很开心。", "ja"),
            ("Hello 안녕", "ko"),
            ("Hello", "en"),
            ("...", "ko"),
        ] {
            assert!(!already_in(words, code), "{words}");
        }
    }

    #[test]
    fn near_silence_never_reaches_the_recogniser() {
        let mut segment = Segment::default();
        assert_eq!(segment.take(&tone(0, SECOND), true), None);
        assert_eq!(segment.take(&tone(30, SECOND), true), None);
        // One quiet syllable in a long pause is still speech.
        let mut quiet = tone(5, SECOND);
        quiet[SECOND / 2..SECOND * 6 / 10].copy_from_slice(&tone(100, SECOND / 10));
        assert_eq!(segment.take(&quiet, true), Some(quiet));
    }

    #[tokio::test]
    #[ignore = "requires VRCLT_MODELS with the downloaded models, and Korean and English Windows voices"]
    async fn my_words_come_back_spoken_and_korean_stays_korean() {
        voice::publish(
            tokio::task::spawn_blocking(|| crate::audio::devices().unwrap().voices)
                .await
                .unwrap(),
        );
        let heami = voice::voice_for("ko").unwrap();
        let speech = tokio::task::spawn_blocking(move || {
            voice::synthesize(&heami, "오늘 처음 왔어요. 만나서 반갑습니다.").unwrap()
        });
        // 24 kHz to the 16 kHz the recogniser hears.
        let speech: Vec<u8> = speech
            .await
            .unwrap()
            .chunks_exact(6)
            .flat_map(|b| {
                let s = |i: usize| i32::from(i16::from_le_bytes([b[i], b[i + 1]]));
                let second = ((s(2) + s(4)) / 2) as i16;
                [s(0) as i16, second].map(i16::to_le_bytes).concat()
            })
            .collect();
        for target in ["en", "ko"] {
            let mut cfg = Config::default();
            cfg.data["local"]["folder"] = std::env::var("VRCLT_MODELS").unwrap().into();
            cfg.data["outbound"]["target_language"] = target.into();
            if let Ok(voice) = std::env::var("VRCLT_VOICE") {
                cfg.data["local"]["voice"] = voice.into();
            }
            let lane = Lane::new(false, 16_000, true, Default::default(), None);
            let (tx, rx) = mpsc::channel(1);
            tx.send(speech.clone()).await.unwrap();
            drop(tx);
            answer(&cfg, &lane, rx, true).await;
            assert_eq!(*lane.issue.lock(), "");
            let said = lane.captions.lock().history[0].caption.clone();
            let played = lane.tts.drain().len();
            println!(
                "{target}: {said:?}, {:.1} s of voice",
                played as f32 / 48_000.
            );
            assert_eq!(said.original().is_empty(), target == "ko");
            assert_eq!(played == 0, target == "ko");
        }
    }

    /// Prints what noises leave behind after the real gate and voice filter.
    #[test]
    #[ignore = "measurement; optional VRCLT_SPEECH_PCM (mono speech at 48 kHz), VRCLT_GPU_BINARY, VRCLT_MODELS"]
    fn measures_what_noises_leave_behind() {
        let tau = std::f32::consts::TAU;
        let mut seed = 7u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            f32::from((seed >> 16) as i16) / 32768.
        };
        let mut sounds: Vec<(&str, Vec<i16>)> = Vec::new();
        let mut make = |name, f: &mut dyn FnMut(usize, f32) -> f32| {
            let burst = (0..48_000 * 8).map(|i| {
                let on = i % 48_000 < 28_800;
                if on {
                    f(i, i as f32 / 48_000.) as i16
                } else {
                    0
                }
            });
            sounds.push((name, burst.collect()));
        };
        make("buzz", &mut |i, _| {
            let x = (i / 3) as f32;
            (x % 100. - 50.) * 110. + (x % 31. - 15.) * 75.
        });
        make("chirp", &mut |_, t| {
            4000. * (tau * (300. * t + 80. * (tau * 4. * t).sin())).sin()
        });
        make("breath", &mut |_, t| {
            5000. * noise() * (tau * 3. * t).sin().abs()
        });
        make("melody", &mut |_, t| {
            let note = [262., 330., 392., 523.][(t * 4.) as usize % 4];
            3000. * ((tau * note * t).sin() + 0.4 * (tau * 2. * note * t).sin())
        });
        if let Some(path) = std::env::var_os("VRCLT_SPEECH_PCM") {
            let speech = std::fs::read(path).unwrap();
            let samples = |gain: f32| {
                speech
                    .chunks_exact(2)
                    .map(|b| (f32::from(i16::from_le_bytes([b[0], b[1]])) * gain) as i16)
                    .collect()
            };
            sounds.push(("speech", samples(1.)));
            sounds.push(("speech at 5%", samples(0.05)));
            // Someone behind a wall: the melody of a voice without its words.
            let mut murmur = samples(1.);
            for _ in 0..4 {
                let mut low = 0f32;
                for s in &mut murmur {
                    low += (f32::from(*s) - low) * 0.03;
                    *s = low as i16;
                }
            }
            sounds.push(("murmur", murmur));
            // A laugh: short bursts of voice.
            let mut laugh = samples(1.);
            for (i, s) in laugh.iter_mut().enumerate() {
                let t = i as f32 / 48_000.;
                *s = (f32::from(*s) * 0.2 + 2500. * (tau * 260. * t).sin() + 1500. * noise())
                    .mul_add((tau * 2.5 * t).sin().max(0.).powi(3), 0.) as i16;
            }
            sounds.push(("laugh", laugh));
        }
        let sounds = &sounds;
        let gpu = std::env::var_os("VRCLT_GPU_BINARY").is_some();
        let models = std::env::var("VRCLT_MODELS").ok();
        let models = &models;
        std::thread::scope(|s| {
            for (name, sound) in sounds {
                s.spawn(move || {
                    let mut cfg = Config::default();
                    cfg.data["inbound"]["vad_enabled"] = true.into();
                    let lane = Lane::new(true, 16_000, true, Default::default(), None);
                    lane.speech_filter
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    lane.nemotron
                        .store(gpu, std::sync::atomic::Ordering::Relaxed);
                    let echo = Default::default();
                    let mut feed = crate::audio::frame_processor(&cfg, &lane, &echo).unwrap();
                    use crate::audio::reuse::Status;
                    while gpu && matches!(*lane.gpu_filter.lock(), Status::Idle | Status::Preparing)
                    {
                        feed(&mut [0; 768]).unwrap();
                        std::thread::sleep(Duration::from_millis(16));
                    }
                    let (mut held, mut next) = (Vec::new(), Instant::now());
                    let mut kept = Vec::new();
                    let mut levels = Vec::new();
                    // The filter answers late, so the last sounds need time to come out.
                    let tail = vec![0; 48_000 * 2];
                    for part in sound.chunks_exact(768).chain(tail.chunks_exact(768)) {
                        feed(&mut part.try_into().unwrap()).unwrap();
                        held.extend(lane.input.drain());
                        let voice = *lane.last_voice.lock();
                        let paused = voice.is_none_or(|v| v.elapsed() > Duration::from_millis(350));
                        if paused && !held.is_empty() {
                            if held.len() >= SHORTEST {
                                levels.push((held.len() * 1000 / SECOND, loudest(&held) as u32));
                                kept.push(std::mem::take(&mut held));
                            }
                            held.clear();
                        }
                        next += Duration::from_millis(16);
                        std::thread::sleep(next.saturating_duration_since(Instant::now()));
                    }
                    let words: Vec<_> = models
                        .iter()
                        .flat_map(|folder| {
                            cfg.data["local"]["folder"] = folder.as_str().into();
                            let rt = tokio::runtime::Runtime::new().unwrap();
                            kept.iter()
                                .map(|pcm| rt.block_on(transcribe(&cfg, pcm)).unwrap())
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    println!("{name}: (ms, level) {levels:?} {words:?}");
                });
            }
        });
    }

    #[test]
    fn speech_is_cut_at_pauses_and_at_the_limit() {
        let mut segment = Segment::default();
        assert_eq!(segment.take(&tone(500, SECOND), false), None);
        assert_eq!(segment.take(&[2; 100], true).unwrap().len(), SECOND + 100);
        // Nothing captured, and a click, are not speech.
        assert_eq!(segment.take(&[], true), None);
        assert_eq!(segment.take(&[1; 500], true), None);
        assert_eq!(segment.take(&[1; 10], false), None);
        let long = tone(500, LONGEST);
        assert_eq!(segment.take(&long, false).unwrap().len(), LONGEST + 10);
    }
}

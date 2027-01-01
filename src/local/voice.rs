//! Speaks translations with the voices installed in Windows (SAPI), including other
//! makers' voices such as RHVoice. Nothing is sent out.
use parking_lot::RwLock;

#[cfg_attr(not(windows), path = "../linux/voice.rs")]
mod sapi;
pub use sapi::{installed, synthesize};

/// What the translated voice is played at: 16-bit mono.
#[cfg_attr(not(windows), allow(dead_code))]
const RATE: u32 = 24_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Voice {
    pub name: String,
    id: String,
    /// Locales such as `ko-KR`.
    locales: Vec<String>,
}
/// The voices found by the last look at this PC's audio devices.
static VOICES: RwLock<Vec<Voice>> = RwLock::new(Vec::new());

pub fn publish(voices: Vec<Voice>) {
    *VOICES.write() = voices;
}
/// The voice for a target language.
pub fn voice_for(code: &str) -> Option<Voice> {
    choose(&VOICES.read(), code).cloned()
}
fn choose<'a>(voices: &'a [Voice], code: &str) -> Option<&'a Voice> {
    // A voice reads its own kind of Chinese; nobody should hear another one instead.
    let (exact, any) = match code {
        "zh-Hans" => ("zh-CN", false),
        "zh-Hant" => ("zh-TW", false),
        "yue" => ("zh-HK", false),
        "no" => ("nb-NO", true),
        _ => (code, true),
    };
    let base = |s: &str| s.split('-').next().unwrap_or(s).to_ascii_lowercase();
    let find = |fits: &dyn Fn(&str) -> bool| {
        voices
            .iter()
            .find(|v| v.locales.iter().any(|locale| fits(locale)))
    };
    find(&|locale| locale.eq_ignore_ascii_case(exact)).or_else(|| {
        any.then(|| find(&|locale| base(locale) == base(exact)))
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::ComApartment;

    #[test]
    #[cfg(windows)]
    fn a_language_gets_a_voice_that_speaks_it() {
        let voice = |name: &str, ids: &str| Voice {
            name: name.into(),
            id: String::new(),
            locales: sapi::locales(ids),
        };
        let voices = [
            voice("Heami", "412"),
            voice("Zira", "409;9"),
            voice("Tracy", "c04"),
            voice("Helia", "816"),
            voice("Maria", "416"),
        ];
        let name = |code| choose(&voices, code).map(|v| v.name.as_str());
        assert_eq!(name("ko"), Some("Heami"));
        assert_eq!(name("en"), Some("Zira"));
        assert_eq!(name("pt-BR"), Some("Maria"));
        assert_eq!(name("yue"), Some("Tracy"));
        for missing in ["ja", "zh-Hans", "zh-Hant"] {
            assert_eq!(name(missing), None, "{missing}");
        }
    }

    #[test]
    #[ignore = "uses the voices installed on this PC"]
    fn speaks_with_the_installed_voices() {
        let com = ComApartment::open().unwrap();
        let voices = installed(&com);
        assert!(!voices.is_empty());
        for voice in voices {
            let started = std::time::Instant::now();
            let pcm = synthesize(&voice, "Hello <b> & 안녕하세요. 1, 2, 3.").unwrap();
            let samples: Vec<i16> = pcm
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            let level = crate::audio::rms(&samples);
            println!(
                "{voice:?}: {:.1} s of sound, level {level}, in {:?}",
                samples.len() as f32 / RATE as f32,
                started.elapsed()
            );
            assert!(samples.len() > RATE as usize / 2 && level > 100.);
        }
    }
}

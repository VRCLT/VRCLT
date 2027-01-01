//! Speaks translations with the voices installed in Windows (SAPI), including other
//! makers' voices such as RHVoice. Nothing is sent out.
use crate::audio::ComApartment;
use anyhow::{Context, Result};
use parking_lot::RwLock;
use windows::{
    Win32::{
        Foundation::HGLOBAL,
        Media::{Audio::WAVEFORMATEX, Speech::*},
        System::Com::{
            CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STREAM_SEEK_SET,
            StructuredStorage::CreateStreamOnHGlobal,
        },
    },
    core::{GUID, HSTRING, PCWSTR, PWSTR, w},
};

/// What the translated voice is played at: 16-bit mono.
const RATE: u32 = 24_000;
const WAVE_FORMAT: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
/// The classic voices, and those Windows adds with a language.
const PLACES: [PCWSTR; 2] = [
    SPCAT_VOICES,
    w!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech_OneCore\\Voices"),
];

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

/// Takes over a string that SAPI allocated.
fn taken(text: PWSTR) -> String {
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}
/// SAPI lists languages as hexadecimal Windows ids: `412` or `409;9`.
fn locales(ids: &str) -> Vec<String> {
    ids.split(';')
        .filter_map(|id| u32::from_str_radix(id.trim(), 16).ok())
        .filter_map(|id| {
            let mut name = [0u16; 85];
            let n = unsafe {
                windows_sys::Win32::Globalization::LCIDToLocaleName(
                    id,
                    name.as_mut_ptr(),
                    name.len() as i32,
                    0,
                )
            };
            (n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]))
        })
        .collect()
}
/// Lists the installed voices. Needs a COM apartment.
pub fn installed(_com: &ComApartment) -> Vec<Voice> {
    let list = |place: PCWSTR| -> windows::core::Result<Vec<Voice>> {
        let mut found = Vec::new();
        unsafe {
            let category: ISpObjectTokenCategory =
                CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
            category.SetId(place, false)?;
            let tokens = category.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
            let mut count = 0;
            tokens.GetCount(&mut count)?;
            for i in 0..count {
                // One broken voice does not hide the others.
                let voice = || -> windows::core::Result<Voice> {
                    let token = tokens.Item(i)?;
                    let about = token.OpenKey(w!("Attributes"))?;
                    Ok(Voice {
                        name: taken(about.GetStringValue(w!("Name"))?).replace(" Desktop", ""),
                        locales: locales(&taken(about.GetStringValue(w!("Language"))?)),
                        id: taken(token.GetId()?),
                    })
                };
                found.extend(voice());
            }
        }
        Ok(found)
    };
    PLACES
        .into_iter()
        .flat_map(|place| list(place).unwrap_or_default())
        .collect()
}

/// Text to 24 kHz mono 16-bit PCM. Blocks while the voice is computed.
pub fn synthesize(voice: &Voice, text: &str) -> Result<Vec<u8>> {
    let _com = ComApartment::open()?;
    let make = || -> windows::core::Result<Vec<u8>> {
        unsafe {
            let token: ISpObjectToken = CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL)?;
            token.SetId(PCWSTR::null(), &HSTRING::from(&voice.id), false)?;
            let memory = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
            let stream: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
            let format = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            stream.SetBaseStream(&memory, &WAVE_FORMAT, &format)?;
            let speaker: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
            speaker.SetOutput(&stream, false)?;
            speaker.SetVoice(&token)?;
            // What people say is never markup.
            speaker.Speak(&HSTRING::from(text), SPF_IS_NOT_XML.0 as u32, None)?;
            let mut end = 0;
            memory.Seek(
                0,
                windows::Win32::System::Com::STREAM_SEEK_END,
                Some(&mut end),
            )?;
            memory.Seek(0, STREAM_SEEK_SET, None)?;
            let mut pcm = vec![0; end as usize];
            let mut read = 0;
            memory
                .Read(pcm.as_mut_ptr().cast(), pcm.len() as u32, Some(&mut read))
                .ok()?;
            pcm.truncate(read as usize & !1);
            Ok(pcm)
        }
    };
    make().with_context(|| format!("The Windows voice {} could not speak", voice.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_gets_a_voice_that_speaks_it() {
        let voice = |name: &str, ids: &str| Voice {
            name: name.into(),
            id: String::new(),
            locales: locales(ids),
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

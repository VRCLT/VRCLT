//! The voices of Windows, through SAPI.
use super::{RATE, Voice};
use crate::audio::ComApartment;
use anyhow::{Context, Result};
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

const WAVE_FORMAT: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
/// The classic voices, and those Windows adds with a language.
const PLACES: [PCWSTR; 2] = [
    SPCAT_VOICES,
    w!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech_OneCore\\Voices"),
];

/// Takes over a string that SAPI allocated.
fn taken(text: PWSTR) -> String {
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}
/// SAPI lists languages as hexadecimal Windows ids: `412` or `409;9`.
pub(super) fn locales(ids: &str) -> Vec<String> {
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

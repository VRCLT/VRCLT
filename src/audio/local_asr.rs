//! Optional offline speech recognition using the small Vosk desktop models.
use anyhow::{Context, Result, bail, ensure};
use libloading::Library;
use parking_lot::Mutex;
use serde_json::Value;
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, Weak},
    time::Duration,
};
use tokio::sync::Mutex as AsyncMutex;

const VOSK_RUNTIME_URL: &str =
    "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip";
const RUSSIAN_MODEL_URL: &str =
    "https://alphacephei.com/vosk/models/vosk-model-small-ru-0.22.zip";
const ENGLISH_MODEL_URL: &str =
    "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip";

type ModelNew = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type ModelFree = unsafe extern "C" fn(*mut c_void);
type RecognizerNew = unsafe extern "C" fn(*mut c_void, f32) -> *mut c_void;
type RecognizerFree = unsafe extern "C" fn(*mut c_void);
type AcceptWaveform = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_int;
type RecognizerResult = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type FinalResult = unsafe extern "C" fn(*mut c_void) -> *const c_char;

struct Api {
    _library: Library,
    model_free: ModelFree,
    recognizer_new: RecognizerNew,
    recognizer_free: RecognizerFree,
    accept_waveform: AcceptWaveform,
    recognizer_result: RecognizerResult,
    final_result: FinalResult,
    model: *mut c_void,
}

// All access to the shared Vosk model is serialized by its cache mutex.
unsafe impl Send for Api {}

impl Drop for Api {
    fn drop(&mut self) {
        unsafe { (self.model_free)(self.model) };
    }
}

type SharedApi = Arc<Mutex<Api>>;
static MODEL_CACHE: OnceLock<Mutex<HashMap<String, Weak<Mutex<Api>>>>> = OnceLock::new();

pub struct LocalAsr {
    api: SharedApi,
}

impl LocalAsr {
    pub async fn install(language: &str) -> Result<PathBuf> {
        let root = data_root()?;
        let _guard = INSTALL_LOCK
            .get_or_init(|| AsyncMutex::new(()))
            .lock()
            .await;

        let runtime = root.join("runtime");
        if find_file(&runtime, "libvosk.dll")?.is_none() {
            let archive = download(VOSK_RUNTIME_URL, 120 * 1024 * 1024).await?;
            let target = runtime.clone();
            tokio::task::spawn_blocking(move || extract_zip(&archive, &target, 160 * 1024 * 1024))
                .await??;
        }

        let model_name = model_name(language)?;
        let model_path = root.join(model_name);
        if !model_path.join("am").exists() {
            let url = match base_language(language).as_str() {
                "ru" => RUSSIAN_MODEL_URL,
                "en" => ENGLISH_MODEL_URL,
                _ => bail!("Локальный Vosk сейчас поддерживает только русский и английский"),
            };
            let archive = download(url, 100 * 1024 * 1024).await?;
            let target = root.clone();
            tokio::task::spawn_blocking(move || extract_zip(&archive, &target, 120 * 1024 * 1024))
                .await??;
        }

        ensure!(
            model_path.join("am").is_dir(),
            "Модель Vosk не распаковалась: {}",
            model_path.display()
        );
        ensure!(
            find_file(&runtime, "libvosk.dll")?.is_some(),
            "В архиве Vosk не найден libvosk.dll"
        );
        Ok(model_path)
    }

    pub fn open(language: &str) -> Result<Self> {
        let root = data_root()?;
        let model = root.join(model_name(language)?);
        let runtime = root.join("runtime");
        ensure!(model.join("am").is_dir(), "Не найдена модель Vosk: {}", model.display());
        let dll = find_file(&runtime, "libvosk.dll")?
            .context("Не найден libvosk.dll. Выбери локальный STT ещё раз для установки.")?;
        let dll_dir = dll.parent().context("У Vosk DLL нет каталога")?;
        add_dll_directory(dll_dir)?;

        let cache_key = model.to_string_lossy().into_owned();
        let cache = MODEL_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut models = cache.lock();
        if let Some(api) = models.get(&cache_key).and_then(Weak::upgrade) {
            return Ok(Self { api });
        }

        let model_path = CString::new(model.to_string_lossy().as_bytes())
            .context("Путь к модели содержит недопустимый нулевой байт")?;

        let api = unsafe {
            let library = Library::new(&dll).context("Не удалось загрузить библиотеку libvosk.dll")?;
            let model_new: ModelNew = *library
                .get::<ModelNew>(b"vosk_model_new\0")
                .context("В libvosk.dll отсутствует vosk_model_new")?;
            let model_free: ModelFree = *library
                .get::<ModelFree>(b"vosk_model_free\0")
                .context("В libvosk.dll отсутствует vosk_model_free")?;
            let recognizer_new: RecognizerNew = *library
                .get::<RecognizerNew>(b"vosk_recognizer_new\0")
                .context("В libvosk.dll отсутствует vosk_recognizer_new")?;
            let recognizer_free: RecognizerFree = *library
                .get::<RecognizerFree>(b"vosk_recognizer_free\0")
                .context("В libvosk.dll отсутствует vosk_recognizer_free")?;
            let accept_waveform: AcceptWaveform = *library
                .get::<AcceptWaveform>(b"vosk_recognizer_accept_waveform\0")
                .context("В libvosk.dll отсутствует vosk_recognizer_accept_waveform")?;
            let recognizer_result: RecognizerResult = *library
                .get::<RecognizerResult>(b"vosk_recognizer_result\0")
                .context("В libvosk.dll отсутствует vosk_recognizer_result")?;
            let final_result: FinalResult = *library
                .get::<FinalResult>(b"vosk_recognizer_final_result\0")
                .context("В libvosk.dll отсутствует vosk_recognizer_final_result")?;

            let model_ptr = model_new(model_path.as_ptr());
            ensure!(!model_ptr.is_null(), "Vosk не смог загрузить локальную модель");

            Arc::new(Mutex::new(Api {
                _library: library,
                model_free,
                recognizer_new,
                recognizer_free,
                accept_waveform,
                recognizer_result,
                final_result,
                model: model_ptr,
            }))
        };

        models.insert(cache_key, Arc::downgrade(&api));
        Ok(Self { api })
    }

    pub fn transcribe(&self, pcm: &[u8]) -> Result<String> {
        ensure!(!pcm.is_empty(), "Для распознавания не получено аудио");
        ensure!(pcm.len() <= c_int::MAX as usize, "Слишком длинная аудиофраза");

        let api = self.api.lock();
        unsafe {
            let recognizer = (api.recognizer_new)(api.model, 16_000.0);
            ensure!(!recognizer.is_null(), "Vosk не смог создать распознаватель");

            let accepted = (api.accept_waveform)(
                recognizer,
                pcm.as_ptr().cast::<c_char>(),
                pcm.len() as c_int,
            );
            let json_ptr = if accepted != 0 {
                (api.recognizer_result)(recognizer)
            } else {
                (api.final_result)(recognizer)
            };
            let result = if json_ptr.is_null() {
                Err(anyhow::anyhow!("Vosk вернул пустой результат"))
            } else {
                (|| -> Result<String> {
                    let json = CStr::from_ptr(json_ptr).to_string_lossy();
                    let value: Value = serde_json::from_str(&json)
                        .context("Vosk вернул некорректный JSON")?;
                    Ok(value["text"].as_str().unwrap_or("").trim().to_owned())
                })()
            };
            (api.recognizer_free)(recognizer);
            result
        }
    }
}

static INSTALL_LOCK: OnceLock<AsyncMutex<()>> = OnceLock::new();

fn data_root() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("Windows не предоставил LOCALAPPDATA")?;
    Ok(base.join("vrclt").join("models").join("vosk"))
}

fn base_language(language: &str) -> String {
    language
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn model_name(language: &str) -> Result<&'static str> {
    match base_language(language).as_str() {
        "ru" => Ok("vosk-model-small-ru-0.22"),
        "en" => Ok("vosk-model-small-en-us-0.15"),
        _ => bail!("Vosk поддерживает локально только русский и английский"),
    }
}

async fn download(url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()?;
    let response = client.get(url).send().await?.error_for_status()?;
    let bytes = response.bytes().await?;
    ensure!(
        !bytes.is_empty() && bytes.len() <= max_bytes,
        "Размер загрузки Vosk превышает допустимый предел"
    );
    Ok(bytes.to_vec())
}

fn extract_zip(bytes: &[u8], destination: &Path, max_unpacked: u64) -> Result<()> {
    fs::create_dir_all(destination)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut remaining = max_unpacked;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let relative = entry
            .enclosed_name()
            .context("В архиве Vosk найден небезопасный путь")?;
        let path = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
            continue;
        }
        ensure!(entry.size() <= remaining, "Распакованный архив Vosk превышает допустимый размер");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = fs::File::create(path)?;
        let written = std::io::copy(&mut entry.by_ref().take(remaining + 1), &mut file)?;
        ensure!(written <= remaining, "Распакованный архив Vosk превышает допустимый размер");
        remaining -= written;
    }
    Ok(())
}

fn find_file(root: &Path, name: &str) -> Result<Option<PathBuf>> {
    if !root.exists() {
        return Ok(None);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Ok(Some(path));
        }
        if path.is_dir()
            && let Some(found) = find_file(&path, name)?
        {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

#[cfg(windows)]
fn add_dll_directory(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::SetDllDirectoryW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe { SetDllDirectoryW(wide.as_ptr()) };
    ensure!(ok != 0, "Не удалось добавить каталог библиотек Vosk");
    Ok(())
}

#[cfg(not(windows))]
fn add_dll_directory(_path: &Path) -> Result<()> {
    bail!("Локальный Vosk поддерживается только в Windows-сборке")
}

//! The files of the local models: what they are, and fetching them once.
use anyhow::{Context, Result, bail, ensure};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};
use tokio::{runtime::Handle, task::AbortHandle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Runtime,
    Reading,
    Translate,
    Speech,
    Voice,
}
pub(super) struct File {
    pub(super) path: &'static str,
    url: &'static str,
    pub(super) size: u64,
    sha256: &'static str,
}
pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub role: Role,
    pub(super) files: &'static [File],
    /// Terms that have to be accepted before the files are fetched.
    pub terms: Option<&'static str>,
}

macro_rules! file {
    ($path:literal, $size:literal, $sha:literal, $url:expr) => {
        File {
            path: $path,
            url: $url,
            size: $size,
            sha256: $sha,
        }
    };
}
macro_rules! hugging_face {
    ($repo:literal, $rev:literal, $name:literal) => {
        concat!(
            "https://huggingface.co/",
            $repo,
            "/resolve/",
            $rev,
            "/",
            $name
        )
    };
}
pub const PLAMO_TERMS: &str = "https://plamo.preferredai.jp/info/plamo-community-license-en";

pub static MODELS: &[Model] = &[
    Model {
        id: "llama.cpp",
        name: "llama.cpp",
        role: Role::Runtime,
        terms: None,
        files: &[file!(
            "runtime/llama-b13800-bin-win-vulkan-x64.zip",
            31_226_267,
            "cecb2f90529c985f5b77e02c87a3a676648b4389340748d8db9008f9fba46b12",
            "https://github.com/ggml-org/llama.cpp/releases/download/b13800/llama-b13800-bin-win-vulkan-x64.zip"
        )],
    },
    Model {
        id: "speech.cpp",
        name: "speech.cpp",
        role: Role::Runtime,
        terms: None,
        files: &[file!(
            "runtime/speech-0.21.0-windows-x64-vulkan.zip",
            21_647_148,
            "1859732d6be42b0856af00b8bf1d7b8609a25822f8f7bfb357dd0a5e830e1945",
            "https://github.com/nyosegawa/speech.cpp/releases/download/v0.21.0/speech-0.21.0-windows-x64-vulkan.zip"
        )],
    },
    Model {
        id: "pp-ocr",
        name: "PP-OCRv6",
        role: Role::Reading,
        terms: None,
        files: &[
            file!(
                "ocr/PP-OCRv6_small_det.onnx",
                9_880_512,
                "d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e",
                hugging_face!(
                    "PaddlePaddle/PP-OCRv6_small_det_onnx",
                    "28fe5895c24fd108c19eb3e8479f4ab385fbfc62",
                    "inference.onnx"
                )
            ),
            file!(
                "ocr/PP-OCRv6_small_rec.onnx",
                21_159_378,
                "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
                hugging_face!(
                    "PaddlePaddle/PP-OCRv6_small_rec_onnx",
                    "b8f84f0b80c529de40b4fbb3544b84fa7233a513",
                    "inference.onnx"
                )
            ),
            file!(
                "ocr/PP-OCRv6_small_rec_onnx.yml",
                150_579,
                "ab078671bb49f06228eadccd34f1bb501e157f7a047095ffb943ba81512c77d1",
                hugging_face!(
                    "PaddlePaddle/PP-OCRv6_small_rec_onnx",
                    "b8f84f0b80c529de40b4fbb3544b84fa7233a513",
                    "inference.yml"
                )
            ),
            file!(
                "ocr/korean_PP-OCRv5_mobile_rec.onnx",
                13_418_787,
                "92f0b7785e64fc9090106a241cf4c1eb97472824558272751b88a2a4476d3a08",
                hugging_face!(
                    "PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx",
                    "5c6f574b8e2230adf4287b33e736d71b9fabd28e",
                    "inference.onnx"
                )
            ),
            file!(
                "ocr/korean_PP-OCRv5_mobile_rec_onnx.yml",
                96_039,
                "f757fa1c40e99edcf27e9cce879b93eb2a51fa46f5ef39095689b8c37dd75998",
                hugging_face!(
                    "PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx",
                    "5c6f574b8e2230adf4287b33e736d71b9fabd28e",
                    "inference.yml"
                )
            ),
        ],
    },
    Model {
        id: "hy-mt3-1.8b",
        name: "Hy-MT3 1.8B",
        role: Role::Translate,
        terms: None,
        files: &[file!(
            "translate/Hy-MT3-1.8B-Q4_K_M.gguf",
            1_348_432_160,
            "bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942",
            hugging_face!(
                "tencent/Hy-MT3-1.8B-GGUF",
                "02969629feae5b30a9c084179517a5de188f8862",
                "Hy-MT3-1.8B-Q4_K_M.gguf"
            )
        )],
    },
    Model {
        id: "hy-mt3-7b",
        name: "Hy-MT3 7B",
        role: Role::Translate,
        terms: None,
        files: &[file!(
            "translate/Hy-MT3-7B-Q4_K_M.gguf",
            5_145_531_232,
            "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9",
            hugging_face!(
                "tencent/Hy-MT3-7B-GGUF",
                "4447cb3fa166b0a9b7219fe942a7fa979ac46423",
                "Hy-MT3-7B-Q4_K_M.gguf"
            )
        )],
    },
    Model {
        id: "plamo-3-2b",
        name: "PLaMo 3 Translate 2B",
        role: Role::Translate,
        terms: Some(PLAMO_TERMS),
        files: &[file!(
            "translate/plamo-3-translate-2b-Q4_K_M.gguf",
            1_807_203_040,
            "1ffd9073afcc70e35ccc942428aa2b73d7aa2b9ea779bf504b775369e0276c13",
            hugging_face!(
                "pfnet/plamo-3-translate-2b-GGUF",
                "784723518cc5a92bdca184a79b4b9934c9543b2d",
                "plamo-3-translate-2b-Q4_K_M.gguf"
            )
        )],
    },
    Model {
        id: "qwen3-asr-0.6b",
        name: "Qwen3-ASR 0.6B",
        role: Role::Speech,
        terms: None,
        files: &[
            file!(
                "speech/Qwen3-ASR-0.6B-Q8_0.gguf",
                804_749_536,
                "05c9e10cecb37f6fc0cac0e786195dba82f12c15021f0b8a09473dbf3b6f090d",
                hugging_face!(
                    "ggml-org/Qwen3-ASR-0.6B-GGUF",
                    "b98bf4381df3b400b929dcaff0dc83b6dafe221b",
                    "Qwen3-ASR-0.6B-Q8_0.gguf"
                )
            ),
            file!(
                "speech/mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
                214_392_544,
                "3b5e371a03e7d14bc1b5a66f38ff3c5eec3a99b3f96deb72b3814da9adafb16d",
                hugging_face!(
                    "ggml-org/Qwen3-ASR-0.6B-GGUF",
                    "b98bf4381df3b400b929dcaff0dc83b6dafe221b",
                    "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf"
                )
            ),
        ],
    },
    Model {
        id: "qwen3-asr-1.7b",
        name: "Qwen3-ASR 1.7B",
        role: Role::Speech,
        terms: None,
        files: &[
            file!(
                "speech/Qwen3-ASR-1.7B-Q8_0.gguf",
                2_165_035_232,
                "cd5f5ce9d7c9c03ff47d54d7f2726e63a39e61e3001640c5d08b6e4d3aed1e6d",
                hugging_face!(
                    "ggml-org/Qwen3-ASR-1.7B-GGUF",
                    "3b2c29585c2180452ccb14d3b6b58127f352400d",
                    "Qwen3-ASR-1.7B-Q8_0.gguf"
                )
            ),
            file!(
                "speech/mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
                355_709_376,
                "24eaf9a96fa94fe36ed0c1de68d44cccdb3f2229ee614e5b1b5bab951bc37883",
                hugging_face!(
                    "ggml-org/Qwen3-ASR-1.7B-GGUF",
                    "3b2c29585c2180452ccb14d3b6b58127f352400d",
                    "mmproj-Qwen3-ASR-1.7B-Q8_0.gguf"
                )
            ),
        ],
    },
    Model {
        id: "qwen3-tts-0.6b",
        name: "Qwen3-TTS 0.6B",
        role: Role::Voice,
        terms: None,
        files: &[file!(
            "voice/Qwen3-TTS-12Hz-0.6B-CustomVoice-Q6_K.gguf",
            994_183_424,
            "417a2e42aaa992cc1d3eb8aad48fe5bafa78af0c3eaeccc0d8c068a20d4045c5",
            hugging_face!(
                "sakasegawa/Qwen3-TTS-12Hz-0.6B-CustomVoice-GGUF",
                "fd9df9364613a92a86b4137074bc281204823033",
                "Qwen3-TTS-12Hz-0.6B-CustomVoice-Q6_K.gguf"
            )
        )],
    },
    Model {
        id: "qwen3-tts-1.7b",
        name: "Qwen3-TTS 1.7B",
        role: Role::Voice,
        terms: None,
        files: &[file!(
            "voice/Qwen3-TTS-12Hz-1.7B-CustomVoice-Q6_K.gguf",
            1_823_619_584,
            "c4f49f4a1d2e15f5649a1e2f6af95e359f97088313a0c832a9d894f9aac44c51",
            hugging_face!(
                "sakasegawa/Qwen3-TTS-12Hz-1.7B-CustomVoice-GGUF",
                "a72e6c6575d67652488cdffc1c863215a9899978",
                "Qwen3-TTS-12Hz-1.7B-CustomVoice-Q6_K.gguf"
            )
        )],
    },
    Model {
        id: super::clone::MINE,
        name: "Qwen3-TTS 1.7B Base",
        role: Role::Voice,
        terms: None,
        files: &[
            file!(
                "voice/Qwen3-TTS-12Hz-1.7B-Base-Q4_K_M.gguf",
                1_035_965_280,
                "8d18c94acb2addd042f97da63c98be144eafa76d0d9495177eab65130cf85129",
                hugging_face!(
                    "ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF",
                    "ca27d74bc954b73dadab5b71ca265d87fc861a7c",
                    "Qwen3-TTS-12Hz-1.7B-Base-Q4_K_M.gguf"
                )
            ),
            file!(
                "voice/mmproj-Qwen3-TTS-12Hz-1.7B-Base-Q8_0.gguf",
                446_422_912,
                "6fd65188839bcd6ecc91b277ad471e22a0edfada4699a0fe82f1165c18cfcce2",
                hugging_face!(
                    "ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF",
                    "ca27d74bc954b73dadab5b71ca265d87fc861a7c",
                    "mmproj-Qwen3-TTS-12Hz-1.7B-Base-Q8_0.gguf"
                )
            ),
        ],
    },
];

pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}
pub fn translators() -> impl Iterator<Item = &'static Model> {
    MODELS.iter().filter(|m| m.role == Role::Translate)
}
impl Model {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    /// Files are checked against their hash when they arrive; afterwards the size
    /// tells a finished file from a missing one.
    pub fn installed(&self, folder: &Path) -> bool {
        if self.role == Role::Runtime {
            return self.directory(folder).join(self.program()).is_file();
        }
        self.files
            .iter()
            .all(|f| fs::metadata(folder.join(f.path)).is_ok_and(|m| m.len() == f.size))
    }
    /// The program that runs a model of this kind.
    pub fn runtime(&self) -> Option<&'static Model> {
        model(match self.role {
            Role::Translate | Role::Speech => "llama.cpp",
            Role::Voice if self.id == super::clone::MINE => "llama.cpp",
            Role::Voice => "speech.cpp",
            Role::Runtime | Role::Reading => return None,
        })
    }
    fn program(&self) -> &'static str {
        if self.id == "speech.cpp" {
            "speech.exe"
        } else {
            "llama-server.exe"
        }
    }
    pub fn directory(&self, folder: &Path) -> PathBuf {
        match self.role {
            Role::Runtime if self.id == "speech.cpp" => folder.join("runtime/speech-0.21.0"),
            Role::Runtime => folder.join("runtime/llama-b13800"),
            Role::Reading => folder.join("ocr"),
            Role::Translate => folder.join("translate"),
            Role::Speech => folder.join("speech"),
            Role::Voice => folder.join("voice"),
        }
    }
    pub(super) fn file(&self, folder: &Path, index: usize) -> String {
        folder
            .join(self.files[index].path)
            .to_string_lossy()
            .into_owned()
    }
}

#[derive(Clone, Default, Debug)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    pub error: String,
}
struct Download {
    progress: Progress,
    task: Option<AbortHandle>,
}
static DOWNLOADS: LazyLock<Mutex<HashMap<&'static str, Download>>> =
    LazyLock::new(Default::default);

/// The download of a model that is running or has failed.
pub fn progress(id: &str) -> Option<Progress> {
    DOWNLOADS.lock().get(id).map(|d| d.progress.clone())
}
/// Stops a download, or puts away its error. What arrived so far is kept, and the
/// next download goes on from there.
pub fn cancel(id: &str) {
    if let Some(task) = DOWNLOADS.lock().remove(id).and_then(|d| d.task) {
        task.abort();
    }
}
/// Fetches a model in the background. `changed` runs whenever there is news.
pub fn download(
    rt: &Handle,
    model: &'static Model,
    folder: PathBuf,
    changed: impl Fn() + Send + Sync + 'static,
) {
    let mut downloads = DOWNLOADS.lock();
    if downloads.get(model.id).is_some_and(|d| d.task.is_some()) {
        return;
    }
    let task = rt.spawn(async move {
        let result = fetch(model, &folder, &changed).await;
        let mut downloads = DOWNLOADS.lock();
        match result {
            Ok(()) => {
                downloads.remove(model.id);
            }
            Err(e) => {
                if let Some(d) = downloads.get_mut(model.id) {
                    d.task = None;
                    d.progress.error = format!("{e:#}").chars().take(200).collect();
                }
            }
        }
        drop(downloads);
        changed();
    });
    downloads.insert(
        model.id,
        Download {
            progress: Progress {
                total: model.size(),
                ..Default::default()
            },
            task: Some(task.abort_handle()),
        },
    );
}

async fn fetch(
    model: &'static Model,
    folder: &Path,
    changed: &(dyn Fn() + Send + Sync),
) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent("VRCLT")
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()?;
    let mut before = 0;
    for file in model.files {
        let path = folder.join(file.path);
        if !fs::metadata(&path).is_ok_and(|m| m.len() == file.size) {
            let mut last = std::time::Instant::now();
            fetch_file(&client, file, &path, &mut |done| {
                if let Some(d) = DOWNLOADS.lock().get_mut(model.id) {
                    d.progress.done = before + done;
                }
                if last.elapsed() > Duration::from_millis(200) {
                    last = std::time::Instant::now();
                    changed();
                }
            })
            .await?;
        }
        before += file.size;
    }
    if model.role == Role::Runtime {
        let folder = folder.to_owned();
        tokio::task::spawn_blocking(move || unpack(model, &folder)).await??;
    }
    Ok(())
}

async fn fetch_file(
    client: &reqwest::Client,
    file: &File,
    path: &Path,
    progress: &mut (dyn FnMut(u64) + Send),
) -> Result<()> {
    fs::create_dir_all(path.parent().context("model folder")?)?;
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(&part)?;
    let mut have = out.metadata()?.len();
    if have > file.size {
        out.set_len(0)?;
        have = 0;
    }
    if have < file.size {
        let mut request = client.get(file.url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let mut answer = request
            .send()
            .await
            .map_err(|e| e.without_url())?
            .error_for_status()
            .map_err(|e| e.without_url())?;
        if have > 0 && answer.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            out.set_len(0)?;
            have = 0;
        }
        while let Some(chunk) = answer.chunk().await.map_err(|e| e.without_url())? {
            have += chunk.len() as u64;
            ensure!(have <= file.size, "The download is larger than expected");
            out.write_all(&chunk)?;
            progress(have);
        }
        out.sync_all()?;
    }
    drop(out);
    ensure!(have == file.size, "The download ended early");
    let (expected, target) = (file.sha256, path.to_owned());
    tokio::task::spawn_blocking(move || {
        let mut hash = Sha256::new();
        let mut input = fs::File::open(&part)?;
        let mut buffer = vec![0; 1 << 20];
        loop {
            match input.read(&mut buffer)? {
                0 => break,
                n => hash.update(&buffer[..n]),
            }
        }
        drop(input);
        if format!("{:x}", hash.finalize()) != expected {
            fs::remove_file(&part)?;
            bail!("The downloaded file does not match and was deleted");
        }
        fs::rename(&part, &target)?;
        Ok(())
    })
    .await?
}

/// Unpacks next to the final folder and moves it into place when complete.
fn unpack(runtime: &Model, folder: &Path) -> Result<()> {
    let target = runtime.directory(folder);
    let archive = folder.join(runtime.files[0].path);
    let stage = tempfile::tempdir_in(folder.join("runtime"))?;
    let mut zip = zip::ZipArchive::new(fs::File::open(&archive)?)?;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let name = item.enclosed_name().context("Invalid archive path")?;
        if item.is_dir() {
            continue;
        }
        let path = stage.path().join(name.file_name().context("Invalid name")?);
        std::io::copy(&mut item, &mut fs::File::create(path)?)?;
    }
    ensure!(
        stage.path().join(runtime.program()).is_file(),
        "Missing local engine in its package"
    );
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::rename(stage.path(), &target)?;
    let _ = fs::remove_file(archive);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn a_download_continues_where_it_stopped_and_is_verified() {
        let body = b"0123456789";
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url: &'static str =
            Box::leak(format!("http://{}/m", listener.local_addr().unwrap()).into_boxed_str());
        let server = tokio::spawn(async move {
            let mut ranges = Vec::new();
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut head = vec![0; 2048];
                let n = socket.read(&mut head).await.unwrap();
                let head = String::from_utf8_lossy(&head[..n]).to_lowercase();
                let from = head
                    .split_once("range: bytes=")
                    .map_or(0, |r| r.1.split_once('-').unwrap().0.parse().unwrap());
                ranges.push(from);
                let rest = &body[from..];
                let status = if from > 0 {
                    "206 Partial Content"
                } else {
                    "200 OK"
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    rest.len()
                );
                socket.write_all(head.as_bytes()).await.unwrap();
                socket.write_all(rest).await.unwrap();
            }
            ranges
        });
        let dir = tempfile::tempdir().unwrap();
        let sha: &'static str = Box::leak(format!("{:x}", Sha256::digest(body)).into_boxed_str());
        let file = |sha256| File {
            path: "m",
            url,
            size: 10,
            sha256,
        };
        let path = dir.path().join("models/m");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path.with_file_name("m.part"), b"0123").unwrap();
        let client = reqwest::Client::new();
        let mut seen = 0;
        fetch_file(&client, &file(sha), &path, &mut |n| seen = n)
            .await
            .unwrap();
        assert_eq!((fs::read(&path).unwrap().as_slice(), seen), (&body[..], 10));
        // A file with other contents is not kept.
        fs::remove_file(&path).unwrap();
        assert!(
            fetch_file(&client, &file("00"), &path, &mut |_| ())
                .await
                .is_err()
        );
        assert!(!path.exists() && !path.with_file_name("m.part").exists());
        assert_eq!(server.await.unwrap(), [4, 0]);
    }
}

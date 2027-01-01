use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};

#[cfg(windows)]
mod runtime {
    pub const URL: &str = "https://github.com/0xShug0/audio.cpp/releases/download/v0.9.6/audio-v0.9.6-lib-windows-x64-vulkan-portable.zip";
    pub const SIZE: usize = 32_205_022;
    pub const HASH: &str = "e0a1fdac56d6c9f684bcc8e42ae5685813d96f15a9bbcc2a5e66a6b75aec2878";
    pub const LIBRARY: &str = "audiocpp.dll";
}
#[cfg(not(windows))]
mod runtime {
    pub const URL: &str = "https://github.com/0xShug0/audio.cpp/releases/download/v0.9.6/audio-v0.9.6-lib-ubuntu-x64-vulkan-portable.tar.gz";
    pub const SIZE: usize = 50_184_152;
    pub const HASH: &str = "c80023d90e29bf6d102f020dcda2a3b85460bf2cd96562e196724a1d9d056097";
    pub const LIBRARY: &str = "libaudiocpp.so";
}
pub const LIBRARY: &str = runtime::LIBRARY;
const MODEL_URL: &str = "https://huggingface.co/audio-cpp/RE-USE-GGUF/resolve/2619b5cc7dcbc0235915104a293d7b94b3b8a1fc/reuse-nemotronlabs-f32.gguf";
pub const MODEL: &str = "reuse-nemotronlabs-f32.gguf";

fn download(
    client: &reqwest::blocking::Client,
    url: &str,
    size: usize,
    hash: &str,
) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(size);
    client
        .get(url)
        .send()?
        .error_for_status()?
        .take(size as u64 + 1)
        .read_to_end(&mut data)?;
    ensure!(
        data.len() == size && format!("{:x}", Sha256::digest(&data)) == hash,
        "GPU package verification failed"
    );
    Ok(data)
}

/// Waits until nobody else holds the file.
#[cfg(windows)]
fn lock(path: &Path) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    loop {
        match fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(path)
        {
            Ok(file) => return Ok(file),
            Err(e) if e.raw_os_error() == Some(32) => {
                std::thread::sleep(Duration::from_millis(200))
            }
            Err(e) => return Err(e.into()),
        }
    }
}
#[cfg(not(windows))]
fn lock(path: &Path) -> Result<fs::File> {
    let file = fs::File::create(path)?;
    file.lock()?;
    Ok(file)
}
#[cfg(windows)]
fn unpack(archive: Vec<u8>, folder: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))?;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let Some(path) = item.enclosed_name() else {
            anyhow::bail!("Invalid GPU package path")
        };
        if path.parent() == Some(Path::new("libs")) && path.extension().is_some_and(|e| e == "dll")
        {
            let mut f = fs::File::create(folder.join(path.file_name().unwrap()))?;
            std::io::copy(&mut item, &mut f)?;
        }
    }
    Ok(())
}
#[cfg(not(windows))]
fn unpack(archive: Vec<u8>, folder: &Path) -> Result<()> {
    crate::platform::unpack(Cursor::new(archive), folder, |path| {
        path.parent().is_some_and(|dir| dir.ends_with("libs"))
    })
}

pub fn prepare() -> Result<PathBuf> {
    let root = crate::platform::data_dir().join("models");
    let dir = root.join("nemotron-reuse-v096-f32");
    if dir.is_dir() {
        return Ok(dir);
    }
    fs::create_dir_all(&root)?;
    // Both translation directions can request the same package on first use.
    let _lock = lock(&root.join("reuse-install.lock"))?;
    if dir.is_dir() {
        return Ok(dir);
    }
    let stage = tempfile::tempdir_in(&root)?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("VRCLT")
        .timeout(Duration::from_secs(150))
        .build()?;
    let archive = download(&client, runtime::URL, runtime::SIZE, runtime::HASH)?;
    unpack(archive, stage.path())?;
    ensure!(stage.path().join(LIBRARY).is_file(), "Missing GPU runtime");
    let weights = download(
        &client,
        MODEL_URL,
        38_675_712,
        "81f47a42fe9e67e123b9a2c16803193d4d28438432ef4a0a063692615f0913f3",
    )?;
    fs::write(stage.path().join(MODEL), weights)?;
    fs::write(
        stage.path().join("LICENSE-NVIDIA.txt"),
        include_bytes!("../../../licenses/nemotron-reuse.txt"),
    )?;
    fs::write(
        stage.path().join("LICENSE-audio.cpp.txt"),
        include_bytes!("../../../licenses/audiocpp.txt"),
    )?;
    fs::rename(stage.path(), &dir)?;
    Ok(dir)
}

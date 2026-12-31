//! A short diary of what the app switched, connected and heard, for finding out later
//! why captions were missing. It never holds what anyone said, nor a key.
use std::{fs, io::Write, path::PathBuf};

const LARGEST: u64 = 512 * 1024;

fn path() -> PathBuf {
    crate::config::Config::path().with_file_name("events.log")
}
fn append(path: &std::path::Path, line: &str) -> std::io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.len() > LARGEST) {
        fs::rename(path, path.with_extension("old.log"))?;
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    // One write per line, as several threads take turns here.
    file.write_all(format!("{line}\n").as_bytes())
}
pub fn note(text: impl AsRef<str>) {
    if cfg!(test) {
        return;
    }
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {}",
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
        now.wMilliseconds,
        text.as_ref().replace(['\r', '\n'], " ")
    );
    let _ = append(&path(), &line);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_diary_starts_over_when_it_grows_too_large() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/events.log");
        append(&path, "one").unwrap();
        append(&path, "two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        fs::write(&path, vec![b'x'; LARGEST as usize + 1]).unwrap();
        append(&path, "three").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "three\n");
        assert!(path.with_extension("old.log").exists());
    }
}

//! What the rest of the app asks of the desktop, on Linux.
use anyhow::{Context as _, Result};
use eframe::egui::{Context, Pos2, Rect, vec2};
use std::{
    env, fs,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command},
    sync::{LazyLock, mpsc},
    thread,
};

/// A folder from the XDG specification, or its default inside the home folder.
fn xdg(variable: &str, default: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(default)))
        .unwrap_or_else(|| ".".into())
        .join("vrclt")
}
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

pub fn register_console(_: &eframe::CreationContext<'_>) {}
pub fn wake_console(ctx: &Context) {
    ctx.request_repaint();
}
pub fn console_size() -> [f32; 2] {
    [980., 828.]
}
/// The screens in points, the main one first, and the pixels of one point.
fn screens() -> Option<(Vec<Rect>, f32)> {
    use x11rb::{connection::Connection, protocol::randr::ConnectionExt};
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    let scale = scale(&conn);
    let mut monitors = conn
        .randr_get_monitors(root, true)
        .ok()?
        .reply()
        .ok()?
        .monitors;
    monitors.sort_by_key(|monitor| !monitor.primary);
    let areas: Vec<_> = monitors
        .iter()
        .map(|m| {
            Rect::from_min_size(
                Pos2::new(m.x.into(), m.y.into()) / scale,
                vec2(m.width.into(), m.height.into()) / scale,
            )
        })
        .filter(Rect::is_positive)
        .collect();
    (!areas.is_empty()).then_some((areas, scale))
}
/// How much larger than usual the desktop asks programs to draw.
pub fn scale(conn: &impl x11rb::connection::Connection) -> f32 {
    x11rb::resource_manager::new_from_default(conn)
        .ok()
        .and_then(|settings| settings.get_value::<f32>("Xft.dpi", "").ok()?)
        .map_or(1., |dpi| (dpi / 96.).clamp(0.5, 4.))
}
pub fn primary_work_area() -> Rect {
    screens().map_or_else(
        || Rect::from_min_size(Pos2::ZERO, vec2(1280., 736.)),
        |(areas, _)| areas[0],
    )
}
/// The screen that holds this point, or the main one.
pub fn overlay_work_area(center: Pos2) -> (Rect, f32) {
    screens().map_or_else(
        || (primary_work_area(), 1.),
        |(areas, scale)| {
            let area = areas.iter().find(|area| area.contains(center));
            (*area.unwrap_or(&areas[0]), scale)
        },
    )
}

/// Held for as long as this process is the only one of its name.
pub struct Handle(#[allow(dead_code)] fs::File);
/// The running app cannot be brought to the front from here yet.
pub fn single_instance(name: &str, _focus_existing: bool) -> std::io::Result<Option<Handle>> {
    let dir = env::var_os("XDG_RUNTIME_DIR").map_or_else(config_dir, PathBuf::from);
    fs::create_dir_all(&dir)?;
    let name = name.rsplit('\\').next().unwrap_or(name);
    let file = fs::File::create(dir.join(format!("{name}.lock")))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Handle(file))),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

/// The program a command line starts. Wine keeps the Windows path of a game there.
pub(crate) fn program(cmdline: &[u8]) -> String {
    let first = cmdline.split(|&b| b == 0).next().unwrap_or_default();
    let name = first
        .rsplit(|b| matches!(b, b'/' | b'\\'))
        .next()
        .unwrap_or_default();
    let name = String::from_utf8_lossy(name).to_ascii_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}
/// The parent is the second field after the name, which can itself hold brackets.
pub(crate) fn parent(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
pub fn process_id(target: &str) -> Option<u32> {
    let target = program(target.trim().as_bytes());
    if target.is_empty() {
        return None;
    }
    let matches: Vec<(u32, u32)> = fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let dir = entry.path();
            if program(&fs::read(dir.join("cmdline")).ok()?) != target {
                return None;
            }
            Some((id, parent(&fs::read_to_string(dir.join("stat")).ok()?)?))
        })
        .collect();
    matches
        .iter()
        .filter(|(_, parent)| !matches.iter().any(|(id, _)| id == parent))
        .max_by_key(|(id, _)| matches.iter().filter(|(_, parent)| parent == id).count())
        .map(|(id, _)| *id)
}

pub fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| env::var(name).ok())
        .find(|value| !value.is_empty())
        .as_deref()
        .and_then(|value| value.split(['_', '.', '-', '@']).next())
        .filter(|language| !matches!(*language, "C" | "POSIX"))
        .unwrap_or("en")
        .to_owned()
}
/// Year, month, day, hour, minute, second and millisecond on the wall clock.
pub fn local_time() -> [u32; 7] {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs() as libc::time_t;
    let t = unsafe {
        let mut t = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut t);
        t
    };
    [
        (t.tm_year + 1900) as u32,
        t.tm_mon as u32 + 1,
        t.tm_mday as u32,
        t.tm_hour as u32,
        t.tm_min as u32,
        t.tm_sec as u32,
        now.subsec_millis(),
    ]
}

/// Starts a helper below normal priority, so the game comes first, that ends with
/// this process, however it ends.
pub fn spawn_background(mut command: Command) -> Result<Child> {
    type Job = (Command, mpsc::Sender<std::io::Result<Child>>);
    // The kernel ends the helper when the *thread* that started it does, so they are
    // all started by one that stays until the app closes.
    static STARTER: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
        let (tx, jobs) = mpsc::channel::<Job>();
        thread::spawn(move || {
            for (mut command, reply) in jobs {
                let _ = reply.send(command.spawn());
            }
        });
        tx
    });
    let app = std::process::id();
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The app may have ended before the line above.
            if libc::getppid() as u32 != app {
                return Err(std::io::ErrorKind::NotFound.into());
            }
            libc::setpriority(libc::PRIO_PROCESS, 0, 5);
            Ok(())
        });
    }
    let (tx, started) = mpsc::channel();
    STARTER
        .send((command, tx))
        .ok()
        .context("The helper thread has ended")?;
    Ok(started.recv()??)
}

/// Unpacks the files of a `.tar.gz` for which `wanted` holds into one folder. The
/// libraries in it are found through links from their short names.
pub fn unpack(
    archive: impl std::io::Read,
    folder: &std::path::Path,
    wanted: impl Fn(&std::path::Path) -> bool,
) -> Result<()> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for item in archive.entries()? {
        let mut item = item?;
        let path = item.path()?.into_owned();
        let kind = item.header().entry_type();
        if !(kind.is_file() || kind.is_symlink()) || !wanted(&path) {
            continue;
        }
        let target = folder.join(path.file_name().context("Invalid name in the package")?);
        if kind.is_symlink() {
            let link = item.link_name()?.context("Invalid link in the package")?;
            anyhow::ensure!(
                link.file_name() == Some(link.as_os_str()),
                "Unexpected link in the package"
            );
            std::os::unix::fs::symlink(&link, target)?;
        } else {
            item.unpack(target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_game_is_found_by_its_name_under_proton() {
        for line in [
            &b"Z:\\steam\\steamapps\\common\\VRChat\\VRChat.exe\0--no-vr\0"[..],
            b"/home/me/VRChat/VRChat.exe\0",
            b"vrchat\0",
        ] {
            assert_eq!(program(line), "vrchat");
        }
        // Proton's own starter only mentions the game.
        assert_eq!(
            program(b"python3\0/proton\0waitforexitandrun\0/VRChat.exe\0"),
            "python3"
        );
        assert_eq!(program(b""), "");
        assert_eq!(parent("12 (a) b) S 7 12 12 0"), Some(7));
    }

    #[test]
    fn a_running_process_is_found_and_a_missing_one_is_not() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        // The name changes only when the new program takes over.
        let found = (0..100).any(|_| {
            thread::sleep(std::time::Duration::from_millis(10));
            process_id("sleep.exe").is_some()
        });
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(found);
        assert_eq!(process_id("no-such-vrclt-program"), None);
        assert_eq!(process_id(""), None);
    }

    #[test]
    fn a_second_instance_is_refused_until_the_first_ends() {
        let name = format!("Local\\vrclt.test.{}", std::process::id());
        let first = single_instance(&name, false).unwrap();
        assert!(first.is_some());
        assert!(single_instance(&name, false).unwrap().is_none());
        drop(first);
        assert!(single_instance(&name, false).unwrap().is_some());
    }

    #[test]
    fn a_helper_outlives_the_thread_that_asked_for_it() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let mut child = thread::spawn(|| spawn_background(command).unwrap())
            .join()
            .unwrap();
        thread::sleep(std::time::Duration::from_millis(100));
        assert!(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn a_package_keeps_its_links_and_refuses_those_that_lead_out() {
        let pack = |target: &str| {
            let zip = flate2::write::GzEncoder::new(Vec::new(), Default::default());
            let mut tar = tar::Builder::new(zip);
            let mut file = tar::Header::new_gnu();
            file.set_size(5);
            file.set_mode(0o755);
            tar.append_data(&mut file, "libs/lib.so.1", &b"VRCLT"[..])
                .unwrap();
            let mut link = tar::Header::new_gnu();
            link.set_entry_type(tar::EntryType::Symlink);
            link.set_size(0);
            tar.append_link(&mut link, "libs/lib.so", target).unwrap();
            tar.into_inner().unwrap().finish().unwrap()
        };
        let dir = tempfile::tempdir().unwrap();
        unpack(&pack("lib.so.1")[..], dir.path(), |_| true).unwrap();
        assert_eq!(fs::read(dir.path().join("lib.so")).unwrap(), b"VRCLT");
        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(&pack("../../lib.so.1")[..], dir.path(), |_| true).is_err());
        let dir = tempfile::tempdir().unwrap();
        unpack(&pack("lib.so.1")[..], dir.path(), |_| false).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

//! Global hotkeys. X11 programs, which includes a game under Proton, pass their keys
//! through a grab. On a Wayland desktop the other windows do not, so the desktop is asked
//! as well, through the portal that KDE and newer GNOME versions offer.
use crate::{config::Config, labels::Lang, osc::Action, platform};
use anyhow::Context as _;
use eframe::egui::Context;
use futures_util::StreamExt;
use parking_lot::Mutex;
use std::{
    collections::HashMap,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::{Arc, LazyLock, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xproto::{ConnectionExt, GrabMode, ModMask},
    },
    rust_connection::RustConnection,
};
use zbus::zvariant::{DynamicType, ObjectPath, OwnedObjectPath, OwnedValue, Value};

const IDS: [&str; 4] = [
    "translation_toggle",
    "subtitles_toggle",
    "translation_hold",
    "read_text",
];
const HOLD: usize = 2;
const READ: usize = 3;
/// The modifiers that change what a key press means, without the locks.
const MODIFIERS: u16 = 1 | 4 | 8 | 64;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Chord {
    modifiers: u16,
    keysym: u32,
    /// The same keys as the portal writes them.
    trigger: String,
}
fn chord(text: &str) -> Option<Chord> {
    let mut modifiers = 0;
    let mut key = None;
    for token in text.split('+').map(|s| s.trim().to_ascii_lowercase()) {
        match token.as_str() {
            "shift" => modifiers |= 1,
            "ctrl" | "control" => modifiers |= 4,
            "alt" | "option" => modifiers |= 8,
            "win" | "windows" | "meta" | "cmd" => modifiers |= 64,
            _ if key.is_some() => return None,
            token => {
                let (keysym, name) = match token {
                    "space" => (0x20, "space"),
                    "backspace" => (0xff08, "BackSpace"),
                    "tab" => (0xff09, "Tab"),
                    "enter" | "return" => (0xff0d, "Return"),
                    "esc" | "escape" => (0xff1b, "Escape"),
                    "home" => (0xff50, "Home"),
                    "left" => (0xff51, "Left"),
                    "up" => (0xff52, "Up"),
                    "right" => (0xff53, "Right"),
                    "down" => (0xff54, "Down"),
                    "end" => (0xff57, "End"),
                    "delete" | "del" => (0xffff, "Delete"),
                    t if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => {
                        (t.as_bytes()[0].into(), t)
                    }
                    t => {
                        let number: u32 = t.strip_prefix('f')?.parse().ok()?;
                        if !(1..=24).contains(&number) {
                            return None;
                        }
                        key = Some((0xffbd + number, format!("F{number}")));
                        continue;
                    }
                };
                key = Some((keysym, name.to_owned()));
            }
        }
    }
    let (keysym, name) = key?;
    let mut trigger = String::new();
    for (bit, prefix) in [(4, "CTRL+"), (8, "ALT+"), (1, "SHIFT+"), (64, "LOGO+")] {
        if modifiers & bit != 0 {
            trigger += prefix;
        }
    }
    Some(Chord {
        modifiers,
        keysym,
        trigger: trigger + &name,
    })
}

/// Where presses go. Both ways of hearing them end here.
struct Target {
    wanted: [bool; 4],
    in_vr: bool,
    tx: Sender<Action>,
    ctx: Context,
    last: [Option<Instant>; 4],
    held: bool,
}
impl Target {
    fn press(&mut self, key: usize) {
        // A desktop may pass on a press that it also reports itself.
        let now = Instant::now();
        let again = self.last[key]
            .replace(now)
            .is_some_and(|last| now - last < Duration::from_millis(150));
        if again || !self.wanted[key] || (!self.in_vr && platform::process_id("vrserver").is_some())
        {
            return;
        }
        crate::journal::note(format!("hotkey {} pressed", key + 1));
        self.held |= key == HOLD;
        self.send(match key {
            0 => Action::ToggleTranslation,
            1 => Action::ToggleSubtitles,
            HOLD => Action::Hold(true),
            _ => Action::ReadText,
        });
    }
    fn release(&mut self, key: usize) {
        if key == HOLD && std::mem::take(&mut self.held) {
            self.send(Action::Hold(false));
        }
    }
    fn send(&self, action: Action) {
        let _ = self.tx.send(action);
        platform::wake_console(&self.ctx);
    }
}
type Shared = Arc<Mutex<Option<Target>>>;
fn with(target: &Shared, act: impl FnOnce(&mut Target)) {
    if let Some(target) = target.lock().as_mut() {
        act(target);
    }
}

pub struct Hotkeys {
    target: Shared,
    worker: Option<(UnixStream, thread::JoinHandle<()>)>,
}
impl Hotkeys {
    /// Outside a session (`session` false) only reading text has a key.
    pub fn start(c: &Config, session: bool, tx: Sender<Action>, ctx: Context) -> Option<Self> {
        if !c.b("/hotkeys/enabled") {
            return None;
        }
        let reading = c.b("/sight/enabled");
        let chords = IDS.map(|id| chord(c.s(&format!("/hotkeys/{id}"))));
        let target = Target {
            wanted: std::array::from_fn(|key| if key == READ { reading } else { session }),
            in_vr: c.b("/hotkeys/enabled_in_vr"),
            tx,
            ctx,
            last: [None; 4],
            held: false,
        };
        let wanted = target.wanted;
        let target = if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()) {
            let mut asked = chords.clone();
            if !reading {
                asked[READ] = None;
            }
            portal(asked, c.lang(&platform::locale()), target)
        } else {
            Arc::new(Mutex::new(Some(target)))
        };
        let grabs = std::array::from_fn(|key| chords[key].clone().filter(|_| wanted[key]));
        let worker = UnixStream::pair().ok().map(|(stop, stopped)| {
            let target = target.clone();
            let worker = thread::spawn(move || {
                if let Err(e) = listen(&grabs, stopped, &target) {
                    crate::journal::note(format!("X11 hotkeys ended: {e:#}"));
                }
            });
            (stop, worker)
        });
        Some(Self { target, worker })
    }
}
impl Drop for Hotkeys {
    fn drop(&mut self) {
        // Nobody would hear the end of a hold any more.
        if let Some(mut target) = self.target.lock().take() {
            target.release(HOLD);
        }
        if let Some((mut stop, worker)) = self.worker.take() {
            let _ = stop.write_all(&[0]);
            let _ = worker.join();
        }
    }
}

/// Hears the keys while an X11 window has the focus; on an X11 desktop, always.
fn listen(
    chords: &[Option<Chord>; 4],
    mut stopped: UnixStream,
    target: &Shared,
) -> anyhow::Result<()> {
    let (conn, screen) = RustConnection::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let (first, last) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn
        .get_keyboard_mapping(first, last - first + 1)?
        .reply()?;
    let codes = chords.each_ref().map(|chord| {
        let chord = chord.as_ref()?;
        let width = usize::from(map.keysyms_per_keycode).max(1);
        map.keysyms
            .chunks(width)
            .position(|symbols| symbols.contains(&chord.keysym))
            .map(|index| first + index as u8)
    });
    for (key, chord) in chords.iter().enumerate() {
        let Some(chord) = chord else { continue };
        let grabbed = codes[key].is_some_and(|code| {
            // Caps Lock and Num Lock count as modifiers, and must not matter.
            [0, 2, 16, 18].into_iter().all(|locks| {
                conn.grab_key(
                    false,
                    root,
                    ModMask::from(chord.modifiers | locks),
                    code,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .is_ok_and(|request| request.check().is_ok())
            })
        });
        if !grabbed {
            let warning = format!("Hotkey unavailable ({}).", key + 1);
            with(target, |t| t.send(Action::Warning(warning)));
        }
    }
    conn.flush()?;
    stopped.set_nonblocking(true)?;
    let mut down = [false; 4];
    loop {
        while let Some(event) = conn.poll_for_event()? {
            let Event::KeyPress(press) = event else {
                continue;
            };
            let state = u16::from(press.state) & MODIFIERS;
            for key in 0..4 {
                let fits = codes[key] == Some(press.detail)
                    && chords[key].as_ref().is_some_and(|c| c.modifiers == state);
                // A key that stays down repeats its press.
                if fits && !std::mem::replace(&mut down[key], true) {
                    with(target, |t| t.press(key));
                }
            }
        }
        let held = down.contains(&true);
        if held {
            let keys = conn.query_keymap()?.reply()?.keys;
            for key in 0..4 {
                let up = codes[key]
                    .is_none_or(|code| keys[usize::from(code / 8)] & (1 << (code % 8)) == 0);
                if down[key] && up {
                    down[key] = false;
                    with(target, |t| t.release(key));
                }
            }
            // The reply may bring events with it, which the short wait below picks up.
        }
        let mut waits = [conn.stream().as_raw_fd(), stopped.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let wait = if held { 30 } else { 1000 };
        unsafe { libc::poll(waits.as_mut_ptr(), 2, wait) };
        if stopped.read(&mut [0]).is_ok() {
            return Ok(());
        }
    }
}

/// Asks the desktop once for each set of keys and then only changes who listens, because
/// asking can open a dialog. What the user answered there also holds for this set.
fn portal(chords: [Option<Chord>; 4], lang: Lang, target: Target) -> Shared {
    type Asked = ([Option<Chord>; 4], Shared, tokio::sync::oneshot::Sender<()>);
    static ASKED: LazyLock<Mutex<Option<Asked>>> = LazyLock::new(Mutex::default);
    let mut asked = ASKED.lock();
    if let Some((old, shared, _)) = &*asked
        && *old == chords
    {
        *shared.lock() = Some(target);
        return shared.clone();
    }
    let shared = Arc::new(Mutex::new(Some(target)));
    let (stop, stopped) = tokio::sync::oneshot::channel();
    // Dropping the sender of the old set ends its session.
    *asked = Some((chords.clone(), shared.clone(), stop));
    let target = shared.clone();
    thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async {
            tokio::select! {
                _ = stopped => {}
                end = ask(&chords, lang, &target) => {
                    if let Err(e) = end {
                        crate::journal::note(format!("no hotkeys from the desktop: {e:#}"));
                    }
                }
            }
        });
    });
    shared
}
const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// Calls the portal, which answers with a signal once the user has decided.
async fn request<B: zbus::export::serde::Serialize + DynamicType>(
    portal: &zbus::Proxy<'_>,
    method: &str,
    body: &B,
) -> anyhow::Result<HashMap<String, OwnedValue>> {
    let connection = portal.connection();
    let me = connection.unique_name().context("Not on the session bus")?;
    let me = me.trim_start_matches(':').replace('.', "_");
    let path = format!("/org/freedesktop/portal/desktop/request/{me}/{method}");
    let request =
        zbus::Proxy::new(connection, PORTAL, path, "org.freedesktop.portal.Request").await?;
    let mut answers = request.receive_signal("Response").await?;
    portal.call_method(method, body).await?;
    let answer = answers.next().await.context("The portal went away")?;
    let (refused, results): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize()?;
    anyhow::ensure!(refused == 0, "{method} was refused ({refused})");
    Ok(results)
}
async fn ask(chords: &[Option<Chord>; 4], lang: Lang, target: &Shared) -> anyhow::Result<()> {
    let names = [
        lang.t(
            "번역 켜기/끄기",
            "Turn translation on or off",
            "翻訳のオン/オフ",
            "开启/关闭翻译",
        ),
        lang.t(
            "자막 켜기/끄기",
            "Turn captions on or off",
            "字幕のオン/オフ",
            "开启/关闭字幕",
        ),
        lang.t(
            "누르는 동안 번역 멈추기",
            "Hold to pause translation",
            "押している間は翻訳を一時停止",
            "按住时暂停翻译",
        ),
        lang.t("화면 번역", "Translate the screen", "画面翻訳", "屏幕翻译"),
    ];
    let keys: Vec<(&str, HashMap<&str, Value<'_>>)> = (0..4)
        .filter_map(|key| {
            let trigger = chords[key].as_ref()?.trigger.as_str();
            let about = [
                ("description", Value::from(names[key])),
                ("preferred_trigger", Value::from(trigger)),
            ];
            Some((IDS[key], about.into()))
        })
        .collect();
    if keys.is_empty() {
        return Ok(());
    }
    // Ending the connection also ends the session.
    let connection = zbus::Connection::session().await?;
    let portal = zbus::Proxy::new(
        &connection,
        PORTAL,
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.GlobalShortcuts",
    )
    .await?;
    let mut pressed = portal.receive_signal("Activated").await?;
    let mut released = portal.receive_signal("Deactivated").await?;
    // KDE files the keys of a program it cannot name under this token, so it must stay the
    // same for the choice to last.
    let options: HashMap<&str, Value<'_>> = [
        ("handle_token", "CreateSession".into()),
        ("session_handle_token", "vrclt".into()),
    ]
    .into();
    let created = request(&portal, "CreateSession", &(options,)).await?;
    let session: &str = created
        .get("session_handle")
        .context("The portal opened no session")?
        .downcast_ref()?;
    let session = ObjectPath::try_from(session)?;
    let options: HashMap<&str, Value<'_>> = [("handle_token", "BindShortcuts".into())].into();
    request(&portal, "BindShortcuts", &(&session, &keys, "", options)).await?;
    crate::journal::note("the desktop listens to the hotkeys");
    loop {
        let (event, press) = tokio::select! {
            Some(event) = pressed.next() => (event, true),
            Some(event) = released.next() => (event, false),
            else => return Ok(()),
        };
        type Key = (OwnedObjectPath, String, u64, HashMap<String, OwnedValue>);
        let (of, id, ..): Key = event.body().deserialize()?;
        let Some(key) = IDS.iter().position(|known| *known == id) else {
            continue;
        };
        if of.as_str() == session.as_str() {
            with(
                target,
                |t| if press { t.press(key) } else { t.release(key) },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{process::Command, sync::mpsc};

    #[test]
    fn hotkeys_are_read_like_on_windows() {
        let keys = chord("Ctrl+Alt+T").unwrap();
        assert_eq!((keys.modifiers, keys.keysym), (12, 0x74));
        assert_eq!(keys.trigger, "CTRL+ALT+t");
        let keys = chord("shift + win + f13").unwrap();
        assert_eq!((keys.modifiers, keys.keysym), (65, 0xffca));
        assert_eq!(keys.trigger, "SHIFT+LOGO+F13");
        for wrong in ["", "Ctrl", "A+B", "F25", "F0", "Ctrl+한"] {
            assert_eq!(chord(wrong), None, "{wrong}");
        }
    }

    #[test]
    #[ignore = "Presses keys with xdotool on the X11 display in DISPLAY"]
    fn keys_are_heard_once_and_a_hold_ends_with_its_key() {
        let keys = |args: &[&str]| {
            assert!(
                Command::new("xdotool")
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
            thread::sleep(Duration::from_millis(250));
        };
        let mut cfg = Config::default();
        cfg.data["hotkeys"]["translation_hold"] = "Ctrl+Alt+H".into();
        cfg.data["sight"]["enabled"] = true.into();
        let (tx, rx) = mpsc::channel();
        let start = |session| Hotkeys::start(&cfg, session, tx.clone(), Context::default());
        let hotkeys = start(true);
        thread::sleep(Duration::from_millis(500));
        keys(&["key", "ctrl+alt+t"]);
        assert!(matches!(rx.try_recv(), Ok(Action::ToggleTranslation)));
        keys(&["key", "Num_Lock", "key", "ctrl+alt+s", "key", "Num_Lock"]);
        assert!(matches!(rx.try_recv(), Ok(Action::ToggleSubtitles)));
        keys(&["key", "ctrl+t", "key", "t"]);
        assert!(rx.try_recv().is_err());
        keys(&["keydown", "ctrl", "keydown", "alt", "keydown", "h"]);
        thread::sleep(Duration::from_millis(900));
        assert!(matches!(rx.try_recv(), Ok(Action::Hold(true))));
        assert!(rx.try_recv().is_err());
        keys(&["keyup", "h", "keyup", "alt", "keyup", "ctrl"]);
        assert!(matches!(rx.try_recv(), Ok(Action::Hold(false))));
        drop(hotkeys);
        // The keys are free again, and outside a session only reading has one.
        let hotkeys = start(false);
        thread::sleep(Duration::from_millis(500));
        keys(&["key", "ctrl+alt+t"]);
        assert!(rx.try_recv().is_err());
        keys(&["key", "ctrl+alt+r"]);
        assert!(matches!(rx.try_recv(), Ok(Action::ReadText)));
        // A second program cannot have the same keys, and says so.
        let _second = start(false);
        thread::sleep(Duration::from_millis(500));
        assert!(matches!(rx.try_recv(), Ok(Action::Warning(_))));
        drop(hotkeys);
    }

    #[test]
    #[ignore = "Needs a Wayland desktop; listens for 12 seconds and expects Ctrl+Alt+T"]
    fn the_desktop_passes_on_its_hotkeys() {
        let (tx, rx) = mpsc::channel();
        let _hotkeys = Hotkeys::start(&Config::default(), true, tx, Context::default());
        let action = rx.recv_timeout(Duration::from_secs(12));
        assert!(matches!(action, Ok(Action::ToggleTranslation)));
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    }
}

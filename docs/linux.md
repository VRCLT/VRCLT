# Building on Linux

The Linux port is in progress. The app opens, hears the microphone and the game, and plays
the translated voice. It was tested with virtual sound devices only, not yet with VRChat.

On Ubuntu 24.04, with Rust installed:

```sh
sudo apt install build-essential cmake clang libclang-dev pkg-config libssl-dev libpulse-dev
export CMAKE_POLICY_VERSION_MINIMUM=3.5
cargo test --release --locked
cargo build --release --locked
```

| Part | State |
| --- | --- |
| Console, settings, captions in the console | Builds and opens |
| Microphone, game sound, playback, virtual microphone | Works on PipeWire and PulseAudio with virtual devices (`src/linux/sound.rs`) |
| Caption window on the desktop | Works on X11 and on KDE with Wayland, above a full-screen window (`src/linux/subtitle_window.rs`) |
| Hotkeys | Work on X11; on Wayland see below (`src/linux/hotkeys.rs`) |
| Tray icon | Not yet |
| VRChat settings inside Proton | Not yet |
| SteamVR panels | Written, never run (`src/linux/textures.rs`) |
| Reading text in the headset | Not yet |
| Engine on this PC (llama.cpp) | Package starts; not tried with a model |
| GPU speech filter (audio.cpp) | Its package needs glibc 2.43, newer than Ubuntu 24.04 has |
| Updates | Not yet; no Linux release exists |

## Virtual microphone

`Add virtual microphone` in the app takes the place of VB-CABLE. It adds the output
`CABLE Input (VRCLT)` and the microphone `CABLE Output (VRCLT)` to the sound server; select
the microphone in VRChat. The sound server forgets them when it restarts, so the app adds
them again when it opens, as long as `~/.config/vrclt/virtual-microphone` exists. To remove
them, close the app, delete that file and log in again.

The sound tests play tones, so they only run when asked for, with `pulseaudio-utils` and
`python3` installed:

```sh
cargo test --release --locked linux::tests -- --ignored --test-threads=1
```

## Hotkeys on Wayland

A Wayland desktop does not tell a program about keys pressed in other windows. VRCLT hears
its hotkeys while an X11 window has the focus, which includes a game under Proton. For all
other windows it asks the desktop through the GlobalShortcuts portal, and the desktop may
open a window to confirm the keys. The keys can then be changed in the desktop's settings.
Only the request was tested with KDE Plasma 5.27, not pressing a key after confirming it.

The caption window needs XWayland, which the common desktops include.

The tests of both use the display in `DISPLAY` and need `xdotool`:

```sh
cargo test --release --locked clicks_pass -- --ignored
cargo test --release --locked keys_are_heard -- --ignored
```

## Files

Settings are in `~/.config/vrclt`, and downloaded models in `~/.local/share/vrclt`.
The Linux side of each part is in `src/linux/`.

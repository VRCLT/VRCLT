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
| Caption window on the desktop, hotkeys, tray | Not yet |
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

## Files

Settings are in `~/.config/vrclt`, and downloaded models in `~/.local/share/vrclt`.
The Linux side of each part is in `src/linux/`.

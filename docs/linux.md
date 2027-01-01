# Building on Linux

The Linux port is in progress. The app builds and opens, and its tests run. It is not
usable for translation yet.

On Ubuntu 24.04, with Rust installed:

```sh
sudo apt install build-essential cmake clang libclang-dev pkg-config libssl-dev
export CMAKE_POLICY_VERSION_MINIMUM=3.5
cargo test --release --locked
cargo build --release --locked
```

| Part | State |
| --- | --- |
| Console, settings, captions in the console | Builds and opens |
| Microphone, game sound, playback, virtual microphone | Not yet (`src/linux/sound.rs`) |
| Caption window on the desktop, hotkeys, tray | Not yet |
| VRChat settings inside Proton | Not yet |
| SteamVR panels | Written, never run (`src/linux/textures.rs`) |
| Reading text in the headset | Not yet |
| Engine on this PC (llama.cpp) | Package starts; not tried with a model |
| GPU speech filter (audio.cpp) | Its package needs glibc 2.43, newer than Ubuntu 24.04 has |
| Updates | Not yet; no Linux release exists |

Settings are in `~/.config/vrclt`, and downloaded models in `~/.local/share/vrclt`.
The Linux side of each part is in `src/linux/`.

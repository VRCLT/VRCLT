//! Sound devices and streams: WASAPI on Windows. The Linux side offers the same calls.
#[cfg(windows)]
pub use wasapi::*;

#[cfg(not(windows))]
#[path = "linux/sound.rs"]
mod linux;
#[cfg(not(windows))]
pub use linux::*;

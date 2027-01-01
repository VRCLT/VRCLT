//! Linux builds are not published yet, so there is nothing to update to.
use anyhow::{Result, bail};
use semver::Version;

#[allow(dead_code)]
pub enum Status {
    Idle,
    Checking,
    Downloading(u8),
    Current,
    Ready(Version, ()),
    Error(String),
}
pub struct Updater {
    pub status: Status,
}
impl Default for Updater {
    fn default() -> Self {
        Self {
            status: Status::Idle,
        }
    }
}
impl Updater {
    pub fn check(&mut self, _: &eframe::egui::Context) {
        self.status = Status::Error("Updates are not available on Linux yet".into());
    }
    pub fn tick(&mut self, _auto: bool, _: &eframe::egui::Context) {}
    pub fn cancel(&mut self) {
        self.status = Status::Idle;
    }
    pub fn install(&mut self, _restart: bool) -> bool {
        false
    }
}
pub fn finish_install(_: &[String]) -> Result<()> {
    bail!("Updates are not available on Linux yet")
}

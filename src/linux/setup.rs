//! The game's own settings live inside its Proton folder, which is not read yet.
use super::Game;
use anyhow::{Result, bail};

pub async fn install_cable() -> Result<()> {
    bail!("VB-CABLE is only for Windows")
}
pub struct Changes;
impl Changes {
    pub fn apply(_mic: Option<&str>, _osc: bool) -> Result<Self> {
        bail!("Changing VRChat's settings is not supported on Linux yet")
    }
    pub fn undo(&self) -> Result<()> {
        Ok(())
    }
}
pub(super) fn game() -> Game {
    Game::default()
}

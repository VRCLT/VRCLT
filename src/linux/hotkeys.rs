//! Global hotkeys are not supported on Linux yet.
use crate::{config::Config, osc::Action};
use eframe::egui::Context;
use std::sync::mpsc::Sender;

pub struct Hotkeys;
impl Hotkeys {
    pub fn start(_: &Config, _session: bool, _: Sender<Action>, _: Context) -> Option<Self> {
        None
    }
}

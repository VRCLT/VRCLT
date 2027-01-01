//! There is no tray icon on Linux yet, so closing the window quits the app.
use crate::{labels::Lang, osc::Action};
use eframe::egui::{Context, IconData};
use std::sync::mpsc::Sender;

pub struct Tray;
impl Tray {
    pub fn new(_: IconData, _: Lang, _: Sender<Action>, _: &Context) -> Option<Self> {
        None
    }
    pub fn set_language(&self, _: Lang) {}
}

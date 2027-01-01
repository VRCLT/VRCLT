//! The caption window on the desktop is not supported on Linux yet. Captions still
//! appear in the app itself.
use crate::captions::Row;
use eframe::egui::Rect;

pub(super) struct CaptionWindow;
pub(super) fn pump_messages() {}
pub(super) fn end_move(_: &std::thread::JoinHandle<()>) {}
impl CaptionWindow {
    pub fn new(_: Rect) -> Option<Self> {
        None
    }
    pub fn bounds(&self) -> Option<Rect> {
        None
    }
    pub fn set_bounds(&self, _: Rect) {}
    pub fn finished_edit(&self) -> bool {
        false
    }
    pub fn hide(&mut self) {}
    pub fn display(&mut self, _: &[Row], _font: f32, _editing: bool) {}
}

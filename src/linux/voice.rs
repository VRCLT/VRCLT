//! There are no voices on this PC to speak with on Linux yet.
use super::Voice;
use crate::audio::ComApartment;
use anyhow::{Result, bail};

pub fn installed(_: &ComApartment) -> Vec<Voice> {
    Vec::new()
}
pub fn synthesize(voice: &Voice, _text: &str) -> Result<Vec<u8>> {
    bail!("The voice {} is not supported on Linux yet", voice.name)
}

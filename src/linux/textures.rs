//! Hands panels to SteamVR as plain pixels, which needs no graphics API.
use super::check;
use crate::sight::ocr::Picture;
use anyhow::{Context, Result, bail, ensure};
use openvr_sys as vr;
use std::marker::PhantomData;

/// Reading the headset picture is not supported on Linux yet, so none is ever made.
pub(super) struct Mirror<'b>(PhantomData<&'b ()>);
/// Owned by the VR render thread for the lifetime of one OpenVR session.
pub(super) struct Textures<'a> {
    overlays: &'a vr::VR_IVROverlay_FnTable,
}
impl<'a> Textures<'a> {
    pub fn new(
        _: &vr::VR_IVRSystem_FnTable,
        overlays: &'a vr::VR_IVROverlay_FnTable,
    ) -> Result<Self> {
        Ok(Self { overlays })
    }
    pub fn upload(&mut self, handle: u64, rgba: &[u8], width: u32, height: u32) -> Result<()> {
        ensure!(
            width > 0
                && height > 0
                && (width as usize)
                    .checked_mul(height as usize)
                    .and_then(|n| n.checked_mul(4))
                    == Some(rgba.len()),
            "Invalid RGBA overlay dimensions"
        );
        // SteamVR copies the pixels before this returns.
        let pixels = rgba.as_ptr().cast_mut().cast();
        check(unsafe { self.overlays.SetOverlayRaw.unwrap()(handle, pixels, width, height, 4) })
            .context("Submit SteamVR picture")
    }
    pub fn mirror<'b>(&self, _: &'b vr::VR_IVRCompositor_FnTable) -> Result<Mirror<'b>> {
        bail!("Reading text in the headset is not supported on Linux yet")
    }
    pub fn eyes(
        &self,
        _: &Mirror,
        _slopes: [[f32; 4]; 2],
        _wanted: [[f32; 4]; 2],
    ) -> Result<[(Picture, [f32; 4]); 2]> {
        bail!("Reading text in the headset is not supported on Linux yet")
    }
}

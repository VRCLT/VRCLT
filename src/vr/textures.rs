use super::check;
#[cfg(test)]
mod tests;
use crate::sight::ocr::Picture;
use anyhow::{Context, Result, bail, ensure};
use openvr_sys as vr;
use std::collections::HashMap;
use windows::{
    Win32::Graphics::{
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN},
        Direct3D11::*,
        Dxgi::{Common::*, CreateDXGIFactory1, IDXGIFactory1},
    },
    core::Interface,
};

struct Surface {
    texture: ID3D11Texture2D,
    size: [u32; 2],
}

/// The compositor's own copies of what the eyes see.
pub(super) struct Mirror<'b> {
    compositor: &'b vr::VR_IVRCompositor_FnTable,
    views: Vec<*mut std::ffi::c_void>,
}
impl Drop for Mirror<'_> {
    fn drop(&mut self) {
        for view in self.views.drain(..) {
            unsafe { self.compositor.ReleaseMirrorTextureD3D11.unwrap()(view) };
        }
    }
}
struct Copied {
    staging: ID3D11Texture2D,
    desc: D3D11_TEXTURE2D_DESC,
    slopes: [f32; 4],
}
/// Owned by the VR render thread for the lifetime of one OpenVR session.
pub(super) struct Textures<'a> {
    overlays: &'a vr::VR_IVROverlay_FnTable,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    surfaces: HashMap<u64, Surface>,
}
impl<'a> Textures<'a> {
    pub fn new(
        system: &vr::VR_IVRSystem_FnTable,
        overlays: &'a vr::VR_IVROverlay_FnTable,
    ) -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut index = -1;
            system.GetDXGIOutputInfo.unwrap()(&mut index);
            let adapter = (index >= 0)
                .then(|| factory.EnumAdapters(index as u32))
                .transpose()?;
            let driver = if adapter.is_some() {
                D3D_DRIVER_TYPE_UNKNOWN
            } else {
                D3D_DRIVER_TYPE_HARDWARE
            };
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                adapter.as_ref(),
                driver,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .context("Create SteamVR graphics device")?;
            Ok(Self {
                overlays,
                device: device.context("Missing D3D11 device")?,
                context: context.context("Missing D3D11 immediate context")?,
                surfaces: HashMap::new(),
            })
        }
    }
    pub fn upload(&mut self, handle: u64, rgba: &[u8], width: u32, height: u32) -> Result<()> {
        let pitch = width.checked_mul(4).context("Overlay row too wide")?;
        ensure!(
            width > 0
                && height > 0
                && (pitch as usize).checked_mul(height as usize) == Some(rgba.len()),
            "Invalid RGBA overlay dimensions"
        );
        let size = [width, height];
        if let Some(surface) = self.surfaces.get(&handle).filter(|s| s.size == size) {
            unsafe {
                self.context.UpdateSubresource(
                    &surface.texture,
                    0,
                    None,
                    rgba.as_ptr().cast(),
                    pitch,
                    0,
                );
            }
            return self.submit(handle, &surface.texture);
        }
        // Populate the replacement before swapping it in when the panel is resized.
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
            MiscFlags: D3D11_RESOURCE_MISC_SHARED.0 as u32,
            ..Default::default()
        };
        let initial = D3D11_SUBRESOURCE_DATA {
            pSysMem: rgba.as_ptr().cast(),
            SysMemPitch: pitch,
            SysMemSlicePitch: 0,
        };
        let mut texture = None;
        unsafe {
            self.device
                .CreateTexture2D(&desc, Some(&initial), Some(&mut texture))?;
        }
        let texture = texture.context("Missing SteamVR texture")?;
        self.submit(handle, &texture)?;
        self.surfaces.insert(handle, Surface { texture, size });
        Ok(())
    }
    /// Asks the compositor to share what both eyes see. It goes on doing so until the
    /// result is dropped; what it gives at first can be an old picture.
    pub fn mirror<'b>(&self, compositor: &'b vr::VR_IVRCompositor_FnTable) -> Result<Mirror<'b>> {
        let mut mirror = Mirror {
            compositor,
            views: Vec::with_capacity(2),
        };
        for eye in 0..2 {
            let mut raw = std::ptr::null_mut();
            let err = unsafe {
                compositor.GetMirrorTextureD3D11.unwrap()(eye, self.device.as_raw(), &mut raw)
            };
            ensure!(
                err == 0 && !raw.is_null(),
                "The headset picture is not available ({err})"
            );
            mirror.views.push(raw);
        }
        Ok(mirror)
    }
    /// Copies what both eyes see now, and the slopes of the edges of each picture.
    /// `wanted` is the part of each view to take, as slopes too.
    pub fn eyes(
        &self,
        mirror: &Mirror,
        slopes: [[f32; 4]; 2],
        wanted: [[f32; 4]; 2],
    ) -> Result<[(Picture, [f32; 4]); 2]> {
        // Reading a picture back takes long enough for the head to move. Both copies are
        // made on the graphics card first, so that the eyes show the same moment.
        let copy = |eye: usize| unsafe {
            ID3D11ShaderResourceView::from_raw_borrowed(&mirror.views[eye])
                .context("Missing headset picture")
                .and_then(|view| self.copy(view, slopes[eye], wanted[eye]))
        };
        let (left, right) = (copy(0)?, copy(1)?);
        unsafe { self.context.Flush() };
        Ok([self.fetch(left)?, self.fetch(right)?])
    }
    fn copy(
        &self,
        view: &ID3D11ShaderResourceView,
        slopes: [f32; 4],
        wanted: [f32; 4],
    ) -> Result<Copied> {
        unsafe {
            let source: ID3D11Texture2D = view.GetResource()?.cast()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            source.GetDesc(&mut desc);
            ensure!(desc.SampleDesc.Count == 1, "Unsupported headset picture");
            let (width, height) = (desc.Width, desc.Height);
            let place = |slope: f32, from: f32, to: f32, size: u32| {
                ((slope - from) / (to - from) * size as f32).clamp(0., size as f32) as u32
            };
            let [left, right, top, bottom] = slopes;
            let [x0, x1] = [wanted[0], wanted[1]].map(|s| place(s, left, right, width));
            let [y0, y1] = [wanted[2], wanted[3]].map(|s| place(s, top, bottom, height));
            ensure!(x1 > x0 && y1 > y0, "Empty headset picture");
            desc.Width = x1 - x0;
            desc.Height = y1 - y0;
            desc.MipLevels = 1;
            desc.ArraySize = 1;
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            self.device
                .CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.context("Missing staging texture")?;
            let part = D3D11_BOX {
                left: x0,
                top: y0,
                front: 0,
                right: x1,
                bottom: y1,
                back: 1,
            };
            self.context
                .CopySubresourceRegion(&staging, 0, 0, 0, 0, &source, 0, Some(&part));
            let at =
                |i: u32, from: f32, to: f32, size: u32| from + (to - from) * i as f32 / size as f32;
            Ok(Copied {
                staging,
                desc,
                slopes: [
                    at(x0, left, right, width),
                    at(x1, left, right, width),
                    at(y0, top, bottom, height),
                    at(y1, top, bottom, height),
                ],
            })
        }
    }
    fn fetch(&self, copied: Copied) -> Result<(Picture, [f32; 4])> {
        let desc = &copied.desc;
        let decode: fn([u8; 4]) -> [u8; 3] = match desc.Format {
            DXGI_FORMAT_R8G8B8A8_TYPELESS
            | DXGI_FORMAT_R8G8B8A8_UNORM
            | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => |p| [p[0], p[1], p[2]],
            DXGI_FORMAT_B8G8R8A8_TYPELESS
            | DXGI_FORMAT_B8G8R8A8_UNORM
            | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
            | DXGI_FORMAT_B8G8R8X8_TYPELESS
            | DXGI_FORMAT_B8G8R8X8_UNORM
            | DXGI_FORMAT_B8G8R8X8_UNORM_SRGB => |p| [p[2], p[1], p[0]],
            DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM => |p| {
                let v = u32::from_le_bytes(p);
                [0, 10, 20].map(|shift| ((v >> shift & 1023) >> 2) as u8)
            },
            other => bail!("Unsupported headset picture format {}", other.0),
        };
        let (width, height) = (desc.Width as usize, desc.Height as usize);
        let mut rgb = Vec::with_capacity(width * height * 3);
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&copied.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for y in 0..height {
                let row = std::slice::from_raw_parts(
                    mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize),
                    width * 4,
                );
                for p in row.as_chunks::<4>().0 {
                    rgb.extend(decode(*p));
                }
            }
            self.context.Unmap(&copied.staging, 0);
        }
        Ok((Picture { width, height, rgb }, copied.slopes))
    }
    fn submit(&self, handle: u64, texture: &ID3D11Texture2D) -> Result<()> {
        let mut frame = vr::Texture_t {
            handle: texture.as_raw(),
            eType: vr::ETextureType_TextureType_DirectX,
            eColorSpace: vr::EColorSpace_ColorSpace_Gamma,
        };
        unsafe {
            self.context.Flush();
            check(self.overlays.SetOverlayTexture.unwrap()(handle, &mut frame))
        }
        .context("Submit SteamVR texture")
    }
}

//! The part of the `wasapi` interface that VRCLT uses. PipeWire is not connected yet:
//! no device is listed, and opening one says so.
use std::fmt;

#[derive(Debug)]
pub struct Unavailable;
impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sound is not supported on Linux yet")
    }
}
impl std::error::Error for Unavailable {}
type Answer<T> = Result<T, Unavailable>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Render,
    Capture,
}
pub enum SampleType {
    Int,
    Float,
}
#[allow(dead_code)]
pub enum StreamMode {
    EventsShared {
        autoconvert: bool,
        buffer_duration_hns: i64,
    },
    PollingShared {
        autoconvert: bool,
        buffer_duration_hns: i64,
    },
}
pub struct WaveFormat;
impl WaveFormat {
    pub fn new(
        _stored_bits: usize,
        _valid_bits: usize,
        _kind: SampleType,
        _rate: usize,
        _channels: usize,
        _mask: Option<u32>,
    ) -> Self {
        Self
    }
}

/// Threads need no preparation here, unlike with COM.
pub struct Ready;
impl Ready {
    pub fn ok(self) -> Answer<()> {
        Ok(())
    }
}
pub fn initialize_mta() -> Ready {
    Ready
}
pub fn deinitialize() {}

pub struct DeviceEnumerator;
impl DeviceEnumerator {
    pub fn new() -> Answer<Self> {
        Ok(Self)
    }
    pub fn get_device_collection(&self, _: Direction) -> Answer<DeviceCollection> {
        Ok(DeviceCollection)
    }
    pub fn get_default_device(&self, _: Direction) -> Answer<Device> {
        Err(Unavailable)
    }
}
pub struct DeviceCollection;
impl IntoIterator for &DeviceCollection {
    type Item = Answer<Device>;
    type IntoIter = std::iter::Empty<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        std::iter::empty()
    }
}
pub struct Device(());
impl Device {
    pub fn get_friendlyname(&self) -> Answer<String> {
        Err(Unavailable)
    }
    pub fn get_interface_friendlyname(&self) -> Answer<String> {
        Err(Unavailable)
    }
    pub fn get_id(&self) -> Answer<String> {
        Err(Unavailable)
    }
    pub fn get_iaudioclient(&self) -> Answer<AudioClient> {
        Err(Unavailable)
    }
}
pub struct AudioClient(());
impl AudioClient {
    pub fn new_application_loopback_client(_process: u32, _tree: bool) -> Answer<Self> {
        Err(Unavailable)
    }
    pub fn initialize_client(
        &mut self,
        _: &WaveFormat,
        _: Direction,
        _: StreamMode,
        _session: Option<()>,
    ) -> Answer<()> {
        Err(Unavailable)
    }
    pub fn set_get_eventhandle(&self) -> Answer<Handle> {
        Err(Unavailable)
    }
    pub fn get_audiorenderclient(&self) -> Answer<AudioRenderClient> {
        Err(Unavailable)
    }
    pub fn get_audiocaptureclient(&self) -> Answer<AudioCaptureClient> {
        Err(Unavailable)
    }
    pub fn get_buffer_size(&self) -> Answer<u32> {
        Err(Unavailable)
    }
    pub fn get_available_space_in_frames(&self) -> Answer<u32> {
        Err(Unavailable)
    }
    pub fn start_stream(&self) -> Answer<()> {
        Err(Unavailable)
    }
    pub fn stop_stream(&self) -> Answer<()> {
        Err(Unavailable)
    }
}
pub struct Handle(());
impl Handle {
    pub fn wait_for_event(&self, _timeout_ms: u32) -> Answer<()> {
        Err(Unavailable)
    }
}
pub struct AudioRenderClient(());
impl AudioRenderClient {
    pub fn write_to_device(&self, _: &[u8], _flags: Option<()>) -> Answer<()> {
        Err(Unavailable)
    }
}
pub struct BufferFlags {
    pub silent: bool,
}
pub struct BufferInfo {
    pub flags: BufferFlags,
}
pub struct AudioCaptureClient(());
impl AudioCaptureClient {
    pub fn get_next_packet_size(&self) -> Answer<Option<u32>> {
        Err(Unavailable)
    }
    pub fn read_from_device(&self, _: &mut [u8]) -> Answer<(u32, BufferInfo)> {
        Err(Unavailable)
    }
}

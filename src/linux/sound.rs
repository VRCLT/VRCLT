//! The part of the `wasapi` interface that VRCLT uses, over the PulseAudio protocol.
//! PipeWire answers it too, so one client covers both sound servers.
use crate::platform;
use libpulse_binding::{
    callbacks::ListResult,
    context::{
        Context, FlagSet as ContextFlags,
        subscribe::{Facility, InterestMaskSet},
    },
    def::BufferAttr,
    mainloop::standard::Mainloop,
    proplist::{Proplist, properties},
    sample::{Format, Spec},
    stream::{FlagSet, PeekResult, SeekMode, Stream},
    time::MicroSeconds,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt, fs,
    rc::Rc,
    sync::Mutex,
    time::{Duration, Instant},
};

/// How long the sound server may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// A stream that sent nothing for this long is not waited for.
const QUIET: Duration = Duration::from_millis(60);

#[derive(Debug)]
pub struct Error(String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
type Answer<T> = Result<T, Error>;
fn failed<T>(what: impl Into<String>) -> Answer<T> {
    Err(Error(what.into()))
}
fn lost() -> Error {
    Error("The connection to the sound server was lost".into())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Render,
    Capture,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SampleType {
    Int,
    Float,
}
/// The server sets the pace here, so the modes only exist for the shared code.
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
#[derive(Clone, Copy)]
pub struct WaveFormat {
    kind: SampleType,
    rate: usize,
    channels: usize,
}
impl WaveFormat {
    pub fn new(
        _stored_bits: usize,
        _valid_bits: usize,
        kind: SampleType,
        rate: usize,
        channels: usize,
        _mask: Option<u32>,
    ) -> Self {
        Self {
            kind,
            rate,
            channels,
        }
    }
    fn sample_bytes(&self) -> usize {
        match self.kind {
            SampleType::Int => 2,
            SampleType::Float => 4,
        }
    }
    fn frame_bytes(&self) -> usize {
        self.sample_bytes() * self.channels
    }
    fn spec(&self, format: Format) -> Spec {
        Spec {
            format,
            rate: self.rate as u32,
            channels: self.channels as u8,
        }
    }
    /// The bytes of this many milliseconds, when a sample takes `sample` bytes.
    fn bytes(&self, ms: usize, sample: usize) -> u32 {
        (self.rate * ms / 1000 * self.channels * sample) as u32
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

/// What a question to the server has brought so far.
struct Reply<T> {
    items: RefCell<Vec<T>>,
    done: Cell<bool>,
}
impl<T> Reply<T> {
    fn end(&self) {
        self.done.set(true);
    }
    fn add(&self, item: T) {
        self.items.borrow_mut().push(item);
    }
}

struct Sink {
    index: u32,
    name: String,
    description: String,
    monitor: String,
}
struct Playing {
    index: u32,
    sink: u32,
    process: Option<u32>,
    names: [String; 2],
}

/// One connection to the sound server, driven by the thread that owns it.
struct Link {
    context: Context,
    mainloop: Mainloop,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.context.disconnect();
    }
}
impl Link {
    fn open() -> Answer<Self> {
        const UNREACHABLE: &str = "No sound server answers (PipeWire or PulseAudio)";
        let mainloop = Mainloop::new().ok_or_else(lost)?;
        let mut about = Proplist::new().ok_or_else(lost)?;
        let _ = about.set_str(properties::APPLICATION_NAME, "VRCLT");
        let context = Context::new_with_proplist(&mainloop, "VRCLT", &about).ok_or_else(lost)?;
        let mut link = Self { context, mainloop };
        link.context
            .connect(None, ContextFlags::NOFLAGS, None)
            .map_err(|e| Error(format!("{UNREACHABLE}: {e}")))?;
        use libpulse_binding::context::State;
        let deadline = Instant::now() + PATIENCE;
        loop {
            match link.context.get_state() {
                State::Ready => return Ok(link),
                State::Failed | State::Terminated => {
                    return failed(format!("{UNREACHABLE}: {}", link.context.errno()));
                }
                _ if Instant::now() >= deadline => return failed(UNREACHABLE),
                _ => link.turn(Duration::from_millis(50))?,
            };
        }
    }
    fn alive(&self) -> bool {
        self.context.get_state() == libpulse_binding::context::State::Ready
    }
    /// Handles what the server sent, waiting for it at most this long.
    fn turn(&mut self, wait: Duration) -> Answer<u32> {
        // Rounded up, so that the last part of a wait does not spin.
        let wait = MicroSeconds(wait.as_micros().min(1_000_000) as u64 + 1);
        self.mainloop
            .prepare(Some(wait))
            .and_then(|()| self.mainloop.poll())
            .and_then(|_| self.mainloop.dispatch())
            .map_err(|_| lost())
    }
    fn ask<T>(&mut self, start: impl FnOnce(&mut Context, Rc<Reply<T>>)) -> Answer<Vec<T>> {
        let reply = Rc::new(Reply {
            items: RefCell::default(),
            done: Cell::new(false),
        });
        if !self.alive() {
            return Err(lost());
        }
        start(&mut self.context, reply.clone());
        let deadline = Instant::now() + PATIENCE;
        while !reply.done.get() {
            if !self.alive() {
                return Err(lost());
            }
            if Instant::now() >= deadline {
                return failed("The sound server does not answer");
            }
            self.turn(Duration::from_millis(50))?;
        }
        Ok(reply.items.take())
    }
    fn sinks(&mut self) -> Answer<Vec<Sink>> {
        self.ask(|context, reply| {
            context
                .introspect()
                .get_sink_info_list(move |answer| match answer {
                    ListResult::Item(sink) => reply.add(Sink {
                        index: sink.index,
                        name: text(&sink.name),
                        description: text(&sink.description),
                        monitor: text(&sink.monitor_source_name),
                    }),
                    _ => reply.end(),
                });
        })
    }
    /// Microphones and other inputs, without the monitors of the outputs.
    fn sources(&mut self) -> Answer<Vec<(String, String)>> {
        self.ask(|context, reply| {
            context
                .introspect()
                .get_source_info_list(move |answer| match answer {
                    ListResult::Item(source) if source.monitor_of_sink.is_none() => {
                        reply.add((text(&source.name), text(&source.description)));
                    }
                    ListResult::Item(_) => {}
                    _ => reply.end(),
                });
        })
    }
    fn playing(&mut self) -> Answer<Vec<Playing>> {
        self.ask(|context, reply| {
            context
                .introspect()
                .get_sink_input_info_list(move |answer| match answer {
                    ListResult::Item(input) => {
                        let about = |key| input.proplist.get_str(key).unwrap_or_default();
                        reply.add(Playing {
                            index: input.index,
                            sink: input.sink,
                            process: about(properties::APPLICATION_PROCESS_ID).parse().ok(),
                            names: [
                                about(properties::APPLICATION_NAME),
                                about(properties::APPLICATION_PROCESS_BINARY),
                            ],
                        });
                    }
                    _ => reply.end(),
                });
        })
    }
    fn default_name(&mut self, dir: Direction) -> Answer<String> {
        let names = self.ask(|context, reply| {
            context.introspect().get_server_info(move |server| {
                reply.add(text(match dir {
                    Direction::Render => &server.default_sink_name,
                    Direction::Capture => &server.default_source_name,
                }));
                reply.end();
            });
        })?;
        Ok(names.into_iter().next().unwrap_or_default())
    }
    fn load(&mut self, module: &str, arguments: &str) -> Answer<()> {
        let index = self.ask(|context, reply| {
            context
                .introspect()
                .load_module(module, arguments, move |index| {
                    reply.add(index);
                    reply.end();
                });
        })?;
        if index.first().is_none_or(|&index| index == u32::MAX) {
            return failed(format!("The sound server refused {module}"));
        }
        Ok(())
    }
}
fn text(value: &Option<std::borrow::Cow<'_, str>>) -> String {
    value.as_deref().unwrap_or_default().to_owned()
}

/// The virtual microphone: what is played into the first can be recorded from the second.
/// The names begin like those of VB-CABLE, which the rest of the app looks for.
mod cable {
    use super::*;
    const SPEAKER: &str = "vrclt_cable_input";
    const MIC: &str = "vrclt_cable_output";
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// The server forgets the devices when it restarts. This file says to add them again.
    fn wanted() -> std::path::PathBuf {
        platform::config_dir().join("virtual-microphone")
    }
    fn add(link: &mut Link) -> Answer<()> {
        let _guard = ONE_AT_A_TIME.lock();
        if !link.sinks()?.iter().any(|sink| sink.name == SPEAKER) {
            link.load(
                "module-null-sink",
                &format!(
                    "sink_name={SPEAKER} rate=48000 channels=2 \
                     sink_properties='device.description=\"CABLE Input (VRCLT)\"'"
                ),
            )?;
        }
        if !link.sources()?.iter().any(|(name, _)| name == MIC) {
            link.load(
                "module-remap-source",
                &format!(
                    "source_name={MIC} master={SPEAKER}.monitor \
                     source_properties='device.description=\"CABLE Output (VRCLT)\"'"
                ),
            )?;
        }
        Ok(())
    }
    pub fn install() -> Answer<()> {
        add(&mut Link::open()?)?;
        let file = wanted();
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, ""))
            .map_err(|e| Error(format!("{}: {e}", file.display())))
    }
    pub fn restore(link: &mut Link) {
        // Without it the app still works, and the settings offer to add it again.
        if wanted().exists() {
            let _ = add(link);
        }
    }
}
pub use cable::install as install_cable;

pub struct DeviceEnumerator(RefCell<Link>);
impl DeviceEnumerator {
    pub fn new() -> Answer<Self> {
        let mut link = Link::open()?;
        cable::restore(&mut link);
        Ok(Self(RefCell::new(link)))
    }
    pub fn get_device_collection(&self, dir: Direction) -> Answer<DeviceCollection> {
        let mut link = self.0.borrow_mut();
        Ok(DeviceCollection(match dir {
            Direction::Render => link
                .sinks()?
                .into_iter()
                .map(|sink| Device {
                    name: sink.name,
                    description: sink.description,
                    monitor: Some(sink.monitor),
                })
                .collect(),
            Direction::Capture => link
                .sources()?
                .into_iter()
                .map(|(name, description)| Device {
                    name,
                    description,
                    monitor: None,
                })
                .collect(),
        }))
    }
    pub fn get_default_device(&self, dir: Direction) -> Answer<Device> {
        let name = self.0.borrow_mut().default_name(dir)?;
        // Without a microphone the server offers the monitor of an output instead.
        self.get_device_collection(dir)?
            .0
            .into_iter()
            .find(|device| device.name == name)
            .ok_or_else(|| Error("There is no default sound device".into()))
    }
}
pub struct DeviceCollection(Vec<Device>);
impl IntoIterator for &DeviceCollection {
    type Item = Answer<Device>;
    type IntoIter = std::vec::IntoIter<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        let devices: Vec<_> = self.0.iter().cloned().map(Ok).collect();
        devices.into_iter()
    }
}
#[derive(Clone)]
pub struct Device {
    name: String,
    description: String,
    /// The source that hears what this output plays. Inputs have none.
    monitor: Option<String>,
}
impl Device {
    pub fn get_friendlyname(&self) -> Answer<String> {
        Ok(self.description.clone())
    }
    pub fn get_interface_friendlyname(&self) -> Answer<String> {
        Ok(self.description.clone())
    }
    pub fn get_id(&self) -> Answer<String> {
        Ok(self.name.clone())
    }
    pub fn get_iaudioclient(&self) -> Answer<AudioClient> {
        AudioClient::open(Target::Device(self.clone()))
    }
}

enum Target {
    Device(Device),
    Process { id: u32, program: String },
}
/// This process and everything it started.
fn tree(id: u32) -> Vec<u32> {
    let parents: Vec<(u32, u32)> = fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let child = entry.file_name().to_str()?.parse().ok()?;
            let stat = fs::read_to_string(entry.path().join("stat")).ok()?;
            Some((child, platform::parent(&stat)?))
        })
        .collect();
    let mut tree = vec![id];
    let mut next = 0;
    while let Some(&parent) = tree.get(next) {
        next += 1;
        for &(child, of) in &parents {
            if of == parent && !tree.contains(&child) {
                tree.push(child);
            }
        }
    }
    tree
}
/// The streams of a program. A container hides the real process numbers, so the name
/// decides when no number fits. Wine gives the name of the game as the application.
fn streams_of<'a>(playing: &'a [Playing], tree: &[u32], program: &str) -> Vec<&'a Playing> {
    let by_id: Vec<_> = playing
        .iter()
        .filter(|stream| stream.process.is_some_and(|id| tree.contains(&id)))
        .collect();
    if !by_id.is_empty() || program.is_empty() {
        return by_id;
    }
    playing
        .iter()
        .filter(|stream| {
            stream
                .names
                .iter()
                .any(|name| platform::program(name.as_bytes()) == program)
        })
        .collect()
}

/// Sound from one stream that was not read yet, as interleaved samples.
struct Heard {
    samples: VecDeque<f32>,
    last: Option<Instant>,
}
impl Heard {
    fn is_live(&self, now: Instant) -> bool {
        self.last.is_some_and(|last| now - last < QUIET)
    }
}
/// The samples every live stream has. Once all went quiet, the rest of any of them.
fn mixable<'a>(heard: impl Iterator<Item = &'a Heard> + Clone, now: Instant) -> usize {
    let live = heard
        .clone()
        .filter(|stream| stream.is_live(now))
        .map(|stream| stream.samples.len())
        .min();
    live.unwrap_or_else(|| heard.map(|stream| stream.samples.len()).max().unwrap_or(0))
}
/// Adds up that many samples. `slack` is how far one stream may stay behind another.
fn mix<'a>(heard: impl Iterator<Item = &'a mut Heard>, out: &mut [f32], slack: usize) {
    out.fill(0.);
    for stream in heard {
        let count = out.len().min(stream.samples.len());
        for (sum, sample) in out.iter_mut().zip(stream.samples.drain(..count)) {
            *sum += sample;
        }
        // Whole frames only, since `slack` and `out` hold whole frames.
        let extra = stream.samples.len().saturating_sub(slack);
        stream.samples.drain(..extra);
    }
}

struct Listener {
    stream: Stream,
    /// The stream of the program and the output it plays on.
    of: Option<(u32, u32)>,
    heard: Heard,
}
struct Client {
    // Streams go before the connection they use.
    playback: Option<Stream>,
    listeners: Vec<Listener>,
    link: Link,
    target: Target,
    format: WaveFormat,
    dir: Direction,
    /// Set by the server when a program starts or stops playing.
    changed: Rc<Cell<bool>>,
    looked: Option<Instant>,
}
impl Client {
    fn stream(&mut self, format: Format) -> Answer<Stream> {
        let spec = self.format.spec(format);
        Stream::new(&mut self.link.context, "VRCLT", &spec, None)
            .ok_or_else(|| Error("The sound server cannot open a stream".into()))
    }
    fn listen(&mut self, source: &str, of: Option<(u32, u32)>) -> Answer<()> {
        let mut stream = self.stream(Format::FLOAT32NE)?;
        if let Some((input, _)) = of {
            stream
                .set_monitor_stream(input)
                .map_err(|e| Error(format!("{e}")))?;
        }
        let attributes = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: self.format.bytes(10, 4),
        };
        // Another microphone must never take the place of the chosen one unnoticed.
        stream
            .connect_record(
                Some(source),
                Some(&attributes),
                FlagSet::ADJUST_LATENCY | FlagSet::DONT_MOVE,
            )
            .map_err(|e| Error(format!("{source}: {e}")))?;
        self.listeners.push(Listener {
            stream,
            of,
            heard: Heard {
                samples: VecDeque::new(),
                last: None,
            },
        });
        Ok(())
    }
    fn start(&mut self) -> Answer<()> {
        let device = match &self.target {
            Target::Device(device) => device.clone(),
            Target::Process { .. } => {
                let changed = self.changed.clone();
                self.link
                    .context
                    .set_subscribe_callback(Some(Box::new(move |facility, _, _| {
                        if facility == Some(Facility::SinkInput) {
                            changed.set(true);
                        }
                    })));
                self.link.ask::<()>(|context, reply| {
                    context.subscribe(InterestMaskSet::SINK_INPUT, move |_| reply.end());
                })?;
                return self.follow();
            }
        };
        if self.dir == Direction::Capture {
            self.listen(device.monitor.as_deref().unwrap_or(&device.name), None)?;
        } else {
            let mut stream = self.stream(match self.format.kind {
                SampleType::Int => Format::S16le,
                SampleType::Float => Format::F32le,
            })?;
            let sample = self.format.sample_bytes();
            let attributes = BufferAttr {
                maxlength: u32::MAX,
                tlength: self.format.bytes(BUFFER_MS, sample),
                prebuf: u32::MAX,
                minreq: self.format.bytes(10, sample),
                fragsize: u32::MAX,
            };
            stream
                .connect_playback(
                    Some(&device.name),
                    Some(&attributes),
                    FlagSet::ADJUST_LATENCY | FlagSet::DONT_MOVE,
                    None,
                    None,
                )
                .map_err(|e| Error(format!("{}: {e}", device.description)))?;
            self.playback = Some(stream);
        }
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.check()?;
            use libpulse_binding::stream::State;
            let streams = self.listeners.iter().map(|l| &l.stream);
            if streams
                .chain(&self.playback)
                .all(|stream| stream.get_state() == State::Ready)
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return failed(format!("{} does not open", device.description));
            }
            self.link.turn(Duration::from_millis(50))?;
        }
    }
    fn stop(&mut self) {
        self.playback = None;
        self.listeners.clear();
    }
    /// A device that went away ends its stream, and so does a lost server.
    fn check(&self) -> Answer<()> {
        if !self.link.alive() {
            return Err(lost());
        }
        let broken = |stream: &Stream| {
            use libpulse_binding::stream::State;
            matches!(stream.get_state(), State::Failed | State::Terminated)
        };
        if let Target::Device(device) = &self.target
            && (self.playback.iter().any(broken)
                || self.listeners.iter().any(|l| broken(&l.stream)))
        {
            return failed(format!("{} is not available", device.description));
        }
        Ok(())
    }
    /// Listens to each stream of the program, which come and go while it runs.
    fn follow(&mut self) -> Answer<()> {
        let Target::Process { id, program } = &self.target else {
            return Ok(());
        };
        // Changes come in bursts. Without one, a stream that failed is still tried again.
        let wait = if self.changed.get() { 100 } else { 2000 };
        if self
            .looked
            .is_some_and(|looked| looked.elapsed() < Duration::from_millis(wait))
        {
            return Ok(());
        }
        self.changed.set(false);
        self.looked = Some(Instant::now());
        let playing = self.link.playing()?;
        let wanted: Vec<_> = streams_of(&playing, &tree(*id), program)
            .iter()
            .map(|stream| (stream.index, stream.sink))
            .collect();
        self.listeners.retain(|l| {
            use libpulse_binding::stream::State;
            l.of.is_some_and(|of| wanted.contains(&of))
                && !matches!(l.stream.get_state(), State::Failed | State::Terminated)
        });
        let new: Vec<_> = wanted
            .into_iter()
            .filter(|&of| !self.listeners.iter().any(|l| l.of == Some(of)))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let sinks = self.link.sinks()?;
        for of in new {
            if let Some(sink) = sinks.iter().find(|sink| sink.index == of.1) {
                // The program may have stopped playing since.
                let _ = self.listen(&sink.monitor, Some(of));
            }
        }
        Ok(())
    }
    /// Takes what arrived out of the streams.
    fn collect(&mut self) -> Answer<()> {
        self.check()?;
        self.follow()?;
        let limit = self.format.rate * self.format.channels * 2;
        for listener in &mut self.listeners {
            let samples = &mut listener.heard.samples;
            if listener.stream.get_state() != libpulse_binding::stream::State::Ready {
                continue;
            }
            loop {
                match listener.stream.peek() {
                    Ok(PeekResult::Data(bytes)) => samples.extend(
                        bytes
                            .chunks_exact(4)
                            .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]])),
                    ),
                    Ok(PeekResult::Hole(bytes)) => {
                        samples.extend(std::iter::repeat_n(0., (bytes / 4).min(limit)));
                    }
                    Ok(PeekResult::Empty) | Err(_) => break,
                }
                listener.heard.last = Some(Instant::now());
                if listener.stream.discard().is_err() {
                    break;
                }
            }
            let extra = samples.len().saturating_sub(limit);
            samples.drain(..extra);
        }
        Ok(())
    }
    fn captured_frames(&self) -> usize {
        mixable(self.listeners.iter().map(|l| &l.heard), Instant::now()) / self.format.channels
    }
    fn writable_frames(&self) -> usize {
        self.playback
            .as_ref()
            .and_then(Stream::writable_size)
            .filter(|&bytes| bytes != usize::MAX)
            .unwrap_or(0)
            / self.format.frame_bytes()
    }
    /// True once there is something to read or room to write.
    fn is_ready(&mut self) -> Answer<bool> {
        if self.playback.is_some() {
            self.check()?;
            return Ok(self.writable_frames() > 0);
        }
        self.collect()?;
        Ok(self.captured_frames() > 0)
    }
}

/// How much playback is buffered. A busy game can hold the thread up for a while.
const BUFFER_MS: usize = 60;

pub struct AudioClient(Rc<RefCell<Client>>);
impl AudioClient {
    fn open(target: Target) -> Answer<Self> {
        Ok(Self(Rc::new(RefCell::new(Client {
            playback: None,
            listeners: Vec::new(),
            link: Link::open()?,
            target,
            format: WaveFormat::new(16, 16, SampleType::Int, 48000, 1, None),
            dir: Direction::Capture,
            changed: Rc::default(),
            looked: None,
        }))))
    }
    pub fn new_application_loopback_client(process: u32, _tree: bool) -> Answer<Self> {
        let program = fs::read(format!("/proc/{process}/cmdline"))
            .map(|line| platform::program(&line))
            .unwrap_or_default();
        Self::open(Target::Process {
            id: process,
            program,
        })
    }
    pub fn initialize_client(
        &mut self,
        format: &WaveFormat,
        dir: Direction,
        _: StreamMode,
        _session: Option<()>,
    ) -> Answer<()> {
        let mut client = self.0.borrow_mut();
        client.format = *format;
        client.dir = dir;
        Ok(())
    }
    pub fn set_get_eventhandle(&self) -> Answer<Handle> {
        Ok(Handle(self.0.clone()))
    }
    pub fn get_audiorenderclient(&self) -> Answer<AudioRenderClient> {
        Ok(AudioRenderClient(self.0.clone()))
    }
    pub fn get_audiocaptureclient(&self) -> Answer<AudioCaptureClient> {
        Ok(AudioCaptureClient(self.0.clone()))
    }
    pub fn get_buffer_size(&self) -> Answer<u32> {
        Ok((self.0.borrow().format.rate * BUFFER_MS / 1000) as u32)
    }
    pub fn get_available_space_in_frames(&self) -> Answer<u32> {
        let client = self.0.borrow();
        client.check()?;
        Ok(client.writable_frames() as u32)
    }
    pub fn start_stream(&self) -> Answer<()> {
        self.0.borrow_mut().start()
    }
    pub fn stop_stream(&self) -> Answer<()> {
        self.0.borrow_mut().stop();
        Ok(())
    }
}
pub struct Handle(Rc<RefCell<Client>>);
impl Handle {
    /// An error means that nothing came in time, as on Windows. When the stream broke this
    /// returns at once, and the next call to it says why.
    pub fn wait_for_event(&self, timeout_ms: u32) -> Answer<()> {
        let mut client = self.0.borrow_mut();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.into());
        loop {
            if client.is_ready().unwrap_or(true) {
                return Ok(());
            }
            let now = Instant::now();
            if now >= deadline {
                return failed("Nothing to read or write yet");
            }
            // Sound that is held back for a quiet stream gets its turn without an event.
            let _ = client.link.turn((deadline - now).min(QUIET / 2));
        }
    }
}
pub struct AudioRenderClient(Rc<RefCell<Client>>);
impl AudioRenderClient {
    pub fn write_to_device(&self, data: &[u8], _flags: Option<()>) -> Answer<()> {
        let mut client = self.0.borrow_mut();
        client.check()?;
        match &mut client.playback {
            Some(stream) => stream
                .write_copy(data, 0, SeekMode::Relative)
                .map_err(|e| Error(format!("{e}"))),
            None => failed("The stream is not playing"),
        }
    }
}
pub struct BufferFlags {
    pub silent: bool,
}
pub struct BufferInfo {
    pub flags: BufferFlags,
}
pub struct AudioCaptureClient(Rc<RefCell<Client>>);
impl AudioCaptureClient {
    pub fn get_next_packet_size(&self) -> Answer<Option<u32>> {
        let mut client = self.0.borrow_mut();
        // Nobody waits for events when polling, so what arrived is handled here.
        for _ in 0..64 {
            if client.link.turn(Duration::ZERO)? == 0 {
                break;
            }
        }
        client.collect()?;
        Ok(Some(client.captured_frames() as u32))
    }
    pub fn read_from_device(&self, data: &mut [u8]) -> Answer<(u32, BufferInfo)> {
        let mut client = self.0.borrow_mut();
        let format = client.format;
        let frames = client
            .captured_frames()
            .min(data.len() / format.frame_bytes());
        let mut sum = vec![0.; frames * format.channels];
        // A single stream is never cut: nothing else waits for it.
        let slack = if client.listeners.len() > 1 {
            format.rate / 10 * format.channels
        } else {
            usize::MAX
        };
        mix(
            client.listeners.iter_mut().map(|l| &mut l.heard),
            &mut sum,
            slack,
        );
        match format.kind {
            SampleType::Int => {
                for (out, sample) in data.chunks_exact_mut(2).zip(&sum) {
                    // The cast keeps what is too loud at the loudest value.
                    out.copy_from_slice(&((sample * 32768.).round() as i16).to_le_bytes());
                }
            }
            SampleType::Float => {
                for (out, sample) in data.chunks_exact_mut(4).zip(&sum) {
                    out.copy_from_slice(&sample.to_le_bytes());
                }
            }
        }
        Ok((
            frames as u32,
            BufferInfo {
                flags: BufferFlags { silent: false },
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    fn playing(index: u32, process: Option<u32>, name: &str, binary: &str) -> Playing {
        Playing {
            index,
            sink: 0,
            process,
            names: [name.into(), binary.into()],
        }
    }
    #[test]
    fn a_game_is_found_by_its_process_and_inside_a_container_by_its_name() {
        let found = |playing: &[Playing]| -> Vec<u32> {
            streams_of(playing, &[40, 41], "vrchat")
                .iter()
                .map(|stream| stream.index)
                .collect()
        };
        let music = playing(1, Some(7), "Firefox", "firefox");
        let child = playing(2, Some(41), "VRChat.exe", "wine64-preloader");
        let other = playing(3, Some(9), "VRChat.exe", "wine64-preloader");
        assert_eq!(found(&[music, child, other]), [2]);
        let music = playing(1, Some(7), "Firefox", "firefox");
        let hidden = playing(3, Some(9), "VRChat.exe", "wine64-preloader");
        assert_eq!(found(&[music, hidden]), [3]);
        assert!(found(&[playing(1, None, "", "")]).is_empty());
        assert!(tree(1).contains(&std::process::id()) || tree(1).len() > 1);
    }
    #[test]
    fn streams_are_added_up_without_waiting_for_a_quiet_one() {
        let now = Instant::now();
        let heard = |samples: &[f32], last| Heard {
            samples: samples.iter().copied().collect(),
            last,
        };
        let mut streams = [
            heard(&[0.25; 8], Some(now)),
            heard(&[0.5; 4], Some(now)),
            heard(&[], None),
        ];
        assert_eq!(mixable(streams.iter(), now), 4);
        let mut out = [1.; 4];
        mix(streams.iter_mut(), &mut out, 2);
        assert_eq!(out, [0.75; 4]);
        // What one is ahead of the others is cut to the slack.
        assert_eq!(streams[0].samples.len(), 2);
        assert_eq!(mixable(streams.iter(), now), 0);
        assert_eq!(mixable(streams.iter(), now + QUIET), 2);
        assert_eq!(mixable([].iter(), now), 0);
    }

    struct Tone(Child);
    impl Drop for Tone {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    /// Another program that plays a tone.
    fn tone(pitch: u32, output: &str) -> Tone {
        tone_of("pacat", pitch, output)
    }
    fn tone_of(player: &str, pitch: u32, output: &str) -> Tone {
        Tone(
            Command::new("python3")
                .args(["-c", include_str!("tone.py"), &pitch.to_string(), output])
                .arg(player)
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        )
    }
    /// How loud one pitch is in mono sound, from 0 to 1.
    fn loudness(sound: &[f32], pitch: f32) -> f32 {
        let (mut re, mut im) = (0., 0.);
        for (i, sample) in sound.iter().enumerate() {
            let angle = std::f32::consts::TAU * pitch * (i % 48000) as f32 / 48000.;
            re += sample * angle.cos();
            im += sample * angle.sin();
        }
        2. * (re * re + im * im).sqrt() / sound.len() as f32
    }
    fn record(mut client: AudioClient, seconds: f32) -> Vec<f32> {
        let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 1, None);
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        };
        client
            .initialize_client(&format, Direction::Capture, mode, None)
            .unwrap();
        let event = client.set_get_eventhandle().unwrap();
        let reader = client.get_audiocaptureclient().unwrap();
        client.start_stream().unwrap();
        let end = Instant::now() + Duration::from_secs_f32(seconds);
        let mut sound = Vec::new();
        while Instant::now() < end {
            if event.wait_for_event(100).is_err() {
                continue;
            }
            let frames = reader.get_next_packet_size().unwrap().unwrap();
            let mut data = vec![0; frames as usize * 4];
            reader.read_from_device(&mut data).unwrap();
            sound.extend(
                data.chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap())),
            );
        }
        client.stop_stream().unwrap();
        sound
    }
    /// Plays a tone through the interface. Tells the samples and the longest wait between
    /// two requests in the last two seconds.
    fn play(output: &str, pitch: f32, seconds: f32) -> (usize, Duration) {
        let e = DeviceEnumerator::new().unwrap();
        let mut client = (&e.get_device_collection(Direction::Render).unwrap())
            .into_iter()
            .flatten()
            .find(|d| d.name == output)
            .unwrap()
            .get_iaudioclient()
            .unwrap();
        let format = WaveFormat::new(16, 16, SampleType::Int, 24000, 1, None);
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        };
        client
            .initialize_client(&format, Direction::Render, mode, None)
            .unwrap();
        let event = client.set_get_eventhandle().unwrap();
        let render = client.get_audiorenderclient().unwrap();
        client.start_stream().unwrap();
        let start = Instant::now();
        let (mut played, mut settled) = (0, 0);
        let (mut last, mut longest) = (start, Duration::ZERO);
        while start.elapsed().as_secs_f32() < seconds {
            if event.wait_for_event(100).is_err() {
                continue;
            }
            let frames = client.get_available_space_in_frames().unwrap() as usize;
            let data: Vec<u8> = (played..played + frames)
                .flat_map(|i| {
                    let angle = std::f32::consts::TAU * pitch * (i % 24000) as f32 / 24000.;
                    ((angle.sin() * 8000.) as i16).to_le_bytes()
                })
                .collect();
            render.write_to_device(&data, None).unwrap();
            played += frames;
            if start.elapsed().as_secs_f32() > seconds - 2. {
                settled += frames;
                longest = longest.max(last.elapsed());
            }
            last = Instant::now();
        }
        client.stop_stream().unwrap();
        (settled, longest)
    }
    #[test]
    #[ignore = "Plays tones; needs a sound server, python3 and pacat"]
    fn only_the_chosen_program_is_heard_also_when_it_starts_later() {
        let game = tone(440, "");
        let _other = tone(1000, "");
        std::thread::sleep(Duration::from_secs(1));
        let client = AudioClient::new_application_loopback_client(game.0.id(), true).unwrap();
        let sound = record(client, 2.);
        let (own, other) = (loudness(&sound, 440.), loudness(&sound, 1000.));
        eprintln!("{} samples, own {own}, other {other}", sound.len());
        assert!(sound.len() > 48000 && own > 0.05 && other < 0.001);

        // The program plays nothing at first: its sound appears while it is listened to.
        let late = Tone(
            Command::new("sh")
                .args(["-c", "sleep 1; python3 -c \"$1\" 700 '' pacat; true", "sh"])
                .arg(include_str!("tone.py"))
                .spawn()
                .unwrap(),
        );
        let client = AudioClient::new_application_loopback_client(late.0.id(), true).unwrap();
        let sound = record(client, 3.);
        let (own, other) = (loudness(&sound, 700.), loudness(&sound, 1000.));
        eprintln!("{} samples, own {own}, other {other}", sound.len());
        assert!(sound.len() > 48000 && own > 0.05 && other < 0.001);
    }
    #[test]
    #[ignore = "Plays tones; needs a sound server, python3 and pacat"]
    fn the_app_captures_the_program_named_in_its_settings() {
        use crate::{audio, config::Config, runtime::Lane};
        use std::sync::Arc;
        let dir = tempfile::tempdir().unwrap();
        let player = dir.path().join("VRChat.exe");
        let found = Command::new("which").arg("pacat").output().unwrap();
        let pacat = String::from_utf8(found.stdout).unwrap();
        std::os::unix::fs::symlink(pacat.trim(), &player).unwrap();
        let _other = tone(1000, "");
        let game = tone_of(player.to_str().unwrap(), 440, "");
        let mut cfg = Config::default();
        cfg.data["inbound"]["process"] = "VRChat.exe".into();
        let lane = Arc::new(Lane::new(true, 16000, false, Default::default(), None));
        let heard = Arc::new(audio::AudioQueue::new(48000 * 2 * 4));
        let worker = {
            let (lane, heard) = (lane.clone(), heard.clone());
            std::thread::spawn(move || {
                audio::capture(&cfg, &lane, &parking_lot::Mutex::new(None), Some(&heard))
            })
        };
        std::thread::sleep(Duration::from_secs(3));
        // The capture ends when the program does.
        drop(game);
        worker.join().unwrap().unwrap();
        let sound: Vec<f32> = heard
            .drain()
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.)
            .collect();
        let (own, other) = (loudness(&sound, 440.), loudness(&sound, 1000.));
        eprintln!("{} samples, own {own}, other {other}", sound.len());
        assert!(sound.len() > 48000 && own > 0.05 && other < 0.001);
    }
    #[test]
    #[ignore = "Adds the virtual microphone; needs a sound server, python3 and pacat"]
    fn what_is_played_into_the_cable_is_heard_from_its_microphone() {
        install_cable().unwrap();
        install_cable().unwrap();
        let e = DeviceEnumerator::new().unwrap();
        let named = |dir, name: &str| {
            let found: Vec<_> = (&e.get_device_collection(dir).unwrap())
                .into_iter()
                .flatten()
                .filter(|d| d.description == name)
                .collect();
            assert_eq!(found.len(), 1, "{name}");
            found.into_iter().next().unwrap()
        };
        let speaker = named(Direction::Render, "CABLE Input (VRCLT)");
        let mic = named(Direction::Capture, "CABLE Output (VRCLT)");
        let speaker = speaker.name;
        let voice = std::thread::spawn(move || play(&speaker, 600., 4.));
        std::thread::sleep(Duration::from_secs(2));
        let sound = record(mic.get_iaudioclient().unwrap(), 2.);
        let level = loudness(&sound, 600.);
        let (played, longest) = voice.join().unwrap();
        eprintln!(
            "{} samples, level {level}; {played} played, once after {longest:?}",
            sound.len()
        );
        assert!(sound.len() > 48000 && level > 0.05);
        // After the start, the server asks for more at the pace it plays.
        assert!(longest < Duration::from_millis(100) && played > 24000);
    }
}

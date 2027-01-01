mod assets;
mod model;

use super::{Decimator, FRAME};
use anyhow::{Result, bail, ensure};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

// 512 ms of new speech with 64 ms of context on either side at 16 kHz.
const HOP: usize = 8192;
const CONTEXT: usize = 1024;
const WINDOW: usize = HOP + 2 * CONTEXT;
const CROSS: usize = 512;

#[derive(Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Preparing,
    Active,
    Assisted,
    Fallback(String),
}
impl Status {
    pub fn description(&self, l: crate::labels::Lang) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Preparing => l
                .t(
                    "GPU 준비 중 / 현재 CPU 필터",
                    "Preparing GPU / CPU filter active",
                    "GPU 準備中 / CPU 処理中",
                    "GPU 准备中 / 正在使用 CPU",
                )
                .into(),
            Self::Active => "NVIDIA Nemotron RE-USE (GPU)".into(),
            Self::Assisted => l
                .t(
                    "GPU 혼잡 / 현재 구간은 CPU 처리",
                    "GPU busy / CPU handling this segment",
                    "GPU 混雑 / この区間は CPU 処理",
                    "GPU 繁忙 / 此段由 CPU 处理",
                )
                .into(),
            Self::Fallback(e) => format!(
                "{} / {}",
                l.t(
                    "CPU 필터로 전환",
                    "Using CPU fallback",
                    "CPU フィルターに切替",
                    "已切换至 CPU"
                ),
                e
            ),
        }
    }
}

pub fn worker_main() -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    // Exercise the speech path at startup, including backends that skip silence.
    let mut samples: Vec<f32> = (0..WINDOW)
        .map(|i| (i as f32 * 0.06).sin() * 0.08)
        .collect();
    let mut enhanced = vec![0i16; WINDOW];
    let mut model = model::Model::load()?;
    model.enhance(&samples, &mut enhanced)?; // compile the graph before switching live audio
    output.write_all(b"READY\n")?;
    output.flush()?;
    let mut pcm = vec![0u8; WINDOW * 2];
    while input.read_exact(&mut pcm).is_ok() {
        for (v, b) in samples.iter_mut().zip(pcm.chunks_exact(2)) {
            *v = i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.;
        }
        model.enhance(&samples, &mut enhanced)?;
        for (b, v) in pcm.chunks_exact_mut(2).zip(&enhanced) {
            b.copy_from_slice(&v.to_le_bytes());
        }
        output.write_all(&pcm)?;
        output.flush()?;
    }
    Ok(())
}

// The answer for a block is awaited for 128 to 384 ms after its window is complete,
// following how long the GPU has taken lately. Shorter blocks were tried instead and
// cleaned speech in noise 2 to 4 dB worse.
const MIN_GRACE: usize = 8;
const MAX_GRACE: usize = 24;

struct Job {
    id: u64,
    samples: Vec<i16>,
    deadline: Instant,
    reply: mpsc::Sender<(u64, Option<Vec<i16>>)>,
}
struct Worker {
    child: parking_lot::Mutex<Child>,
    jobs: SyncSender<Job>,
    state: std::sync::Arc<parking_lot::Mutex<Status>>,
}
impl Worker {
    fn launch(binary: &std::path::Path) -> Result<Self> {
        let mut command = Command::new(binary);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x08000000);
        let mut child = command
            .arg("--nemotron-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut to_child = child.stdin.take().unwrap();
        let mut from_child = BufReader::new(child.stdout.take().unwrap());
        let (tx, jobs) = mpsc::sync_channel::<Job>(2);
        let state = std::sync::Arc::new(parking_lot::Mutex::new(Status::Preparing));
        let report = state.clone();
        thread::spawn(move || {
            let run = || -> Result<()> {
                let mut hello = String::new();
                from_child.read_line(&mut hello)?;
                ensure!(
                    hello.trim() == "READY",
                    "{}",
                    if hello.trim().is_empty() {
                        "GPU worker exited during setup"
                    } else {
                        hello.trim()
                    }
                );
                *report.lock() = Status::Active;
                let mut bytes = vec![0u8; 2 * WINDOW];
                for job in jobs {
                    let rendered = if Instant::now() < job.deadline {
                        for (b, v) in bytes.chunks_exact_mut(2).zip(job.samples) {
                            b.copy_from_slice(&v.to_le_bytes());
                        }
                        to_child.write_all(&bytes)?;
                        from_child.read_exact(&mut bytes)?;
                        Some(
                            bytes
                                .chunks_exact(2)
                                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                                .collect(),
                        )
                    } else {
                        None
                    };
                    // A stopped lane can leave the shared model running for the other lane.
                    let _ = job.reply.send((job.id, rendered));
                }
                Ok(())
            };
            if let Err(e) = run() {
                *report.lock() = Status::Fallback(format!("{e:#}"));
            }
        });
        Ok(Self {
            child: parking_lot::Mutex::new(child),
            jobs: tx,
            state,
        })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let child = self.child.get_mut();
        let _ = child.kill();
        let _ = child.wait();
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Output {
    Preparing,
    Restored,
    Cpu,
}
struct Block {
    id: u64,
    original: Vec<i16>,
    restored: Option<Vec<i16>>,
    silent: bool,
}
struct Playout {
    waiting: Option<Block>,
    ticks: usize,
    samples: VecDeque<i16>,
    source_levels: [f32; HOP / 256],
    tail: Option<Vec<i16>>,
    mode: Output,
}
impl Default for Playout {
    fn default() -> Self {
        Self {
            waiting: None,
            ticks: 0,
            samples: VecDeque::new(),
            source_levels: [0.; HOP / 256],
            tail: None,
            mode: Output::Restored,
        }
    }
}
impl Playout {
    /// Starts the wait for a block's answer and returns its length in frames. A block
    /// follows the one being played without a gap, so the wait is what is left of that
    /// one. It moves to `wanted` only where the sound around the seam is below `quiet`:
    /// the rest of the old block is skipped, or silence fills the longer wait.
    fn queue(&mut self, block: Block, wanted: usize, quiet: f32) -> usize {
        debug_assert!(self.waiting.is_none());
        let left = self.samples.len() / 256;
        let rest = &self.source_levels[HOP / 256 - left..];
        let calm = |levels: &[f32]| levels.iter().all(|&level| level < quiet);
        let calm_start = || {
            let mut frames = block.original[..512].chunks_exact(256);
            frames.all(|frame| super::rms(frame) < quiet)
        };
        self.ticks = if left == 0
            || (wanted + 1 < left && calm(rest))
            || (wanted > left && calm(&rest[left.saturating_sub(2)..]) && calm_start())
        {
            wanted
        } else {
            left
        };
        self.waiting = Some(block);
        self.ticks
    }
    fn receive(&mut self, id: u64, samples: Option<Vec<i16>>) {
        if let Some(block) = &mut self.waiting
            && block.id == id
        {
            block.restored = samples;
        }
    }
    fn advance(&mut self) {
        if self.ticks != 0 {
            self.ticks -= 1;
            return;
        }
        let Some(block) = self.waiting.take() else {
            return;
        };
        let mut core = block.original;
        for (level, frame) in self.source_levels.iter_mut().zip(core.chunks_exact(256)) {
            *level = super::rms(frame);
        }
        if let Some(wet) = block.restored {
            core.copy_from_slice(&wet[CONTEXT..CONTEXT + HOP]);
            if let Some(last) = &self.tail {
                for i in 0..CROSS {
                    let t = (i + 1) as f32 / (CROSS + 1) as f32;
                    core[i] = (last[i] as f32 * (1. - t) + core[i] as f32 * t).round() as i16;
                }
            }
            self.tail = Some(wet[CONTEXT + HOP..CONTEXT + HOP + CROSS].to_vec());
            self.mode = Output::Restored;
        } else {
            self.tail = None;
            if !block.silent {
                self.mode = Output::Cpu;
            }
        }
        self.samples = core.into();
    }
}
pub(super) struct Gpu {
    worker: std::sync::Arc<Worker>,
    rx: Receiver<(u64, Option<Vec<i16>>)>,
    reply: mpsc::Sender<(u64, Option<Vec<i16>>)>,
    downsample: Decimator,
    input: Vec<i16>,
    playout: Playout,
    next_id: u64,
    in_flight: bool,
    asked: Instant,
    // Frames the last answers took. The slowest of them sets the next wait.
    took: VecDeque<usize>,
    last_sample: i16,
    started: Instant,
}
impl Gpu {
    pub fn start() -> Result<Self> {
        #[cfg(test)]
        if let Some(binary) = std::env::var_os("VRCLT_GPU_BINARY") {
            return Self::start_with(binary.as_ref());
        }
        Self::start_with(&std::env::current_exe()?)
    }
    fn start_with(binary: &std::path::Path) -> Result<Self> {
        use std::sync::{Arc, Weak};
        static SHARED: parking_lot::Mutex<Weak<Worker>> = parking_lot::Mutex::new(Weak::new());
        let mut shared = SHARED.lock();
        let worker = if let Some(worker) = shared.upgrade() {
            worker
        } else {
            let worker = Arc::new(Worker::launch(binary)?);
            *shared = Arc::downgrade(&worker);
            worker
        };
        let (reply, rx) = mpsc::channel();
        Ok(Self {
            worker,
            rx,
            reply,
            downsample: Decimator::new(16000),
            input: vec![0; CONTEXT],
            playout: Playout::default(),
            next_id: 0,
            in_flight: false,
            asked: Instant::now(),
            took: VecDeque::new(),
            last_sample: 0,
            started: Instant::now(),
        })
    }
    /// Frames to wait for the next answer: half again as long as the slowest recent one.
    fn grace(&self) -> usize {
        self.took.iter().max().map_or(MAX_GRACE, |slowest| {
            (slowest * 3 / 2 + 2).clamp(MIN_GRACE, MAX_GRACE)
        })
    }
    /// Sound below `quiet` never opens the gate, so the delay may change there.
    pub fn process(&mut self, frame: &mut [i16; FRAME], quiet: f32) -> Result<Output> {
        match &*self.worker.state.lock() {
            Status::Preparing => {
                ensure!(
                    self.started.elapsed() < Duration::from_secs(360),
                    "GPU setup timed out"
                );
                return Ok(Output::Preparing);
            }
            Status::Fallback(err) => bail!("{err}"),
            _ => {}
        }
        while let Ok((id, samples)) = self.rx.try_recv() {
            self.in_flight = false;
            // A block the worker could not begin in time asks for the longest wait.
            let frames = match samples {
                Some(_) => (self.asked.elapsed().as_millis() as usize).div_ceil(16),
                None => MAX_GRACE,
            };
            self.took.push_back(frames.min(MAX_GRACE));
            if self.took.len() > 32 {
                self.took.pop_front();
            }
            self.playout.receive(id, samples);
        }
        let mut mono = [0i16; 256];
        self.downsample.process(frame, &mut mono);
        self.input.extend_from_slice(&mono);
        if self.input.len() >= WINDOW {
            ensure!(
                self.worker.child.lock().try_wait()?.is_none(),
                "GPU worker exited"
            );
            let id = self.next_id;
            self.next_id += 1;
            let silent = self.input[..WINDOW].iter().all(|&v| v == 0);
            let block = Block {
                id,
                original: self.input[CONTEXT..CONTEXT + HOP].to_vec(),
                restored: None,
                silent,
            };
            let grace = self.playout.queue(block, self.grace(), quiet);
            if !silent && !self.in_flight {
                self.asked = Instant::now();
                let job = Job {
                    id,
                    samples: self.input[..WINDOW].to_vec(),
                    deadline: self.asked + Duration::from_millis(grace as u64 * 16),
                    reply: self.reply.clone(),
                };
                match self.worker.jobs.try_send(job) {
                    Ok(()) => self.in_flight = true,
                    Err(mpsc::TrySendError::Full(_)) => {}
                    Err(mpsc::TrySendError::Disconnected(_)) => bail!("GPU worker disconnected"),
                }
            }
            self.input.drain(..HOP);
        }
        self.playout.advance();
        for group in frame.chunks_exact_mut(3) {
            let next = self.playout.samples.pop_front().unwrap_or(0);
            let (a, b) = (i32::from(self.last_sample), i32::from(next));
            group.copy_from_slice(&[((2 * a + b) / 3) as i16, ((a + 2 * b) / 3) as i16, next]);
            self.last_sample = next;
        }
        Ok(self.playout.mode)
    }
    /// Input level of the frame just delivered, measured before enhancement.
    pub fn source_level(&self) -> f32 {
        let played = HOP - self.playout.samples.len();
        self.playout.source_levels[played.saturating_sub(1) / 256]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_gpu_blocks_are_substituted_once_and_following_blocks_can_recover() {
        let mut play = Playout::default();
        let mut emitted = Vec::new();
        for id in 0..5 {
            let block = Block {
                id,
                original: vec![id as i16; HOP],
                restored: None,
                silent: false,
            };
            assert_eq!(play.queue(block, MAX_GRACE, 0.), MAX_GRACE);
            if id > 0 {
                play.receive(id - 1, Some(vec![99; WINDOW]));
            }
            if id == 0 || id == 4 {
                play.receive(id, Some(vec![10 + id as i16; WINDOW]));
            }
            for _ in 0..=MAX_GRACE {
                play.advance();
            }
            assert_eq!(
                play.mode,
                if id == 0 || id == 4 {
                    Output::Restored
                } else {
                    Output::Cpu
                }
            );
            emitted.extend(play.samples.drain(..));
            assert!(play.source_levels.iter().all(|&level| level == id as f32));
        }
        assert_eq!(
            emitted,
            [10, 1, 2, 3, 14]
                .into_iter()
                .flat_map(|v| std::iter::repeat_n(v, HOP))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_wait_changes_only_where_the_seam_is_quiet() {
        let mut play = Playout::default();
        // One block period: a block arrives, then 32 frames are played.
        let mut period = |sound: i16, wanted| {
            let block = Block {
                id: 0,
                original: vec![sound; HOP],
                restored: None,
                silent: false,
            };
            let wait = play.queue(block, wanted, 40.);
            let mut heard = Vec::new();
            for _ in 0..HOP / 256 {
                play.advance();
                heard.push(play.samples.drain(..256.min(play.samples.len())).next());
            }
            (wait, heard)
        };
        let frames = |heard: &[Option<i16>], sound| heard.iter().filter(|&&v| v == sound).count();
        // Nothing is playing at first, so the first block gets the wait that is wanted.
        assert_eq!(period(500, MAX_GRACE).0, MAX_GRACE);
        // A faster GPU shortens the wait, but not in the middle of speech.
        assert_eq!(period(501, MIN_GRACE).0, MAX_GRACE);
        assert_eq!(period(3, MIN_GRACE).0, MAX_GRACE);
        // The quiet block is playing now: what is left of it beyond the new wait is skipped.
        let (wait, heard) = period(503, MIN_GRACE);
        assert_eq!(wait, MIN_GRACE);
        assert_eq!(frames(&heard, Some(3)), MIN_GRACE);
        assert_eq!(frames(&heard, Some(503)), 32 - MIN_GRACE);
        // A slower GPU lengthens the wait at the next quiet seam, with silence in between.
        assert_eq!(period(504, MAX_GRACE).0, MIN_GRACE);
        assert_eq!(period(5, MAX_GRACE).0, MIN_GRACE);
        let (wait, heard) = period(6, MAX_GRACE);
        assert_eq!(wait, MAX_GRACE);
        assert_eq!(
            [Some(5), None, Some(6)].map(|sound| frames(&heard, sound)),
            [MIN_GRACE, MAX_GRACE - MIN_GRACE, 32 - MAX_GRACE]
        );
    }

    #[test]
    #[ignore = "requires a Vulkan GPU, VRCLT_GPU_BINARY and VRCLT_SPEECH_PCM"]
    fn live_gpu_worker_restores_speech_and_reports_exit() {
        let exe = std::env::var_os("VRCLT_GPU_BINARY").unwrap();
        let bytes = std::fs::read(std::env::var_os("VRCLT_SPEECH_PCM").unwrap()).unwrap();
        let mut gpu = Gpu::start_with(std::path::Path::new(&exe)).unwrap();
        let mut second = Gpu::start_with(std::path::Path::new(&exe)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&gpu.worker, &second.worker));
        while gpu.process(&mut [0; FRAME], 40.).unwrap() == Output::Preparing {
            thread::sleep(Duration::from_millis(16));
        }
        let clock = Instant::now();
        let mut dry = Vec::new();
        let mut wet = Vec::new();
        for i in 0..450 {
            let mut frame = [0; FRAME];
            if i < 320 {
                for (s, b) in frame.iter_mut().zip(bytes[i * FRAME * 2..].chunks_exact(2)) {
                    *s = i16::from_le_bytes([b[0], b[1]]);
                }
            }
            dry.push(super::super::rms(&frame));
            // Both directions can contain speech concurrently in a real call.
            let mut other = frame;
            second.process(&mut other, 40.).unwrap();
            assert!(
                gpu.process(&mut frame, 40.)
                    .unwrap_or_else(|e| panic!("frame {i}, elapsed {:?}: {e}", clock.elapsed()))
                    != Output::Preparing
            );
            wet.push(super::super::rms(&frame));
            thread::sleep(
                (clock + Duration::from_millis((i as u64 + 1) * 16))
                    .saturating_duration_since(Instant::now()),
            );
        }
        // The delay of a stretch of speech, in frames, and how well the output follows it.
        let track = |frames: std::ops::Range<usize>| {
            (16..110)
                .map(|offset| {
                    let x = &dry[frames.clone()];
                    let y = &wet[frames.start + offset..frames.end + offset];
                    let dot: f32 = x.iter().zip(y).map(|(a, b)| a * b).sum();
                    let energy = |z: &[f32]| z.iter().map(|s| s * s).sum::<f32>().sqrt();
                    (offset, dot / (energy(x) * energy(y)))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap()
        };
        // The wait starts at its longest and follows the GPU's speed from the first pause on.
        let (first, later) = (track(0..120), track(200..320));
        println!(
            "Live GPU speech envelope delay {} ms (similarity {:.3}), then {} ms ({:.3}); frames the answers took: {:?}",
            first.0 * 16,
            first.1,
            later.0 * 16,
            later.1,
            gpu.took
        );
        assert!(
            first.1 > 0.75 && later.1 > 0.75,
            "restored speech must track the input"
        );
        assert!(later.0 <= first.0);
        gpu.worker.child.lock().kill().unwrap();
        gpu.worker.child.lock().wait().unwrap();
        assert!((0..=HOP / 256).any(|_| gpu.process(&mut [0; FRAME], 40.).is_err()));
    }
}

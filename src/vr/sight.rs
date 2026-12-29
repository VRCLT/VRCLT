//! Reads the text in front of the wearer and hangs its translation in the same place.
use super::{
    check,
    placement::Pose,
    space::{self, Eye, Surface, locate},
    textures::{Mirror, Textures},
};
use crate::{
    captions::TextRenderer,
    config::Config,
    local,
    sight::{
        self, Block, Label, Status,
        ocr::{Picture, Reader},
    },
};
use anyhow::{Result, anyhow, ensure};
use futures_util::{StreamExt, stream::FuturesUnordered};
use openvr_sys as vr;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

const MOST: usize = 24;
const PREFIX: &str = "vrclt.rust.sight";

struct Shot {
    eyes: [Eye; 2],
    /// Labels already hanging, with the text they stand for.
    labels: Vec<(u64, Surface, String)>,
    /// Our own panels, whose text is not part of the world.
    panels: Vec<Surface>,
    /// Whether to ask for another shot when the eyes show different moments.
    picky: bool,
    cfg: Config,
}
/// What the eyes see now, and our own panels in it.
type Glance = ([Eye; 2], Vec<Surface>);
struct Found {
    label: Label,
    surface: Surface,
    source: String,
}
enum News {
    Found(Box<Found>),
    /// The text behind a label is still there.
    Same(u64),
    /// The text behind a label is somewhere else now.
    Gone(u64),
    /// The worker waits for a glance at what there is now.
    Look,
    /// The eyes showed different moments.
    Torn,
    Done(Option<String>),
}

fn work(
    shots: Receiver<Shot>,
    glances: Receiver<Option<Glance>>,
    news: Sender<News>,
    wake: thread::Thread,
) {
    let mut reader: Option<(PathBuf, Reader)> = None;
    let mut known = HashMap::new();
    let renderer = TextRenderer::for_headset();
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    loop {
        let shot = match shots.recv_timeout(Duration::from_secs(600)) {
            Ok(shot) => shot,
            Err(RecvTimeoutError::Timeout) => {
                reader = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let tell = |item| {
            let _ = news.send(item);
            wake.unpark();
        };
        if shot.picky && !space::same_moment(&shot.eyes[0], &shot.eyes[1]) {
            tell(News::Torn);
            continue;
        }
        let glance = || {
            while glances.try_recv().is_ok() {}
            tell(News::Look);
            glances.recv_timeout(Duration::from_secs(1)).ok().flatten()
        };
        let result = rt.block_on(read(
            &shot,
            &mut reader,
            &mut known,
            &renderer,
            &tell,
            &glance,
        ));
        tell(News::Done(result.err().map(|e| format!("{e:#}"))));
    }
}

async fn read(
    shot: &Shot,
    reader: &mut Option<(PathBuf, Reader)>,
    known: &mut HashMap<String, String>,
    renderer: &TextRenderer,
    tell: &dyn Fn(News),
    glance: &dyn Fn() -> Option<Glance>,
) -> Result<()> {
    let cfg = &shot.cfg;
    if let Some(gap) = sight::missing(cfg) {
        return Err(match gap {
            local::Missing::Model(id) => anyhow!(
                "{} is not downloaded yet",
                local::model(id).map_or(id, |m| m.name)
            ),
            local::Missing::Address => anyhow!("Enter the address and model of your server"),
        });
    }
    let folder = cfg.models_dir().join("ocr");
    if reader.as_ref().is_none_or(|r| r.0 != folder) {
        *reader = Some((folder.clone(), Reader::open(&folder)?));
    }
    let reader = &mut reader.as_mut().expect("just opened").1;
    let [eye, other] = &shot.eyes;
    let target = cfg.s("/sight/target_language");
    let mut lines = reader.read(&eye.picture)?;
    lines.retain(|l| !shot.panels.iter().any(|p| p.covers(eye, l.quad.center)));
    let cover = cfg.s("/sight/placement") != "below";
    // Drawing one block, and where it goes in the picture the console shows.
    let write = |block: &Block, translation: &str, size: [f32; 2]| {
        sight::draw(
            renderer,
            &sight::look(&eye.picture, block),
            size,
            translation,
            block.centered,
            cover,
        )
    };
    let mut standing = Vec::new();
    let mut placed = Vec::new();
    let mut waiting = FuturesUnordered::new();
    let blocks = sight::blocks(&lines);
    // Where the eyes do not agree on a text, it is most likely as far away as the
    // nearest text on which they do.
    let distances: Vec<([f32; 2], f32)> = blocks
        .iter()
        .filter_map(|b| Some((b.quad.center, space::distance(eye, other, &b.quad)?)))
        .collect();
    let usual = |[x, y]: [f32; 2]| {
        distances
            .iter()
            .min_by(|a, b| {
                let far = |c: [f32; 2]| (c[0] - x).hypot(c[1] - y);
                far(a.0).total_cmp(&far(b.0))
            })
            .map_or(2., |d| d.1)
    };
    let mut latest: Option<(Instant, Option<Glance>)> = None;
    for block in blocks {
        if let Some((id, _, source)) = shot
            .labels
            .iter()
            .find(|l| l.1.covers(eye, block.quad.center))
        {
            if *source == block.text {
                tell(News::Same(*id));
                standing.push(block);
            }
            continue;
        }
        if !sight::wanted(&block.text, target) || waiting.len() >= MOST {
            continue;
        }
        // The same text right beside its label: a menu or a person moved.
        for (id, surface, source) in &shot.labels {
            let beside = eye.project(surface.pose.pos()).is_some_and(|[x, y]| {
                let [cx, cy] = block.quad.center;
                (x - cx).hypot(y - cy) < block.quad.width + block.quad.height
            });
            if beside && *source == block.text {
                tell(News::Gone(*id));
            }
        }
        let key = format!("{}\n{target}\n{}", cfg.translator(), block.text);
        let cached = known.get(&key).cloned();
        waiting.push(async move {
            let translation = match cached {
                Some(t) => Ok(t),
                None => local::translate(cfg, &block.text, target).await,
            };
            (key, block, translation)
        });
    }
    let mut failed = None;
    while let Some((key, block, translation)) = waiting.next().await {
        let translation = match translation {
            Ok(t) => t,
            Err(e) => {
                failed = Some(e);
                continue;
            }
        };
        if known.len() > 2000 {
            known.clear();
        }
        known.insert(key, translation.clone());
        if translation.is_empty() || translation == block.text {
            continue;
        }
        sight::remember(&block.text, &translation);
        let mut surface = locate(eye, other, &block.quad, usual(block.quad.center));
        // Reading and translating took a while. Hang the label where the text is now.
        if latest
            .as_ref()
            .is_none_or(|l| l.0.elapsed() > Duration::from_millis(400))
        {
            let seen = glance();
            latest = Some((Instant::now(), seen));
        }
        if let Some((_, Some(([eye_now, other_now], panels)))) = &latest {
            let covered = eye_now
                .project(surface.pose.pos())
                .is_none_or(|p| !eye_now.shows(p) || panels.iter().any(|s| s.covers(eye_now, p)));
            if !covered {
                let Some(quad) = space::again(eye, &block.quad, &surface, eye_now) else {
                    continue;
                };
                let away: [f32; 3] =
                    std::array::from_fn(|i| surface.pose.pos()[i] - eye_now.pose.pos()[i]);
                let away = away.iter().map(|v| v * v).sum::<f32>().sqrt();
                surface = locate(eye_now, other_now, &quad, away);
            }
        }
        let mut quad = block.quad;
        let line = if quad.vertical() {
            // Letters side by side need more room than a column gives them.
            let line = surface.width;
            surface.width *= 2.5;
            quad.width *= 2.5;
            line
        } else {
            surface.height * block.line / block.quad.height
        }
        .max(0.002);
        let label = write(
            &block,
            &translation,
            [surface.width / line, surface.height / line],
        );
        placed.push((quad, label.clone()));
        let below = surface.height / 2.;
        surface.width *= label.scale[0];
        surface.height *= label.scale[1];
        if !cover {
            surface.pose = surface.pose.offset([0., -below - surface.height / 2., 0.]);
        }
        tell(News::Found(Box::new(Found {
            label,
            surface,
            source: block.text,
        })));
    }
    if !placed.is_empty() {
        for block in standing {
            let key = format!("{}\n{target}\n{}", cfg.translator(), block.text);
            let Some(translation) = known.get(&key) else {
                continue;
            };
            let mut quad = block.quad;
            let line = if quad.vertical() {
                quad.width *= 2.5;
                block.quad.width
            } else {
                block.line
            };
            let label = write(&block, translation, [quad.width / line, quad.height / line]);
            placed.push((quad, label));
        }
        let (before, scale) = sight::reduced(&eye.picture, 1200);
        let mut after = Picture {
            rgb: before.rgb.clone(),
            ..before
        };
        for (mut quad, label) in placed {
            quad.center = quad.center.map(|v| v * scale);
            quad.width *= scale;
            quad.height *= scale;
            sight::paste(&mut after, quad, &label, cover);
        }
        sight::set_view(Some(sight::View { before, after }));
    }
    failed.map_or(Ok(()), Err)
}

/// The part of the view where people read, for the left eye. The right eye needs a
/// little more on the left, where near things appear to it.
const READ: [[f32; 4]; 2] = [[-0.85, 0.85, 0.75, -0.75], [-1.1, 0.87, 0.78, -0.78]];
/// What both eyes see now, with the head at `head`.
fn look(
    sys: &vr::VR_IVRSystem_FnTable,
    mirror: &Mirror,
    textures: &Textures,
    head: Pose,
) -> Result<[Eye; 2]> {
    let mut slopes = [[0f32; 4]; 2];
    let mut poses = [head; 2];
    for i in 0..2 {
        let mut s = [0f32; 4];
        let to_head = unsafe {
            let [a, b, c, d] = &mut s;
            sys.GetProjectionRaw.unwrap()(i as i32, a, b, c, d);
            sys.GetEyeToHeadTransform.unwrap()(i as i32)
        };
        ensure!(s[1] > s[0] && s[3] > s[2], "Unexpected headset projection");
        // OpenVR calls the upper edge "bottom": its slopes grow upwards.
        slopes[i] = [s[0], s[1], s[3], s[2]];
        poses[i] = head.compose(Pose(to_head.m));
    }
    let [left, right] = textures.eyes(mirror, slopes, READ)?;
    let eye = |(picture, slopes), pose| Eye {
        picture,
        slopes,
        pose,
    };
    Ok([eye(left, poses[0]), eye(right, poses[1])])
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Idle,
    /// Until the head is still and nothing covers the view.
    Waiting(Instant),
    /// Our panels are out of the picture from this moment on.
    Hiding(Instant),
    Reading,
}
struct Hung {
    handle: u64,
    surface: Surface,
    source: String,
    until: Instant,
}
pub struct Headset<'a> {
    pub ov: &'a vr::VR_IVROverlay_FnTable,
    pub sys: &'a vr::VR_IVRSystem_FnTable,
    pub compositor: Option<&'a vr::VR_IVRCompositor_FnTable>,
}
/// Panels of ours that are visible: which device they hang on, and how.
pub type OwnPanel = (u32, Pose, [f32; 2]);

struct Worker {
    shots: Sender<Shot>,
    glances: Sender<Option<Glance>>,
    news: Receiver<News>,
}
pub struct Sight<'a> {
    worker: Option<Worker>,
    hung: Vec<Hung>,
    spare: Vec<u64>,
    created: usize,
    phase: Phase,
    /// The wearer moved on: what is being read belongs to another place.
    stale: bool,
    shown: usize,
    next: Instant,
    /// Where the head has been since when, give or take a little.
    calm: Option<(Pose, Instant)>,
    /// Held while reading: the compositor needs a moment to fill it.
    mirror: Option<(Mirror<'a>, Instant)>,
    /// Since when the worker waits for a glance.
    glance: Option<Instant>,
    tries: u8,
}
impl<'a> Sight<'a> {
    pub fn new() -> Self {
        Self {
            worker: None,
            hung: vec![],
            spare: vec![],
            created: 0,
            phase: Phase::Idle,
            stale: false,
            shown: 0,
            next: Instant::now(),
            calm: None,
            mirror: None,
            glance: None,
            tries: 0,
        }
    }
    /// Whether our panels should be out of the picture.
    pub fn hiding(&self) -> bool {
        matches!(self.phase, Phase::Hiding(_))
    }
    /// Returns whether what the screens say has changed.
    pub fn tick(
        &mut self,
        vr: &Headset<'a>,
        textures: &mut Textures,
        cfg: &Config,
        dashboard: bool,
        panels: &[OwnPanel],
    ) -> Result<bool> {
        let asked = sight::take_request();
        let cleared = sight::take_clear();
        if !cfg.b("/sight/enabled") {
            if self.worker.is_none() && self.hung.is_empty() {
                return Ok(false);
            }
            self.clear(vr.ov)?;
            self.worker = None;
            self.mirror = None;
            self.phase = Phase::Idle;
            return Ok(sight::set_status(Status::Idle));
        }
        let now = Instant::now();
        let always = cfg.s("/sight/mode") == "always";
        let stay = Duration::from_secs_f64(cfg.n("/sight/show_sec", 20.).clamp(2., 600.));
        let mut changed = false;
        let mut poses =
            [vr::TrackedDevicePose_t::default(); vr::k_unMaxTrackedDeviceCount as usize];
        unsafe {
            vr.sys.GetDeviceToAbsoluteTrackingPose.unwrap()(
                vr::ETrackingUniverseOrigin_TrackingUniverseStanding,
                0.,
                poses.as_mut_ptr(),
                poses.len() as u32,
            );
        }
        let pose = |index: u32| {
            poses
                .get(index as usize)
                .filter(|p| p.bDeviceIsConnected && p.bPoseIsValid)
                .map(|p| Pose(p.mDeviceToAbsoluteTracking.m))
        };
        // Moving or turning with a stick moves the world, not the room the labels are
        // in. They would float along with the wearer.
        if cleared || walking(vr.sys) {
            self.clear(vr.ov)?;
            self.stale = self.phase == Phase::Reading;
            self.next = now + Duration::from_millis(700);
            if self.phase == Phase::Idle {
                changed |= sight::set_status(Status::Idle);
            }
        }
        changed |= self.receive(vr.ov, textures, now + stay)?;
        let mut kept = Vec::new();
        for label in std::mem::take(&mut self.hung) {
            if label.until > now {
                kept.push(label);
            } else {
                self.take_down(vr.ov, label.handle)?;
            }
        }
        self.hung = kept;
        if self.hung.is_empty()
            && self.phase == Phase::Idle
            && matches!(sight::status(), Status::Shown(n) if n > 0)
        {
            changed |= sight::set_status(Status::Idle);
        }

        if self.phase == Phase::Idle {
            if asked {
                self.clear(vr.ov)?;
                self.phase = Phase::Waiting(now);
            } else if always && now >= self.next && !dashboard {
                self.phase = Phase::Waiting(now);
            }
        }
        let head = pose(0);
        self.calm = head.map(|head| match self.calm {
            Some((at, since)) if steady(head, at) => (at, since),
            _ => (head, now),
        });
        // The picture is a few frames old: the head has to be where it was then.
        let still = self
            .calm
            .is_some_and(|c| now - c.1 >= Duration::from_millis(100));
        if self.phase == Phase::Idle {
            self.mirror = None;
            self.glance = None;
        } else if self.mirror.is_none()
            && let Some(compositor) = vr.compositor
        {
            match textures.mirror(compositor) {
                Ok(mirror) => self.mirror = Some((mirror, now)),
                Err(e) => changed |= self.fail(e),
            }
        }
        let filled = self
            .mirror
            .as_ref()
            .is_none_or(|m| now - m.1 >= Duration::from_millis(120));
        // Our panels stay visible while labels go up.
        let own = || -> Vec<Surface> {
            panels
                .iter()
                .filter_map(|&(device, at, [width, height])| {
                    Some(Surface {
                        pose: pose(device)?.compose(at),
                        width,
                        height,
                    })
                })
                .collect()
        };
        if let Some(since) = self.glance {
            let ready = still && filled && !dashboard;
            if ready || now - since > Duration::from_millis(600) {
                self.glance = None;
                let seen = head
                    .filter(|_| ready)
                    .zip(self.mirror.as_ref())
                    .and_then(|(head, m)| look(vr.sys, &m.0, textures, head).ok())
                    .map(|eyes| (eyes, own()));
                if let Some(worker) = &self.worker {
                    let _ = worker.glances.send(seen);
                }
            }
        }
        match (self.phase, head) {
            (Phase::Waiting(_), _) if dashboard => {
                self.phase = Phase::Waiting(now);
                changed |= sight::set_status(Status::Covered);
            }
            (Phase::Waiting(since), Some(_)) => {
                changed |= sight::set_status(Status::Reading);
                // Reading on its own can wait for a quiet moment.
                let late = !always && now - since > Duration::from_secs(3);
                if filled && (still || late) {
                    self.phase = Phase::Hiding(now);
                    if always {
                        // Panels blinking every few seconds would be worse than
                        // not reading behind them.
                        changed |= self.shoot(vr, textures, cfg, head, own());
                    }
                }
            }
            (Phase::Hiding(since), Some(_)) if now - since > Duration::from_millis(100) => {
                changed |= self.shoot(vr, textures, cfg, head, vec![]);
            }
            _ => {}
        }
        Ok(changed)
    }
    fn receive(
        &mut self,
        ov: &vr::VR_IVROverlay_FnTable,
        textures: &mut Textures,
        until: Instant,
    ) -> Result<bool> {
        let mut changed = false;
        while let Some(news) = self.worker.as_ref().and_then(|w| w.news.try_recv().ok()) {
            match news {
                News::Found(found) if !self.stale && self.hung.len() < MOST => {
                    self.hang(ov, textures, *found, until)?;
                    self.shown += 1;
                }
                News::Found(_) => {}
                News::Same(id) => {
                    if let Some(label) = self.hung.iter_mut().find(|l| l.handle == id) {
                        label.until = until;
                    }
                }
                News::Gone(id) => {
                    if let Some(i) = self.hung.iter().position(|l| l.handle == id) {
                        self.hung.remove(i);
                        self.take_down(ov, id)?;
                    }
                }
                News::Look => self.glance = Some(Instant::now()),
                News::Torn => {
                    self.tries += 1;
                    self.phase = if self.stale {
                        Phase::Idle
                    } else {
                        Phase::Waiting(Instant::now())
                    };
                    self.stale = false;
                }
                News::Done(error) => {
                    self.tries = 0;
                    self.phase = Phase::Idle;
                    // Leave time for the game between two readings.
                    self.next = Instant::now()
                        + Duration::from_millis(if error.is_some() { 10_000 } else { 1500 });
                    changed |= sight::set_status(match error {
                        Some(e) => Status::Failed(e.chars().take(200).collect()),
                        None if self.stale => Status::Idle,
                        None => Status::Shown(self.hung.len()),
                    });
                    self.stale = false;
                }
            }
        }
        Ok(changed)
    }
    fn shoot(
        &mut self,
        vr: &Headset,
        textures: &Textures,
        cfg: &Config,
        head: Option<Pose>,
        panels: Vec<Surface>,
    ) -> bool {
        self.shown = 0;
        self.stale = false;
        let shot = (|| {
            let (mirror, _) = self
                .mirror
                .as_ref()
                .ok_or_else(|| anyhow!("SteamVR does not share the headset picture"))?;
            let head = head.ok_or_else(|| anyhow!("The headset is not tracked"))?;
            Ok(Shot {
                eyes: look(vr.sys, mirror, textures, head)?,
                labels: self
                    .hung
                    .iter()
                    .map(|l| (l.handle, l.surface, l.source.clone()))
                    .collect(),
                panels,
                picky: self.tries < 3,
                cfg: cfg.clone(),
            })
        })();
        let sent = shot.and_then(|shot: Shot| {
            let worker = self.worker.get_or_insert_with(|| {
                let (shots, shots_in) = channel();
                let (glances, glances_in) = channel();
                let (news_out, news) = channel();
                let wake = thread::current();
                thread::spawn(move || work(shots_in, glances_in, news_out, wake));
                Worker {
                    shots,
                    glances,
                    news,
                }
            });
            worker
                .shots
                .send(shot)
                .map_err(|_| anyhow!("The reader stopped"))
        });
        match sent {
            Ok(()) => {
                self.phase = Phase::Reading;
                false
            }
            Err(e) => self.fail(e),
        }
    }
    fn fail(&mut self, e: anyhow::Error) -> bool {
        self.worker = None;
        self.mirror = None;
        self.phase = Phase::Idle;
        self.next = Instant::now() + Duration::from_secs(10);
        sight::set_status(Status::Failed(format!("{e:#}")))
    }
    fn hang(
        &mut self,
        ov: &vr::VR_IVROverlay_FnTable,
        textures: &mut Textures,
        found: Found,
        until: Instant,
    ) -> Result<()> {
        let handle = match self.spare.pop() {
            Some(handle) => handle,
            None => {
                let mut handle = 0;
                let key = std::ffi::CString::new(format!("{PREFIX}.{}", self.created))?;
                check(unsafe {
                    ov.CreateOverlay.unwrap()(
                        key.as_ptr().cast_mut(),
                        c"VRCLT".as_ptr().cast_mut(),
                        &mut handle,
                    )
                })?;
                self.created += 1;
                handle
            }
        };
        let label = &found.label;
        self.hung.push(Hung {
            handle,
            surface: found.surface,
            source: found.source,
            until,
        });
        textures.upload(handle, &label.rgba, label.width as u32, label.height as u32)?;
        unsafe {
            check(ov.SetOverlayWidthInMeters.unwrap()(
                handle,
                found.surface.width,
            ))?;
            check(ov.SetOverlayTransformAbsolute.unwrap()(
                handle,
                vr::ETrackingUniverseOrigin_TrackingUniverseStanding,
                &mut vr::HmdMatrix34_t {
                    m: found.surface.pose.0,
                },
            ))?;
            check(ov.ShowOverlay.unwrap()(handle))
        }
    }
    fn take_down(&mut self, ov: &vr::VR_IVROverlay_FnTable, handle: u64) -> Result<()> {
        self.spare.push(handle);
        check(unsafe { ov.HideOverlay.unwrap()(handle) })
    }
    fn clear(&mut self, ov: &vr::VR_IVROverlay_FnTable) -> Result<()> {
        for label in std::mem::take(&mut self.hung) {
            self.take_down(ov, label.handle)?;
        }
        Ok(())
    }
    pub fn handles(&self) -> impl Iterator<Item = u64> {
        self.hung
            .iter()
            .map(|l| l.handle)
            .chain(self.spare.iter().copied())
    }
}
/// The picture was drawn a moment before it is read; a turning head would put the
/// labels beside their signs.
fn steady(a: Pose, b: Pose) -> bool {
    let moved: f32 = a
        .pos()
        .iter()
        .zip(b.pos())
        .map(|(a, b)| (a - b).powi(2))
        .sum();
    let facing: f32 = (0..3).map(|r| a.0[r][2] * b.0[r][2]).sum();
    moved.sqrt() < 0.006 && facing > 0.3_f32.to_radians().cos()
}
fn walking(sys: &vr::VR_IVRSystem_FnTable) -> bool {
    [1, 2].into_iter().any(|role| unsafe {
        let index = sys.GetTrackedDeviceIndexForControllerRole.unwrap()(role);
        let mut state = vr::VRControllerState_t::default();
        index != u32::MAX
            && sys.GetControllerState.unwrap()(index, &mut state, size_of_val(&state) as u32)
            // The stick is the first axis, or the third beside a touchpad.
            && [0, 2]
                .into_iter()
                .any(|i| state.rAxis[i].x.hypot(state.rAxis[i].y) > 0.5)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints measurements only: neither the picture nor its words leave the test.
    #[test]
    #[ignore = "requires a running SteamVR headset, and VRCLT_MODELS"]
    fn measures_the_headset_view() -> Result<()> {
        use crate::vr::{Session, table};
        let mut err = 0;
        unsafe { vr::VR_InitInternal(&mut err, vr::EVRApplicationType_VRApplication_Background) };
        ensure!(err == 0, "OpenVR initialization error {err}");
        let session = Session;
        let ov = unsafe { table::<vr::VR_IVROverlay_FnTable>(&session, vr::IVROverlay_Version)? };
        let sys = unsafe { table::<vr::VR_IVRSystem_FnTable>(&session, vr::IVRSystem_Version)? };
        let compositor = unsafe { table(&session, vr::IVRCompositor_Version)? };
        let textures = Textures::new(sys, ov)?;
        let (mut w, mut h) = (0, 0);
        unsafe { sys.GetRecommendedRenderTargetSize.unwrap()(&mut w, &mut h) };
        println!("target {w}x{h}");
        let folder = PathBuf::from(std::env::var_os("VRCLT_MODELS").unwrap());
        let mut reader = Reader::open(&folder.join("ocr"))?;
        let sum = |p: &Picture| {
            let mut n = 0u64;
            for y in (0..p.height).step_by(7) {
                for x in (0..p.width).step_by(7) {
                    n = n
                        .wrapping_mul(31)
                        .wrapping_add(p.pixel(x as i32, y as i32)[1].into());
                }
            }
            n % 100_000
        };
        for _ in 0..3 {
            let mirror = textures.mirror(compositor)?;
            let begin = Instant::now();
            for wait in [0, 0, 0, 0, 0, 100, 100] {
                thread::sleep(Duration::from_millis(wait));
                let at = begin.elapsed();
                let [a, b] = look(sys, &mirror, &textures, Pose::IDENTITY)?;
                println!("held {at:?}: {} {}", sum(&a.picture), sum(&b.picture));
            }
            drop(mirror);
            thread::sleep(Duration::from_millis(500));
        }
        let mirror = textures.mirror(compositor)?;
        for round in 0..4 {
            let pose = |ahead: f32| {
                let mut p =
                    [vr::TrackedDevicePose_t::default(); vr::k_unMaxTrackedDeviceCount as usize];
                unsafe {
                    sys.GetDeviceToAbsoluteTrackingPose.unwrap()(
                        vr::ETrackingUniverseOrigin_TrackingUniverseStanding,
                        ahead,
                        p.as_mut_ptr(),
                        p.len() as u32,
                    )
                };
                Pose(p[0].mDeviceToAbsoluteTracking.m)
            };
            let head = pose(0.);
            let started = Instant::now();
            let [left, right] = look(sys, &mirror, &textures, head)?;
            println!(
                "took {:?}, {}x{}",
                started.elapsed(),
                left.picture.width,
                left.picture.height
            );
            let after = pose(0.);
            println!(
                "round {round} still {} same moment {}",
                steady(head, after),
                space::same_moment(&left, &right)
            );
            let lines = reader.read(&left.picture)?;
            for b in sight::blocks(&lines).into_iter().take(9) {
                let at = locate(&left, &right, &b.quad, 2.);
                let q = &b.quad;
                let n = b.text.chars().count();
                println!(
                    "  chars {n} lines {} at {:.0?} size {:.0}x{:.0} line {:.1} angle {:.1} -> {}",
                    b.text.lines().count(),
                    q.center,
                    q.width,
                    q.height,
                    b.line,
                    q.angle.to_degrees(),
                    super::super::space::report(&left, &right, q, &at),
                );
            }
            thread::sleep(Duration::from_millis(1500));
        }
        Ok(())
    }

    #[test]
    fn a_still_head_is_told_from_a_turning_one() {
        let turn = |deg: f32| Pose::pitch(deg).at([0., 1.6, 0.]);
        assert!(steady(turn(0.), turn(0.1)));
        assert!(!steady(turn(0.), turn(1.)));
        assert!(!steady(turn(0.), turn(0.).at([0.02, 1.6, 0.])));
    }
}

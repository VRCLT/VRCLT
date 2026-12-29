//! A conversation direction on the local models: speech to words to translation.
use super::{Missing, missing, model, transcribe, translate};
use crate::{
    config::Config,
    runtime::{Lane, Phase},
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    time::{MissedTickBehavior, interval},
};

/// Bytes of 16 kHz mono 16-bit audio in a second.
const SECOND: usize = 32_000;
/// A speaker who does not pause is cut here, so the caption does not wait forever.
const LONGEST: usize = SECOND * 12;
/// Shorter sounds are coughs and clicks; the recogniser would invent words for them.
const SHORTEST: usize = SECOND * 3 / 10;

/// Collects the audio of one stretch of speech.
#[derive(Default)]
struct Segment(Vec<u8>);
impl Segment {
    /// Adds what was captured and returns the segment once its speaker has paused.
    fn take(&mut self, pcm: &[u8], paused: bool) -> Option<Vec<u8>> {
        self.0.extend(pcm);
        if self.0.len() < LONGEST && !(paused && !self.0.is_empty()) {
            return None;
        }
        let segment = std::mem::take(&mut self.0);
        (segment.len() >= SHORTEST).then_some(segment)
    }
}

pub async fn supervise(cfg: Config, lane: Arc<Lane>) {
    if let Some(gap) = missing(&cfg, true) {
        *lane.issue.lock() = match gap {
            Missing::Model(id) => {
                format!("{} is not downloaded yet", model(id).map_or(id, |m| m.name))
            }
            Missing::Address => "Enter the address and model of your server".into(),
        };
        lane.phase(Phase::Stopped);
        return;
    }
    let pause = Duration::from_secs_f64(
        if lane.inbound {
            cfg.n("/audio/inbound_turn_end_silence_sec", 0.35)
        } else {
            cfg.n("/audio/turn_end_silence_sec", 0.55)
        }
        .clamp(0.1, 5.),
    );
    // Speech goes on while the last sentence is being worked on. A few sentences may
    // wait; when even those are full the oldest words are the ones already on screen.
    let (tx, rx) = mpsc::channel(6);
    tokio::select! {
        () = listen(&lane, pause, tx) => {}
        () = answer(&cfg, &lane, rx) => {}
    }
}

async fn listen(lane: &Lane, pause: Duration, tx: mpsc::Sender<Vec<u8>>) {
    let mut tick = interval(Duration::from_millis(40));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut segment = Segment::default();
    loop {
        tick.tick().await;
        let paused = lane.last_voice.lock().is_none_or(|v| v.elapsed() > pause);
        if let Some(speech) = segment.take(&lane.input.drain(), paused) {
            // Dropping a sentence beats captions that fall further and further behind.
            let _ = tx.try_send(speech);
        }
    }
}

async fn answer(cfg: &Config, lane: &Lane, mut speech: mpsc::Receiver<Vec<u8>>) {
    let target = cfg.s(Config::target_path(lane.inbound)).to_owned();
    // Load the models before the first words instead of after them.
    lane.phase(Phase::Connecting);
    let silence = vec![0; SECOND / 2];
    let (heard, written) = tokio::join!(transcribe(cfg, &silence), translate(cfg, "OK", &target));
    let mut failed = heard.and(written).err();
    loop {
        match failed.take() {
            None => {
                lane.issue.lock().clear();
                lane.phase(Phase::Live);
            }
            Some(e) => {
                *lane.issue.lock() = format!("{e:#}").chars().take(250).collect();
                lane.phase(Phase::Retry);
            }
        }
        let Some(pcm) = speech.recv().await else {
            return;
        };
        let started = Instant::now();
        let result = async {
            let words = transcribe(cfg, &pcm).await?;
            if words.is_empty() {
                return Ok(());
            }
            lane.fragment(true, &words, "");
            lane.publish_partial();
            let translated = translate(cfg, &words, &target).await?;
            lane.fragment(false, &translated, "");
            anyhow::Ok(())
        }
        .await;
        lane.finish();
        failed = result.err();
        if failed.is_some() && started.elapsed() < Duration::from_secs(1) {
            // A server that refuses at once should not be asked in a tight loop.
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_is_cut_at_pauses_and_at_the_limit() {
        let mut segment = Segment::default();
        assert_eq!(segment.take(&[1; SECOND], false), None);
        assert_eq!(segment.take(&[2; 100], true).unwrap().len(), SECOND + 100);
        // Nothing captured, and a click, are not speech.
        assert_eq!(segment.take(&[], true), None);
        assert_eq!(segment.take(&[1; 500], true), None);
        assert_eq!(segment.take(&[1; 10], false), None);
        let long = vec![0; LONGEST];
        assert_eq!(segment.take(&long, false).unwrap().len(), LONGEST + 10);
    }
}

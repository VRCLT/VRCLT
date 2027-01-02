//! Registers the user's own voice for the engine on this PC. The recording never leaves it.
use super::*;
use crate::audio::voice_sample::{self, Capture, CaptureMode};
use crate::local::{self, clone};
use std::sync::mpsc;

const MIN_SECONDS: u32 = 5;
const LIMIT_SECONDS: u32 = 20;

#[derive(Default)]
pub(super) struct MyVoice {
    open: bool,
    capture: Option<Capture>,
    /// A sentence in the registered voice that is being made.
    sample: Option<mpsc::Receiver<anyhow::Result<()>>>,
    error: String,
}
impl MyVoice {
    /// The microphone is only open while this is on the screen.
    pub(super) fn leave(&mut self) {
        self.capture = None;
    }
}
/// The first sentences of the script, which take about ten seconds.
fn script(l: Lang) -> &'static str {
    let all = l.t(
        include_str!("../voices/ko.txt"),
        include_str!("../voices/en.txt"),
        include_str!("../voices/ja.txt"),
        include_str!("../voices/zh.txt"),
    );
    let end = all
        .char_indices()
        .filter(|(_, c)| matches!(c, '.' | '!' | '?' | '。' | '！' | '？'))
        .map(|(i, c)| i + c.len_utf8())
        .nth(3);
    all[..end.unwrap_or(all.len())].trim()
}

impl Studio {
    fn my_voice_file(&self) -> PathBuf {
        self.path.with_file_name("my-voice.wav")
    }
    pub(super) fn my_voice(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        self.my_voice_results(ctx);
        let registered = clone::recorded(&self.cfg);
        let recording = self.my_voice.capture.is_some();
        card_frame()
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.label(bold(
                            l.t("내 목소리", "My voice", "自分の声", "我的声音"),
                            17.,
                        ));
                        let (text, color) = if registered {
                            (
                                l.t(
                                    "등록됨 · 번역을 내 목소리로 말합니다",
                                    "Registered · translations are spoken in your voice",
                                    "登録済み · 翻訳を自分の声で話します",
                                    "已注册 · 用你的声音朗读翻译",
                                ),
                                MINT,
                            )
                        } else {
                            (
                                l.t(
                                    "10초쯤 녹음하면 등록됩니다",
                                    "Record about ten seconds to register it",
                                    "10 秒ほど録音すると登録できます",
                                    "录制约 10 秒即可注册",
                                ),
                                ALERT,
                            )
                        };
                        ui.label(RichText::new(text).size(13.).color(color));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if recording {
                            return;
                        }
                        let size = vec2(88., 34.);
                        let text = if self.my_voice.open {
                            l.t("접기", "Close", "閉じる", "收起")
                        } else if registered {
                            l.t("다시 녹음", "Record again", "録り直す", "重新录制")
                        } else {
                            l.t("등록하기", "Register", "登録する", "注册")
                        };
                        if ui.add(Button::new(text).min_size(size)).clicked() {
                            self.my_voice.open = !self.my_voice.open;
                            self.my_voice.error.clear();
                        }
                        if registered {
                            let text = l.t("삭제", "Delete", "削除", "删除");
                            if ui.add(Button::new(text).min_size(size)).clicked() {
                                self.forget_my_voice(ctx);
                            }
                            let busy = self.my_voice.sample.is_some();
                            let text = l.t("들어보기", "Listen", "試聴", "试听");
                            if ui
                                .add_enabled(!busy, Button::new(text).min_size(size))
                                .clicked()
                            {
                                self.hear_my_voice(ctx);
                            }
                            if busy {
                                ui.spinner();
                            }
                        }
                    });
                });
                if self.my_voice.open || recording {
                    self.record_my_voice(ui, ctx);
                }
                if !self.my_voice.error.is_empty() {
                    ui.label(RichText::new(&self.my_voice.error).size(13.).color(ALERT));
                }
            });
    }
    fn record_my_voice(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        ui.separator();
        hint(
            ui,
            l.t(
                "조용한 곳에서 아래 글을 평소 말투로 읽어 주세요. 본인 목소리만 등록해 주세요. 녹음은 이 PC에만 저장됩니다.",
                "Read this in your usual voice, somewhere quiet. Register only your own voice. The recording stays on this PC.",
                "静かな場所で、次の文章をいつもの話し方で読んでください。登録するのは自分の声だけにしてください。録音はこの PC にのみ保存されます。",
                "请在安静的地方用平常的语气朗读下面的文字。请只注册自己的声音。录音只保存在本机。",
            ),
        );
        ui.label(RichText::new(script(l)).size(17.));
        ui.horizontal(|ui| {
            let text = if self.my_voice.capture.is_some() {
                l.t("녹음 마치기", "Stop recording", "録音を終了", "结束录音")
            } else {
                l.t("녹음 시작", "Start recording", "録音を開始", "开始录音")
            };
            if primary(ui, text).clicked() {
                if let Some(capture) = &self.my_voice.capture {
                    capture.stop();
                } else {
                    self.my_voice.error.clear();
                    self.my_voice.capture = Some(Capture::start(
                        self.cfg.s("/outbound/mic_device").into(),
                        CaptureMode::Record(LIMIT_SECONDS),
                        ctx.clone(),
                    ));
                }
            }
            if let Some(capture) = &self.my_voice.capture {
                let seconds = capture.progress().frames / 48_000;
                ui.label(format!("{seconds} / {LIMIT_SECONDS}"));
            }
        });
        if let Some(capture) = &self.my_voice.capture {
            crate::theme::meter(ui, capture.progress().level, false);
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
    fn my_voice_results(&mut self, ctx: &Context) {
        let l = self.lang;
        if let Some(result) = self
            .my_voice
            .sample
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.my_voice.sample = None;
            if let Err(e) = result {
                self.my_voice.error = format!("{e:#}").chars().take(250).collect();
            }
        }
        let Some(result) = self
            .my_voice
            .capture
            .as_ref()
            .and_then(|c| c.result.try_recv().ok())
        else {
            return;
        };
        self.my_voice.capture = None;
        let saved = result.and_then(|wav| {
            anyhow::ensure!(
                voice_sample::seconds(&wav) >= MIN_SECONDS,
                l.t(
                    "5초 이상 녹음해 주세요.",
                    "Record at least five seconds.",
                    "5 秒以上録音してください。",
                    "请至少录制五秒。",
                )
            );
            let wav = clone::leveled(wav).ok_or_else(|| {
                anyhow::anyhow!(l.t(
                    "목소리가 거의 들리지 않습니다. 마이크를 확인해 주세요.",
                    "Your voice is barely audible. Check the microphone.",
                    "声がほとんど聞こえません。マイクを確認してください。",
                    "几乎听不到声音。请检查麦克风。",
                ))
            })?;
            std::fs::write(self.my_voice_file(), wav)?;
            Ok(())
        });
        match saved {
            Ok(()) => {
                let file = self.my_voice_file().to_string_lossy().into_owned();
                self.set_local("my_voice", file.into(), ctx);
                self.my_voice.open = false;
            }
            Err(e) => self.my_voice.error = format!("{e:#}"),
        }
    }
    fn forget_my_voice(&mut self, ctx: &Context) {
        // A file the user pointed to in the settings is theirs; only our recording goes.
        let file = self.my_voice_file();
        if std::path::Path::new(self.cfg.s("/local/my_voice")) == file
            && let Err(e) = std::fs::remove_file(&file)
        {
            self.my_voice.error = e.to_string();
            return;
        }
        self.set_local("my_voice", "".into(), ctx);
    }
    /// Says a sentence in the language others hear, on the default output of Windows.
    fn hear_my_voice(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        self.my_voice.sample = Some(rx);
        self.my_voice.error.clear();
        let (cfg, ctx) = (self.cfg.clone(), ctx.clone());
        self.rt.spawn(async move {
            let target = cfg.s(Config::target_path(false)).to_owned();
            let (code, text) = match local::speaker::language(&target) {
                Some("ko") => ("ko", "만나서 반가워요. 오늘은 어디로 놀러 갈까요?"),
                Some("ja") => ("ja", "はじめまして。今日はどこへ遊びに行きましょうか？"),
                Some("zh") => ("zh", "很高兴认识你。今天我们去哪里玩？"),
                _ => ("en", "Nice to meet you. Where shall we go today?"),
            };
            let mut pcm = Vec::new();
            let mut keep = |part: &[u8]| pcm.extend_from_slice(part);
            let result = match clone::speak(&cfg, text, code, &mut keep).await {
                Ok(()) => tokio::task::spawn_blocking(move || clone::play(&pcm))
                    .await
                    .unwrap_or_else(|e| Err(e.into())),
                Err(e) => Err(e),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_script_is_a_few_whole_sentences() {
        for l in [Lang::Ko, Lang::En, Lang::Ja, Lang::Zh] {
            let text = script(l);
            assert!(text.ends_with(['.', '。', '?', '？', '!', '！']), "{text}");
            assert!((40..400).contains(&text.chars().count()), "{text}");
        }
    }
}

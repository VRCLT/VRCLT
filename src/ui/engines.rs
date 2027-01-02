//! The page for engines: who translates what, and the models on this PC.
use super::{sight::segments, *};
use crate::local::{self, Missing, Model, Role};

const ORDER: [&str; 5] = ["local", "soniox", "gemini", "qwen", "openai"];

fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{:.0} MB", bytes as f64 / 1e6)
    }
}
fn describe(id: &str, l: Lang) -> &'static str {
    match id {
        "hy-mt3-1.8b" => l.t(
            "번역 전용 · 가벼움",
            "Made for translation · light",
            "翻訳専用 · 軽い",
            "翻译专用 · 轻量",
        ),
        "hy-mt3-7b" => l.t(
            "번역 전용 · 더 정확하지만 느림",
            "Made for translation · more accurate, slower",
            "翻訳専用 · より正確で遅め",
            "翻译专用 · 更准确但较慢",
        ),
        "plamo-3-2b" => "Built with PLaMo",
        "qwen3-tts-0.6b" => l.t(
            "그래픽 메모리 약 1 GB · 짧은 말에서 덜 안정적",
            "About 1 GB of graphics memory · less steady on short words",
            "グラフィックメモリ約 1 GB · 短い言葉では不安定なことがあります",
            "约占 1 GB 显存 · 短句不够稳定",
        ),
        "qwen3-tts-1.7b" => l.t(
            "추천 · 더 또렷하고 바로 말함 · 그래픽 메모리 약 2 GB",
            "Recommended · clearer, starts at once · about 2 GB of graphics memory",
            "おすすめ · より明瞭ですぐ話す · グラフィックメモリ約 2 GB",
            "推荐 · 更清晰、立即开口 · 约占 2 GB 显存",
        ),
        local::clone::MINE => l.t(
            "내 목소리로 말함 · 문장마다 1~2초 뒤에 시작 · 그래픽 메모리 약 2 GB",
            "Speaks in your voice · starts 1–2 s after a sentence · about 2 GB of graphics memory",
            "自分の声で話す · 文ごとに 1～2 秒後に開始 · グラフィックメモリ約 2 GB",
            "用你的声音说话 · 每句约 1～2 秒后开始 · 约占 2 GB 显存",
        ),
        "qwen3-asr-0.6b" => l.t("가벼움", "Light", "軽い", "轻量"),
        "qwen3-asr-1.7b" => l.t(
            "더 정확하지만 느림",
            "More accurate, slower",
            "より正確で遅め",
            "更准确但较慢",
        ),
        _ => "",
    }
}
enum Press {
    Use,
    Download,
    Cancel,
}
fn model_row(
    ui: &mut Ui,
    l: Lang,
    model: &Model,
    installed: bool,
    selected: bool,
) -> Option<Press> {
    let mut press = None;
    let progress = local::progress(model.id);
    let used = selected && installed;
    card_frame()
        .inner_margin(Margin::symmetric(14, 9))
        .fill(if used { SOFT } else { PAPER })
        .stroke(Stroke::new(1_f32, if used { SKY } else { LINE }))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    ui.label(bold(model.name, 17.));
                    ui.label(RichText::new(describe(model.id, l)).size(13.).color(MUTE));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let button = |ui: &mut Ui, text: &str, color| {
                        ui.add(
                            Button::new(RichText::new(text).color(color)).min_size(vec2(88., 34.)),
                        )
                        .clicked()
                    };
                    match &progress {
                        Some(p) if p.error.is_empty() => {
                            if button(ui, l.t("취소", "Cancel", "中止", "取消"), TEXT) {
                                press = Some(Press::Cancel);
                            }
                            let part = p.done as f32 / p.total.max(1) as f32;
                            ui.add(
                                ProgressBar::new(part)
                                    .desired_width(110.)
                                    .fill(SKY.gamma_multiply(0.6))
                                    .text(format!("{:.0}%", part * 100.)),
                            );
                        }
                        _ if used => {
                            ui.add_sized(
                                vec2(88., 34.),
                                Label::new(
                                    RichText::new(l.t("사용 중", "In use", "使用中", "使用中"))
                                        .color(MINT),
                                ),
                            );
                        }
                        _ if installed => {
                            if button(ui, l.t("사용", "Use", "使う", "使用"), TEXT) {
                                press = Some(Press::Use);
                            }
                        }
                        _ => {
                            if button(ui, l.download(), SKY) {
                                press = Some(Press::Download);
                            }
                        }
                    }
                    ui.label(RichText::new(size(model.size())).size(14.).color(MUTE));
                });
            });
            if let Some(p) = progress.filter(|p| !p.error.is_empty()) {
                ui.label(RichText::new(p.error).size(13.).color(ALERT));
            }
        });
    press
}

impl Studio {
    pub(super) fn open_engines(&mut self) {
        self.flush_volume();
        self.draft = self.cfg.clone();
        self.page = Page::Engines;
        self.error.clear();
    }
    /// The settings of one engine: its key, voice and details.
    pub(super) fn open_engine(&mut self, p: &'static str) {
        if p == "local" {
            self.open_engines();
            return;
        }
        self.setup_page(1);
        self.detail = p;
    }
    /// Running translations that use the models on this PC start again.
    pub(super) fn restart_local(&mut self, ctx: &Context) {
        for i in 0..2 {
            if self.cfg.is_local(i == 1) && self.routes[i].is_some() {
                self.route(i, ctx);
            }
        }
        self.update_vr();
    }
    pub(super) fn pick_engine(&mut self, inbound: bool, p: &'static str, ctx: &Context) {
        if self.cfg.engine(inbound) == p {
            return;
        }
        if p != "local" && !self.cfg.engine_ready(p) {
            self.open_engine(p);
            self.draft.set_engine(inbound, p);
            self.error = l_key(self.lang, p);
            return;
        }
        let mut cfg = self.cfg.clone();
        cfg.set_engine(inbound, p);
        if self.save(cfg) {
            self.draft.data["provider"] = self.cfg.data["provider"].clone();
            self.draft.data["inbound"]["provider"] = self.cfg.data["inbound"]["provider"].clone();
            self.route(usize::from(inbound), ctx);
        }
    }
    fn fetch(&mut self, model: &'static Model, ctx: &Context) {
        if model.terms.is_some() {
            self.terms = Some(model);
        } else {
            self.fetch_now(model, ctx);
        }
    }
    pub(super) fn fetch_now(&mut self, model: &'static Model, ctx: &Context) {
        let folder = self.cfg.models_dir();
        // Most models need the program that runs them.
        for m in model.runtime().into_iter().chain([model]) {
            if m.installed(&folder) {
                continue;
            }
            let ctx = ctx.clone();
            local::download(self.rt.handle(), m, folder.clone(), move || {
                platform::wake_console(&ctx);
                ctx.request_repaint();
            });
        }
        self.downloading = true;
    }
    /// Lets waiting translations start once their models have arrived.
    pub(super) fn follow_downloads(&mut self, ctx: &Context) {
        if self.downloading
            && !local::MODELS
                .iter()
                .any(|m| local::progress(m.id).is_some_and(|p| p.error.is_empty()))
        {
            self.downloading = false;
            self.restart_local(ctx);
        }
    }
    /// A card that fetches everything a feature still needs.
    pub(super) fn missing_models(&mut self, ui: &mut Ui, needed: &[&'static Model], ctx: &Context) {
        let l = self.lang;
        card(ui, |ui| {
            ui.label(bold(
                l.t(
                    "처음 한 번 모델을 내려받아야 합니다",
                    "Models have to be downloaded once",
                    "最初に一度モデルのダウンロードが必要です",
                    "首次使用需要下载模型",
                ),
                16.,
            ));
            let names: Vec<_> = needed
                .iter()
                .map(|m| format!("{} ({})", m.name, size(m.size())))
                .collect();
            hint(ui, &names.join(" · "));
            let states: Vec<_> = needed
                .iter()
                .filter_map(|m| local::progress(m.id))
                .collect();
            for p in states.iter().filter(|p| !p.error.is_empty()) {
                ui.label(RichText::new(&p.error).size(13.).color(ALERT));
            }
            if states.iter().any(|p| p.error.is_empty()) {
                let total: u64 = needed.iter().map(|m| m.size()).sum();
                let done: u64 = states.iter().map(|p| p.done).sum();
                let part = done as f32 / total.max(1) as f32;
                ui.add(
                    ProgressBar::new(part)
                        .fill(SKY.gamma_multiply(0.6))
                        .text(format!("{:.0}%", part * 100.)),
                );
            } else if primary(ui, l.download()).clicked() {
                for m in needed {
                    self.fetch(m, ctx);
                }
            }
        });
    }
    pub(super) fn engines_page(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        ui.label(bold(l.engines(), 25.));
        ui.add_space(4.);
        card(ui, |ui| {
            ui.columns(3, |cols| {
                for (inbound, name, tint) in [(false, l.out(), SKY), (true, l.incoming(), MINT)] {
                    let ui = &mut cols[usize::from(inbound)];
                    ui.label(RichText::new(name).size(14.).color(tint));
                    let now = self.cfg.engine(inbound).to_owned();
                    let mut picked = None;
                    ComboBox::from_id_salt(("engine", inbound))
                        .width(ui.available_width())
                        .selected_text(engine_label(&now, l))
                        .show_ui(ui, |ui| {
                            for p in ORDER {
                                if ui.selectable_label(now == p, engine_label(p, l)).clicked() {
                                    picked = Some(p);
                                }
                            }
                        });
                    if let Some(p) = picked {
                        self.pick_engine(inbound, p, ctx);
                    }
                }
                let ui = &mut cols[2];
                ui.label(RichText::new(l.seen_text()).size(14.).color(SAND));
                ui.add_enabled_ui(false, |ui| {
                    ComboBox::from_id_salt("engine-sight")
                        .width(ui.available_width())
                        .selected_text(engine_label("local", l))
                        .show_ui(ui, |_| {});
                });
            });
            if self.cfg.is_local(false) {
                let target = self.cfg.s(Config::target_path(false));
                let label = l.t("번역 음성", "Translated voice", "翻訳音声", "翻译语音");
                if local::speaker::speaks(&self.cfg, target) {
                    let id = local::speaker::speaker(&self.cfg, target);
                    let name = if self.cfg.local_voice() == local::clone::MINE {
                        l.t("내 목소리", "My voice", "自分の声", "我的声音")
                    } else {
                        local::speaker::SPEAKERS
                            .iter()
                            .find(|s| s.0 == id)
                            .map_or(id, |s| s.1)
                    };
                    hint(ui, &format!("{label}: {name} (Qwen3-TTS)"));
                } else if let Some(voice) = local::voice::voice_for(target) {
                    hint(ui, &format!("{label}: {} (Windows)", voice.name));
                } else if self.devices_ready {
                    hint(ui, l.no_local_voice());
                    ui.horizontal(|ui| {
                        ui.hyperlink_to(
                            l.t(
                                "Windows 음성 추가",
                                "Add a Windows voice",
                                "Windows の音声を追加",
                                "添加 Windows 语音",
                            ),
                            "ms-settings:speech",
                        );
                        let again = l.t("다시 찾기", "Search again", "再検索", "重新查找");
                        if ui
                            .add_enabled(self.devices_rx.is_none(), Button::new(again))
                            .clicked()
                        {
                            self.discover(ctx);
                        }
                    });
                }
            }
        });
        ui.add_space(8.);
        ui.horizontal(|ui| {
            ui.label(bold(engine_label("local", l), 20.));
            Frame::new()
                .stroke(Stroke::new(1_f32, MINT))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(7, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(l.t(
                            "무료 · 키 필요 없음",
                            "Free · no key",
                            "無料 · キー不要",
                            "免费 · 无需密钥",
                        ))
                        .size(12.)
                        .color(MINT),
                    );
                });
        });
        self.models(ui, Role::Translate, ctx);
        self.online(ui, ctx);
        self.own_server(ui, ctx);
        ui.add_space(6.);
        self.models(ui, Role::Speech, ctx);
        ui.add_space(6.);
        self.voices(ui, ctx);
        self.local_options(ui, ctx);
        ui.add_space(8.);
        ui.label(bold(l.t("온라인", "Online", "オンライン", "在线"), 20.));
        let mut open = None;
        ui.columns(4, |cols| {
            for (ui, p) in cols.iter_mut().zip(ORDER.into_iter().skip(1)) {
                let ready = self.cfg.engine_ready(p);
                let state = if ready {
                    l.t("키 입력됨", "Key entered", "キー入力済み", "已填写密钥")
                } else {
                    l.t("키 입력", "Enter key", "キーを入力", "填写密钥")
                };
                let response = card_frame()
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 3.;
                        ui.label(bold(engine_label(p, l), 17.));
                        ui.label(RichText::new(state).size(13.).color(if ready {
                            MINT
                        } else {
                            MUTE
                        }));
                    })
                    .response;
                let click = ui
                    .interact(response.rect, Id::new(("online", p)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if click.hovered() || click.has_focus() {
                    ui.painter().rect_stroke(
                        response.rect,
                        10,
                        Stroke::new(1_f32, SKY),
                        StrokeKind::Inside,
                    );
                }
                if click.clicked() {
                    open = Some(p);
                }
            }
        });
        if let Some(p) = open {
            self.open_engine(p);
            // A direction that cannot run yet takes the engine being set up.
            for inbound in [false, true] {
                if !self.cfg.engine_ready(self.cfg.engine(inbound)) {
                    self.draft.set_engine(inbound, p);
                }
            }
        }
    }
    fn models(&mut self, ui: &mut Ui, role: Role, ctx: &Context) {
        let l = self.lang;
        hint(
            ui,
            match role {
                Role::Translate => l.t("번역 모델", "Translation model", "翻訳モデル", "翻译模型"),
                Role::Voice => l.t(
                    "번역을 말해 줄 음성",
                    "Voice that speaks translations",
                    "翻訳を読み上げる音声",
                    "朗读翻译的语音",
                ),
                _ => l.t(
                    "음성 인식 모델 (말소리 → 글 → 번역)",
                    "Speech model (speech → text → translation)",
                    "音声認識モデル (声 → 文字 → 翻訳)",
                    "语音识别模型 (语音 → 文字 → 翻译)",
                ),
            },
        );
        let folder = self.cfg.models_dir();
        let (now, key) = match role {
            Role::Translate => (self.cfg.translator().to_owned(), "translator"),
            Role::Voice => (self.cfg.local_voice().to_owned(), "voice"),
            _ => (self.cfg.recognizer().to_owned(), "speech"),
        };
        for model in local::MODELS.iter().filter(|m| m.role == role) {
            let runtime = model.runtime().is_none_or(|m| m.installed(&folder));
            let installed = runtime && model.installed(&folder);
            match model_row(ui, l, model, installed, now == model.id) {
                Some(Press::Use) => self.set_local(key, model.id.into(), ctx),
                Some(Press::Download) => self.fetch(model, ctx),
                Some(Press::Cancel) => local::cancel(model.id),
                None => {}
            }
        }
    }
    /// Saves one option of the engine on this PC and lets it take effect.
    pub(super) fn set_local(&mut self, key: &str, value: serde_json::Value, ctx: &Context) {
        let mut cfg = self.cfg.clone();
        cfg.data["local"][key] = value.clone();
        if self.save(cfg) {
            self.draft.data["local"][key] = value;
            self.restart_local(ctx);
        }
    }
    /// The voice that speaks translations: the models, who speaks, and where they run.
    fn voices(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        self.models(ui, Role::Voice, ctx);
        if self.cfg.local_voice() == "windows" {
            hint(
                ui,
                l.t(
                    "지금은 Windows에 설치된 음성이 말합니다.",
                    "The voices installed in Windows speak now.",
                    "現在は Windows にインストールされた音声が読み上げます。",
                    "目前由 Windows 中安装的语音朗读。",
                ),
            );
            return;
        }
        let mine = self.cfg.local_voice() == local::clone::MINE;
        if mine {
            self.my_voice(ui, ctx);
        }
        ui.horizontal(|ui| {
            let now = self.cfg.s("/local/speaker").to_owned();
            let auto = l.t(
                "언어에 맞게 자동",
                "Automatic for the language",
                "言語に合わせて自動",
                "按语言自动选择",
            );
            let mut picked = None;
            if !mine {
                ComboBox::from_id_salt("local-speaker")
                    .width(220.)
                    .selected_text(
                        local::speaker::SPEAKERS
                            .iter()
                            .find(|s| s.0 == now)
                            .map_or(auto, |s| s.1),
                    )
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(now.is_empty(), auto).clicked() {
                            picked = Some("");
                        }
                        for (id, name, home) in local::speaker::SPEAKERS {
                            let text = format!("{name} · {}", lang_name(home));
                            if ui.selectable_label(now == id, text).clicked() {
                                picked = Some(id);
                            }
                        }
                    });
            }
            if let Some(id) = picked.filter(|id| *id != now) {
                self.set_local("speaker", id.into(), ctx);
            }
            ui.scope(|ui| {
                ui.set_max_width(240.);
                let gpu = self.cfg.b("/local/voice_gpu");
                if segments(
                    ui,
                    "local-voice-gpu",
                    [
                        "CPU",
                        l.t("그래픽 카드", "Graphics card", "グラフィックカード", "显卡"),
                    ],
                    gpu,
                ) {
                    self.set_local("voice_gpu", (!gpu).into(), ctx);
                }
            });
            let windows = l.t(
                "Windows 음성으로 돌아가기",
                "Back to Windows voices",
                "Windows の音声に戻す",
                "改回 Windows 语音",
            );
            if ui.button(windows).clicked() {
                self.set_local("voice", "windows".into(), ctx);
            }
        });
    }
    /// The translators of this list that are online. One key serves them all.
    fn online(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        let used = local::online(self.cfg.translator()).map(|o| o.id);
        let key = self.cfg.online_key();
        card_frame()
            .inner_margin(Margin::symmetric(14, 9))
            .fill(if used.is_some() { SOFT } else { PAPER })
            .stroke(Stroke::new(1_f32, if used.is_some() { SKY } else { LINE }))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.label(bold(
                            l.t("온라인 모델", "Online models", "オンラインモデル", "在线模型"),
                            17.,
                        ));
                        ui.label(
                            RichText::new(l.t(
                                "유료 · OpenRouter 키 하나로 사용 · 인식한 글이 전송됩니다",
                                "Paid · one OpenRouter key for all · the recognized text is sent out",
                                "有料 · OpenRouter のキー 1 つで使えます · 認識した文字が送信されます",
                                "付费 · 共用一个 OpenRouter 密钥 · 识别出的文字会被发送",
                            ))
                            .size(13.)
                            .color(MUTE),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = if self.online_open.is_some() {
                            l.t("접기", "Close", "閉じる", "收起")
                        } else {
                            l.t("키 입력", "Enter key", "キーを入力", "填写密钥")
                        };
                        if ui.add(Button::new(text).min_size(vec2(88., 34.))).clicked() {
                            self.online_open = match self.online_open {
                                Some(_) => None,
                                None => Some(used.unwrap_or(local::LUNA)),
                            };
                        }
                    });
                });
                for model in &local::ONLINE {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(model.name).size(15.));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if used == Some(model.id) {
                                ui.label(
                                    RichText::new(l.t("사용 중", "In use", "使用中", "使用中"))
                                        .color(MINT),
                                );
                                return;
                            }
                            let text = l.t("사용", "Use", "使う", "使用");
                            if ui.add(Button::new(text).min_size(vec2(88., 30.))).clicked() {
                                if model.takes(&key) {
                                    self.set_local("translator", model.id.into(), ctx);
                                } else {
                                    self.online_open = Some(model.id);
                                }
                            }
                        });
                    });
                }
                let Some(model) = self.online_open.and_then(local::online) else {
                    return;
                };
                ui.separator();
                self.edit(
                    ui,
                    "/local/luna_key",
                    l.t(
                        "OpenRouter 키 (GPT-6 Luna는 OpenAI 키로도 됩니다)",
                        "OpenRouter key (GPT-6 Luna also takes an OpenAI key)",
                        "OpenRouter のキー (GPT-6 Luna は OpenAI のキーでも使えます)",
                        "OpenRouter 密钥 (GPT-6 Luna 也可使用 OpenAI 密钥)",
                    ),
                );
                let draft = self.draft.s("/local/luna_key").trim().to_owned();
                let mut cfg = self.cfg.clone();
                cfg.data["local"]["luna_key"] = draft.into();
                cfg.data["local"]["translator"] = model.id.into();
                let ready = model.takes(&cfg.online_key());
                ui.add_enabled_ui(ready, |ui| {
                    let text = match l {
                        Lang::Ko => format!("저장하고 {} 사용", model.name),
                        Lang::Ja => format!("保存して {} を使う", model.name),
                        Lang::Zh => format!("保存并使用 {}", model.name),
                        _ => format!("Save and use {}", model.name),
                    };
                    if primary(ui, &text).clicked() && self.save(cfg) {
                        self.draft.data["local"] = self.cfg.data["local"].clone();
                        self.online_open = None;
                        self.restart_local(ctx);
                    }
                });
            });
    }
    fn own_server(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        let used = self.cfg.translator() == local::CUSTOM;
        card_frame()
            .inner_margin(Margin::symmetric(14, 9))
            .fill(if used { SOFT } else { PAPER })
            .stroke(Stroke::new(1_f32, if used { SKY } else { LINE }))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        ui.label(bold(l.own_server(), 17.));
                        ui.label(
                            RichText::new(l.t(
                                "Ollama, LM Studio 등 내가 쓰는 LLM",
                                "Ollama, LM Studio or another LLM you run",
                                "Ollama、LM Studio など自分の LLM",
                                "Ollama、LM Studio 等自己运行的 LLM",
                            ))
                            .size(13.)
                            .color(MUTE),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = if self.server_open {
                            l.t("접기", "Close", "閉じる", "收起")
                        } else {
                            l.t("주소 입력", "Set address", "アドレス入力", "填写地址")
                        };
                        if ui.add(Button::new(text).min_size(vec2(88., 34.))).clicked() {
                            self.server_open = !self.server_open;
                        }
                        if used {
                            ui.label(
                                RichText::new(l.t("사용 중", "In use", "使用中", "使用中"))
                                    .color(MINT),
                            );
                        }
                    });
                });
                if !self.server_open {
                    return;
                }
                ui.add_space(4.);
                self.edit(
                    ui,
                    "/local/custom_url",
                    l.t(
                        "OpenAI 호환 주소 (예: http://localhost:11434/v1)",
                        "OpenAI-compatible address (e.g. http://localhost:11434/v1)",
                        "OpenAI 互換アドレス (例: http://localhost:11434/v1)",
                        "OpenAI 兼容地址 (例如 http://localhost:11434/v1)",
                    ),
                );
                self.edit(
                    ui,
                    "/local/custom_model",
                    l.t("모델 이름", "Model name", "モデル名", "模型名称"),
                );
                self.edit(
                    ui,
                    "/local/custom_key",
                    l.t(
                        "키 (필요할 때만)",
                        "Key (only if needed)",
                        "キー (必要な場合のみ)",
                        "密钥 (仅在需要时)",
                    ),
                );
                let filled = ["/local/custom_url", "/local/custom_model"]
                    .iter()
                    .all(|p| !self.draft.s(p).trim().is_empty());
                ui.add_enabled_ui(filled, |ui| {
                    if primary(
                        ui,
                        l.t(
                            "저장하고 사용",
                            "Save and use",
                            "保存して使う",
                            "保存并使用",
                        ),
                    )
                    .clicked()
                    {
                        let mut cfg = self.cfg.clone();
                        for key in ["custom_url", "custom_model", "custom_key"] {
                            let value = self.draft.s(&format!("/local/{key}")).trim().to_owned();
                            cfg.data["local"][key] = value.into();
                        }
                        cfg.data["local"]["translator"] = local::CUSTOM.into();
                        if self.save(cfg) {
                            self.draft.data["local"] = self.cfg.data["local"].clone();
                            self.server_open = false;
                            self.restart_local(ctx);
                        }
                    }
                });
            });
    }
    fn local_options(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        ui.collapsing(
            l.t(
                "실행 장치와 저장 폴더",
                "Processor and folder",
                "実行デバイスと保存先",
                "运行设备和保存位置",
            ),
            |ui| {
                ui.scope(|ui| {
                    ui.set_max_width(360.);
                    if segments(
                        ui,
                        "local-gpu",
                        ["CPU", l.t("그래픽 카드", "Graphics card", "グラフィックカード", "显卡")],
                        self.cfg.b("/local/gpu"),
                    ) {
                        self.set_local("gpu", (!self.cfg.b("/local/gpu")).into(), ctx);
                    }
                });
                hint(
                    ui,
                    l.t(
                        "VR 게임은 그래픽 카드를 거의 다 쓰므로 CPU가 더 빠를 때가 많습니다.",
                        "VR games keep the graphics card busy, so the CPU is often faster.",
                        "VR ゲームはグラフィックカードをほぼ使い切るため、CPU のほうが速いことが多いです。",
                        "VR 游戏会占满显卡，因此 CPU 往往更快。",
                    ),
                );
                let shown = self.cfg.models_dir();
                self.edit(
                    ui,
                    "/local/folder",
                    l.t(
                        "모델 폴더 (비우면 기본 위치)",
                        "Model folder (empty for the default)",
                        "モデルのフォルダー (空欄で既定)",
                        "模型文件夹 (留空使用默认位置)",
                    ),
                );
                ui.horizontal(|ui| {
                    let changed = self.draft.s("/local/folder") != self.cfg.s("/local/folder");
                    if ui
                        .add_enabled(
                            changed,
                            Button::new(l.t("폴더 저장", "Save folder", "保存", "保存")),
                        )
                        .clicked()
                    {
                        let folder = self.draft.s("/local/folder").trim().to_owned();
                        self.set_local("folder", folder.into(), ctx);
                    }
                    ui.label(
                        RichText::new(shown.display().to_string())
                            .size(13.)
                            .color(MUTE),
                    );
                });
            },
        );
    }
    /// The terms of a model that asks for consent.
    pub(super) fn terms_dialog(&mut self, ctx: &Context) {
        let Some(model) = self.terms else {
            return;
        };
        let l = self.lang;
        let modal = Modal::new(Id::new("model-terms")).show(ctx, |ui| {
            ui.set_max_width(430.);
            ui.heading(model.name);
            ui.label(l.t(
                "Preferred Networks가 만든 모델로, PLaMo Community License를 따릅니다. 개인 및 비상업 용도는 무료이고, 상업적으로 쓰려면 Preferred Networks에 등록해야 합니다.",
                "Made by Preferred Networks under the PLaMo Community License. Personal and non-commercial use is free; commercial use needs a registration with Preferred Networks.",
                "Preferred Networks のモデルで、PLaMo Community License が適用されます。個人・非商用は無料、商用利用には Preferred Networks への登録が必要です。",
                "由 Preferred Networks 制作，适用 PLaMo Community License。个人和非商业用途免费，商业用途需向 Preferred Networks 登记。",
            ));
            if let Some(url) = model.terms {
                ui.hyperlink_to(
                    l.t("약관 전문 ↗", "Full terms ↗", "規約全文 ↗", "完整条款 ↗"),
                    url,
                );
            }
            ui.add_space(6.);
            ui.horizontal(|ui| {
                if primary(
                    ui,
                    l.t(
                        "동의하고 내려받기",
                        "Agree and download",
                        "同意してダウンロード",
                        "同意并下载",
                    ),
                )
                .clicked()
                {
                    self.terms = None;
                    self.fetch_now(model, ctx);
                }
                if ui.button(l.t("취소", "Cancel", "キャンセル", "取消")).clicked() {
                    self.terms = None;
                }
            });
        });
        if modal.should_close() {
            self.terms = None;
        }
    }
}
/// What a direction still needs before it can start.
pub(super) fn needs(cfg: &Config, inbound: bool, l: Lang) -> Option<String> {
    let p = cfg.engine(inbound);
    if p != "local" {
        let key = cfg.key(p);
        return (key.is_empty() || key.contains("://")).then(|| l_key(l, p));
    }
    Some(match local::missing(cfg, true)? {
        Missing::Address => l.server_needed().into(),
        Missing::Key(name) => format!("{name}  —  {}", l.key_needed()),
        Missing::Model(id) => {
            let name = local::model(id).map_or(id, |m| m.name);
            match l {
                Lang::Ko => format!("내 PC 엔진에 필요한 {name}을(를) 먼저 내려받아 주세요."),
                Lang::Ja => {
                    format!("この PC のエンジンに必要な {name} を先にダウンロードしてください。")
                }
                Lang::Zh => format!("请先下载本机引擎所需的 {name}。"),
                _ => format!("Download {name} first; the engine on this PC needs it."),
            }
        }
    })
}
fn l_key(l: Lang, p: &str) -> String {
    format!("{}  —  {}", engine_name(p), l.key_needed())
}

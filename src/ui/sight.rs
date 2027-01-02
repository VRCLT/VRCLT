//! The page for text seen in the headset.
use super::*;
use crate::{
    local,
    sight::{self, Change},
};

/// What was read last, as pictures the console can draw.
#[derive(Default)]
pub(super) struct Preview {
    of: Option<Arc<sight::View>>,
    pictures: Option<[TextureHandle; 2]>,
    original: bool,
}
impl Preview {
    fn load(&mut self, ctx: &Context) {
        let latest = sight::view();
        let same = match (&self.of, &latest) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if same {
            return;
        }
        self.pictures = latest.as_ref().map(|view| {
            [("before", &view.before), ("after", &view.after)].map(|(name, p)| {
                ctx.load_texture(
                    format!("sight-{name}"),
                    ColorImage::from_rgb([p.width, p.height], &p.rgb),
                    TextureOptions::LINEAR,
                )
            })
        });
        self.of = latest;
    }
}
/// Two choices side by side. Returns whether the other one was picked.
pub(super) fn segments(ui: &mut Ui, id: &str, names: [&str; 2], second: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
    ui.painter()
        .rect(r, 8, INK, Stroke::new(1_f32, LINE), StrokeKind::Inside);
    let mut changed = false;
    for (i, name) in names.into_iter().enumerate() {
        let on = second == (i == 1);
        let half = Rect::from_min_size(
            r.min + vec2(r.width() / 2. * i as f32, 0.),
            vec2(r.width() / 2., r.height()),
        )
        .shrink(3.);
        let response = ui
            .interact(half, Id::new((id, i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if on || response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(half, 6, if on { SOFT } else { NAV });
        }
        let color = if on { TEXT } else { MUTE };
        let galley = ui.painter().layout_no_wrap(
            name.to_owned(),
            FontId::proportional(if name.chars().count() > 14 { 13. } else { 15. }),
            color,
        );
        ui.painter()
            .galley(half.center() - galley.size() / 2., galley, color);
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
        changed |= response.clicked() && !on;
    }
    changed
}
/// The large switch of a page or a direction.
pub(super) fn switch(ui: &mut Ui, on: bool, tint: Color32, name: &str) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(44., 25.), Sense::click());
    ui.painter()
        .rect_filled(r, 13, if on { tint } else { LINE });
    let x = if on {
        r.right() - 12.5
    } else {
        r.left() + 12.5
    };
    ui.painter()
        .circle_filled(pos2(x, r.center().y), 8.5, if on { INK } else { MUTE });
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            14,
            Stroke::new(1_f32, SKY),
            StrokeKind::Outside,
        );
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(name)
        .clicked()
}

impl Studio {
    /// Saves an option of reading, wherever it was changed.
    pub(super) fn change_sight(&mut self, change: &Change, ctx: &Context) {
        let mut cfg = self.cfg.clone();
        change.apply(&mut cfg);
        if !self.save_session_settings(cfg) {
            return;
        }
        for part in ["sight", "local"] {
            self.draft.data[part] = self.cfg.data[part].clone();
        }
        self.start_vr(ctx);
        if matches!(change, Change::Translator(_)) {
            self.restart_local(ctx);
        }
    }
    /// Reads the view now. Asking for it also turns reading on.
    pub(super) fn read_text(&mut self, ctx: &Context) {
        if !self.cfg.b("/sight/enabled") {
            self.change_sight(&Change::Enabled, ctx);
        }
        sight::request();
        self.update_vr();
    }
    pub(super) fn sight_page(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        let on = self.cfg.b("/sight/enabled");
        let needed = sight::needed(&self.cfg);
        let ready = sight::missing(&self.cfg).is_none();
        ui.horizontal(|ui| {
            ui.label(bold(l.seen_text(), 25.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, on, SAND, l.seen_text()) {
                    self.change_sight(&Change::Enabled, ctx);
                }
                ui.add_space(6.);
                ui.add_enabled_ui(ready && sight::headset(), |ui| {
                    if primary(ui, l.read_now()).clicked() {
                        self.read_text(ctx);
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            hint(ui, &sight::describe(&self.cfg, l));
            let keys = self.cfg.s("/hotkeys/read_text");
            if on && self.cfg.b("/hotkeys/enabled") && !keys.is_empty() {
                ui.label(RichText::new(keys).size(13.).color(SKY));
            }
        });
        ui.add_space(6.);
        if !needed.is_empty() {
            self.missing_models(ui, &needed, ctx);
            ui.add_space(6.);
        } else if !ready {
            card(ui, |ui| {
                hint(ui, l.server_needed());
                if ui.link(l.engines()).clicked() {
                    self.open_engines();
                }
            });
            ui.add_space(6.);
        }
        self.preview(ui, ctx);
        ui.add_space(8.);
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                hint(ui, l.t("읽는 때", "When to read", "読むとき", "读取时机"));
                if segments(
                    ui,
                    "sight-mode",
                    [
                        l.t("누를 때", "When asked", "押したとき", "按下时"),
                        l.t("계속", "Always", "常に", "持续"),
                    ],
                    self.cfg.s("/sight/mode") == "always",
                ) {
                    self.change_sight(&Change::Mode, ctx);
                }
                ui.add_space(4.);
                hint(
                    ui,
                    l.t("번역할 언어", "Translate into", "翻訳先", "目标语言"),
                );
                self.sight_language(ui, ctx);
            });
            card(&mut cols[1], |ui| {
                hint(ui, l.t("표시 방식", "Shown", "表示方法", "显示方式"));
                if segments(
                    ui,
                    "sight-placement",
                    [
                        l.t(
                            "글자 위에 덮기",
                            "Over the text",
                            "文字に重ねる",
                            "覆盖原文",
                        ),
                        l.t(
                            "아래에 붙이기",
                            "Below the text",
                            "下に付ける",
                            "显示在下方",
                        ),
                    ],
                    self.cfg.s("/sight/placement") == "below",
                ) {
                    self.change_sight(&Change::Placement, ctx);
                }
                ui.add_space(4.);
                hint(
                    ui,
                    l.t("번역 모델", "Translation model", "翻訳モデル", "翻译模型"),
                );
                self.sight_translator(ui, ctx);
            });
        });
        let recent = sight::recent();
        if !recent.is_empty() {
            ui.add_space(8.);
            ui.columns(2, |cols| {
                for (i, (source, translation)) in recent.iter().enumerate() {
                    let one_line = |s: &str| s.replace('\n', " ");
                    cols[i % 2].horizontal_wrapped(|ui| {
                        ui.label(RichText::new(one_line(source)).color(MUTE));
                        ui.label(RichText::new("→").color(MUTE));
                        ui.label(bold(&one_line(translation), 15.));
                    });
                }
            });
        }
        if on {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }
    fn sight_language(&mut self, ui: &mut Ui, ctx: &Context) {
        let mut code = self.cfg.s("/sight/target_language").to_owned();
        let translator = self.cfg.translator();
        ComboBox::from_id_salt("sight-language")
            .width(ui.available_width())
            .selected_text(named(lang_name(&code)))
            .show_ui(ui, |ui| {
                let first = ["ko", "en", "ja", "zh-Hans", "zh-Hant"];
                let rest = LANGUAGES
                    .iter()
                    .map(|l| l.0)
                    .filter(|code| !first.contains(code));
                for option in first.into_iter().chain(rest) {
                    if local::supports_target(translator, option) {
                        ui.selectable_value(&mut code, option.into(), named(lang_name(option)));
                    }
                }
            });
        if code != self.cfg.s("/sight/target_language") {
            self.change_sight(&Change::Target(code), ctx);
        }
    }
    fn sight_translator(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        let folder = self.cfg.models_dir();
        let now = self.cfg.translator().to_owned();
        let mut picked = None;
        let mut more = false;
        ComboBox::from_id_salt("sight-translator")
            .width(ui.available_width())
            .truncate()
            .selected_text(format!(
                "{} · {}",
                engine_label("local", l),
                sight::translator_name(&self.cfg, l)
            ))
            .show_ui(ui, |ui| {
                for m in local::translators().filter(|m| m.installed(&folder)) {
                    if ui.selectable_label(now == m.id, m.name).clicked() {
                        picked = Some(m.id);
                    }
                }
                if !self.cfg.s("/local/custom_url").is_empty()
                    && ui
                        .selectable_label(now == local::CUSTOM, l.own_server())
                        .clicked()
                {
                    picked = Some(local::CUSTOM);
                }
                if (now == local::LUNA || !self.cfg.s("/local/luna_key").is_empty())
                    && ui
                        .selectable_label(now == local::LUNA, local::LUNA_NAME)
                        .clicked()
                {
                    picked = Some(local::LUNA);
                }
                ui.separator();
                more = ui
                    .selectable_label(
                        false,
                        l.t("모델 더 보기", "More models", "ほかのモデル", "更多模型"),
                    )
                    .clicked();
            });
        if let Some(id) = picked.filter(|id| *id != now) {
            self.change_sight(&Change::Translator(id), ctx);
        }
        if more {
            self.open_engines();
        }
    }
    fn preview(&mut self, ui: &mut Ui, ctx: &Context) {
        let l = self.lang;
        self.preview.load(ctx);
        let width = ui.available_width();
        let Some(pictures) = &self.preview.pictures else {
            let (r, _) = ui.allocate_exact_size(vec2(width, 150.), Sense::hover());
            ui.painter()
                .rect(r, 10, INK, Stroke::new(1_f32, LINE), StrokeKind::Inside);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                l.t(
                    "헤드셋에서 읽은 화면이 여기에 나타납니다",
                    "The view that was read appears here",
                    "読み取った画面がここに表示されます",
                    "读取的画面会显示在这里",
                ),
                FontId::proportional(15.),
                MUTE,
            );
            return;
        };
        let size = pictures[0].size_vec2();
        let scale = (width / size.x).min(400. / size.y);
        let (r, _) = ui.allocate_exact_size(vec2(width, size.y * scale), Sense::hover());
        ui.painter().rect_filled(r, 10, INK);
        let shown = Rect::from_center_size(r.center(), size * scale);
        Image::new(&pictures[usize::from(!self.preview.original)])
            .corner_radius(8)
            .paint_at(ui, shown);
        let choice = Rect::from_min_size(r.max - vec2(172., 50.), vec2(160., 38.));
        ui.scope_builder(UiBuilder::new().max_rect(choice), |ui| {
            if segments(
                ui,
                "sight-view",
                [
                    l.t("원문", "Original", "原文", "原文"),
                    l.t("번역", "Translated", "翻訳", "译文"),
                ],
                !self.preview.original,
            ) {
                self.preview.original = !self.preview.original;
            }
        });
    }
}

use ab_glyph::{Font as _, FontRef};
use eframe::egui::{self, *};
use std::sync::{
    LazyLock, OnceLock,
    atomic::{AtomicU8, Ordering},
};
pub const INK: Color32 = Color32::from_rgb(19, 23, 32);
pub const NAV: Color32 = Color32::from_rgb(46, 55, 73);
pub const MUTE: Color32 = Color32::from_rgb(164, 177, 193);
pub const CANVAS: Color32 = Color32::from_rgb(24, 29, 40);
pub const PAPER: Color32 = Color32::from_rgb(34, 41, 55);
pub const TEXT: Color32 = Color32::from_rgb(237, 242, 247);
pub const LINE: Color32 = Color32::from_rgb(62, 73, 92);
pub const SKY: Color32 = Color32::from_rgb(152, 204, 248);
pub const MINT: Color32 = Color32::from_rgb(140, 209, 196);
pub const SOFT: Color32 = Color32::from_rgb(44, 66, 87);
pub const ALERT: Color32 = Color32::from_rgb(255, 181, 141);
pub static CJK: &[u8] = include_bytes!("../assets/fonts/NotoSansCJKkr-Regular.otf");
pub static PRETENDARD: &[u8] = include_bytes!("../assets/fonts/PretendardJP-Regular.otf");
pub static PRETENDARD_BOLD: &[u8] = include_bytes!("../assets/fonts/PretendardJP-Bold.otf");

// Fonts are chosen for a whole text, never character by character. Pretendard JP
// holds the 7,000 Han characters Japanese uses, so Chinese drawn through it took
// about a third of its characters from the fallback font: two typefaces inside
// one word, and regular weight inside bold headings.
const HEADING: &str = "Heading";
const PLAIN: [&str; 2] = ["Pretendard", "PretendardHeading"];
const CHINESE: [&str; 2] = ["Chinese", "ChineseHeading"];

/// The Chinese the current settings can show.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Scripts {
    /// The interface is Chinese: every label uses the Chinese fonts.
    pub chinese_ui: bool,
    /// Chinese is the interface or a translation language. Text made only of Han
    /// characters is then Chinese, and the system's Chinese font is worth loading.
    pub chinese: bool,
}
impl Scripts {
    pub fn of(cfg: &crate::config::Config, lang: crate::labels::Lang) -> Self {
        let chinese_ui = lang == crate::labels::Lang::Zh;
        let target = |path| {
            let code = cfg.s(path);
            code.starts_with("zh") || code == "yue"
        };
        Self {
            chinese_ui,
            chinese: chinese_ui
                || target("/outbound/target_language")
                || target("/inbound/target_language"),
        }
    }
}
static ACTIVE: AtomicU8 = AtomicU8::new(0);
pub fn scripts() -> Scripts {
    let bits = ACTIVE.load(Ordering::Relaxed);
    Scripts {
        chinese_ui: bits & 1 != 0,
        chinese: bits & 2 != 0,
    }
}
/// The console sets the scripts from the saved settings. The caption windows and
/// the headset panels draw on other threads and follow on their next frame.
/// Called every frame: does nothing until the settings change what is shown.
pub fn apply_scripts(ctx: &Context, wanted: Scripts) {
    if wanted != scripts() {
        ACTIVE.store(
            u8::from(wanted.chinese_ui) | u8::from(wanted.chinese) << 1,
            Ordering::Relaxed,
        );
        ctx.set_fonts(fonts(wanted));
    }
}

/// The fonts that suit a text as a whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    /// Whatever the interface language uses.
    Interface,
    /// Pretendard JP: text with kana or Hangul in it.
    Plain,
    Chinese,
}
pub fn face(text: &str, scripts: Scripts) -> Face {
    static PRETENDARD_GLYPHS: LazyLock<FontRef<'static>> =
        LazyLock::new(|| FontRef::try_from_slice(PRETENDARD).unwrap());
    let (mut han, mut uncovered) = (false, false);
    for ch in text.chars() {
        match ch as u32 {
            // Kana or Hangul: Japanese or Korean, whatever Han characters come with it.
            0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => return Face::Plain,
            0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7A3 => return Face::Plain,
            0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F => {
                han = true;
                uncovered |= PRETENDARD_GLYPHS.glyph_id(ch).0 == 0;
            }
            _ => {}
        }
    }
    if han && (scripts.chinese || uncovered) {
        Face::Chinese
    } else {
        Face::Interface
    }
}
/// The font family for a caption or a name, which may not be in the interface language.
pub fn family(text: &str, scripts: Scripts, bold: bool) -> FontFamily {
    match face(text, scripts) {
        Face::Chinese => FontFamily::Name(CHINESE[usize::from(bold)].into()),
        // Only a Chinese interface draws its own labels with other fonts than these.
        Face::Plain if scripts.chinese_ui => FontFamily::Name(PLAIN[usize::from(bold)].into()),
        _ if bold => FontFamily::Name(HEADING.into()),
        _ => FontFamily::Proportional,
    }
}
/// A device, language or voice name, drawn with one font throughout.
pub fn named(text: &str) -> RichText {
    RichText::new(text).family(family(text, scripts(), false))
}

/// Microsoft YaHei, which every Windows 10 and 11 has. Read on the first Chinese
/// text and kept for the life of the process.
pub struct ChineseFaces {
    pub regular: FontRef<'static>,
    pub bold: FontRef<'static>,
    data: [(&'static [u8], u32); 2],
}
pub fn chinese_faces() -> Option<&'static ChineseFaces> {
    static FACES: OnceLock<Option<ChineseFaces>> = OnceLock::new();
    FACES
        .get_or_init(|| {
            let dir = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
            let load = |file: &str| {
                let bytes: &'static [u8] =
                    Box::leak(std::fs::read(dir.join(file)).ok()?.into_boxed_slice());
                // The second face of each collection is the interface cut: the same
                // glyphs with a line height closer to Pretendard's.
                [1, 0].into_iter().find_map(|index| {
                    let font = FontRef::try_from_slice_and_index(bytes, index).ok()?;
                    (font.glyph_id('译').0 != 0).then_some((font, (bytes, index)))
                })
            };
            let (regular, regular_data) = load("msyh.ttc")?;
            let (bold, bold_data) = load("msyhbd.ttc")?;
            Some(ChineseFaces {
                regular,
                bold,
                data: [regular_data, bold_data],
            })
        })
        .as_ref()
}

/// Windows fonts for the scripts the bundled fonts leave out, such as Thai, Arabic,
/// Hebrew, the Indic scripts, Burmese and Amharic. A caption in one of them drew as
/// empty boxes. Read once and kept; a file this Windows lacks is skipped.
pub fn world_faces() -> &'static [(FontRef<'static>, &'static [u8])] {
    static FACES: OnceLock<Vec<(FontRef<'static>, &'static [u8])>> = OnceLock::new();
    FACES.get_or_init(|| {
        let Some(windows) = std::env::var_os("WINDIR") else {
            return Vec::new();
        };
        let dir = std::path::PathBuf::from(windows).join("Fonts");
        WORLD_FONTS
            .iter()
            .filter_map(|file| {
                let bytes: &'static [u8] =
                    Box::leak(std::fs::read(dir.join(file)).ok()?.into_boxed_slice());
                Some((FontRef::try_from_slice(bytes).ok()?, bytes))
            })
            .collect()
    })
}
/// Segoe UI (Greek, Cyrillic, Arabic, Hebrew, Armenian, Georgian, Vietnamese),
/// Leelawadee UI (Thai, Lao, Khmer), Nirmala UI (Indic scripts and Sinhala),
/// Myanmar Text and Ebrima (Ethiopic).
const WORLD_FONTS: [&str; 5] = [
    "segoeui.ttf",
    "LeelawUI.ttf",
    "Nirmala.ttc",
    "mmrtext.ttf",
    "ebrima.ttf",
];

pub fn fonts(scripts: Scripts) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let builtin = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes) in [
        ("Pretendard", PRETENDARD),
        ("Bold", PRETENDARD_BOLD),
        ("CJK", CJK),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
    }
    let system = scripts.chinese.then(chinese_faces).flatten();
    if let Some(faces) = system {
        for (name, (bytes, index)) in ["Chinese", "ChineseBold"].into_iter().zip(faces.data) {
            let mut data = FontData::from_static(bytes);
            data.index = index;
            fonts.font_data.insert(name.into(), data.into());
        }
    }
    let mut world = Vec::new();
    for (i, (_, bytes)) in world_faces().iter().enumerate() {
        world.push(format!("World{i}"));
        let data = FontData::from_static(bytes);
        fonts.font_data.insert(world[i].clone(), data.into());
    }
    // Each stack ends with the built-in symbol fonts, the full CJK font and the
    // system fonts for every other script.
    let stack = |first: &[&str]| {
        let mut names: Vec<String> = Vec::new();
        for name in first
            .iter()
            .map(|name| name.to_string())
            .chain(builtin.iter().cloned())
            .chain(["CJK".to_owned()])
            .chain(world.iter().cloned())
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    };
    let plain = [stack(&["Pretendard"]), stack(&["Bold", "Pretendard"])];
    // Without the system font the bundled one draws everything, in one weight.
    let chinese = if system.is_some() {
        [
            stack(&["Chinese", "Pretendard"]),
            stack(&["ChineseBold", "Chinese", "Bold", "Pretendard"]),
        ]
    } else {
        [
            stack(&["CJK", "Pretendard"]),
            stack(&["CJK", "Bold", "Pretendard"]),
        ]
    };
    let interface = if scripts.chinese_ui { &chinese } else { &plain };
    for (family, names) in [
        (FontFamily::Proportional, &interface[0]),
        (FontFamily::Name(HEADING.into()), &interface[1]),
        (FontFamily::Name(PLAIN[0].into()), &plain[0]),
        (FontFamily::Name(PLAIN[1].into()), &plain[1]),
        (FontFamily::Name(CHINESE[0].into()), &chinese[0]),
        (FontFamily::Name(CHINESE[1].into()), &chinese[1]),
    ] {
        fonts.families.insert(family, names.clone());
    }
    fonts
}
pub fn setup(ctx: &Context) {
    ctx.set_fonts(fonts(scripts()));
    ctx.set_theme(Theme::Dark);
    let mut v = Visuals::dark();
    v.panel_fill = CANVAS;
    v.window_fill = PAPER;
    v.extreme_bg_color = INK;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = SKY;
    v.widgets.inactive.bg_fill = PAPER;
    v.widgets.inactive.weak_bg_fill = PAPER;
    v.widgets.inactive.bg_stroke = Stroke::new(1_f32, LINE);
    v.widgets.hovered.bg_fill = SOFT;
    v.widgets.hovered.weak_bg_fill = SOFT;
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, SKY);
    v.selection.bg_fill = SOFT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, TEXT);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 30.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(16.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.));
        s.visuals.window_corner_radius = 8.into();
    });
}
pub fn bold(s: &str, size: f32) -> RichText {
    RichText::new(s).font(FontId::new(size, FontFamily::Name("Heading".into())))
}
pub fn hint(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(15.).color(MUTE));
}
pub fn card_frame() -> Frame {
    Frame::new()
        .fill(PAPER)
        .stroke(Stroke::new(1_f32, LINE))
        .inner_margin(18)
        .corner_radius(10)
}
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    card_frame().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui);
    });
}
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        Button::new(bold(text, 16.).color(INK))
            .fill(SKY)
            .stroke(Stroke::NONE)
            .min_size(vec2(130., 38.))
            .corner_radius(7),
    )
}
pub fn mark(p: &Painter, pos: Pos2, size: f32) {
    for (x, y, c, right) in [
        (0., 0., Color32::from_rgb(245, 243, 237), false),
        (0.41, 0.38, SKY, true),
    ] {
        let o = pos + vec2(x * size, y * size);
        let r = Rect::from_min_size(o, vec2(size * 0.60, size * 0.44));
        if right {
            p.rect_filled(r.expand(1.8), 4, INK);
        }
        p.rect_filled(r, 4, c);
        let a = if right { r.right() - 3. } else { r.left() + 3. };
        let sign = if right { -1. } else { 1. };
        p.add(Shape::convex_polygon(
            vec![
                pos2(a, r.bottom() - 2.),
                pos2(a, r.bottom() + size * 0.12),
                pos2(a + sign * size * 0.16, r.bottom() - 1.),
            ],
            c,
            Stroke::NONE,
        ));
    }
}
pub fn choice(ui: &mut Ui, id: &str, title: &str, description: &str, selected: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 66.), Sense::click());
    let p = ui.painter();
    p.rect(
        r,
        8,
        if selected { SOFT } else { PAPER },
        Stroke::new(
            if selected { 1.7_f32 } else { 1_f32 },
            if selected { SKY } else { LINE },
        ),
        StrokeKind::Inside,
    );
    let center = pos2(r.left() + 23., r.center().y);
    p.circle_stroke(
        center,
        7.,
        Stroke::new(1.7_f32, if selected { SKY } else { MUTE }),
    );
    if selected {
        p.circle_filled(center, 3.6, SKY);
    }
    p.text(
        pos2(r.left() + 44., r.top() + 21.),
        Align2::LEFT_CENTER,
        title,
        FontId::new(18., FontFamily::Name("Heading".into())),
        TEXT,
    );
    p.text(
        pos2(r.left() + 44., r.top() + 45.),
        Align2::LEFT_CENTER,
        description,
        FontId::proportional(14.),
        MUTE,
    );
    resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, selected, id));
    if resp.has_focus() {
        p.rect_stroke(r.shrink(3.), 6, Stroke::new(1_f32, SKY), StrokeKind::Inside);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
pub fn engines(
    ui: &mut Ui,
    selected: &str,
    gemini: &str,
    l: crate::labels::Lang,
) -> Option<&'static str> {
    let mut picked = None;
    ui.columns(4, |cols| {
        for (col, (id, name, model, tag)) in cols.iter_mut().zip([
            (
                "soniox",
                "Soniox",
                "Speech-to-Text + TTS",
                l.t("가장 추천", "Top pick", "一番おすすめ", "首选推荐"),
            ),
            (
                "gemini",
                "Gemini",
                gemini,
                l.t("무료 추천", "Free tier", "無料枠", "免费推荐"),
            ),
            ("qwen", "Qwen", "LiveTranslate", ""),
            ("openai", "GPT", "OpenAI Realtime", ""),
        ]) {
            let active = selected == id;
            let (r, response) =
                col.allocate_exact_size(vec2(col.available_width(), 76.), Sense::click());
            let p = col.painter();
            let border = if active || response.has_focus() {
                SKY
            } else if response.hovered() {
                MUTE
            } else {
                LINE
            };
            p.rect(
                r,
                7,
                if active { SOFT } else { PAPER },
                Stroke::new(if active { 1.6_f32 } else { 1_f32 }, border),
                StrokeKind::Inside,
            );
            let x = r.left() + 14.;
            let y = r.top() + 13.;
            p.text(
                pos2(x, y),
                Align2::LEFT_TOP,
                name,
                FontId::new(24., FontFamily::Name("Heading".into())),
                TEXT,
            );
            if !tag.is_empty() {
                p.text(
                    pos2(r.right() - 11., y + 2.),
                    Align2::RIGHT_TOP,
                    tag,
                    FontId::proportional(12.),
                    if id == "soniox" { MINT } else { SKY },
                );
            }
            p.text(
                pos2(x, r.bottom() - 12.),
                Align2::LEFT_BOTTOM,
                model,
                FontId::proportional(14.),
                MUTE,
            );
            response
                .widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, active, name));
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                picked = Some(id);
            }
        }
    });
    picked
}
pub fn meter(ui: &mut Ui, level: u32, inbound: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    let p = ui.painter();
    let width = r.width() - 59.;
    let db = 20. * ((level.max(1) as f32) / 32768.).log10();
    let lit = (((db + 60.) / 60.).clamp(0., 1.) * 38.).ceil() as usize;
    for i in 0..38 {
        let w = width / 38.;
        let x = r.left() + w * i as f32;
        p.rect_filled(
            Rect::from_min_size(pos2(x, r.top() + 2.), vec2((w - 2.).max(1.), 9.)),
            1,
            if i >= lit {
                LINE
            } else if i > 34 {
                ALERT
            } else if inbound {
                MINT
            } else {
                SKY
            },
        );
    }
    for (part, s) in [(0., "−60"), (0.4, "−36"), (0.8, "−12"), (1., "0")] {
        p.text(
            pos2(r.left() + part * (width - 10.), r.top() + 15.),
            Align2::LEFT_TOP,
            s,
            FontId::monospace(10.),
            MUTE,
        );
    }
    let value = if level == 0 {
        "−∞ dB".to_owned()
    } else {
        format!("{db:.0} dB")
    };
    p.text(
        pos2(r.right(), r.top()),
        Align2::RIGHT_TOP,
        value,
        FontId::monospace(12.),
        if inbound { MINT } else { SKY },
    );
}
pub fn device(
    ui: &mut Ui,
    id: &str,
    label: &str,
    value: &mut String,
    names: &[String],
    empty: &str,
) {
    ui.label(bold(label, 15.));
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width().min(540.))
        .selected_text(if value.is_empty() {
            RichText::new(empty)
        } else {
            named(value)
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(value, String::new(), empty);
            for n in names {
                ui.selectable_value(value, n.clone(), named(n));
            }
        });
}
pub fn resize(ctx: &Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let r = ctx.screen_rect();
    let n = p.y - r.top() < 5.;
    let s = r.bottom() - p.y < 7.;
    let w = p.x - r.left() < 5.;
    let e = r.right() - p.x < 5.;
    use ResizeDirection::*;
    let (dir, icon) = match (n, s, w, e) {
        (true, _, true, _) | (_, true, _, true) => (
            if n { NorthWest } else { SouthEast },
            CursorIcon::ResizeNwSe,
        ),
        (true, _, _, true) | (_, true, true, _) => (
            if n { NorthEast } else { SouthWest },
            CursorIcon::ResizeNeSw,
        ),
        (_, _, true, _) | (_, _, _, true) => {
            (if w { West } else { East }, CursorIcon::ResizeHorizontal)
        }
        (true, _, _, _) | (_, true, _, _) => {
            (if n { North } else { South }, CursorIcon::ResizeVertical)
        }
        _ => return,
    };
    ctx.set_cursor_icon(icon);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Config, labels::Lang};

    const CHINESE_UI: Scripts = Scripts {
        chinese_ui: true,
        chinese: true,
    };
    const CHINESE_TEXT: Scripts = Scripts {
        chinese_ui: false,
        chinese: true,
    };
    fn is_han(ch: &char) -> bool {
        matches!(*ch as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF)
    }

    #[test]
    fn scripts_outside_the_bundled_fonts_use_windows_fonts() {
        let bundled = [PRETENDARD, CJK].map(|bytes| FontRef::try_from_slice(bytes).unwrap());
        let world = world_faces();
        let installed = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
        for (file, sample) in [
            ("segoeui.ttf", "مرحبا שלום Привет Γειά Việt բարև გამარჯობა"),
            ("LeelawUI.ttf", "สวัสดีครับ ສະບາຍດີ សួស្តី"),
            (
                "Nirmala.ttc",
                "नमस्ते বাংলা தமிழ் తెలుగు ಕನ್ನಡ മലയാളം ગુજરાતી ਪੰਜਾਬੀ සිංහල",
            ),
            ("mmrtext.ttf", "မင်္ဂလာပါ"),
            ("ebrima.ttf", "ሰላም"),
        ] {
            // Server editions of Windows ship fewer fonts; a missing file is skipped there.
            if !installed.join(file).exists() {
                continue;
            }
            for ch in sample.chars().filter(|ch| !ch.is_whitespace()) {
                let faces = bundled.iter().chain(world.iter().map(|face| &face.0));
                assert!(
                    faces.into_iter().any(|font| font.glyph_id(ch).0 != 0),
                    "{ch} ({file})"
                );
            }
        }
        // The system fonts close every stack, so the bundled fonts keep drawing all they can.
        let stack = &fonts(Scripts::default()).families[&FontFamily::Proportional];
        let cjk = stack.iter().position(|name| name == "CJK").unwrap();
        assert_eq!(stack.len() - cjk - 1, world.len());
    }

    #[test]
    fn settings_decide_which_chinese_is_shown() {
        let mut cfg = Config::default();
        cfg.data["outbound"]["target_language"] = "ja".into();
        cfg.data["inbound"]["target_language"] = "ko".into();
        assert_eq!(Scripts::of(&cfg, Lang::Ko), Scripts::default());
        assert_eq!(Scripts::of(&cfg, Lang::Zh), CHINESE_UI);
        for code in ["zh-Hans", "zh-Hant", "yue"] {
            cfg.data["inbound"]["target_language"] = code.into();
            assert_eq!(Scripts::of(&cfg, Lang::Ja), CHINESE_TEXT, "{code}");
        }
    }

    #[test]
    fn a_text_chooses_its_fonts_as_a_whole() {
        let none = Scripts::default();
        // Pretendard JP lacks 译 and 你: one missing character moves the whole text.
        assert_eq!(face("翻译控制台", none), Face::Chinese);
        assert_eq!(face("你好", none), Face::Chinese);
        assert_eq!(face("简体中文", none), Face::Chinese);
        // Han characters Japanese shares are only Chinese when Chinese is in use.
        assert_eq!(face("日本語", none), Face::Interface);
        assert_eq!(face("好的", none), Face::Interface);
        assert_eq!(face("好的", CHINESE_TEXT), Face::Chinese);
        // Kana and Hangul settle it, whatever else the text holds.
        assert_eq!(face("設定を保存する", CHINESE_UI), Face::Plain);
        assert_eq!(face("나 (화자 1) 你好", CHINESE_UI), Face::Plain);
        assert_eq!(face("VB-CABLE 200%", CHINESE_UI), Face::Interface);

        let name = |family| match family {
            FontFamily::Name(name) => name.to_string(),
            other => format!("{other:?}"),
        };
        assert_eq!(name(family("你好", none, true)), "ChineseHeading");
        assert_eq!(name(family("你好", none, false)), "Chinese");
        // Nothing changes for Korean or Japanese text outside a Chinese interface.
        assert_eq!(name(family("안녕하세요", CHINESE_TEXT, true)), "Heading");
        assert_eq!(family("こんにちは", none, false), FontFamily::Proportional);
        assert_eq!(
            name(family("こんにちは", CHINESE_UI, true)),
            "PretendardHeading"
        );
        assert_eq!(family("Hello", CHINESE_UI, false), FontFamily::Proportional);
    }

    #[test]
    fn chinese_comes_from_one_font_in_each_weight() {
        let text = include_str!("voices/zh.txt");
        let labels = "翻译控制台设置检查清单翻译我的语音对方字幕通话应用点击穿透字幕监听我的译音";
        for scripts in [Scripts::default(), CHINESE_TEXT, CHINESE_UI] {
            let fonts = fonts(scripts);
            let mut families = vec![
                FontFamily::Name("Chinese".into()),
                FontFamily::Name("ChineseHeading".into()),
            ];
            if scripts.chinese_ui {
                families.extend([FontFamily::Proportional, FontFamily::Name("Heading".into())]);
            }
            for family in families {
                let first = &fonts.font_data[&fonts.families[&family][0]];
                let font = FontRef::try_from_slice_and_index(&first.font, first.index).unwrap();
                let missing: String = text
                    .chars()
                    .chain(labels.chars())
                    .filter(is_han)
                    .filter(|ch| font.glyph_id(*ch).0 == 0)
                    .collect();
                assert!(missing.is_empty(), "{scripts:?} {family:?} lacks {missing}");
            }
        }
        // With the system font, bold Chinese is bold: the reported headings mixed weights.
        if chinese_faces().is_some() {
            let fonts = fonts(CHINESE_UI);
            assert_eq!(fonts.families[&FontFamily::Proportional][0], "Chinese");
            assert_eq!(
                fonts.families[&FontFamily::Name("Heading".into())][..2],
                ["ChineseBold", "Chinese"]
            );
        }
    }

    #[test]
    fn other_interfaces_keep_pretendard_first() {
        for scripts in [Scripts::default(), CHINESE_TEXT] {
            let fonts = fonts(scripts);
            let plain = &fonts.families[&FontFamily::Proportional];
            let bold = &fonts.families[&FontFamily::Name("Heading".into())];
            // Only the system fonts for other scripts come after the full CJK font.
            let last_bundled = |names: &[String]| {
                let bundled = names.iter().rev().find(|n| !n.starts_with("World"));
                bundled.unwrap().clone()
            };
            assert_eq!(
                (plain[0].as_str(), last_bundled(plain).as_str()),
                ("Pretendard", "CJK")
            );
            assert_eq!(bold[..2], ["Bold", "Pretendard"]);
            assert_eq!(last_bundled(bold), "CJK");
            assert_eq!(
                plain,
                &fonts.families[&FontFamily::Name("Pretendard".into())]
            );
            // No font is listed twice, and every listed font exists.
            for names in fonts.families.values() {
                for (i, name) in names.iter().enumerate() {
                    assert!(!names[..i].contains(name), "{name} twice");
                    assert!(fonts.font_data.contains_key(name), "{name} missing");
                }
            }
        }
        // The system font is only read when Chinese is shown.
        assert!(!fonts(Scripts::default()).font_data.contains_key("Chinese"));
    }
}

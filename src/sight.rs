//! Text seen in the headset: which of it to translate, and drawing the translation
//! so that it looks like it belongs there.
pub mod ocr;

use crate::{captions::TextRenderer, config::Config, labels::Lang, local};
use eframe::egui::Color32;
use ocr::{Line, Picture, Quad};
use parking_lot::Mutex;
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// What the screens say about reading.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    Idle,
    /// The SteamVR dashboard covers the view.
    Covered,
    Reading,
    /// Finished, with this many translations shown.
    Shown(usize),
    Failed(String),
}
/// The picture that was read last, without and with its translations.
pub struct View {
    pub before: Picture,
    pub after: Picture,
}
#[derive(Default)]
struct Shared {
    status: Status,
    view: Option<Arc<View>>,
    /// Source and translation, newest first.
    recent: VecDeque<(String, String)>,
}
static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static REQUESTED: AtomicBool = AtomicBool::new(false);
static CLEARED: AtomicBool = AtomicBool::new(false);
static HEADSET: AtomicBool = AtomicBool::new(false);

/// Whether there is a headset to read from.
pub fn set_headset(ready: bool) {
    HEADSET.store(ready, Ordering::Release);
}
pub fn headset() -> bool {
    HEADSET.load(Ordering::Acquire)
}
pub fn view() -> Option<Arc<View>> {
    SHARED.lock().as_ref()?.view.clone()
}
pub fn set_view(view: Option<View>) {
    SHARED.lock().get_or_insert_default().view = view.map(Arc::new);
}

/// Asks the headset thread to read what is in view.
pub fn request() {
    REQUESTED.store(true, Ordering::Release);
}
pub fn take_request() -> bool {
    REQUESTED.swap(false, Ordering::AcqRel)
}
/// Takes the translations down.
pub fn clear() {
    CLEARED.store(true, Ordering::Release);
}
pub fn take_clear() -> bool {
    CLEARED.swap(false, Ordering::AcqRel)
}
pub fn status() -> Status {
    SHARED
        .lock()
        .as_ref()
        .map_or(Status::Idle, |s| s.status.clone())
}
/// Returns whether that changed anything.
pub fn set_status(status: Status) -> bool {
    let mut shared = SHARED.lock();
    let shared = shared.get_or_insert_default();
    let changed = shared.status != status;
    shared.status = status;
    changed
}
pub fn recent() -> Vec<(String, String)> {
    SHARED
        .lock()
        .as_ref()
        .map_or_else(Vec::new, |s| s.recent.iter().cloned().collect())
}
pub fn remember(source: &str, translation: &str) {
    let mut shared = SHARED.lock();
    let recent = &mut shared.get_or_insert_default().recent;
    recent.retain(|r| r.0 != source);
    recent.push_front((source.into(), translation.into()));
    recent.truncate(12);
}
/// What is missing before seen text can be translated.
pub fn missing(cfg: &Config) -> Option<local::Missing> {
    let reading = local::model("pp-ocr").expect("listed");
    if reading.installed(&cfg.models_dir()) {
        local::missing(cfg, false)
    } else {
        Some(local::Missing::Model(reading.id))
    }
}

/// The state of reading, in the words of the screens.
pub fn describe(cfg: &Config, l: Lang) -> String {
    if missing(cfg).is_some() {
        return l
            .t(
                "PC에서 모델을 먼저 준비해 주세요",
                "Get the models ready on the PC first",
                "先に PC でモデルを準備してください",
                "请先在电脑上准备模型",
            )
            .into();
    }
    if !cfg.b("/sight/enabled") {
        return l
            .t("꺼져 있습니다", "Turned off", "オフです", "已关闭")
            .into();
    }
    if !headset() {
        return l
            .t(
                "SteamVR과 헤드셋이 켜지면 읽을 수 있습니다",
                "Ready once SteamVR and the headset are on",
                "SteamVR とヘッドセットを起動すると読み取れます",
                "启动 SteamVR 和头显后即可读取",
            )
            .into();
    }
    match status() {
        Status::Idle if cfg.s("/sight/mode") == "always" => l
            .t(
                "화면을 계속 번역합니다",
                "Translating what comes into view",
                "画面を翻訳し続けます",
                "持续翻译画面",
            )
            .into(),
        Status::Idle => l
            .t(
                "읽을 준비가 됐습니다",
                "Ready to read",
                "読み取れます",
                "可以读取",
            )
            .into(),
        Status::Covered => l
            .t(
                "SteamVR 메뉴를 닫으면 읽습니다",
                "Close the SteamVR menu to read",
                "SteamVR メニューを閉じると読み取ります",
                "关闭 SteamVR 菜单后开始读取",
            )
            .into(),
        Status::Reading => l
            .t("읽는 중입니다", "Reading", "読み取り中です", "正在读取")
            .into(),
        Status::Shown(0) => l
            .t(
                "번역할 글자를 찾지 못했습니다",
                "Found nothing to translate",
                "翻訳する文字が見つかりません",
                "没有找到需要翻译的文字",
            )
            .into(),
        Status::Shown(n) => match l {
            Lang::Ko => format!("글 {n}곳을 번역했습니다"),
            Lang::Ja => format!("{n} か所を翻訳しました"),
            Lang::Zh => format!("已翻译 {n} 处文字"),
            _ if n == 1 => "Translated 1 text".into(),
            _ => format!("Translated {n} texts"),
        },
        Status::Failed(e) => e,
    }
}
/// The models that must be fetched before text can be read and translated.
pub fn needed(cfg: &Config) -> Vec<&'static local::Model> {
    let folder = cfg.models_dir();
    let mut ids = vec!["pp-ocr"];
    if cfg.translator() != local::CUSTOM {
        ids.extend(["llama.cpp", cfg.translator()]);
    }
    ids.into_iter()
        .filter_map(local::model)
        .filter(|m| !m.installed(&folder))
        .collect()
}
/// One option of reading, changed from a screen in the headset or on the PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Enabled,
    Mode,
    Placement,
    Target(String),
    Translator(&'static str),
}
impl Change {
    pub fn apply(&self, cfg: &mut Config) {
        let swap = |now: &str, a: &str, b: &str| if now == a { b } else { a }.to_owned();
        let sight = &cfg.data["sight"];
        let text = |key: &str| sight[key].as_str().unwrap_or("").to_owned();
        match self {
            Self::Enabled => cfg.data["sight"]["enabled"] = (!cfg.b("/sight/enabled")).into(),
            Self::Mode => {
                cfg.data["sight"]["mode"] = swap(&text("mode"), "always", "press").into();
            }
            Self::Placement => {
                cfg.data["sight"]["placement"] = swap(&text("placement"), "below", "cover").into();
            }
            Self::Target(code) => cfg.data["sight"]["target_language"] = code.clone().into(),
            Self::Translator(id) => cfg.data["local"]["translator"] = (*id).into(),
        }
    }
}
pub fn translator_name(cfg: &Config, l: Lang) -> &'static str {
    local::model(cfg.translator()).map_or_else(|| l.own_server(), |m| m.name)
}
/// The next translation model that is ready to use, for a button in the headset.
pub fn next_translator(cfg: &Config) -> Option<&'static str> {
    let folder = cfg.models_dir();
    let mut ready: Vec<&'static str> = local::translators()
        .filter(|m| m.installed(&folder))
        .map(|m| m.id)
        .collect();
    if !cfg.s("/local/custom_url").is_empty() && !cfg.s("/local/custom_model").is_empty() {
        ready.push(local::CUSTOM);
    }
    let now = ready.iter().position(|id| *id == cfg.translator());
    let next = ready.get(now.map_or(0, |i| (i + 1) % ready.len()))?;
    (*next != cfg.translator()).then_some(*next)
}

fn hangul(c: char) -> bool {
    matches!(c, '가'..='힣' | 'ㄱ'..='ㆎ')
}
fn kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{30ff}') && c != '・' && c != 'ー'
}
fn han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '々')
}
/// Whether a text is worth translating into `target`.
pub fn wanted(text: &str, target: &str) -> bool {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    let part = |f: fn(char) -> bool| {
        letters.iter().filter(|c| f(**c)).count() as f32 / letters.len().max(1) as f32
    };
    let asian = letters.iter().any(|&c| hangul(c) || kana(c) || han(c));
    // Prices, times and stray marks. One Han character can be a word.
    if letters.is_empty() || !asian && letters.len() < 3 {
        return false;
    }
    // Account names such as "neko_2041".
    if !asian
        && !text.trim().contains(char::is_whitespace)
        && text.contains(|c: char| c.is_ascii_digit() || c == '_' || c == '@')
    {
        return false;
    }
    match target {
        "ko" => part(hangul) < 0.5,
        "ja" => part(kana) == 0.,
        "zh-Hans" | "zh-Hant" | "yue" => part(han) < 0.9,
        "en" => !letters.iter().all(char::is_ascii),
        _ => true,
    }
}

/// Lines that belong together, translated as one text.
#[derive(Clone, Debug)]
pub struct Block {
    pub quad: Quad,
    pub text: String,
    /// Height of one line in the picture.
    pub line: f32,
    pub centered: bool,
    lines: Vec<Quad>,
}
pub fn blocks(lines: &[Line]) -> Vec<Block> {
    let mut order: Vec<&Line> = lines.iter().collect();
    order.sort_by(|a, b| a.quad.center[1].total_cmp(&b.quad.center[1]));
    let mut groups: Vec<Vec<&Line>> = Vec::new();
    for line in order {
        let above = groups.iter_mut().find(|group| {
            let last = group.last().expect("never empty");
            !line.quad.vertical() && !last.quad.vertical() && follows(&last.quad, &line.quad)
        });
        match above {
            Some(group) => group.push(line),
            None => groups.push(vec![line]),
        }
    }
    groups
        .into_iter()
        .map(|group| {
            let angle = group[0].quad.angle;
            let quad = Quad::around(group.iter().flat_map(|l| l.quad.corners()), angle);
            let spread = |edge: f32| {
                let at: Vec<f32> = group
                    .iter()
                    .map(|l| quad.local(l.quad.at(edge, 0.))[0])
                    .collect();
                at.iter().copied().fold(f32::MIN, f32::max)
                    - at.iter().copied().fold(f32::MAX, f32::min)
            };
            Block {
                quad,
                text: group
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                line: group
                    .iter()
                    .map(|l| l.quad.height.min(l.quad.width))
                    .sum::<f32>()
                    / group.len() as f32,
                centered: group.len() == 1 || spread(0.) < spread(-0.5),
                lines: group.iter().map(|l| l.quad).collect(),
            }
        })
        .collect()
}
/// Whether `b` continues the text of `a` on the next line.
fn follows(a: &Quad, b: &Quad) -> bool {
    let size = a.height.max(b.height);
    if size > a.height.min(b.height) * 1.45 || (a.angle - b.angle).abs() > 0.12 {
        return false;
    }
    let [x, y] = a.local(b.center);
    let gap = y - (a.height + b.height) / 2.;
    let left = (x - b.width / 2. + a.width / 2.).abs();
    gap > -size * 0.5 && gap < size * 0.7 && (left < size * 0.8 || x.abs() < size * 0.8)
}

/// The colours a text was written with.
#[derive(Clone, Debug)]
pub struct Look {
    /// Colours along the edge of the block, with their place in it (-0.5 to 0.5).
    paper: Vec<([f32; 2], [f32; 3])>,
    pub ink: [u8; 3],
    /// Size for the letters of a translation, in lines of the original.
    letters: f32,
}
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}
fn brightness(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}
fn median(mut colours: Vec<[f32; 3]>) -> [f32; 3] {
    let middle = colours.len() / 2;
    std::array::from_fn(|i| {
        colours.sort_by(|a, b| a[i].total_cmp(&b[i]));
        colours[middle][i]
    })
}
pub fn look(picture: &Picture, block: &Block) -> Look {
    let quad = &block.quad;
    let color = |u: f32, v: f32| {
        let [x, y] = quad.at(u, v);
        picture.sample(x - 0.5, y - 0.5)
    };
    // Just outside the letters, a little inwards from what may be the sign's own edge.
    let margin = [
        block.line * 0.08 / quad.width.max(1.),
        block.line * 0.08 / quad.height.max(1.),
    ];
    let mut paper = Vec::new();
    const PARTS: usize = 6;
    for side in 0..4 {
        for part in 0..PARTS {
            let samples: Vec<_> = (0..12)
                .map(|i| {
                    let along = (part as f32 + (i as f32 + 0.5) / 12.) / PARTS as f32 - 0.5;
                    match side {
                        0 => color(along, -0.5 - margin[1]),
                        1 => color(along, 0.5 + margin[1]),
                        2 => color(-0.5 - margin[0], along),
                        _ => color(0.5 + margin[0], along),
                    }
                })
                .collect();
            let along = (part as f32 + 0.5) / PARTS as f32 - 0.5;
            let place = match side {
                0 => [along, -0.5],
                1 => [along, 0.5],
                2 => [-0.5, along],
                _ => [0.5, along],
            };
            paper.push((place, median(samples)));
        }
    }
    let base = median(paper.iter().map(|p| p.1).collect());
    // A frame or a neighbouring object touches the edge here and there.
    for p in &mut paper {
        if apart(p.1, base) > 60. {
            p.1 = base;
        }
    }
    let mut inside: Vec<[f32; 3]> = block
        .lines
        .iter()
        .flat_map(|q| {
            let (n, m) = (
                (q.width as usize).clamp(8, 160),
                (q.height as usize).clamp(8, 48),
            );
            (0..n * m).map(move |i| {
                q.at(
                    ((i % n) as f32 + 0.5) / n as f32 - 0.5,
                    ((i / n) as f32 + 0.5) / m as f32 - 0.5,
                )
            })
        })
        .map(|[x, y]| picture.sample(x - 0.5, y - 0.5))
        .collect();
    inside.sort_by(|a, b| apart(*b, base).total_cmp(&apart(*a, base)));
    inside.truncate((inside.len() / 12).max(1));
    let mut ink = median(inside);
    if (brightness(ink) - brightness(base)).abs() < 70. {
        ink = if brightness(base) > 128. {
            [24.; 3]
        } else {
            [245.; 3]
        };
    }
    Look {
        letters: letters(picture, block, base, ink),
        paper,
        ink: ink.map(|v| v.round() as u8),
    }
}
/// The found lines have a margin that differs from sign to sign. Measuring how tall the
/// letters really are gives the translation the size of the original.
fn letters(picture: &Picture, block: &Block, paper: [f32; 3], ink: [f32; 3]) -> f32 {
    const ROWS: usize = 40;
    /// Height of a Hangul or Han letter in its font size.
    const TALL: f32 = 0.88;
    const USUAL: f32 = 0.8;
    let toward: [f32; 3] = std::array::from_fn(|i| ink[i] - paper[i]);
    let length: f32 = toward.iter().map(|v| v * v).sum();
    if block.quad.vertical() || length < 1. {
        return USUAL;
    }
    let mut found: Vec<f32> = block
        .lines
        .iter()
        .filter_map(|q| {
            let across = (q.width as usize).clamp(8, 400);
            let inked = |row: &usize| {
                let v = (*row as f32 + 0.5) / ROWS as f32 - 0.5;
                let marks = (0..across)
                    .filter(|i| {
                        let [x, y] = q.at((*i as f32 + 0.5) / across as f32 - 0.5, v);
                        let c = picture.sample(x - 0.5, y - 0.5);
                        let along: f32 = (0..3).map(|i| (c[i] - paper[i]) * toward[i]).sum();
                        along > length * 0.5
                    })
                    .count();
                marks * 40 > across
            };
            let first = (0..ROWS).find(inked)?;
            let last = (0..ROWS).rev().find(inked)?;
            Some((last + 1 - first) as f32 / ROWS as f32 * q.height / block.line / TALL)
        })
        .collect();
    found.sort_by(f32::total_cmp);
    found
        .get(found.len() / 2)
        .map_or(USUAL, |v| v.clamp(0.55, 0.9))
}
impl Look {
    fn paper_at(&self, u: f32, v: f32) -> [f32; 3] {
        let (mut sum, mut weights) = ([0.; 3], 0.);
        for (place, colour) in &self.paper {
            let d = (place[0] - u).powi(2) + (place[1] - v).powi(2);
            let w = 1. / (d + 0.01);
            weights += w;
            for i in 0..3 {
                sum[i] += colour[i] * w;
            }
        }
        sum.map(|v| v / weights)
    }
}

/// A drawn translation. `scale` is its size relative to the block it stands for.
#[derive(Clone)]
pub struct Label {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub scale: [f32; 2],
}
/// Pixels per line of the original text.
const DENSITY: f32 = 56.;
/// Draws `text` for a block whose real size, in lines of its text, is `size`.
pub fn draw(
    renderer: &TextRenderer,
    look: &Look,
    size: [f32; 2],
    text: &str,
    centered: bool,
    cover: bool,
) -> Label {
    const EDGE: f32 = 0.16;
    let size = size.map(|v| v.max(0.8));
    // Room for the soft edge around the block.
    let outer = [size[0] + EDGE * 2., size[1] + EDGE * 2.];
    let density = DENSITY.min(1600. / outer[0]).min(1200. / outer[1]);
    let width = (outer[0] * density).round().max(8.) as usize;
    let room = (outer[1] * density).round().max(8.) as usize;
    let pad = (EDGE * density).round() as usize;
    let inner = (width - pad * 2).max(1);
    // Letters up to the size of the original. A long translation gets smaller letters,
    // and once those would be hard to read, a taller label.
    let (letters, needed) = renderer.fit(
        text,
        inner as f32,
        (room - pad * 2).max(1) as f32,
        density * look.letters,
        density * look.letters.min(0.46),
    );
    let height = room.max(needed.ceil() as usize + pad * 2);
    let stretch = room as f32 / height as f32;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32 - 0.5;
            let v = (y as f32 + 0.5) / height as f32 - 0.5;
            pixels.push(if cover {
                let [r, g, b] = look.paper_at(u, v).map(|c| c.round() as u8);
                Color32::from_rgb(r, g, b)
            } else {
                Color32::from_rgb(18, 21, 28)
            });
        }
    }
    let ink = if cover {
        let [r, g, b] = look.ink;
        Color32::from_rgb(r, g, b)
    } else {
        Color32::from_rgb(240, 244, 248)
    };
    renderer.write(
        text,
        letters,
        ink,
        centered,
        [width, height],
        pad,
        &mut pixels,
    );
    let soft = pad as f32 * 0.8;
    let rgba = pixels
        .iter()
        .enumerate()
        .flat_map(|(i, c)| {
            let (x, y) = (i % width, i / width);
            let edge = x.min(width - 1 - x).min(y).min(height - 1 - y) as f32 + 0.5;
            let alpha = (edge / soft).min(1.) * if cover { 1. } else { 0.92 };
            [c.r(), c.g(), c.b(), (alpha * 255.).round() as u8]
        })
        .collect();
    Label {
        width,
        height,
        rgba,
        scale: [outer[0] / size[0], outer[1] / size[1] / stretch],
    }
}

/// Puts a label into a picture, `quad` being the place of the original text.
pub fn paste(picture: &mut Picture, mut quad: Quad, label: &Label, cover: bool) {
    let height = quad.height;
    quad.width *= label.scale[0];
    quad.height *= label.scale[1];
    if !cover {
        let down = (height + quad.height) / 2.;
        quad.center = quad.at(0., down / quad.height.max(0.01));
    }
    let corners = quad.corners();
    let range = |axis: usize, most: usize| {
        let values = corners.map(|c| c[axis]);
        let low = values.into_iter().fold(f32::MAX, f32::min).max(0.) as usize;
        let high = values.into_iter().fold(0_f32, f32::max).ceil() as usize;
        low..high.min(most)
    };
    for y in range(1, picture.height) {
        for x in range(0, picture.width) {
            let [a, b] = quad.local([x as f32 + 0.5, y as f32 + 0.5]);
            let (u, v) = (a / quad.width + 0.5, b / quad.height + 0.5);
            if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) {
                continue;
            }
            let i = ((v * label.height as f32) as usize * label.width
                + (u * label.width as f32) as usize)
                * 4;
            let alpha = f32::from(label.rgba[i + 3]) / 255.;
            for c in 0..3 {
                let old = &mut picture.rgb[(y * picture.width + x) * 3 + c];
                *old =
                    (f32::from(*old) * (1. - alpha) + f32::from(label.rgba[i + c]) * alpha) as u8;
            }
        }
    }
}
/// A smaller copy for a screen, and its size relative to `picture`.
pub fn reduced(picture: &Picture, most: usize) -> (Picture, f32) {
    let scale = (most as f32 / picture.width.max(1) as f32).min(1.);
    let width = ((picture.width as f32 * scale) as usize).max(1);
    let height = ((picture.height as f32 * scale) as usize).max(1);
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let at = |v: usize, d: f32| (v as f32 + d) / scale - 0.5;
            let mut sum = [0.; 3];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let c = picture.sample(at(x, dx), at(y, dy));
                for i in 0..3 {
                    sum[i] += c[i] / 4.;
                }
            }
            rgb.extend(sum.map(|v| v.round() as u8));
        }
    }
    (Picture { width, height, rgb }, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32, width: f32, height: f32) -> Line {
        Line {
            quad: Quad {
                center: [x, y],
                width,
                height,
                angle: 0.,
            },
            text: text.into(),
        }
    }

    #[test]
    fn only_foreign_words_are_translated() {
        for (text, target, expected) in [
            ("ようこそ", "ko", true),
            ("어서 오세요", "ko", false),
            ("立入禁止", "ko", true),
            ("500", "ko", false),
            ("12:30 PM", "ko", false),
            ("neko_2041", "ko", false),
            ("Mirror", "ko", true),
            ("駅", "ko", true),
            ("Mirror", "en", false),
            ("関係者以外", "zh-Hans", false),
            ("これは水です", "ja", false),
            ("禁止入内", "ja", true),
        ] {
            assert_eq!(wanted(text, target), expected, "{text} -> {target}");
        }
    }

    #[test]
    fn letters_follow_the_size_of_the_original() {
        // Dark strokes of two heights in lines of the same height.
        let size = |tall: usize| {
            let (width, height) = (300, 100);
            let mut picture = Picture {
                width,
                height,
                rgb: vec![230; width * height * 3],
            };
            for y in 50 - tall / 2..50 + tall / 2 {
                for x in (60..240).filter(|x| x % 12 < 5) {
                    picture.rgb[(y * width + x) * 3..][..3].fill(20);
                }
            }
            let block = blocks(&[line("看板", 150., 50., 200., 50.)]).remove(0);
            look(&picture, &block).letters
        };
        let (small, large) = (size(30), size(38));
        assert!((small - 30. / 50. / 0.88).abs() < 0.05, "{small}");
        assert!((large - 38. / 50. / 0.88).abs() < 0.05, "{large}");
    }

    #[test]
    fn lines_of_one_sign_are_joined() {
        let found = blocks(&[
            line("立入禁止", 100., 150., 120., 30.),
            line("関係者以外", 100., 110., 150., 30.),
            // Another size, another column and a distant line stay on their own.
            line("カフェ", 100., 60., 200., 60.),
            line("トイレ", 400., 112., 90., 30.),
            line("出口", 100., 300., 60., 30.),
        ]);
        let mut texts: Vec<_> = found.iter().map(|b| b.text.as_str()).collect();
        texts.sort();
        assert_eq!(texts, ["カフェ", "トイレ", "出口", "関係者以外\n立入禁止"]);
        let sign = found.iter().find(|b| b.text.contains('\n')).unwrap();
        assert!(sign.centered);
        assert_eq!((sign.quad.width, sign.quad.height), (150., 70.));
    }

    #[test]
    fn a_label_takes_the_colours_of_its_sign() {
        let (w, h) = (200, 100);
        let mut picture = Picture {
            width: w,
            height: h,
            rgb: [30, 90, 60].repeat(w * h),
        };
        // Cream strokes on a green board.
        for y in 40..60 {
            for x in (60..140).filter(|x| x % 8 < 3) {
                picture.rgb[(y * w + x) * 3..][..3].copy_from_slice(&[250, 240, 210]);
            }
        }
        let block = &blocks(&[line("看板", 100., 50., 90., 28.)])[0];
        let look = look(&picture, block);
        assert_eq!(look.ink, [250, 240, 210]);
        assert!(apart(look.paper_at(0., 0.), [30., 90., 60.]) < 2.);
        let renderer = TextRenderer::default();
        let short = draw(&renderer, &look, [3.2, 1.], "간판", true, true);
        assert_eq!(short.rgba.len(), short.width * short.height * 4);
        // The edge fades out, the middle hides what is below.
        assert!(short.rgba[3] < 60);
        assert_eq!(
            short.rgba[(short.height / 2 * short.width + short.width / 2) * 4 + 3],
            255
        );
        assert!(short.scale[1] < 1.5);
        let long = draw(
            &renderer,
            &look,
            [3.2, 1.],
            "아주 길게 늘어난 번역문은 아래로 더 커집니다",
            true,
            true,
        );
        assert!(long.scale[1] > 1.6 && long.scale[0] == short.scale[0]);
    }

    #[tokio::test]
    #[ignore = "requires VRCLT_MODELS, VRCLT_OCR_PNG and VRCLT_OUT"]
    async fn translates_a_picture() {
        let mut cfg = Config::default();
        cfg.data["local"]["folder"] = std::env::var("VRCLT_MODELS").unwrap().into();
        let target = std::env::var("VRCLT_TARGET").unwrap_or("ko".into());
        let mut image = image::open(std::env::var_os("VRCLT_OCR_PNG").unwrap())
            .unwrap()
            .to_rgb8();
        let picture = Picture {
            width: image.width() as usize,
            height: image.height() as usize,
            rgb: image.as_raw().clone(),
        };
        let mut after = Picture {
            rgb: picture.rgb.clone(),
            ..picture
        };
        let mut reader = ocr::Reader::open(&cfg.models_dir().join("ocr")).unwrap();
        let renderer = TextRenderer::for_headset();
        for block in blocks(&reader.read(&picture).unwrap()) {
            if !wanted(&block.text, &target) {
                println!("skip {:?}", block.text);
                continue;
            }
            let text = local::translate(&cfg, &block.text, &target).await.unwrap();
            println!("{:?} -> {text:?}", block.text);
            let look = look(&picture, &block);
            let size = [
                block.quad.width / block.line,
                block.quad.height / block.line,
            ];
            let label = draw(&renderer, &look, size, &text, block.centered, true);
            paste(&mut after, block.quad, &label, true);
        }
        image.as_mut().copy_from_slice(&after.rgb);
        image.save(std::env::var_os("VRCLT_OUT").unwrap()).unwrap();
    }
}

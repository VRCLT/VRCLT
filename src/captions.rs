use crate::{
    labels::Lang,
    runtime::{Caption, Lane},
    theme,
};
use eframe::egui::{
    self, Color32, FontFamily, FontId, TextFormat,
    text::{Fonts, LayoutJob},
};
use parking_lot::Mutex;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub label: String,
    pub color: Color32,
    original: String,
    pub body: String,
    pub partial: bool,
}
fn speaker_color(id: &str) -> Color32 {
    let palette = [
        [125, 190, 246],
        [238, 184, 110],
        [140, 212, 172],
        [204, 164, 232],
        [239, 152, 174],
        [129, 211, 218],
    ];
    let index = id
        .parse::<i64>()
        .map(|n| n.saturating_sub(1).max(0) as usize)
        .unwrap_or_else(|_| {
            id.chars()
                .enumerate()
                .map(|(i, ch)| (i + 1) * ch as usize)
                .sum()
        });
    let [r, g, b] = palette[index % palette.len()];
    Color32::from_rgb(r, g, b)
}
/// Whether a character ends a word or a sentence in the languages people speak here.
pub fn ends_word(c: char) -> bool {
    ".,!?~…。、！？〜，．।॥؟،".contains(c)
}
/// Shortens the same words repeated many times inside one caption ("응. 응. 응. 응.")
/// so that they do not push out what else was said.
fn shorten(text: &str) -> String {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let word = rest.find(ends_word).unwrap_or(rest.len());
        let end = rest[word..]
            .find(|c: char| !ends_word(c) && !c.is_whitespace())
            .map_or(rest.len(), |n| word + n);
        parts.push((rest[..word].trim(), &rest[..end]));
        rest = &rest[end..];
    }
    let mut short = String::with_capacity(text.len());
    for run in parts.chunk_by(|a, b| a.0 == b.0) {
        let kept = if run.len() > 3 { 2 } else { run.len() };
        short.extend(run[..kept].iter().map(|part| part.1));
        if kept < run.len() {
            short.truncate(short.trim_end().len());
            short.push_str(" … ");
        }
    }
    short.truncate(short.trim_end().len());
    short
}
impl Row {
    pub fn new(c: &Caption, lang: Lang, source: bool, partial: bool, outbound: bool) -> Self {
        let me = lang.t("나", "Me", "自分", "我");
        let label = if c.speaker.is_empty() {
            if outbound { me.into() } else { String::new() }
        } else {
            let who = format!(
                "{} {}",
                lang.t("화자", "Speaker", "話者", "说话人"),
                c.speaker
            );
            if outbound {
                format!("{me} ({who})")
            } else {
                who
            }
        };
        let body = if c.text.trim().is_empty() {
            shorten(&c.source)
        } else {
            shorten(&c.text)
        };
        Self {
            label,
            original: if source && !c.text.trim().is_empty() {
                shorten(c.original())
            } else {
                String::new()
            },
            color: if outbound && c.speaker.is_empty() {
                theme::SKY
            } else {
                speaker_color(&c.speaker)
            },
            body,
            partial,
        }
    }
    fn prefix_format(&self, size: f32) -> TextFormat {
        TextFormat {
            font_id: FontId::new(size, FontFamily::Name("Heading".into())),
            color: self.color,
            italics: self.partial,
            ..Default::default()
        }
    }
    fn body_format(&self, size: f32, scripts: theme::Scripts) -> TextFormat {
        TextFormat {
            font_id: FontId::new(size, theme::family(&self.body, scripts, true)),
            italics: self.partial,
            color: if self.partial {
                theme::MUTE
            } else {
                theme::TEXT
            },
            ..Default::default()
        }
    }
    pub fn inline(&self, size: f32) -> LayoutJob {
        let mut job = LayoutJob::default();
        if !self.label.is_empty() {
            job.append(&self.label, 0., self.prefix_format(size));
        }
        let indent = if self.label.is_empty() { 0. } else { 8. };
        self.append_text(&mut job, size, indent, theme::scripts());
        job
    }
    // The words may be in another language than the interface, so they choose
    // their own fonts. The speaker label is always an interface string.
    fn append_text(&self, job: &mut LayoutJob, size: f32, indent: f32, scripts: theme::Scripts) {
        if self.original.is_empty() {
            job.append(&self.body, indent, self.body_format(size, scripts));
        } else {
            job.append(
                &format!("{}\n", self.original),
                indent,
                TextFormat {
                    font_id: FontId::new(
                        size * 0.87,
                        theme::family(&self.original, scripts, false),
                    ),
                    color: theme::MUTE,
                    ..Default::default()
                },
            );
            job.append(&self.body, 0., self.body_format(size, scripts));
        }
    }
}

/// Shows the same words said again and again ("응", "응", "응") as one line, the
/// newest. Listeners take turns with such short replies, so those also count as
/// repeated when the speaker changes; a longer sentence only from one speaker.
pub fn fold<T>(rows: Vec<T>, row: impl Fn(&T) -> (bool, &Row)) -> Vec<T> {
    fn words(r: &Row) -> &str {
        r.body
            .trim_matches(|c: char| c.is_whitespace() || ".,!?~…。、！？〜".contains(c))
    }
    let mut kept: Vec<T> = Vec::with_capacity(rows.len());
    for next in rows {
        if let Some(last) = kept.last_mut() {
            let ((side, a), (other, b)) = (row(last), row(&next));
            let said = words(a);
            if side == other
                && !said.is_empty()
                && said == words(b)
                && (a.label == b.label || said.chars().count() <= 6)
            {
                *last = next;
                continue;
            }
        }
        kept.push(next);
    }
    kept
}

pub fn recent(lane: &Lane, lang: Lang, count: usize, seconds: f64, source: bool) -> Vec<Row> {
    let transcript = lane.captions.lock();
    let pending = transcript
        .overlay_draft
        .as_ref()
        .unwrap_or(&transcript.pending);
    let rows = transcript
        .history
        .iter()
        .map(|r| (r.body_changed, &r.caption, false, r.expects_translation))
        .chain(
            pending
                .iter()
                .map(|r| (r.body_changed, &r.caption, true, r.expects_translation)),
        );
    let mut visible: Vec<_> = rows
        .filter(|(at, c, _, expects_translation)| {
            at.elapsed().as_secs_f64() < seconds
                && (!c.text.trim().is_empty()
                    || (!c.source.trim().is_empty() && (source || !expects_translation)))
        })
        .collect();
    // The HMD clips from the top. Reserve the bottom line for the most recent
    // visible words even if they translate a speaker who started earlier.
    visible.sort_by_key(|r| r.0);
    let rows = visible
        .iter()
        .map(|(_, c, live, _)| Row::new(c, lang, source, *live, false))
        .collect();
    let mut rows = fold(rows, |r| (false, r));
    let limit = count + usize::from(rows.iter().any(|r| r.partial));
    rows.drain(..rows.len().saturating_sub(limit));
    rows
}

// Use the same bundled fonts, wrapping and speaker palette on both native overlays.
pub struct TextRenderer {
    // Rebuilt when the settings start or stop showing Chinese.
    fonts: Mutex<(theme::Scripts, Fonts)>,
    subpixel: bool,
    pinned: Option<theme::Scripts>,
}
impl Default for TextRenderer {
    fn default() -> Self {
        Self::new(None, false)
    }
}
impl TextRenderer {
    fn new(pinned: Option<theme::Scripts>, subpixel: bool) -> Self {
        let scripts = pinned.unwrap_or_else(theme::scripts);
        Self {
            fonts: Mutex::new((scripts, Fonts::new(1., 2048, theme::fonts(scripts)))),
            subpixel,
            pinned,
        }
    }
    pub fn for_headset() -> Self {
        Self::new(None, true)
    }
    /// Draws for `scripts` whatever the settings say: previews of other languages.
    #[cfg(test)]
    pub fn pinned(scripts: theme::Scripts, subpixel: bool) -> Self {
        Self::new(Some(scripts), subpixel)
    }
    fn fonts(&self) -> (theme::Scripts, Fonts) {
        let scripts = self.pinned.unwrap_or_else(theme::scripts);
        let mut held = self.fonts.lock();
        if held.0 != scripts {
            *held = (scripts, Fonts::new(1., 2048, theme::fonts(scripts)));
        }
        (scripts, held.1.clone())
    }
    fn sign(
        &self,
        fonts: &Fonts,
        scripts: theme::Scripts,
        text: &str,
        size: f32,
        width: f32,
        color: Color32,
    ) -> std::sync::Arc<egui::Galley> {
        let mut job = LayoutJob::default();
        job.append(
            text,
            0.,
            TextFormat {
                font_id: FontId::new(size, theme::family(text, scripts, true)),
                color,
                ..Default::default()
            },
        );
        job.wrap.max_width = width;
        fonts.layout_job(job)
    }
    /// The space `text` takes, at most `width` wide unless a word is wider.
    pub fn measure(&self, text: &str, size: f32, width: f32) -> [f32; 2] {
        let (scripts, fonts) = self.fonts();
        fonts.begin_pass(1., 2048);
        self.sign(&fonts, scripts, text, size, width, Color32::WHITE)
            .size()
            .into()
    }
    /// The largest letters, between two sizes, with which `text` fits a space, and the
    /// height it then takes. The smallest letters may need more than there is.
    pub fn fit(&self, text: &str, width: f32, height: f32, largest: f32, least: f32) -> (f32, f32) {
        let (scripts, fonts) = self.fonts();
        fonts.begin_pass(1., 2048);
        let lines = text.lines().count().max(1);
        let search = |breaks: bool, end: f32| {
            let mut size = largest;
            while size >= end {
                let galley = self.sign(&fonts, scripts, text, size, width, Color32::WHITE);
                if galley.size().y <= height && (breaks || galley.rows.len() <= lines) {
                    return Some((size, galley.size().y));
                }
                size *= 0.92;
            }
            None
        };
        // A line broken for its last letter looks worse than somewhat smaller letters,
        // but a sign with room for two lines should not end up with tiny ones.
        let whole = search(false, largest * 0.62);
        let broken = search(true, least);
        match (whole, broken) {
            (Some(a), Some(b)) if b.0 > a.0 * 1.2 => return b,
            (Some(a), _) => return a,
            (None, Some(b)) => return b,
            (None, None) => {}
        }
        let galley = self.sign(&fonts, scripts, text, least, width, Color32::WHITE);
        (least, galley.size().y)
    }
    pub fn write(
        &self,
        text: &str,
        size: f32,
        color: Color32,
        centered: bool,
        [width, height]: [usize; 2],
        pad: usize,
        pixels: &mut [Color32],
    ) {
        let (scripts, fonts) = self.fonts();
        fonts.begin_pass(1., 2048);
        let room = (width - pad * 2) as f32;
        let galley = self.sign(&fonts, scripts, text, size, room, color);
        let atlas = fonts.texture_atlas();
        let guard = atlas.lock();
        let mut y = (height as f32 - galley.size().y) / 2.;
        for row in &galley.rows {
            let left = if centered {
                (room - row.rect.width()).max(0.) / 2.
            } else {
                0.
            };
            blit(
                row,
                &galley,
                guard.image(),
                pad as f32 + left,
                y,
                width,
                height,
                pixels,
                self.subpixel,
            );
            y += row.rect.height();
        }
    }
    pub fn draw(
        &self,
        rows: &[Row],
        width: usize,
        height: usize,
        size: f32,
        pixels: &mut [Color32],
    ) {
        let (scripts, fonts) = self.fonts();
        fonts.begin_pass(1., 2048);
        let pad = (size * 0.55).round().max(3.);
        let mut laid_out = Vec::new();
        for row in rows {
            let mut prefix = LayoutJob::default();
            prefix.append(&row.label, 0., row.prefix_format(size * 0.85));
            prefix.wrap.max_width = (width as f32 * 0.32).max(1.);
            prefix.wrap.max_rows = 1;
            let label = fonts.layout_job(prefix);
            let gutter = if row.label.is_empty() {
                0.
            } else {
                label.size().x + size * 0.4
            };
            let mut job = LayoutJob::default();
            row.append_text(&mut job, size, 0., scripts);
            job.wrap.max_width = (width as f32 - pad * 2. - gutter).max(1.);
            laid_out.push((label, fonts.layout_job(job), gutter));
        }
        let mut visible = Vec::new();
        let mut used = 0.;
        let spacing = (size * 0.12).round();
        'rows: for (index, (_, body, _)) in laid_out.iter().enumerate().rev() {
            for (n, line) in body.rows.iter().enumerate().rev() {
                let h = line.rect.height();
                if !visible.is_empty() && used + h > height as f32 - pad {
                    break 'rows;
                }
                visible.push((index, n));
                used += h;
            }
            used += spacing;
        }
        let atlas = fonts.texture_atlas();
        let guard = atlas.lock();
        let texture = guard.image();
        let mut y = ((height as f32 - used + spacing) * 0.5).max(0.);
        let mut previous = None;
        for (index, n) in visible.into_iter().rev() {
            let (label, body, gutter) = &laid_out[index];
            if previous != Some(index) {
                if previous.is_some() {
                    y += spacing;
                }
                if let Some(line) = label.rows.first() {
                    let offset = y + (body.rows[n].rect.height() - line.rect.height()) * 0.5;
                    blit(
                        line,
                        label,
                        texture,
                        pad,
                        offset,
                        width,
                        height,
                        pixels,
                        self.subpixel,
                    );
                }
            }
            blit(
                &body.rows[n],
                body,
                texture,
                pad + gutter,
                y,
                width,
                height,
                pixels,
                self.subpixel,
            );
            y += body.rows[n].rect.height();
            previous = Some(index);
        }
    }
}
fn blit(
    row: &egui::epaint::text::Row,
    galley: &egui::Galley,
    atlas: &egui::FontImage,
    x: f32,
    y: f32,
    width: usize,
    height: usize,
    dst: &mut [Color32],
    subpixel: bool,
) {
    for g in &row.glyphs {
        let uv = g.uv_rect;
        let origin = g.pos + uv.offset;
        let pen_x = x + origin.x;
        let y0 = (y + origin.y - row.rect.top()).round() as i32;
        let format = &galley.job.sections[g.section_index as usize].format;
        let color = format.color;
        for v in uv.min[1]..uv.max[1] {
            let py = y0 + i32::from(v - uv.min[1]);
            if !(0..height as i32).contains(&py) {
                continue;
            }
            let skew = if format.italics {
                f32::from(uv.max[1] - v) * 0.25
            } else {
                0.
            };
            let (left, fraction) = if subpixel {
                let start = pen_x + skew;
                let floor = start.floor();
                (floor as i32, start - floor)
            } else {
                ((pen_x.round() + skew.round()) as i32, 0.)
            };
            let begin = v as usize * atlas.width() + usize::from(uv.min[0]);
            let mask = &atlas.pixels[begin..begin + usize::from(uv.max[0] - uv.min[0])];
            let mut previous = 0.;
            // Interpolate coverage before compositing so fractional glyph positions
            // and slanted live text keep smooth edges without dark seams.
            for (column, coverage) in mask
                .iter()
                .copied()
                .chain((fraction > 0.).then_some(0.))
                .enumerate()
            {
                let alpha = coverage + (previous - coverage) * fraction;
                previous = coverage;
                let px = left + column as i32;
                if !(0..width as i32).contains(&px) {
                    continue;
                }
                if alpha > 0. {
                    let i = py as usize * width + px as usize;
                    dst[i] = dst[i].blend(color.gamma_multiply(alpha));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_shows_above_translation_and_source_only_appears_once() {
        let mut c = Caption {
            source: "hello".into(),
            text: "안녕".into(),
            ..Default::default()
        };
        let job = Row::new(&c, Lang::Ko, true, false, false).inline(24.);
        assert_eq!(job.text, "hello\n안녕");
        assert!(job.sections[0].format.font_id.size < job.sections[1].format.font_id.size);
        assert_eq!(
            Row::new(&c, Lang::Ko, false, false, false).inline(24.).text,
            "안녕"
        );
        // Words that needed no translation appear once.
        c.text = "Hello!".into();
        assert_eq!(
            Row::new(&c, Lang::Ko, true, false, false).inline(24.).text,
            "Hello!"
        );
        c.text.clear();
        assert_eq!(
            Row::new(&c, Lang::Ko, true, false, false).inline(24.).text,
            "hello"
        );
    }
    #[test]
    fn a_word_repeated_inside_one_caption_leaves_room_for_the_rest() {
        assert_eq!(shorten(&"응. ".repeat(40)), "응. 응. …");
        assert_eq!(
            shorten("甘いの。うん。うん。うん。うん。うん。僕好きかも。"),
            "甘いの。うん。うん。 … 僕好きかも。"
        );
        assert_eq!(shorten(&"हाँ। ".repeat(20)), "हाँ। हाँ। …");
        for untouched in [
            "응. 응. 응.",
            " 3.5점, 진짜? 와!! ",
            "ははははははは",
            "...",
            "",
        ] {
            assert_eq!(shorten(untouched), untouched.trim());
        }
    }
    #[test]
    fn the_same_short_reply_again_and_again_is_one_line() {
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        let say = |text: &str, who: &str| {
            lane.fragment(false, text, who);
            lane.finish();
        };
        say("어제 뭐 했어?", "1");
        for who in ["2", "1", "2", "2"] {
            say("응.", who);
        }
        let shown = || -> Vec<_> {
            recent(&lane, Lang::Ko, 3, 7., false)
                .into_iter()
                .map(|r| (r.label, r.body))
                .collect()
        };
        let row = |who: &str, text: &str| (format!("화자 {who}"), text.to_owned());
        assert_eq!(shown(), [row("1", "어제 뭐 했어?"), row("2", "응.")]);
        // Words that only begin the same way are a line of their own.
        lane.fragment(false, "응, 갔다 왔어", "2");
        assert_eq!(shown().len(), 3);
        lane.finish();
        // Two people saying the same sentence are two people.
        say("내일 같이 갈까요?", "1");
        say("내일 같이 갈까요?", "2");
        say("내일 같이 갈까요?", "2");
        assert_eq!(
            shown()[1..],
            [row("1", "내일 같이 갈까요?"), row("2", "내일 같이 갈까요?")]
        );
        // Nothing is lost from the conversation itself.
        assert_eq!(lane.captions.lock().history.len(), 9);
    }
    #[test]
    fn scrolls_recent_turns_with_stable_colors_and_live_tail() {
        let lane = Lane::new(true, 16000, true, Default::default(), None);
        for (who, words) in [
            ("2", "old"),
            ("1", "첫 번째"),
            ("2", "두 번째"),
            ("1", "세 번째"),
        ] {
            lane.fragment(false, words, who);
            lane.finish();
        }
        lane.fragment(false, "말하는 중", "2");
        let rows = recent(&lane, Lang::Ko, 3, 7., false);
        assert_eq!(
            rows.iter()
                .map(|r| (&*r.label, &*r.body, r.partial))
                .collect::<Vec<_>>(),
            [
                ("화자 1", "첫 번째", false),
                ("화자 2", "두 번째", false),
                ("화자 1", "세 번째", false),
                ("화자 2", "말하는 중", true)
            ]
        );
        assert_eq!(rows[0].color, Color32::from_rgb(125, 190, 246));
        assert_eq!(rows[1].color, Color32::from_rgb(238, 184, 110));
        let mut pixels = vec![Color32::TRANSPARENT; 520 * 160];
        TextRenderer::default().draw(&rows, 520, 160, 23., &mut pixels);
        for r in &rows[..2] {
            assert!(pixels.contains(&r.color));
        }
        let plain = Row::new(
            &Caption {
                text: "번역문".into(),
                ..Default::default()
            },
            Lang::Ko,
            false,
            false,
            false,
        );
        let job = plain.inline(17.);
        assert_eq!(job.text, "번역문");
        assert_eq!(job.sections.len(), 1);
        assert_eq!(job.sections[0].leading_space, 0.);
    }
    #[test]
    fn chinese_words_use_one_font_whatever_the_interface_language() {
        let caption = |source: &str, text: &str| Caption {
            source: source.into(),
            text: text.into(),
            ..Default::default()
        };
        let families = |c: &Caption| -> Vec<String> {
            Row::new(c, Lang::Ko, true, false, false)
                .inline(24.)
                .sections
                .iter()
                .map(|s| match &s.format.font_id.family {
                    FontFamily::Name(name) => name.to_string(),
                    other => format!("{other:?}"),
                })
                .collect()
        };
        // Pretendard JP has 听得 but not 见吗: the line used to mix two fonts.
        assert_eq!(
            families(&caption("잘 들리세요?", "听得见吗？")),
            ["Proportional", "ChineseHeading"]
        );
        assert_eq!(
            families(&caption("你好，听得见吗？", "잘 들리세요?")),
            ["Chinese", "Heading"]
        );
        // Drawing Chinese rows works with and without the system font loaded.
        let rows = [Row::new(
            &caption("", "听得很清楚。"),
            Lang::Zh,
            false,
            false,
            false,
        )];
        for scripts in [
            theme::Scripts::default(),
            theme::Scripts {
                chinese_ui: true,
                chinese: true,
            },
        ] {
            let mut pixels = vec![Color32::TRANSPARENT; 520 * 160];
            TextRenderer::pinned(scripts, false).draw(&rows, 520, 160, 23., &mut pixels);
            assert!(pixels.iter().any(|p| p.a() > 0), "{scripts:?}");
        }
    }
}

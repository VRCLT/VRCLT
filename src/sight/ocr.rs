//! Finds and reads text in a picture with the PP-OCR models, on the CPU.
use anyhow::{Context, Result, anyhow, ensure};
use ort::{session::Session, value::TensorRef};
use std::path::Path;

/// Eight-bit RGB, rows from the top.
#[derive(Clone, Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}
impl Picture {
    pub fn pixel(&self, x: i32, y: i32) -> [u8; 3] {
        let x = x.clamp(0, self.width as i32 - 1) as usize;
        let y = y.clamp(0, self.height as i32 - 1) as usize;
        let i = (y * self.width + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
    /// The colour between four pixels.
    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let (fx, fy) = (x.floor(), y.floor());
        let (dx, dy) = (x - fx, y - fy);
        let (x, y) = (fx as i32, fy as i32);
        let [a, b, c, d] = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
            .map(|(x, y)| self.pixel(x, y).map(f32::from));
        std::array::from_fn(|i| {
            (a[i] * (1. - dx) + b[i] * dx) * (1. - dy) + (c[i] * (1. - dx) + d[i] * dx) * dy
        })
    }
}

/// A rectangle turned by `angle` radians: the text runs along `angle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub center: [f32; 2],
    pub width: f32,
    pub height: f32,
    pub angle: f32,
}
impl Quad {
    /// The point at `u` along the text and `v` across it, both from -0.5 to 0.5.
    pub fn at(&self, u: f32, v: f32) -> [f32; 2] {
        let (s, c) = self.angle.sin_cos();
        let (x, y) = (u * self.width, v * self.height);
        [
            self.center[0] + x * c - y * s,
            self.center[1] + x * s + y * c,
        ]
    }
    /// Where a point lies in this rectangle's own axes, from its centre in pixels.
    pub fn local(&self, p: [f32; 2]) -> [f32; 2] {
        let (s, c) = self.angle.sin_cos();
        let (x, y) = (p[0] - self.center[0], p[1] - self.center[1]);
        [x * c + y * s, -x * s + y * c]
    }
    /// The smallest rectangle at `angle` around some points.
    pub fn around(points: impl IntoIterator<Item = [f32; 2]>, angle: f32) -> Self {
        let axis = Self {
            center: [0.; 2],
            width: 0.,
            height: 0.,
            angle,
        };
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in points {
            let q = axis.local(p);
            for i in 0..2 {
                low[i] = low[i].min(q[i]);
                high[i] = high[i].max(q[i]);
            }
        }
        let (s, c) = angle.sin_cos();
        let (x, y) = ((low[0] + high[0]) / 2., (low[1] + high[1]) / 2.);
        Self {
            center: [x * c - y * s, x * s + y * c],
            width: high[0] - low[0],
            height: high[1] - low[1],
            angle,
        }
    }
    pub fn corners(&self) -> [[f32; 2]; 4] {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(u, v)| self.at(u, v))
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub quad: Quad,
    pub text: String,
}

pub struct Reader {
    detector: Session,
    recognizers: Vec<Recognizer>,
}
struct Recognizer {
    session: Session,
    letters: Vec<String>,
}

pub const DETECTOR: &str = "PP-OCRv6_small_det.onnx";
/// The main recogniser has no Hangul, so Korean has a model of its own.
pub const RECOGNIZERS: [(&str, &str); 2] = [
    ("PP-OCRv6_small_rec.onnx", "PP-OCRv6_small_rec_onnx.yml"),
    (
        "korean_PP-OCRv5_mobile_rec.onnx",
        "korean_PP-OCRv5_mobile_rec_onnx.yml",
    ),
];
const LONG_SIDE: f32 = 1280.;
const INK: f32 = 0.2;
const BOX: f32 = 0.45;
const UNCLIP: f32 = 1.4;
const LINE: usize = 48;

fn session(path: &Path) -> Result<Session> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 3).clamp(1, 6));
    Session::builder()?
        .with_intra_threads(threads)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(path)
        .with_context(|| path.display().to_string())
}

impl Reader {
    pub fn open(dir: &Path) -> Result<Self> {
        let recognizers = RECOGNIZERS
            .iter()
            .map(|(model, info)| {
                let info: serde_json::Value =
                    serde_yaml_ng::from_str(&std::fs::read_to_string(dir.join(info))?)?;
                let letters: Vec<String> = info["PostProcess"]["character_dict"]
                    .as_array()
                    .context("Missing OCR alphabet")?
                    .iter()
                    .map(|v| match v {
                        serde_json::Value::String(s) => s.clone(),
                        // Digits come out of YAML as numbers.
                        other => other.to_string(),
                    })
                    .collect();
                Ok(Recognizer {
                    session: session(&dir.join(model))?,
                    letters,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            detector: session(&dir.join(DETECTOR))?,
            recognizers,
        })
    }

    pub fn read(&mut self, picture: &Picture) -> Result<Vec<Line>> {
        let mut lines = Vec::new();
        for quad in self.detect(picture)? {
            let mut best: Option<(String, f32)> = None;
            for r in &mut self.recognizers {
                let (text, confidence) = r.read(picture, &quad)?;
                // The Korean model also knows Latin letters; it only wins with Hangul.
                // The main one skips Hangul without a doubt: beside "벚꽃 300엔" it is
                // sure of "300". Kana or Han characters mean it did read the line.
                let hangul = text.chars().any(|c| ('가'..='힣').contains(&c));
                if best.as_ref().is_none_or(|(first, c)| {
                    hangul
                        && (confidence > *c
                            || confidence > 0.75
                                && !first.chars().any(|c| ('\u{3040}'..'\u{a000}').contains(&c)))
                }) {
                    best = Some((text, confidence));
                }
            }
            if let Some((text, confidence)) = best {
                let text = text.trim().to_owned();
                if confidence >= 0.6 && !text.is_empty() {
                    lines.push(Line { quad, text });
                }
            }
        }
        Ok(lines)
    }

    fn detect(&mut self, picture: &Picture) -> Result<Vec<Quad>> {
        ensure!(
            picture.width > 0 && picture.height > 0,
            "Empty picture for text detection"
        );
        let long = picture.width.max(picture.height) as f32;
        let scale = (LONG_SIDE / long).min(1.);
        let fit = |n: usize| ((n as f32 * scale / 32.).round() as usize).max(1) * 32;
        let (w, h) = (fit(picture.width), fit(picture.height));
        let (sx, sy) = (
            picture.width as f32 / w as f32,
            picture.height as f32 / h as f32,
        );
        let mean = [0.406, 0.456, 0.485];
        let deviation = [0.225, 0.224, 0.229];
        let mut input = vec![0f32; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let rgb = picture.sample((x as f32 + 0.5) * sx - 0.5, (y as f32 + 0.5) * sy - 0.5);
                for c in 0..3 {
                    input[c * w * h + y * w + x] = (rgb[2 - c] / 255. - mean[c]) / deviation[c];
                }
            }
        }
        let output = self.detector.run(ort::inputs![TensorRef::from_array_view((
            [1, 3, h, w],
            &input[..]
        ))?])?;
        let map = output[0].try_extract_tensor::<f32>()?.1;
        ensure!(map.len() == w * h, "Unexpected text detection output");
        Ok(quads(map, w, h)
            .into_iter()
            .map(|q| {
                // Both axes shrink by almost the same factor; keep the angle true.
                let points = q.corners().map(|p| [p[0] * sx, p[1] * sy]);
                let [a, b, ..] = points;
                Quad::around(points, (b[1] - a[1]).atan2(b[0] - a[0]))
            })
            .collect())
    }
}

/// Turns the probability map into rectangles around connected ink.
fn quads(map: &[f32], w: usize, h: usize) -> Vec<Quad> {
    let mut seen = vec![false; w * h];
    let mut found = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if seen[start] || map[start] <= INK {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut sum, mut count) = (0f32, 0usize);
        // The extremes of each row are enough for the hull.
        let mut rows: std::collections::BTreeMap<usize, (usize, usize)> = Default::default();
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            sum += map[i];
            count += 1;
            let row = rows.entry(y).or_insert((x, x));
            *row = (row.0.min(x), row.1.max(x));
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let n = ny * w + nx;
                    if !seen[n] && map[n] > INK {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
        if count < 12 || sum / (count as f32) < BOX {
            continue;
        }
        let points: Vec<_> = rows
            .iter()
            .flat_map(|(&y, &(a, b))| {
                let (top, bottom) = (y as f32, y as f32 + 1.);
                [
                    [a as f32, top],
                    [b as f32 + 1., top],
                    [a as f32, bottom],
                    [b as f32 + 1., bottom],
                ]
            })
            .collect();
        let mut quad = smallest(&hull(points));
        if quad.width.min(quad.height) < 4. {
            continue;
        }
        // The map marks the core of the letters. Grow it back to their outline.
        let grow = quad.width * quad.height * UNCLIP / (2. * (quad.width + quad.height));
        quad.width += grow * 2.;
        quad.height += grow * 2.;
        found.push(quad);
        if found.len() == 200 {
            break;
        }
    }
    found
}

fn hull(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let mut hull: Vec<[f32; 2]> = Vec::new();
    for pass in 0..2 {
        let base = hull.len();
        let step = |hull: &mut Vec<[f32; 2]>, p: [f32; 2]| {
            while hull.len() >= base + 2 {
                let [a, b] = [hull[hull.len() - 2], hull[hull.len() - 1]];
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0. {
                    break;
                }
                hull.pop();
            }
            hull.push(p);
        };
        if pass == 0 {
            points.iter().for_each(|&p| step(&mut hull, p));
        } else {
            points.iter().rev().for_each(|&p| step(&mut hull, p));
        }
        hull.pop();
    }
    hull
}

/// The rectangle with the least area, read left to right. Text that is much taller
/// than wide is a vertical line and keeps its upright rectangle.
fn smallest(hull: &[[f32; 2]]) -> Quad {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let mut best = Quad::around(hull.iter().copied(), 0.);
    // The outline of one or two letters has no direction to go by.
    if best.width < best.height * 1.6 && best.height < best.width * 1.6 {
        return best;
    }
    for (i, a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        let mut angle = (b[1] - a[1]).atan2(b[0] - a[0]) % FRAC_PI_2;
        if angle > FRAC_PI_4 {
            angle -= FRAC_PI_2;
        } else if angle < -FRAC_PI_4 {
            angle += FRAC_PI_2;
        }
        let quad = Quad::around(hull.iter().copied(), angle);
        // A small gain is only the ragged edge of the map; prefer the level one.
        if quad.width * quad.height < best.width * best.height * 0.97 {
            best = quad;
        }
    }
    best
}

impl Quad {
    pub fn vertical(&self) -> bool {
        self.height > self.width * 1.3
    }
}

impl Recognizer {
    fn read(&mut self, picture: &Picture, quad: &Quad) -> Result<(String, f32)> {
        let vertical = quad.vertical();
        let (along, across) = if vertical {
            (quad.height, quad.width)
        } else {
            (quad.width, quad.height)
        };
        let width = ((LINE as f32 * along / across.max(1.)).ceil() as usize).clamp(16, 3200);
        let padded = width.max(320);
        let mut input = vec![0f32; LINE * padded * 3];
        for y in 0..LINE {
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32 - 0.5;
                let v = (y as f32 + 0.5) / LINE as f32 - 0.5;
                // A vertical line is laid on its side, first letter on the left.
                let [px, py] = if vertical {
                    quad.at(-v, u)
                } else {
                    quad.at(u, v)
                };
                let rgb = picture.sample(px - 0.5, py - 0.5);
                for c in 0..3 {
                    input[(c * LINE + y) * padded + x] = rgb[2 - c] / 127.5 - 1.;
                }
            }
        }
        let output = self.session.run(ort::inputs![TensorRef::from_array_view((
            [1, 3, LINE, padded],
            &input[..]
        ))?])?;
        let (shape, scores) = output[0].try_extract_tensor::<f32>()?;
        let classes = *shape.last().context("Unexpected text recognition output")? as usize;
        ensure!(
            classes == self.letters.len() + 2,
            "The OCR alphabet does not match its model"
        );
        let (mut text, mut sum, mut count) = (String::new(), 0., 0);
        let mut previous = 0;
        for step in scores.chunks_exact(classes) {
            let (best, &score) = step
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            if best != 0 && best != previous {
                text.push_str(self.letters.get(best - 1).map_or(" ", |s| s));
                sum += score;
                count += 1;
            }
            previous = best;
        }
        Ok((text, if count > 0 { sum / count as f32 } else { 0. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_stroke_gives_a_tilted_rectangle() {
        let (w, h) = (200, 120);
        let truth = Quad {
            center: [100., 60.],
            width: 120.,
            height: 20.,
            angle: 0.2,
        };
        let map: Vec<f32> = (0..w * h)
            .map(|i| {
                let [x, y] = truth.local([(i % w) as f32 + 0.5, (i / w) as f32 + 0.5]);
                if x.abs() < 60. && y.abs() < 10. {
                    0.9
                } else {
                    0.
                }
            })
            .collect();
        let found = quads(&map, w, h);
        assert_eq!(found.len(), 1);
        let q = found[0];
        assert!((q.angle - 0.2).abs() < 0.03, "{q:?}");
        assert!((q.center[0] - 100.).abs() < 1.5 && (q.center[1] - 60.).abs() < 1.5);
        // 120 x 20 grown by area * 1.4 / perimeter on every side.
        assert!(
            (q.width - 144.).abs() < 5. && (q.height - 44.).abs() < 5.,
            "{q:?}"
        );
        assert!(quads(&vec![0.1; w * h], w, h).is_empty());
    }

    #[test]
    fn a_single_letter_stays_level() {
        // Letters such as "令" or "公" are pointed, not tilted.
        let (w, h) = (100, 100);
        let map: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - 50., (i / w) as f32 - 50.);
                if x.abs() + y.abs() < 20. { 0.9 } else { 0. }
            })
            .collect();
        assert_eq!(quads(&map, w, h)[0].angle, 0.);
    }

    #[test]
    #[ignore = "requires VRCLT_OCR_DIR with the PP-OCR models and VRCLT_OCR_PNG"]
    fn reads_a_picture() {
        let dir = std::path::PathBuf::from(std::env::var_os("VRCLT_OCR_DIR").unwrap());
        let image = image::open(std::env::var_os("VRCLT_OCR_PNG").unwrap())
            .unwrap()
            .to_rgb8();
        let picture = Picture {
            width: image.width() as usize,
            height: image.height() as usize,
            rgb: image.into_raw(),
        };
        let mut reader = Reader::open(&dir).unwrap();
        for _ in 0..2 {
            let started = std::time::Instant::now();
            let lines = reader.read(&picture).unwrap();
            println!("{} lines in {:?}", lines.len(), started.elapsed());
            for l in &lines {
                println!("{:?} {:?}", l.text, l.quad);
            }
            assert!(!lines.is_empty());
        }
    }
}

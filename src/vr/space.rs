//! Where something seen by both eyes is in the room.
use super::placement::Pose;
use crate::sight::ocr::{Picture, Quad};

type V3 = [f32; 3];
fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V3) -> Option<V3> {
    let n = dot(a, a).sqrt();
    (n > 1e-5).then(|| a.map(|v| v / n))
}

/// What one eye saw. The picture may be the middle part of its view.
pub struct Eye {
    pub picture: Picture,
    /// Slopes of the view at the picture's left, right, top and bottom edges;
    /// up is positive.
    pub slopes: [f32; 4],
    /// From this eye to the room.
    pub pose: Pose,
}
impl Eye {
    /// The point `depth` metres in front of the eye's plane at a place in the picture.
    fn point(&self, [x, y]: [f32; 2], depth: f32) -> V3 {
        let [left, right, top, bottom] = self.slopes;
        let sx = left + (right - left) * x / self.picture.width as f32;
        let sy = top + (bottom - top) * y / self.picture.height as f32;
        self.pose.offset([sx * depth, sy * depth, -depth]).pos()
    }
    /// Whether a place is inside the picture.
    pub fn shows(&self, [x, y]: [f32; 2]) -> bool {
        (0. ..self.picture.width as f32).contains(&x)
            && (0. ..self.picture.height as f32).contains(&y)
    }
    /// Where a point of the room is in the picture.
    pub fn project(&self, p: V3) -> Option<[f32; 2]> {
        let [x, y, z] = self.pose.inverse().offset(p).pos();
        if z > -0.05 {
            return None;
        }
        let [left, right, top, bottom] = self.slopes;
        Some([
            (x / -z - left) / (right - left) * self.picture.width as f32,
            (y / -z - top) / (bottom - top) * self.picture.height as f32,
        ])
    }
}

const NEAR: f32 = 0.3;
const FAR: f32 = 40.;
const STEPS: usize = 160;

/// How far away the part of `quad` from `from` to `to` (-0.5 to 0.5) is, found by
/// looking for the same picture in the other eye. None without a clear match.
fn depth(eye: &Eye, other: &Eye, quad: &Quad, from: f32, to: f32) -> Option<f32> {
    const N: usize = 28;
    const M: usize = 10;
    let places: Vec<[f32; 2]> = (0..N * M)
        .map(|i| {
            let u = ((i % N) as f32 + 0.5) / N as f32;
            let v = ((i / N) as f32 + 0.5) / M as f32 - 0.5;
            quad.at(from + (to - from) * u, v)
        })
        .collect();
    let own: Vec<f32> = places.iter().map(|&p| grey(&eye.picture, p)).collect();
    let score = |depth: f32| {
        let mut theirs = Vec::with_capacity(own.len());
        for &p in &places {
            let q = other.project(eye.point(p, depth))?;
            let inside = q[0] >= 0.
                && q[1] >= 0.
                && q[0] < other.picture.width as f32
                && q[1] < other.picture.height as f32;
            if !inside {
                return None;
            }
            theirs.push(grey(&other.picture, q));
        }
        Some(similar(&own, &theirs))
    };
    // Even steps in 1/depth are even steps in the picture.
    let at = |i: f32| 1. / (1. / FAR + (1. / NEAR - 1. / FAR) * i / (STEPS - 1) as f32);
    let scores: Vec<f32> = (0..STEPS)
        .map(|i| score(at(i as f32)).unwrap_or(-1.))
        .collect();
    let (best, &top) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if top < 0.7 {
        return None;
    }
    // Narrow in between the steps.
    let (mut low, mut high) = (best as f32 - 1., best as f32 + 1.);
    for _ in 0..12 {
        let third = (high - low) / 3.;
        let value = |i: f32| score(at(i.max(0.))).unwrap_or(-1.);
        if value(low + third) < value(high - third) {
            low += third;
        } else {
            high -= third;
        }
    }
    Some(at(((low + high) / 2.).max(0.)))
}
fn grey(picture: &Picture, [x, y]: [f32; 2]) -> f32 {
    let [r, g, b] = picture.sample(x - 0.5, y - 0.5);
    r * 0.299 + g * 0.587 + b * 0.114
}
/// Correlation of two sets of brightness, 1 for the same picture.
fn similar(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0., 0., 0.);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma).powi(2);
        bb += (y - mb).powi(2);
    }
    // Two plain areas say nothing about depth.
    if aa < n * 4. || bb < n * 4. {
        return -1.;
    }
    ab / (aa * bb).sqrt()
}

/// A surface in the room with its size in metres. X runs along the text, Y up.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub pose: Pose,
    pub width: f32,
    pub height: f32,
}
/// How far away a text is, if both eyes agree on it.
pub fn distance(eye: &Eye, other: &Eye, quad: &Quad) -> Option<f32> {
    depth(eye, other, quad, -0.5, 0.5)
}
/// Where the line of sight through a place in the picture meets a wall through `on`.
fn hit(eye: &Eye, place: [f32; 2], on: V3, normal: V3, usual: f32) -> V3 {
    let from = eye.pose.pos();
    let ray = sub(eye.point(place, 1.), from);
    let slope = dot(ray, normal);
    let t = if slope.abs() < 1e-4 {
        usual
    } else {
        (dot(sub(on, from), normal) / slope).clamp(0.1, FAR * 1.5)
    };
    std::array::from_fn(|i| from[i] + ray[i] * t)
}
/// Finds the surface a text is written on. Text is on upright surfaces: that is
/// what tells the tilt of the wall from the slant of the writing. `usual` is the
/// distance to assume when the eyes do not tell.
pub fn locate(eye: &Eye, other: &Eye, quad: &Quad, usual: f32) -> Surface {
    let eye_at = eye.pose.pos();
    let whole = distance(eye, other, quad);
    let halves = depth(eye, other, quad, -0.5, 0.)
        .zip(depth(eye, other, quad, 0., 0.5))
        .map(|(l, r)| {
            (
                eye.point(quad.at(-0.25, 0.), l),
                eye.point(quad.at(0.25, 0.), r),
            )
        });
    let distance = whole.unwrap_or(usual);
    let center = eye.point(quad.center, distance);
    let toward = unit(sub(eye_at, center)).unwrap_or([0., 0., 1.]);
    let along_view = unit(sub(
        eye.point(quad.at(0.5, 0.), distance),
        eye.point(quad.at(-0.5, 0.), distance),
    ))
    .unwrap_or([1., 0., 0.]);
    let up = [0., 1., 0.];
    // What an error of half a pixel between the eyes does to a distance. On a short
    // text it would turn the label at random.
    let apart = sub(other.pose.pos(), eye_at);
    let pixel = (eye.slopes[1] - eye.slopes[0]).abs() / eye.picture.width as f32;
    let blur = distance * distance * pixel * 0.5 / dot(apart, apart).sqrt().max(0.01);
    // Where the eyes do not tell, the wall is taken to face the viewer and to stand
    // upright. Leaning it towards the eyes would lay down whatever hangs high or low.
    // Only a text far above or below has to lean to be readable.
    let faces = Some([toward[0], 0., toward[2]])
        .filter(|_| toward[1].abs() < 0.75)
        .and_then(unit);
    let facing = faces.unwrap_or_else(|| {
        unit(sub(toward, along_view.map(|v| v * dot(toward, along_view)))).unwrap_or(toward)
    });
    let agree = |normal, on| {
        let (mut own, mut theirs) = (Vec::new(), Vec::new());
        for i in 0..32 * 10 {
            let u = ((i % 32) as f32 + 0.5) / 32. - 0.5;
            let v = ((i / 32) as f32 + 0.5) / 10. - 0.5;
            let place = quad.at(u, v);
            let there = other.project(hit(eye, place, on, normal, distance))?;
            own.push(grey(&eye.picture, place));
            theirs.push(grey(&other.picture, there));
        }
        Some(similar(&own, &theirs))
    };
    let slanted = halves.filter(|_| whole.is_some()).and_then(|(a, b)| {
        let span = sub(b, a);
        if dot(span, span).sqrt() < blur * 3. {
            return None;
        }
        let x = unit(span)?;
        let normal = unit(cross(x, up))?;
        // A surface seen almost edge-on could not have been read: a false match.
        if dot(normal, toward) < 0.4 || dot(x, along_view) < 0.2 {
            return None;
        }
        // Each half may have been matched wrongly. A real tilt makes the whole text
        // look more alike in both eyes than a wall that faces the viewer.
        let middle = std::array::from_fn(|i| (a[i] + b[i]) / 2.);
        let (tilted, flat) = (agree(normal, middle)?, agree(facing, center)?);
        (1. - tilted < (1. - flat) * 0.75).then_some((normal, middle))
    });
    let upright = slanted.is_some() || faces.is_some();
    let (normal, on) = slanted.unwrap_or((facing, center));
    let hit = |place| hit(eye, place, on, normal, distance);
    // Along the writing as it is seen, or level if it nearly is: the detector is not
    // sure of the slant of a short word, and the head may lean over.
    let seen = unit(sub(hit(quad.at(0.5, 0.)), hit(quad.at(-0.5, 0.)))).unwrap_or(along_view);
    let x = Some(cross(up, normal))
        .filter(|_| upright)
        .and_then(unit)
        .filter(|level| {
            let rise = dot(seen, cross(normal, *level)).abs();
            let along = dot(seen, *level);
            let long = (quad.width / quad.height.max(1.)).max(1.);
            along > 0.7 && rise / along * long < 0.4
        })
        .unwrap_or(seen);
    let y = cross(normal, x);
    let size = |a, b| {
        let d = sub(b, a);
        dot(d, d).sqrt()
    };
    let middle = hit(quad.center);
    Surface {
        pose: Pose(std::array::from_fn(|r| [x[r], y[r], normal[r], middle[r]])),
        width: size(hit(quad.at(-0.5, 0.)), hit(quad.at(0.5, 0.))),
        height: size(hit(quad.at(0., -0.5)), hit(quad.at(0., 0.5))),
    }
}
/// Whether both eyes show the same moment. When the head turned between the two
/// pictures, things sit higher or lower in one of them, which no distance explains.
pub fn same_moment(eye: &Eye, other: &Eye) -> bool {
    const ACROSS: usize = 6;
    const DOWN: usize = 5;
    const N: usize = 14;
    const M: usize = 7;
    const REACH: i32 = 14;
    let small = |e: &Eye| Eye {
        picture: crate::sight::reduced(&e.picture, 700).0,
        slopes: e.slopes,
        pose: e.pose,
    };
    let (eye, other) = (small(eye), small(other));
    let (w, h) = (eye.picture.width as f32, eye.picture.height as f32);
    let mut totals = [0f32; REACH as usize * 2 + 1];
    let mut used = 0;
    for i in 0..ACROSS * DOWN {
        let quad = Quad {
            center: [
                w * (0.2 + 0.7 * (i % ACROSS) as f32 / (ACROSS - 1) as f32),
                h * (0.15 + 0.7 * (i / ACROSS) as f32 / (DOWN - 1) as f32),
            ],
            width: 42.,
            height: 28.,
            angle: 0.,
        };
        let places: Vec<_> = (0..N * M)
            .map(|i| {
                quad.at(
                    ((i % N) as f32 + 0.5) / N as f32 - 0.5,
                    ((i / N) as f32 + 0.5) / M as f32 - 0.5,
                )
            })
            .collect();
        let own: Vec<f32> = places.iter().map(|&p| grey(&eye.picture, p)).collect();
        let mean = own.iter().sum::<f32>() / own.len() as f32;
        let spread = own.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / own.len() as f32;
        if spread < 64. {
            continue;
        }
        used += 1;
        let mut best = [-1f32; REACH as usize * 2 + 1];
        for step in 0..STEPS / 2 {
            let near = step as f32 / (STEPS / 2 - 1) as f32;
            let depth = 1. / (1. / FAR + (1. / NEAR - 1. / FAR) * near);
            let Some(there) = places
                .iter()
                .map(|&p| other.project(eye.point(p, depth)))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            if there
                .iter()
                .any(|q| q[0] < 0. || q[0] >= w.min(other.picture.width as f32))
            {
                continue;
            }
            for (i, best) in best.iter_mut().enumerate() {
                let up = (i as i32 - REACH) as f32;
                let theirs: Vec<f32> = there
                    .iter()
                    .map(|q| grey(&other.picture, [q[0], q[1] + up]))
                    .collect();
                *best = best.max(similar(&own, &theirs));
            }
        }
        for (total, best) in totals.iter_mut().zip(best) {
            *total += best;
        }
    }
    let level = REACH as usize;
    let straight = totals[level - 1..=level + 1]
        .iter()
        .copied()
        .fold(f32::MIN, f32::max);
    let shifted = totals.iter().copied().fold(f32::MIN, f32::max);
    // A scene without detail says nothing.
    used < 3 || shifted - straight < 0.06 * used as f32
}
/// Looks for a text again in a later picture, near where it was. `quad` is its place
/// in `before`, `surface` its place in the room.
pub fn again(before: &Eye, quad: &Quad, surface: &Surface, now: &Eye) -> Option<Quad> {
    const N: usize = 40;
    const M: usize = 10;
    let place = |u: f32, v: f32| {
        now.project(
            surface
                .pose
                .offset([u * surface.width, -v * surface.height, 0.])
                .pos(),
        )
    };
    let mut own = Vec::with_capacity(N * M);
    let mut there = Vec::with_capacity(N * M);
    for i in 0..N * M {
        let u = ((i % N) as f32 + 0.5) / N as f32 - 0.5;
        let v = ((i / N) as f32 + 0.5) / M as f32 - 0.5;
        own.push(grey(&before.picture, quad.at(u, v)));
        there.push(place(u, v)?);
    }
    let score = |x: f32, y: f32| {
        let theirs: Vec<f32> = there
            .iter()
            .map(|q| grey(&now.picture, [q[0] + x, q[1] + y]))
            .collect();
        similar(&own, &theirs)
    };
    let reach = (quad.height.min(quad.width) * 1.5).clamp(12., 90.);
    let mut best = (score(0., 0.), 0., 0.);
    let mut step = (quad.height.min(quad.width) / 14.).clamp(1., 4.);
    let around = (reach / step) as i32;
    for y in -around..=around {
        for x in -around..=around {
            let (x, y) = (x as f32 * step, y as f32 * step);
            let s = score(x, y);
            if s > best.0 {
                best = (s, x, y);
            }
        }
    }
    while step > 0.3 {
        step /= 2.;
        let (_, cx, cy) = best;
        for (x, y) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
            let (x, y) = (cx + x * step, cy + y * step);
            let s = score(x, y);
            if s > best.0 {
                best = (s, x, y);
            }
        }
    }
    if best.0 < 0.55 {
        return None;
    }
    let corners = [(-0.5, 0.), (0.5, 0.), (0., -0.5), (0., 0.5)].map(|(u, v)| place(u, v));
    let [Some(a), Some(b), Some(top), Some(bottom)] = corners else {
        return None;
    };
    let shifted = |p: [f32; 2]| [p[0] + best.1, p[1] + best.2];
    Some(Quad::around(
        [a, b, top, bottom].map(shifted),
        (b[1] - a[1]).atan2(b[0] - a[0]),
    ))
}
impl Surface {
    /// Whether a place in an eye's picture shows this surface.
    pub fn covers(&self, eye: &Eye, [x, y]: [f32; 2]) -> bool {
        let ray = sub(eye.point([x, y], 1.), eye.pose.pos());
        let normal = [self.pose.0[0][2], self.pose.0[1][2], self.pose.0[2][2]];
        let slope = dot(ray, normal);
        if slope.abs() < 1e-4 {
            return false;
        }
        let t = dot(sub(self.pose.pos(), eye.pose.pos()), normal) / slope;
        let hit = std::array::from_fn(|i| eye.pose.pos()[i] + ray[i] * t);
        let [u, v, _] = self.pose.inverse().offset(hit).pos();
        t > 0. && u.abs() <= self.width / 2. && v.abs() <= self.height / 2.
    }
}

/// How well a found surface agrees with the other eye, for measuring on a headset.
#[cfg(test)]
pub fn report(eye: &Eye, other: &Eye, quad: &Quad, found: &Surface) -> String {
    let places: Vec<_> = (0..40 * 12)
        .map(|i| {
            quad.at(
                ((i % 40) as f32 + 0.5) / 40. - 0.5,
                ((i / 40) as f32 + 0.5) / 12. - 0.5,
            )
        })
        .collect();
    let own: Vec<f32> = places.iter().map(|&p| grey(&eye.picture, p)).collect();
    // A free search, knowing nothing about the lenses.
    let far = other
        .project(eye.point(quad.center, 1000.))
        .unwrap_or_default();
    let (fx, fy) = (
        (far[0] - quad.center[0]) as i32,
        (far[1] - quad.center[1]) as i32,
    );
    let mut best = (-1., 0, 0);
    let coarse = (-20..=20).flat_map(|y| (-130..=130).map(move |x| (fx - 200 + x * 3, fy + y * 3)));
    for pass in 0..2 {
        let (_, cx, cy) = best;
        let fine = (-3..=3).flat_map(move |y| (-3..=3).map(move |x| (cx + x, cy + y)));
        let places_to_try: Vec<(i32, i32)> = if pass == 0 {
            coarse.clone().collect()
        } else {
            fine.collect()
        };
        for (dx, dy) in places_to_try {
            let theirs: Vec<f32> = places
                .iter()
                .map(|p| grey(&other.picture, [p[0] + dx as f32, p[1] + dy as f32]))
                .collect();
            let s = similar(&own, &theirs);
            if s > best.0 {
                best = (s, dx, dy);
            }
        }
    }
    let there = other.project(found.pose.pos()).unwrap_or_default();
    let d = |a, b| depth(eye, other, quad, a, b);
    format!(
        "free {:.2} ({}, {}) | far ({:.1}, {:.1}) label ({:.1}, {:.1}) | depth {:?} {:?} {:?} size {:.2}x{:.2} yaw {:.0}",
        best.0,
        best.1,
        best.2,
        far[0] - quad.center[0],
        far[1] - quad.center[1],
        there[0] - quad.center[0],
        there[1] - quad.center[1],
        d(-0.5, 0.5),
        d(-0.5, 0.),
        d(0., 0.5),
        found.width,
        found.height,
        found.pose.0[0][2].atan2(found.pose.0[2][2]).to_degrees(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a textured sign, and a wall behind it, as an eye would see them.
    fn see(pose: Pose, sign: &Surface) -> Eye {
        let (width, height) = (900, 900);
        let mut eye = Eye {
            picture: Picture {
                width,
                height,
                rgb: vec![90; width * height * 3],
            },
            slopes: [-0.8, 0.8, 0.8, -0.8],
            pose,
        };
        for y in 0..height {
            for x in 0..width {
                let place = [x as f32 + 0.5, y as f32 + 0.5];
                if !sign.covers(&eye, place) {
                    continue;
                }
                let from = eye.pose.pos();
                let ray = sub(eye.point(place, 1.), from);
                let n = std::array::from_fn(|r| sign.pose.0[r][2]);
                let t = dot(sub(sign.pose.pos(), from), n) / dot(ray, n);
                let p = std::array::from_fn(|i| from[i] + ray[i] * t);
                let [u, v, _] = sign.pose.inverse().offset(p).pos();
                // Irregular strokes, soft like real letters.
                let ink = (u * 61.).sin() + (u * 23. + v * 40.).sin() + (v * 90. + u * 7.).cos();
                let value = (128. + ink * 40.) as u8;
                eye.picture.rgb[(y * width + x) * 3..][..3].fill(value);
            }
        }
        eye
    }
    fn turned(yaw: f32, roll: f32, at: V3) -> Pose {
        let (s, c) = yaw.to_radians().sin_cos();
        let (sr, cr) = roll.to_radians().sin_cos();
        Pose([[c, 0., s, 0.], [0., 1., 0., 0.], [-s, 0., c, 0.]])
            .compose(Pose([
                [cr, -sr, 0., 0.],
                [sr, cr, 0., 0.],
                [0., 0., 1., 0.],
            ]))
            .at(at)
    }

    #[test]
    fn a_sign_is_found_where_it_hangs() {
        for (yaw, roll, at) in [
            (0., 0., [0.2, 1.7, -2.]),
            (40., 0., [-0.8, 1.5, -2.5]),
            (-35., 8., [0.5, 1.9, -1.5]),
        ] {
            let sign = Surface {
                pose: turned(yaw, roll, at),
                width: 0.8,
                height: 0.2,
            };
            // A tilted head, away from the origin, with eyes 64 mm apart.
            let head = turned(5., 4., [0.1, 1.6, 0.1]);
            let [left, right] = [-0.032, 0.032].map(|x| see(head.offset([x, 0., 0.]), &sign));
            let corners = [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)].map(|(u, v)| {
                let p = sign.pose.offset([u * 0.8, v * 0.2, 0.]).pos();
                left.project(p).unwrap()
            });
            let angle = (corners[1][1] + corners[2][1] - corners[0][1] - corners[3][1])
                .atan2(corners[1][0] + corners[2][0] - corners[0][0] - corners[3][0]);
            // As the text detector would: the middle of the four sides.
            let mid = |a: usize, b: usize| {
                [
                    (corners[a][0] + corners[b][0]) / 2.,
                    (corners[a][1] + corners[b][1]) / 2.,
                ]
            };
            let quad = Quad::around([mid(0, 1), mid(1, 2), mid(2, 3), mid(3, 0)], angle);
            let found = locate(&left, &right, &quad, 2.);
            let off = sub(found.pose.pos(), at);
            assert!(dot(off, off).sqrt() < 0.12, "{yaw}: {off:?}");
            for axis in 0..3 {
                let a = std::array::from_fn(|r| found.pose.0[r][axis]);
                let b = std::array::from_fn(|r| sign.pose.0[r][axis]);
                assert!(dot(a, b) > 0.985, "{yaw}: axis {axis} {a:?} {b:?}");
            }
            assert!((found.width - 0.8).abs() < 0.08, "{yaw}: {}", found.width);
            assert!((found.height - 0.2).abs() < 0.05, "{yaw}: {}", found.height);
            assert!(found.covers(&left, quad.center));
        }
    }

    #[test]
    fn pictures_of_two_moments_are_told_apart() {
        let sign = Surface {
            pose: turned(10., 0., [0., 1.6, -1.5]),
            width: 2.,
            height: 1.6,
        };
        let eyes = |later: f32| {
            let head = turned(0., 0., [0., 1.6, 0.]);
            let left = see(head.offset([-0.032, 0., 0.]), &sign);
            // The right eye is drawn with the head turned a little further, while
            // everybody believes it was where it had been.
            let moved = head.offset([0.032, 0., 0.]).compose(Pose::pitch(later));
            let mut right = see(moved, &sign);
            right.pose = head.offset([0.032, 0., 0.]);
            (left, right)
        };
        let (left, right) = eyes(0.);
        assert!(same_moment(&left, &right));
        let (left, right) = eyes(1.2);
        assert!(!same_moment(&left, &right));
    }

    #[test]
    fn a_text_that_moved_is_followed() {
        let sign = |x: f32, y: f32| Surface {
            pose: turned(15., 0., [x, y, -1.5]),
            width: 0.6,
            height: 0.12,
        };
        let head = turned(0., 0., [0., 1.6, 0.]);
        let look = |head: Pose, sign: &Surface| {
            [-0.032, 0.032].map(|x| see(head.offset([x, 0., 0.]), sign))
        };
        let was = sign(0.1, 1.6);
        let [left, _] = look(head, &was);
        let place = |eye: &Eye, s: &Surface| {
            let [a, b, c, d] = [[-0.3, 0.], [0.3, 0.], [0., 0.06], [0., -0.06]]
                .map(|[x, y]| eye.project(s.pose.offset([x, y, 0.]).pos()).unwrap());
            Quad::around([a, b, c, d], (b[1] - a[1]).atan2(b[0] - a[0]))
        };
        let quad = place(&left, &was);
        // The head and the sign have both moved a little.
        let is = sign(0.13, 1.62);
        let [now, other] = look(turned(3., 1., [0.03, 1.61, 0.02]), &is);
        let found = again(&left, &quad, &was, &now).unwrap();
        let expected = place(&now, &is);
        for i in 0..2 {
            assert!(
                (found.center[i] - expected.center[i]).abs() < 3.,
                "{found:?} {expected:?}"
            );
        }
        let at = sub(locate(&now, &other, &found, 2.).pose.pos(), is.pose.pos());
        assert!(dot(at, at).sqrt() < 0.05, "{at:?}");
        // Gone altogether.
        let [now, _] = look(head, &sign(3., 1.6));
        assert!(again(&left, &quad, &was, &now).is_none());
    }

    #[test]
    fn without_a_match_the_label_faces_the_viewer() {
        let blank = |x: f32| Eye {
            picture: Picture {
                width: 100,
                height: 100,
                rgb: vec![70; 30_000],
            },
            slopes: [-1., 1., 1., -1.],
            pose: Pose::IDENTITY.at([x, 0., 0.]),
        };
        let quad = Quad {
            center: [50., 50.],
            width: 20.,
            height: 5.,
            angle: 0.,
        };
        let found = locate(&blank(0.), &blank(0.064), &quad, 2.);
        assert!((found.pose.pos()[2] + 2.).abs() < 0.01);
        assert!((found.pose.0[2][2] - 1.).abs() < 0.01);
        assert!((found.width - 0.8).abs() < 0.01 && (found.height - 0.2).abs() < 0.01);
    }

    #[test]
    fn a_label_stands_upright_where_the_eyes_do_not_agree() {
        let blank = |x: f32| Eye {
            picture: Picture {
                width: 1000,
                height: 1000,
                rgb: vec![70; 3_000_000],
            },
            slopes: [-1., 1., 1., -1.],
            pose: Pose::IDENTITY.at([x, 1.6, 0.]),
        };
        // A sign well below the eyes, and a single letter with the head leaning over.
        for (center, roll) in [([500., 800.], 0.), ([500., 200.], 0.), ([500., 700.], 12.)] {
            let quad = Quad {
                center,
                width: if roll > 0. { 40. } else { 200. },
                height: 40.,
                angle: 0.,
            };
            let [mut a, mut b] = [blank(0.), blank(0.064)];
            for eye in [&mut a, &mut b] {
                let at = eye.pose.pos();
                eye.pose = turned(0., roll, at);
            }
            let found = locate(&a, &b, &quad, 2.);
            assert!(found.pose.0[1][1] > 0.995, "{center:?}: {:?}", found.pose);
            // It still covers the text it stands for.
            let middle = a.project(found.pose.pos()).unwrap();
            assert!((middle[0] - center[0]).abs() < 1. && (middle[1] - center[1]).abs() < 1.);
        }
    }

    #[test]
    fn a_grainy_picture_does_not_turn_a_label_away() {
        let mut turned_away = vec![];
        // Pictures on which the halves alone gave 26 to 58 degrees.
        for seed in 0..6u32 {
            let sign = Surface {
                pose: turned(0., 0., [0.1, 1.5, -2.2]),
                width: 0.4,
                height: 0.08,
            };
            let head = turned(0., 0., [0., 1.6, 0.]);
            let mut state = seed * 7919 + 1;
            let [left, right] = [-0.032, 0.032].map(|x| {
                let mut eye = see(head.offset([x, 0., 0.]), &sign);
                for v in &mut eye.picture.rgb {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    *v = (f32::from(*v) + ((state >> 24) as f32 - 128.) * 0.55).clamp(0., 255.)
                        as u8;
                }
                eye
            });
            let [a, b, c, d] = [[-0.2, 0.], [0.2, 0.], [0., 0.04], [0., -0.04]]
                .map(|[x, y]| left.project(sign.pose.offset([x, y, 0.]).pos()).unwrap());
            let found = locate(&left, &right, &Quad::around([a, b, c, d], 0.), 2.);
            let yaw = found.pose.0[0][2].atan2(found.pose.0[2][2]).to_degrees();
            if yaw.abs() > 25. {
                turned_away.push(yaw.round());
            }
        }
        assert!(turned_away.is_empty(), "{turned_away:?}");
    }
}

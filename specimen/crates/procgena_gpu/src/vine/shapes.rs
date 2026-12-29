//! The outlines of the leaves and flowers of hanging and climbing plants, and the triangles cut
//! from them. A leaf is 1 long. Its tip points along y, and x runs across it. A flower is seen
//! from the front, with its middle at (0, 0.5) and its petals within 0.5 of that. After
//! ProcThreeTree 2.31.0, `hanging/texture.js`; see `flora/LICENSE-TreeGen`.

use glam::{Vec2, vec2};
use procgena_flora::vine::{FlowerForm, VineTraits};
use std::f32::consts::TAU;

/// How far the outline of a flower may be from the real one, at each level of detail.
const PETAL_TOLERANCE: [f32; 3] = [0.022, 0.12, 0.16];
/// Leaves shorter than this, in metres, have simpler blades. A vine has very many of them.
const TINY: f32 = 0.03;

/// The points that half a blade keeps of the outline of its leaf, at a level of detail.
fn half_blade(traits: &VineTraits, detail: usize) -> Vec<Vec2> {
    if detail == 0 {
        let outline = margin(traits);
        return if traits.size < TINY {
            widest(&outline, 8)
        } else {
            simplified(&outline, 0.012)
        };
    }

    // Lower levels have no teeth. A few points are enough for a leaf without lobes. Others may be
    // 6 mm off, within limits.
    let runs = smooth_margin(traits);
    let outline = runs.concat();
    if runs.len() == 1 {
        return widest(&outline, 4);
    }
    let most = 0.13;
    let tolerance = [most, (0.006 / traits.size).clamp(0.062, most), most][detail];
    simplified(&outline, tolerance)
}

/// The right half of the outline of a leaf, from the tip to the stalk, with its teeth. The left
/// half mirrors it.
pub(super) fn margin(traits: &VineTraits) -> Vec<Vec2> {
    let runs = smooth_margin(traits);
    let mut out: Vec<Vec2> = if traits.teeth > 0.0 {
        runs.iter().flat_map(|run| toothed(traits, run)).collect()
    } else {
        runs.iter()
            .flat_map(|run| run[..run.len() - 1].iter().copied())
            .collect()
    };
    out.extend(runs.last().and_then(|run| run.last()));
    out
}

/// The outline without teeth, rounded between its sharp corners: a run of points from each corner
/// to the next.
fn smooth_margin(traits: &VineTraits) -> Vec<Vec<Vec2>> {
    const STEPS: u8 = 8;
    let points = traits.outline;
    let last = points.len() - 1;
    let place = |i: usize| vec2(points[i][0] * traits.widen, points[i][1]);
    let mut runs = vec![];
    let mut run = vec![];
    for i in 0..last {
        // A Catmull-Rom spline that stops at corners.
        let [b, c] = [place(i), place(i + 1)];
        let a = if points[i][2] > 0.0 || i == 0 {
            b
        } else {
            place(i - 1)
        };
        let ends = points[i + 1][2] > 0.0 || i + 1 == last;
        let d = if ends { c } else { place(i + 2) };
        run.extend((0..STEPS).map(|k| {
            let t = f32::from(k) / f32::from(STEPS);
            let p = b.catmull(a, c, d, t);
            vec2(p.x.max(0.0), p.y)
        }));
        if ends {
            run.push(c);
            runs.push(std::mem::take(&mut run));
        }
    }
    runs
}

/// Cuts teeth that point to the tip into a run of the outline. Leaves out its last point.
fn toothed(traits: &VineTraits, run: &[Vec2]) -> Vec<Vec2> {
    // Leaflets have few, coarse teeth.
    let wide = if traits.fingers > 1 { 0.2 } else { 0.13 };
    let length: f32 = run.windows(2).map(|w| w[0].distance(w[1])).sum();
    let teeth = (length / wide).round().max(1.0);

    // The point at a distance along the run, moved outwards.
    let place = |far: f32, out: f32| {
        let mut left = far;
        for w in run.windows(2) {
            let own = w[0].distance(w[1]);
            if left <= own {
                let way = (w[1] - w[0]).normalize_or_zero();
                let p = w[0].lerp(w[1], left / own.max(1e-6));
                // The rim is smooth around the tip and the stalk.
                let out = if (0.12..0.95).contains(&p.y) {
                    out
                } else {
                    0.0
                };
                let p = p + out * traits.teeth * vec2(-way.y, way.x);
                return vec2(p.x.max(0.0), p.y);
            }
            left -= own;
        }
        run[run.len() - 1]
    };
    (0..teeth as u8)
        .flat_map(|i| {
            let at = f32::from(i);
            let notch = if i == 0 { 0.0 } else { -0.6 };
            [(at, notch), (at + 0.3, 1.0)]
        })
        .map(|(at, out)| place(at * length / teeth, out))
        .collect()
}

trait Spline {
    /// The point at `t` between this point and `c` on a Catmull-Rom spline through `a`, this
    /// point, `c` and `d`.
    fn catmull(self, a: Vec2, c: Vec2, d: Vec2, t: f32) -> Vec2;
}
impl Spline for Vec2 {
    fn catmull(self, a: Vec2, c: Vec2, d: Vec2, t: f32) -> Vec2 {
        let b = self;
        0.5 * (2.0 * b
            + (c - a) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
            + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    }
}

/// Keeps the points of `path` that it needs to stay within `tolerance`, its ends included.
fn simplified(path: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    let [first, .., last] = path else {
        return path.to_vec();
    };
    let way = *last - *first;
    let off = |p: Vec2| {
        let t = ((p - *first).dot(way) / way.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(*first + way * t)
    };
    let (at, far) =
        path.iter()
            .enumerate()
            .map(|(i, p)| (i, off(*p)))
            .fold(
                (0, 0.0),
                |best, own| if own.1 > best.1 { own } else { best },
            );
    if far <= tolerance {
        return vec![*first, *last];
    }
    let mut kept = simplified(&path[..=at], tolerance);
    kept.pop();
    kept.extend(simplified(&path[at..], tolerance));
    kept
}

/// The `count` points of `path`, its ends included, that enclose the largest area. `path` runs
/// clockwise and has at least `count` points.
fn widest(path: &[Vec2], count: usize) -> Vec<Vec2> {
    // For each number of steps and each point: the largest area up to that point, and the point
    // before it.
    let area = |i: usize, j: usize| path[j].perp_dot(path[i]);
    let mut best = vec![vec![(f32::NEG_INFINITY, 0); path.len()]; count];
    best[0][0].0 = 0.0;
    for step in 1..count {
        for j in step..path.len() {
            best[step][j] = (step - 1..j)
                .map(|i| (best[step - 1][i].0 + area(i, j), i))
                .fold((f32::NEG_INFINITY, 0), |a, b| if b.0 > a.0 { b } else { a });
        }
    }

    // Walk back from the last point.
    let mut at = path.len() - 1;
    let mut kept = vec![path[at]];
    for step in (1..count).rev() {
        at = best[step][at].1;
        kept.push(path[at]);
    }
    kept.reverse();
    kept
}

/// The triangles of a leaf blade at a level of detail, from 0 (full) to 2, as three corners each.
/// They face the viewer when x points right and y points up, and none crosses the midrib.
pub(super) fn blade(traits: &VineTraits, detail: usize) -> Vec<[Vec2; 3]> {
    // The right half: down the margin, then back up along the midrib.
    let mut half = half_blade(traits, detail);
    let [tip, stalk] = [half[0], half[half.len() - 1]];
    if detail == 0 && traits.size >= TINY {
        // The blade also bends along its midrib.
        half.extend([0.4, 0.72].map(|t| stalk.lerp(tip, t)));
    }
    mirrored(&triangulated(&half))
}

/// The triangles of the right half of a leaf, and those of its left half.
fn mirrored(right: &[[Vec2; 3]]) -> Vec<[Vec2; 3]> {
    let flip = |t: &[Vec2; 3]| [t[0], t[2], t[1]].map(|p| vec2(-p.x, p.y));
    let left: Vec<_> = right.iter().map(flip).collect();
    [right, &left].concat()
}

/// The triangles of a plant's flower at a level of detail, or of one of its bracts. They face the
/// viewer, like those of [`blade`].
pub(super) fn flower(traits: &VineTraits, form: FlowerForm, detail: usize) -> Vec<[Vec2; 3]> {
    if form == FlowerForm::Bracts {
        // A papery leaf. There are many, so it is simpler than a green one.
        let margin = smooth_margin(traits).concat();
        let tolerance = [0.03, 0.1, 0.2][detail];
        return mirrored(&triangulated(&simplified(&margin, tolerance)));
    }

    // One petal, from the middle up its left side, around its rim and back down.
    const STEPS: u8 = 12;
    let petal = Petal(form);
    let point = |r: f32, s: f32| (r, s);
    let top = (1..=200u8)
        .map(|i| f32::from(i) / 400.0)
        .find(|r| petal.rim(-petal.half(*r)) <= *r && petal.rim(petal.half(*r)) <= *r)
        .unwrap_or(0.5);
    let steps = |n: u8| (0..=n).map(move |i| f32::from(i) / f32::from(n));
    let side: Vec<_> = steps(STEPS)
        .map(|t| t * top)
        .filter(|r| *r < petal.rim(-petal.half(*r)))
        .map(|r| point(r, -petal.half(r)))
        .collect();
    let wide = petal.half(top);
    let rim = steps(STEPS).map(|t| (2.0 * t - 1.0) * wide);
    let rim = rim.map(|s| point(petal.rim(s), s));
    let back = steps(STEPS)
        .map(|t| (1.0 - t) * top)
        .filter(|r| *r < petal.rim(petal.half(*r)))
        .map(|r| point(r, petal.half(r)));
    let outline: Vec<_> = side.into_iter().chain(rim).chain(back).collect();

    // Five of them.
    let mut out = vec![];
    for k in 0..5u8 {
        let place = |&(r, s): &(f32, f32)| {
            let a = (f32::from(k) + 0.5 * (s + 1.0)) * TAU / 5.0 + petal.twist() * r;
            vec2(r * a.sin(), 0.5 + r * a.cos())
        };
        let mut path: Vec<_> = outline.iter().map(place).collect();
        path = simplified(&path, PETAL_TOLERANCE[detail]);
        // The path ends where it starts.
        path.pop();
        out.extend(triangulated(&path));
    }
    out
}

/// The shape of one of five petals. `s` runs across it, from -1 to 1, and `r` is the distance
/// from the middle of the flower.
struct Petal(FlowerForm);

impl Petal {
    /// How far the petal reaches.
    fn rim(&self, s: f32) -> f32 {
        let q = s.abs();
        match self.0 {
            FlowerForm::Trumpet => 0.485 * (0.985 - 0.075 * q.powi(3)),
            FlowerForm::Petals => 0.48 * (1.0 - 0.34 * q.powf(2.4)) - 0.02 * smooth(0.25, 0.0, q),
            FlowerForm::Pinwheel => 0.48 * (0.91 + 0.11 * s),
            FlowerForm::Cup | FlowerForm::Bracts => 0.48 * (1.0 - 0.36 * q.powf(1.6)),
        }
    }
    /// Half its width, as a share of a fifth of the circle.
    fn half(&self, r: f32) -> f32 {
        match self.0 {
            FlowerForm::Trumpet => 1.0,
            FlowerForm::Petals => 0.76 * smooth(0.0, 0.3, r) + 0.16,
            FlowerForm::Pinwheel => 0.42 + 0.4 * smooth(0.08, 0.4, r),
            FlowerForm::Cup | FlowerForm::Bracts => 0.93,
        }
    }
    /// How far it turns on its way out.
    fn twist(&self) -> f32 {
        if self.0 == FlowerForm::Pinwheel {
            1.15
        } else {
            0.0
        }
    }
}

/// From 0 at `a` to 1 at `b`, which may be below `a`.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Splits a polygon that runs clockwise into triangles that run anticlockwise, with the shortest
/// sides that it can find.
fn triangulated(polygon: &[Vec2]) -> Vec<[Vec2; 3]> {
    let n = polygon.len();
    let area = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);

    // The least total length of the sides inside the part from corner i to corner j, and the
    // third corner of the triangle on the side between those two.
    let mut best = vec![vec![(0.0_f32, 0); n]; n];
    for span in 2..n {
        for i in 0..n - span {
            let j = i + span;
            best[i][j] = (i + 1..j)
                .map(|k| {
                    let [a, b, c] = [polygon[i], polygon[k], polygon[j]];
                    let own = a.distance(b) + b.distance(c);
                    let folds = area(a, b, c) > -1e-6;
                    let penalty = if folds { 1e3 } else { 0.0 };
                    (best[i][k].0 + best[k][j].0 + own + penalty, k)
                })
                .fold((f32::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a });
        }
    }

    // Walk back through the choices.
    let mut out = vec![];
    let mut parts = vec![(0, n - 1)];
    while let Some((i, j)) = parts.pop() {
        if j - i < 2 {
            continue;
        }
        let k = best[i][j].1;
        out.push([polygon[i], polygon[j], polygon[k]]);
        parts.extend([(i, k), (k, j)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_flora::vine::VinePlant;

    fn area(triangles: &[[Vec2; 3]]) -> f32 {
        let own = |t: &[Vec2; 3]| (t[1] - t[0]).perp_dot(t[2] - t[0]) / 2.0;
        triangles.iter().map(own).sum()
    }

    #[test]
    fn blades_cover_their_leaves_without_folds() {
        for plant in VinePlant::ALL {
            let traits = plant.traits();
            let outline = margin(traits);
            let whole: f32 = outline
                .windows(2)
                .map(|w| -w[0].perp_dot(w[1]))
                .sum::<f32>()
                .abs();
            let mut counts = vec![];
            for (detail, loss) in [0.04, 0.2, 0.35].into_iter().enumerate() {
                let blade = blade(traits, detail);
                for t in &blade {
                    let own = area(&[*t]);
                    assert!(own > 0.0, "{} folds at level {detail}: {t:?}", traits.name);
                    let sides = t.map(|p| p.x);
                    assert!(
                        sides.iter().all(|x| *x >= 0.0) || sides.iter().all(|x| *x <= 0.0),
                        "{} crosses its midrib",
                        traits.name
                    );
                }
                let off = (area(&blade) / whole - 1.0).abs();
                assert!(off < loss, "{} level {detail} is off by {off}", traits.name);
                counts.push(blade.len());
            }
            assert!(counts[0] <= 60, "{} has {counts:?} triangles", traits.name);
            assert!(
                3 * counts[1] <= counts[0] + 6 && counts[1] >= counts[2],
                "{}: {counts:?}",
                traits.name
            );
        }
    }

    #[test]
    fn flowers_have_five_petals_without_folds() {
        for plant in VinePlant::ALL {
            let traits = plant.traits();
            let Some(own) = traits.flower else { continue };
            let mut last = usize::MAX;
            for detail in 0..3 {
                let shape = flower(traits, own.form, detail);
                assert!(shape.len() <= last, "{} level {detail}", traits.name);
                last = shape.len();
                for t in &shape {
                    assert!(area(&[*t]) > 0.0, "{} level {detail}: {t:?}", traits.name);
                    for p in t {
                        assert!(p.x.abs() <= 0.5 && (0.0..=1.0).contains(&p.y), "{p}");
                    }
                }
                // Between a narrow star and a full disc.
                let size = area(&shape);
                assert!((0.15..0.8).contains(&size), "{} is {size}", traits.name);
            }
        }
    }
}

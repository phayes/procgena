//! The outlines of the leaves of hanging and climbing plants, and the blades cut from them. A
//! leaf is 1 long. Its tip points along y, and x runs across it. After ProcThreeTree 2.31.0,
//! `hanging/texture.js`; see `flora/LICENSE-TreeGen`.

use glam::{Vec2, vec2};
use procgena_flora::vine::VineTraits;

/// How far the outline of a blade may be from the leaf's, at each level of detail.
const TOLERANCE: [f32; 3] = [0.012, 0.05, 0.12];

/// The right half of the outline of a leaf, from the tip to the stalk, rounded between its sharp
/// corners. The left half mirrors it.
pub(super) fn margin(traits: &VineTraits) -> Vec<Vec2> {
    const STEPS: u8 = 8;
    let points = traits.outline;
    let last = points.len() - 1;
    let place = |i: usize| vec2(points[i][0] * traits.widen, points[i][1]);
    let mut out = vec![];
    for i in 0..last {
        // A Catmull-Rom spline that stops at corners.
        let [b, c] = [place(i), place(i + 1)];
        let a = if points[i][2] > 0.0 || i == 0 {
            b
        } else {
            place(i - 1)
        };
        let d = if points[i + 1][2] > 0.0 || i + 1 == last {
            c
        } else {
            place(i + 2)
        };
        out.extend((0..STEPS).map(|k| {
            let t = f32::from(k) / f32::from(STEPS);
            let p = b.catmull(a, c, d, t);
            vec2(p.x.max(0.0), p.y)
        }));
    }
    out.push(place(last));
    out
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

/// The triangles of a leaf blade at a level of detail, from 0 (full) to 2, as three corners each.
/// They face the viewer when x points right and y points up, and none crosses the midrib.
pub(super) fn blade(traits: &VineTraits, detail: usize) -> Vec<[Vec2; 3]> {
    // The right half: down the margin, then back up along the midrib.
    let mut half = simplified(&margin(traits), TOLERANCE[detail]);
    let [tip, stalk] = [half[0], half[half.len() - 1]];
    if detail == 0 {
        half.extend([0.4, 0.72].map(|t| stalk.lerp(tip, t)));
    }
    let right = triangulated(&half);
    let mirrored = |t: &[Vec2; 3]| [t[0], t[2], t[1]].map(|p| vec2(-p.x, p.y));
    let left: Vec<_> = right.iter().map(mirrored).collect();
    [right, left].concat()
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
            for (detail, loss) in [0.04, 0.15, 0.35].into_iter().enumerate() {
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
            assert!(counts[0] <= 44, "{} has {counts:?} triangles", traits.name);
            assert!(
                counts[0] > counts[1] && counts[1] >= counts[2],
                "{counts:?}"
            );
        }
    }
}

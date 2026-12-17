//! How one baked view is marched along the viewer's ray, and how the views
//! are blended: a CPU copy of `view_sample`, `cross_depth`, `gap` and the
//! blend in `impostor_surface` in `shaders/surface.wesl`, for tests. The two
//! must match.

use bevy::math::{Vec2, Vec3};

/// One baked view, as the march reads it.
pub(crate) struct View<'a> {
    /// The stored height towards the view's camera at a place on its square,
    /// -1 to 1, as the normal atlas's alpha holds it after filtering.
    pub(crate) depth: &'a dyn Fn(Vec2) -> f32,
    /// Whether the view saw the object at a place on its square.
    pub(crate) covers: &'a dyn Fn(Vec2) -> bool,
}

/// What one view says about the viewer's ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Seen {
    /// The ray meets the surface this far along it, 0 to 1.
    Hit(f32),
    /// The ray passes clear through the view's picture of the object.
    Clear,
    /// The ray passes behind something the view saw, so the view can't
    /// tell what it meets there. `guess` is where it first went behind a
    /// nearer surface, if it did, as a best guess.
    Unknown { guess: Option<f32> },
}

/// What view `view` shows along the ray from `entry` to `exit`, each a place
/// on its square and a height (see `view_sample`), in `steps` steps.
pub(crate) fn march(view: &View, entry: Vec3, exit: Vec3, steps: u32) -> Seen {
    let across = entry.truncate().distance(exit.truncate());
    let mut above = 0.0;
    let mut gap_above = 0.0;
    let mut below = false;
    let mut blocked = false;
    let mut guess = None;
    for i in 0..=steps {
        let s = i as f32 / steps as f32;
        let point = entry.lerp(exit, s);
        let gap_here = gap(view, point);
        if gap_here > 0.0 {
            below = false;
            above = s;
            gap_above = gap_here;
            continue;
        }

        // Below the stored depth without having met the surface. Beside the
        // silhouette, crossing into it means meeting the side of the stored
        // depth, which shows nothing; behind a nearer surface, the ray waits
        // to come out.
        if below {
            if !blocked && (view.covers)(point.truncate()) {
                break;
            }
            continue;
        }

        // Coming down from above. A jump in the stored depth is the edge of
        // a nearer surface, not a surface the ray meets.
        if i > 0 {
            let height_above = entry.z + (exit.z - entry.z) * above;
            let rise = (point.z - gap_here) - (height_above - gap_above);
            if rise > jump_limit((s - above) * across) {
                below = true;
                blocked = true;
                guess.get_or_insert(s);
                continue;
            }
        }
        let mut crossing = s;
        if i > 0 {
            let (at, jump) = cross_depth(view, entry, exit, above, s);
            crossing = at;
            if jump {
                below = true;
                blocked = true;
                guess.get_or_insert(crossing);
                continue;
            }
        }
        if (view.covers)(entry.truncate().lerp(exit.truncate(), crossing)) {
            return Seen::Hit(crossing);
        }
        below = true;
    }
    if blocked {
        Seen::Unknown { guess }
    } else {
        Seen::Clear
    }
}

/// The most the stored depth may rise across a step that moves `sideways`
/// across the square for the ray to be meeting a surface rather than
/// passing under a nearer one's edge. As `jump_limit` in `surface.wesl`.
fn jump_limit(sideways: f32) -> f32 {
    MAX_SLOPE * sideways + DEPTH_STEP
}

/// The steepest stored surface taken as one the ray can meet, as height
/// risen per unit across the square: surfaces turned more than about 76°
/// from the view, which the view barely sees.
const MAX_SLOPE: f32 = 4.0;

/// Two steps of the 8-bit depth the atlas stores, in height units.
const DEPTH_STEP: f32 = 4.0 / 255.0;

/// How many times `cross_depth` halves the step, as `REFINE_STEPS`.
const REFINE_STEPS: u32 = 3;

/// Where between `above` and `below` the ray crosses the stored depth, and
/// whether it is a jump there rather than a surface (see `jump_limit`).
fn cross_depth(view: &View, entry: Vec3, exit: Vec3, above: f32, below: f32) -> (f32, bool) {
    let mut high = above;
    let mut low = below;
    for _ in 0..REFINE_STEPS {
        let middle = (high + low) * 0.5;
        if gap(view, entry.lerp(exit, middle)) <= 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let gap_high = gap(view, entry.lerp(exit, high));
    let gap_low = gap(view, entry.lerp(exit, low));
    let crossing =
        high + (low - high) * (gap_high / (gap_high - gap_low).max(1e-6)).clamp(0.0, 1.0);

    // How far the stored depth rises across the narrowed step.
    let height = |s: f32| entry.z + (exit.z - entry.z) * s;
    let rise = (height(low) - gap_low) - (height(high) - gap_high);
    let sideways = (low - high) * entry.truncate().distance(exit.truncate());
    (crossing, rise > jump_limit(sideways))
}

/// How far `point` is above the stored surface; off the square, above it.
fn gap(view: &View, point: Vec3) -> f32 {
    if point.x.abs() > 1.0 || point.y.abs() > 1.0 {
        return 1.0;
    }
    point.z - (view.depth)(point.truncate())
}

/// One view's part in a fragment: its blend weight, what it saw, and the
/// coverage (albedo alpha) where it saw it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part {
    pub(crate) weight: f32,
    pub(crate) seen: Seen,
    pub(crate) coverage: f32,
}

/// How much of the fragment the blended views cover: the views that can
/// tell, weighted among themselves, or the best guesses of all three when
/// none can.
pub(crate) fn blend(parts: [Part; 3]) -> f32 {
    let (mut known, mut known_coverage) = (0.0, 0.0);
    let (mut guessed, mut guessed_coverage) = (0.0, 0.0);
    for part in parts {
        if matches!(part.seen, Seen::Unknown { .. }) {
            guessed += part.weight;
            guessed_coverage += part.weight * part.coverage;
        } else {
            known += part.weight;
            known_coverage += part.weight * part.coverage;
        }
    }
    if known > 0.0 {
        known_coverage / known
    } else {
        guessed_coverage / f32::max(guessed, 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texels along each side of the test views' squares.
    const TEXELS: usize = 64;

    /// A view whose stored depth and coverage vary only across x, given per
    /// texel and filtered linearly between texel centres, as the GPU's
    /// sampler does.
    struct Row {
        depth: Vec<f32>,
        covered: Vec<bool>,
    }

    impl Row {
        /// A view of `surfaces`, each a span of x and its height, the
        /// nearest winning where they overlap. Uncovered texels take the
        /// nearest covered texel's depth, as the bake's dilation does.
        fn new(surfaces: &[(f32, f32, f32)]) -> Self {
            let centre = |t: usize| (t as f32 + 0.5) / TEXELS as f32 * 2.0 - 1.0;
            let mut depth = vec![f32::NAN; TEXELS];
            let mut covered = vec![false; TEXELS];
            for t in 0..TEXELS {
                for &(from, to, height) in surfaces {
                    let x = centre(t);
                    if x >= from && x <= to && (depth[t].is_nan() || height > depth[t]) {
                        depth[t] = height;
                        covered[t] = true;
                    }
                }
            }
            let filled: Vec<f32> = (0..TEXELS)
                .map(|t| {
                    (0..TEXELS)
                        .filter(|&u| covered[u])
                        .min_by_key(|&u| u.abs_diff(t))
                        .map_or(-1.0, |u| depth[u])
                })
                .collect();
            Self {
                depth: filled,
                covered,
            }
        }

        /// The texel coordinate of `x`, with texel centres at whole numbers.
        fn texel(x: f32) -> f32 {
            ((x + 1.0) * 0.5 * TEXELS as f32 - 0.5).clamp(0.0, TEXELS as f32 - 1.0)
        }

        fn depth_at(&self, at: Vec2) -> f32 {
            let t = Self::texel(at.x);
            let low = t.floor() as usize;
            let high = (low + 1).min(TEXELS - 1);
            let f = t - low as f32;
            self.depth[low] * (1.0 - f) + self.depth[high] * f
        }

        /// Coverage filtered linearly and cut at one half, as `covers`.
        fn covers_at(&self, at: Vec2) -> bool {
            let t = Self::texel(at.x);
            let low = t.floor() as usize;
            let high = (low + 1).min(TEXELS - 1);
            let f = t - low as f32;
            let alpha = |c: bool| if c { 1.0 } else { 0.0 };
            alpha(self.covered[low]) * (1.0 - f) + alpha(self.covered[high]) * f >= 0.5
        }

        fn march(&self, entry: Vec3, exit: Vec3) -> Seen {
            let depth = |at: Vec2| self.depth_at(at);
            let covers = |at: Vec2| self.covers_at(at);
            let view = View {
                depth: &depth,
                covers: &covers,
            };
            let texels = (exit.x - entry.x).abs() * 0.5 * TEXELS as f32;
            let steps = (texels.ceil() as u32).clamp(6, 16);
            march(&view, entry, exit, steps)
        }
    }

    /// Where along the ray from `entry` to `exit` x reaches `x`.
    fn along(entry: Vec3, exit: Vec3, x: f32) -> f32 {
        (x - entry.x) / (exit.x - entry.x)
    }

    #[test]
    fn a_ray_passing_under_the_edge_of_a_near_leaf_is_not_a_hit() {
        // A far leaf, and a near one in front of part of it. The ray passes
        // in front of the far leaf, under the near leaf's edge, and leaves
        // over the far leaf again without coming down onto it.
        let row = Row::new(&[(-0.8, 0.8, -0.5), (0.2, 0.6, 0.5)]);
        let (entry, exit) = (Vec3::new(-0.6, 0.0, 0.3), Vec3::new(0.9, 0.0, -0.2));
        let seen = row.march(entry, exit);
        assert!(
            !matches!(seen, Seen::Hit(_)),
            "the near leaf's edge is drawn as if it reached back: {seen:?}"
        );
        let Seen::Unknown { guess: Some(guess) } = seen else {
            panic!("the ray went behind the near leaf: {seen:?}");
        };
        // The best guess is the near leaf's edge.
        let edge = along(entry, exit, 0.2);
        assert!(guess >= edge && guess < edge + 0.1, "guess {guess}");
    }

    #[test]
    fn a_small_jump_inside_a_long_step_is_still_found() {
        // A long ray takes few steps for the texels it crosses, so a step
        // spans several texels; the near leaf is only 0.35 nearer.
        let row = Row::new(&[(-0.95, 0.95, -0.2), (0.2, 0.5, 0.15)]);
        let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.25), Vec3::new(0.9, 0.0, -0.15));
        let seen = row.march(entry, exit);
        assert!(
            matches!(seen, Seen::Unknown { guess: Some(_) }),
            "the near leaf's edge is drawn as if it reached back: {seen:?}"
        );
    }

    #[test]
    fn a_ray_passing_under_a_near_leaf_finds_the_far_one_behind_it() {
        let row = Row::new(&[(-0.9, 0.9, -0.3), (-0.2, 0.1, 0.5)]);
        let (entry, exit) = (Vec3::new(-0.5, 0.0, 0.3), Vec3::new(0.9, 0.0, -0.6));
        let Seen::Hit(s) = row.march(entry, exit) else {
            panic!("the far leaf is missed");
        };
        // The far leaf is met where the ray comes down to -0.3, not at the
        // near leaf's edge at x = -0.2.
        let expected = (0.3 + 0.3) / 0.9;
        assert!((s - expected).abs() < 0.03, "met at {s}, not {expected}");
    }

    #[test]
    fn a_steep_but_continuous_surface_is_still_hit() {
        // A surface rising towards the view's camera at 3.5 across each
        // unit of the square, as a slope seen nearly edge-on.
        let surfaces: Vec<(f32, f32, f32)> = (0..TEXELS)
            .map(|t| {
                let x = (t as f32 + 0.5) / TEXELS as f32 * 2.0 - 1.0;
                let half = 1.0 / TEXELS as f32;
                (x - half, x + half, ((x + 0.2) * 3.5).clamp(-0.9, 0.9))
            })
            .collect();
        let row = Row::new(&surfaces);
        let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.2), Vec3::new(0.9, 0.0, -0.4));
        // The ray height is 0.2 - (x + 0.9) / 3; the surface (x + 0.2) * 3.5.
        let x = (0.2 - 0.3 - 0.7) / (3.5 + 1.0 / 3.0);
        let Seen::Hit(s) = row.march(entry, exit) else {
            panic!("the slope is missed");
        };
        assert!((s - along(entry, exit, x)).abs() < 0.02, "met at {s}");
    }

    #[test]
    fn a_ray_coming_under_the_outline_into_the_object_shows_nothing() {
        // The ray comes down beside the object, where the stored depth is
        // the outline's, then passes into the object below its surface: it
        // meets the side of the stored depth, which the view never saw.
        let row = Row::new(&[(0.0, 0.8, 0.3)]);
        let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.5), Vec3::new(0.9, 0.0, -0.5));
        assert_eq!(row.march(entry, exit), Seen::Clear);
    }

    #[test]
    fn a_ray_passing_over_the_object_or_beside_it_sees_clear_through() {
        let row = Row::new(&[(-0.3, 0.3, 0.2)]);
        // Over it.
        let seen = row.march(Vec3::new(-0.9, 0.0, 0.9), Vec3::new(0.9, 0.0, 0.5));
        assert_eq!(seen, Seen::Clear);
        // Down beside it, under the outline's depth, never entering it.
        let seen = row.march(Vec3::new(0.4, 0.0, 0.5), Vec3::new(0.95, 0.0, -0.5));
        assert_eq!(seen, Seen::Clear);
    }

    #[test]
    fn a_view_that_cannot_tell_does_not_thin_the_coverage() {
        let hit = |weight| Part {
            weight,
            seen: Seen::Hit(0.5),
            coverage: 1.0,
        };
        let clear = |weight| Part {
            weight,
            seen: Seen::Clear,
            coverage: 0.0,
        };
        let blocked = |weight| Part {
            weight,
            seen: unknown(),
            coverage: 0.0,
        };
        assert!((blend([hit(0.5), blocked(0.3), hit(0.2)]) - 1.0).abs() < 1e-6);
        assert!((blend([hit(0.5), blocked(0.3), clear(0.2)]) - 0.5 / 0.7).abs() < 1e-6);
        assert_eq!(blend([clear(0.5), blocked(0.3), clear(0.2)]), 0.0);
    }

    #[test]
    fn when_no_view_can_tell_their_best_guesses_are_used() {
        let guessed = |weight, coverage| Part {
            weight,
            seen: unknown(),
            coverage,
        };
        let coverage = blend([guessed(0.5, 1.0), guessed(0.3, 0.0), guessed(0.2, 1.0)]);
        assert!((coverage - 0.7).abs() < 1e-6);
    }

    /// A view that can't tell, with no guess.
    fn unknown() -> Seen {
        Seen::Unknown { guess: None }
    }
}

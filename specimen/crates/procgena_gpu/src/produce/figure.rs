//! One piece's own outline and unevenness, drawn from its settings and seed. The shaders read
//! it for the mesh and for the maps, so grooves, eyes and scars agree in both. Lengths are in
//! centimetres. After ProcThreeTree 2.31.0, `nature/produce-shape.js`; see
//! `fruit/LICENSE-TreeGen`.

use super::shapes::{Shape, shape};
use crate::mulberry::Rng;
use procgena_fruit::{CutKind, ProduceCondition, ProduceDetail, ProduceForm, ProduceOptions};
use std::f64::consts::{PI, TAU};

/// How many steps the outline's tables have. They hold one entry more.
pub(super) const STEPS: usize = 256;
/// The largest number of ribs around a piece, `depths` in `produce_figure.wesl`.
const RIBS: usize = 12;
/// The largest number of eyes on a skin, `eyes` in `produce_figure.wesl`.
const EYES: usize = 300;
/// Rows of kernels around a cob.
const KERNEL_ROWS: u32 = 16;
/// Length of a kernel along the cob.
const KERNEL_LENGTH: f64 = 0.47;

/// The outline as three tables with one pace: rows are closer together where it turns.
pub(super) struct Outline {
    /// Radius.
    pub r: Vec<f64>,
    /// Height above the origin.
    pub y: Vec<f64>,
    /// Length along the outline from the foot.
    pub s: Vec<f64>,
}

/// A piece's outline and everything about it that its seed decides.
pub(super) struct Figure {
    pub form: ProduceForm,
    pub shape: Shape,
    pub seed: u32,
    pub outline: Outline,
    /// Height of the stalk's end above the origin.
    pub top: f64,
    /// Largest radius.
    pub wide: f64,
    /// Decay, from 0 (fresh) through 1 (old) to 2 (spoilt).
    pub old: f64,
    /// Unripeness, from 0 to 1.
    pub unripe: f64,
    /// Unevenness of shape and colour, from 0.35 to 1.4.
    pub vary: f64,
    pub bumps: f64,
    pub phase: f64,
    /// Depth of the groove in front of each rib.
    pub depths: Vec<f64>,
    pub shift: [f64; 3],
    pub bend: f64,
    pub side: f64,
    /// The part of a turn that a cut from end to end leaves, or 0.
    pub around: f64,
    /// The stretch of the outline that a cut across leaves.
    pub stretch: [f64; 2],
    /// Settings of the makers.
    pub stem: f64,
    pub hairs: f64,
    pub length: f64,
    pub girth: f64,
    pub closeup: bool,
    pub cut: CutKind,
}

impl Figure {
    /// The figure of `options`, which must be [resolved](ProduceOptions::resolved).
    pub fn new(options: &ProduceOptions) -> Self {
        let shape = shape(options.form);
        let mut rng = Rng::new(options.default_seed.wrapping_add(401));
        let mut uneven = {
            let mut rng = rng.clone();
            move || rng.next_f64() * 2.0 - 1.0
        };

        // Below 0 is unripe, 1 is old and 2 is spoilt. The slider ends just short of that.
        let stage = match options.condition {
            ProduceCondition::Natural => 0.0,
            ProduceCondition::Young => -1.0,
            ProduceCondition::Aged => 1.0,
        };
        let age = stage + 1.7 * decimal(options.ageing);
        let vary = 0.35 + 1.05 * decimal(options.variation);

        // Every fruit of a kind is a little taller, fuller or more tapered than the next.
        let tall = 1.0 + 0.05 * vary * uneven();
        let heavy = 0.05 * vary * uneven();
        let line = stretched(options, &shape, tall, heavy);
        let top = line.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let wide = line.iter().map(|p| p[0]).fold(f64::MIN, f64::max);

        // Ribs of uneven depth, and an axis that is never quite straight.
        for _ in 0..2 {
            rng.next_f64();
        }
        let phase = rng.next_f64() * TAU;
        let mut uneven = || rng.next_f64() * 2.0 - 1.0;
        let [ribs, deep, _] = shape.lobes.unwrap_or_default();
        let depths = (0..ribs as usize)
            .map(|_| deep * (1.0 + 0.55 * vary * uneven()))
            .collect();
        let mut shift = [0.0; 3];
        for x in &mut shift {
            *x = 0.05 * vary * uneven();
        }
        let own = if options.form == ProduceForm::BananaFinger {
            0.25
        } else {
            1.1
        };
        let bend =
            shape.bend * (1.0 + own * vary * uneven()) + 1.1 * decimal(options.shape.bend) / top;
        let mut side = shape.side * (0.3 + 1.6 * vary * (uneven() + 1.0) / 2.0);
        if uneven() < 0.0 {
            side = -side;
        }

        // A knife goes straight through, so both halves of the cut lie in one plane.
        let around = match options.cut.kind {
            CutKind::Half => 0.5,
            CutKind::Wedge => decimal(options.cut.size),
            _ => 0.0,
        };
        if around > 0.0 {
            shift = [0.0; 3];
            side = 0.0;
        }

        let mut figure = Self {
            form: options.form,
            seed: options.default_seed,
            outline: Outline::trace(&line),
            top,
            wide,
            old: age.clamp(0.0, 2.0),
            unripe: (-age).max(0.0),
            vary,
            bumps: decimal(options.shape.bumps),
            phase,
            depths,
            shift,
            bend,
            side,
            around,
            stretch: [0.0, 1.0],
            stem: decimal(options.shape.stem),
            hairs: decimal(options.shape.hairs),
            length: decimal(options.shape.length),
            girth: decimal(options.shape.girth),
            closeup: options.game_level == ProduceDetail::Closeup,
            cut: options.cut.kind,
            shape,
        };
        figure.stretch = figure.kept(decimal(options.cut.at), decimal(options.cut.size));
        figure
    }

    /// The stretch of the outline that a cut at the height `at` leaves. `at` and `size` are
    /// shares of the whole height.
    fn kept(&self, at: f64, size: f64) -> [f64; 2] {
        match self.cut {
            CutKind::Slice => [
                self.level((at - size / 2.0).max(0.04)),
                self.level((at + size / 2.0).min(0.96)),
            ],
            CutKind::Across if self.shape.keeps_top => [self.level(at), 1.0],
            CutKind::Across => [0.0, self.level(at)],
            _ => [0.0, 1.0],
        }
    }

    /// The place along the outline at the height `share`, a share of the whole height.
    fn level(&self, share: f64) -> f64 {
        let Outline { r, y, .. } = &self.outline;
        let low = y.iter().copied().fold(f64::MAX, f64::min);
        let want = low + (self.top - low) * share;

        // Search the flank only: a dimple passes some heights twice.
        let (mut a, mut b) = (0, STEPS);
        while r[a + 1] > r[a] && y[a + 1] <= y[a] {
            a += 1;
        }
        while b > a + 1 && y[b - 1] >= y[b] {
            b -= 1;
        }
        while b - a > 1 {
            let middle = usize::midpoint(a, b);
            if y[middle] <= want {
                a = middle;
            } else {
                b = middle;
            }
        }
        (a as f64 + ((want - y[a]) / nonzero(y[b] - y[a])).clamp(0.0, 1.0)) / STEPS as f64
    }

    /// The last height of the outline, in the hollow of the stalk if there is one.
    pub fn crown(&self) -> f64 {
        self.outline.y[STEPS]
    }

    /// The first height of the outline.
    pub fn foot(&self) -> f64 {
        self.outline.y[0]
    }

    /// Where the middle of kernel `j` of row `i` of a maize cob sits: its places around the cob
    /// and along the outline.
    pub fn kernel(&self, i: u32, j: u32) -> [f64; 2] {
        // Every row has a pace and a start of its own, and every kernel a place in its cell.
        let draw = |n: u32| drawn(self.seed.wrapping_add(733), n);
        let shift = draw(i);
        let pace = 0.93 + 0.14 * draw(KERNEL_ROWS + i);
        let own = ((i * 131 + j * 17) & 1023) * 4;
        let own = |k: u32| draw(2 * KERNEL_ROWS + own + k) - 0.5;
        let along =
            f64::from(j) + 0.5 - (0.2 * own(1) * self.bumps + f64::from(i % 2)) / 2.0 - shift;
        let want = along / pace * KERNEL_LENGTH;

        // The place along the outline, then the sway of the rows there.
        let s = &self.outline.s;
        let a = s[1..STEPS].partition_point(|s| *s <= want);
        let t = (a as f64 + (want - s[a]) / nonzero(s[a + 1] - s[a])) / STEPS as f64;
        let sway = 0.03 * (3.0 * t + self.phase).sin();
        let u = (f64::from(i) + 0.5 - 0.08 * own(0) * self.bumps) / f64::from(KERNEL_ROWS);
        [u - sway, t]
    }

    /// The figure as `Figure` in `produce_figure.wesl` lays it out. `base` and `accent` are
    /// the colours of the skin in linear light, and `height` that of the whole piece in metres.
    pub fn words(&self, base: [f32; 3], accent: [f32; 3], height: f32) -> Vec<u32> {
        let Self { shape, outline, .. } = self;
        let [ribs, _, round] = shape.lobes.unwrap_or_default();
        let [edges, edge] = shape.flute.unwrap_or_default();
        let mut words = vec![
            self.form.number(),
            self.seed,
            cut_number(self.cut),
            u32::from(self.closeup),
        ];

        // Scalars, four to a row.
        let flag = |on: bool| f64::from(u8::from(on));
        let [x, y, z] = self.shift;
        let [from, till] = self.stretch;
        words.extend(
            [
                [self.around, from, till, ribs],
                [self.top, self.wide, self.phase, outline.s[STEPS]],
                [self.bend, self.side, self.old, self.unripe],
                [self.vary, self.bumps, self.stem, round],
                [x, y, z, shape.wobble],
                [edges, edge, shape.belly, shape.flat],
                [
                    flag(shape.crest),
                    flag(shape.keeps_top),
                    f64::from(shape.lie as u8),
                    shape.tip,
                ],
                [
                    shape.firm,
                    flag(shape.upright),
                    f64::from(shape.eyes),
                    f64::from(height),
                ],
            ]
            .as_flattened()
            .iter()
            .map(|x| bits(*x)),
        );
        for [r, g, b] in [base, accent] {
            words.extend([r, g, b, 0.0].map(f32::to_bits));
        }

        // The grooves, padded to their full number.
        words.extend((0..RIBS).map(|i| bits(self.depths.get(i).copied().unwrap_or(0.0))));

        // The outline with the area below each step, and the eyes spread evenly over it.
        let area = self.area();
        for (i, area) in area.iter().enumerate() {
            words.extend([outline.r[i], outline.y[i], outline.s[i], *area].map(bits));
        }
        let eyes = self.eyes(&area);
        for i in 0..EYES {
            let [u, s, t] = eyes.get(i).copied().unwrap_or_default();
            words.extend([u, s, t, 0.0].map(bits));
        }

        // The noise in space.
        let (values, order) = solid_noise(self.seed.wrapping_add(77));
        words.extend(values.iter().map(|x| bits(*x)));
        words.extend(order);
        words
    }

    /// The surface below each step of the outline, up to a constant factor.
    pub fn area(&self) -> Vec<f64> {
        let Outline { r, s, .. } = &self.outline;
        let mut area = vec![0.0];
        for i in 1..=STEPS {
            area.push(area[i - 1] + (r[i] + r[i - 1]) * (s[i] - s[i - 1]));
        }
        area
    }

    /// Where the fruitlets of a pineapple or the knobs of a lychee sit, on the spiral that
    /// packs them evenly: the place around, the length along the outline and the place on it.
    fn eyes(&self, area: &[f64]) -> Vec<[f64; 3]> {
        let golden = (5f64.sqrt() - 1.0) / 2.0;
        let count = self.shape.eyes;
        let mut j = 0;
        (0..count)
            .map(|i| {
                let want = area[STEPS] * (f64::from(i) + 0.5) / f64::from(count);
                while area[j + 1] < want {
                    j += 1;
                }
                let around = (f64::from(i) * golden).fract();
                [around, self.outline.s[j], j as f64 / STEPS as f64]
            })
            .collect()
    }
}

/// The number of a cut in the shaders.
pub(super) fn cut_number(cut: CutKind) -> u32 {
    match cut {
        CutKind::Whole => 0,
        CutKind::Half => 1,
        CutKind::Across => 2,
        CutKind::Wedge => 3,
        CutKind::Slice => 4,
    }
}

/// The number that a person wrote for `value`: 0.1 rather than the `f32` closest to it. Seeded
/// choices then fall the same way as in ProcThreeTree, which reads the same text as `f64`.
pub(super) fn decimal(value: f32) -> f64 {
    value.to_string().parse().expect("a printed number reads")
}

/// `value` in single precision, as a shader's word.
pub(super) fn bits(value: f64) -> u32 {
    (value as f32).to_bits()
}

/// Draw `index` of the sequence of `seed`.
fn drawn(seed: u32, index: u32) -> f64 {
    Rng::new(seed.wrapping_add(index.wrapping_mul(0x6d2b_79f5))).next_f64()
}

/// `x`, or 1 in place of 0.
fn nonzero(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { x }
}

/// The outline of `shape` after the settings for its proportions.
fn stretched(options: &ProduceOptions, shape: &Shape, tall: f64, heavy: f64) -> Vec<[f64; 2]> {
    let s = &options.shape;
    let [length, girth] = [s.length, s.girth].map(decimal);
    let [taper, shoulder, tail] = [s.taper, s.shoulder, s.tail].map(decimal);
    let points = shape.line.points();
    let top = points.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    points
        .into_iter()
        .map(|[r, y]| {
            // The share of the height decides how much a point widens.
            let q = y / top;
            let mut k = (1.0 - heavy * (q - 0.5) * 2.0) * girth;
            k *= (1.0 + taper * 0.75 * (q - 0.5)).max(0.25);
            k *= 1.0 + 0.32 * shoulder * (-((q - 0.9) / 0.13).powi(2)).exp();

            // The thin end of a root has a length of its own.
            let y = match shape.tail {
                Some(start) if y < start => start - (start - y) * tail,
                _ => y,
            };
            [r * k, y * tall * length]
        })
        .collect()
}

impl Outline {
    /// Points along `line` at an even pace, slower where it turns, so that a dimple or a tip
    /// gets its share of rows and texels.
    fn trace(line: &[[f64; 2]]) -> Self {
        let fine = smooth(line);

        // Length and turning up to each point.
        let mut arc = vec![0.0];
        let mut pace = vec![0.0];
        for i in 1..fine.len() {
            let [p, q, s] = [fine[i.saturating_sub(2)], fine[i - 1], fine[i]];
            let d = (s[0] - q[0]).hypot(s[1] - q[1]);
            let turn = if i > 1 {
                let turn = (s[1] - q[1]).atan2(s[0] - q[0]) - (q[1] - p[1]).atan2(q[0] - p[0]);
                (turn - TAU * (turn / TAU + 0.5).floor()).abs()
            } else {
                0.0
            };
            arc.push(arc[i - 1] + d);
            pace.push(pace[i - 1] + d + turn);
        }

        // Turning weighs against length in proportion to the size of the whole outline.
        let last = fine.len() - 1;
        let length = arc[last];
        let turned = pace[last] - length;
        let speed: Vec<f64> = arc
            .iter()
            .zip(&pace)
            .map(|(s, p)| s / length + (p - s) / turned.max(PI) * 0.55)
            .collect();

        // Read the outline at even steps of that pace.
        let mut outline = Self {
            r: Vec::with_capacity(STEPS + 1),
            y: Vec::with_capacity(STEPS + 1),
            s: Vec::with_capacity(STEPS + 1),
        };
        let mut j = 1;
        for i in 0..=STEPS {
            let want = speed[last] * i as f64 / STEPS as f64;
            while j < last && speed[j] < want {
                j += 1;
            }
            let f = ((want - speed[j - 1]) / nonzero(speed[j] - speed[j - 1])).clamp(0.0, 1.0);
            let between = |a: f64, b: f64| single(a + f * (b - a));
            outline.r.push(between(fine[j - 1][0], fine[j][0]).max(0.0));
            outline.y.push(between(fine[j - 1][1], fine[j][1]));
            outline.s.push(between(arc[j - 1], arc[j]));
        }
        outline.r[0] = 0.0;
        outline.r[STEPS] = 0.0;
        outline
    }
}

/// `x` rounded to single precision, as the tables of the shaders hold it.
fn single(x: f64) -> f64 {
    f64::from(x as f32)
}

/// A smooth curve through the points of `line`, twenty to a section. The line goes on past both
/// ends mirrored at the axis.
fn smooth(line: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = line.len();
    let at = |i: isize| match usize::try_from(i) {
        Err(_) => [-line[1][0], line[1][1]],
        Ok(i) if i >= n => [-line[n - 2][0], line[n - 2][1]],
        Ok(i) => line[i],
    };
    let mut fine = vec![];
    for i in 0..n as isize - 1 {
        let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];

        // Centripetal knots keep the curve from swinging past close points.
        let knot = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]).sqrt() + 1e-6;
        let t1 = knot(b, a);
        let t2 = t1 + knot(c, b);
        let t3 = t2 + knot(d, c);
        for j in 0..20 {
            let t = t1 + (t2 - t1) * f64::from(j) / 20.0;
            let mixed = |p: [f64; 2], q: [f64; 2], s: f64, e: f64| {
                [0, 1].map(|x| (p[x] * (e - t) + q[x] * (t - s)) / (e - s))
            };
            let e = mixed(a, b, 0.0, t1);
            let f = mixed(b, c, t1, t2);
            let g = mixed(c, d, t2, t3);
            fine.push(mixed(mixed(e, f, 0.0, t2), mixed(f, g, t1, t3), t1, t2));
        }
    }
    fine.push(line[n - 1]);
    fine
}

/// The values and the shuffled order of the noise in space of `seed`.
pub(super) fn solid_noise(seed: u32) -> (Vec<f64>, Vec<u32>) {
    let mut rng = Rng::new(seed);
    let values = (0..512).map(|_| single(rng.next_f64())).collect();
    let mut order: Vec<u32> = (0..256).collect();
    for i in (1..256usize).rev() {
        let j = (rng.next_f64() * (i as f64 + 1.0)) as usize;
        order.swap(i, j);
    }
    order.extend_from_within(..);
    (values, order)
}

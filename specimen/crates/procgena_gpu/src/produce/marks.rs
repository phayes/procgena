//! Where the marks on a skin go: pores, freckles, seeds, eyes, scratches and rot, in the order
//! in which they are drawn over each other. `produce_marks.wesl` draws them. After
//! ProcThreeTree 2.31.0, `nature/produce-texture.js`; see `fruit/LICENSE-TreeGen`.

use super::{
    figure::{Figure, STEPS, solid_noise},
    parts::Cell,
};
use crate::mulberry::Rng;
use bytemuck::{Pod, Zeroable};
use procgena_fruit::ProduceForm;
use std::f64::consts::{PI, TAU};

/// An sRGB colour from 0 to 1.
pub(super) type Srgb = [f64; 3];

const BROWN: u32 = 0x6b4a2b;
const SOOT: u32 = 0x2c1f17;
const UMBER: u32 = 0x4a3322;
/// How far the closing rows of a skin repeat its ends, in texels.
const OVERLAP: f64 = 6.0;

/// `Stamp` in `produce_marks.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Stamp {
    at: [f32; 2],
    size: f32,
    kind: u32,
    ink: [f32; 4],
    own: [f32; 4],
    bounds: [f32; 4],
}

#[derive(Clone, Copy)]
enum Mark {
    Dot,
    Line,
    Rot,
    Pore,
    Seed,
    Wart,
    BudEye,
    Cleft,
    FlowerBud,
}

/// Fine dots of one kind, strewn over the whole skin.
#[derive(Clone, Copy)]
struct Dots {
    /// Smallest and largest radius in centimetres.
    size: [f64; 2],
    ink: Srgb,
    strength: f64,
    height: f64,
    gloss: f64,
    /// Length as a multiple of the width.
    long: f64,
}
impl Dots {
    fn new(size: [f64; 2], ink: Srgb, strength: f64) -> Self {
        Self {
            size,
            ink,
            strength,
            height: 0.0,
            gloss: 0.0,
            long: 1.0,
        }
    }
    fn raised(self, height: f64) -> Self {
        Self { height, ..self }
    }
    fn rough(self, gloss: f64) -> Self {
        Self { gloss, ..self }
    }
    fn long(self, long: f64) -> Self {
        Self { long, ..self }
    }
}

/// A worn line over the skin: a scratch, a run of sap or a seam of cork.
#[derive(Clone, Copy)]
struct Line {
    /// Places around the skin and along it, then the direction.
    from: [f64; 3],
    long: f64,
    size: f64,
    ink: Srgb,
    strength: f64,
    height: f64,
    gloss: f64,
    /// How soon the ink is full towards the middle.
    gain: f64,
}

/// The marks of `figure` on maps of `n` texels whose skin takes the part `skin`.
pub(super) fn marks(figure: &Figure, base: Srgb, accent: Srgb, skin: Cell, n: u32) -> Vec<Stamp> {
    let mut pen = Pen {
        rng: Rng::new(figure.seed.wrapping_add(911)),
        area: figure.area(),
        figure,
        base,
        accent,
        skin,
        overlap: OVERLAP / f64::from(n),
        stamps: vec![],
    };
    pen.form();
    if figure.old > 0.0 {
        pen.rot();
    }
    pen.stamps
}

fn hex(c: u32) -> Srgb {
    [16, 8, 0].map(|shift| f64::from(c >> shift & 255) / 255.0)
}
fn blend(a: Srgb, b: Srgb, t: f64) -> Srgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn dim(a: Srgb, k: f64) -> Srgb {
    a.map(|x| x * k)
}

struct Pen<'a> {
    rng: Rng,
    figure: &'a Figure,
    /// The surface below each step of the outline.
    area: Vec<f64>,
    base: Srgb,
    accent: Srgb,
    skin: Cell,
    overlap: f64,
    stamps: Vec<Stamp>,
}

impl Pen<'_> {
    fn draw(&mut self) -> f64 {
        self.rng.next_f64()
    }

    /// The colour of a skin between its unripe and its old one.
    fn stage(&self, young: Srgb, late: Srgb) -> Srgb {
        let fresh = blend(self.base, young, self.figure.unripe);
        blend(fresh, late, self.figure.old.min(1.0))
    }

    /// The outline's `table` at the place `t`.
    fn read(table: &[f64], t: f64) -> f64 {
        let x = (t * STEPS as f64).clamp(0.0, STEPS as f64 - 1e-4);
        let i = x as usize;
        table[i] + (table[i + 1] - table[i]) * (x - i as f64)
    }

    /// The place along the outline at the length `s` from the foot.
    fn place(&self, s: f64) -> f64 {
        let table = &self.figure.outline.s;
        let i = table[1..STEPS].partition_point(|x| *x <= s);
        let gap = table[i + 1] - table[i];
        let share = if gap > 0.0 { (s - table[i]) / gap } else { 0.0 };
        (i as f64 + share.clamp(0.0, 1.0)) / STEPS as f64
    }

    /// The place of mark `i` of `count` spread evenly over the skin.
    fn spread(&mut self, i: f64, count: f64, jitter: f64) -> [f64; 2] {
        let share = (i + 0.5 + jitter * (self.draw() - 0.5) * 3.0) / count;
        let want = self.area[STEPS] * share.clamp(0.0, 0.9999);
        let a = self.area[1..STEPS].partition_point(|x| *x <= want);
        let gap = self.area[a + 1] - self.area[a];
        let step = (want - self.area[a]) / if gap == 0.0 { 1.0 } else { gap };
        let around = i * 0.618_033_988_75 + jitter * 0.9 * (self.draw() - 0.5) / count.sqrt();
        [around % 1.0, (a as f64 + step) / STEPS as f64]
    }

    /// Adds one mark, and its copies where it crosses the closing line of the skin.
    fn stamp(&mut self, mark: Mark, [u, t]: [f64; 2], size: f64, ink: (Srgb, f64), own: [f64; 4]) {
        let outline = &self.figure.outline;
        let [left, low, wide, tall] = self.skin;

        // The rows within reach. At an end they go on into the margin.
        let s = Self::read(&outline.s, t);
        let [first, last] = [self.place(s - size), self.place(s + size)];
        let bottom = low + first * tall - if first <= 0.0 { self.overlap } else { 0.0 };
        let top = low + last * tall + if last >= 1.0 { self.overlap } else { 0.0 };

        // Its width where the skin is narrowest.
        let steps = (first * STEPS as f64) as usize..=(last * STEPS as f64).ceil() as usize;
        let narrow = outline.r[steps].iter().copied().fold(f64::MAX, f64::min);
        let r = f64::midpoint(narrow, Self::read(&outline.r, t)).max(0.004 * self.figure.wide);
        let half = (size / (TAU * r)).min(0.5);

        let ([red, green, blue], strength) = ink;
        for turn in [-1.0, 0.0, 1.0] {
            let u = u + turn;
            let from = left + (u - half) * wide;
            let till = left + (u + half) * wide;
            if till <= 0.0 || from >= 1.0 {
                continue;
            }
            self.stamps.push(Stamp {
                at: [u, t].map(|x| x as f32),
                size: size as f32,
                kind: mark as u32,
                ink: [red, green, blue, strength].map(|x| x as f32),
                own: own.map(|x| x as f32),
                bounds: [from, bottom, till, top].map(|x| x as f32),
            });
        }
    }

    fn dots(&mut self, count: f64, dots: Dots) {
        self.dots_where(count, dots, |_, _| 1.0);
    }

    /// Strews `count` dots, each with the chance that `keep` gives its place.
    fn dots_where(&mut self, count: f64, dots: Dots, keep: impl Fn(f64, f64) -> f64) {
        let [small, large] = dots.size;
        let mut i = 0.0;
        while i < count {
            let at = self.spread(i, count, 1.0);
            i += 1.0;
            if self.draw() > keep(at[0], at[1]) {
                continue;
            }
            let size = small + (large - small) * self.draw().powf(1.7);
            let amount = 0.55 + 0.45 * self.draw();
            let own = [size, amount, dots.height, dots.gloss];
            let ink = (dots.ink, dots.strength);
            self.stamp(Mark::Dot, at, size * dots.long, ink, own);
        }
    }

    fn line(&mut self, line: Line) {
        let [mut u, mut t, mut way] = line.from;
        let step = line.size * 0.6;
        let mut s = 0.0;
        while s < line.long {
            let fade = (PI * ((s + step) / (line.long + step)).min(1.0)).sin();
            let own = [fade, line.height, line.gloss, line.gain];
            let ink = (line.ink, line.strength);
            self.stamp(Mark::Line, [u, t], line.size, ink, own);
            way += (self.draw() - 0.5) * 0.16;

            // The place runs slower where the outline turns, so measure the pace on the spot.
            let outline = &self.figure.outline;
            let r = Self::read(&outline.r, t).max(0.1);
            u = (u + way.cos() * step / (TAU * r) + 1.0) % 1.0;
            let ahead = Self::read(&outline.s, (t + 0.01).min(1.0));
            let behind = Self::read(&outline.s, (t - 0.01).max(0.0));
            let pace = ((ahead - behind) / 0.02).max(0.2 * outline.s[STEPS]);
            t = (t + way.sin() * step / pace).clamp(0.02, 0.98);
            s += step;
        }
    }

    /// Corky scratches and rubbed places from wind, leaves and handling.
    fn scuffs(&mut self, count: f64, long: f64, size: f64, ink: u32, height: f64) {
        let mut i = 0.0;
        while i < count * (0.5 + 0.5 * self.figure.vary) {
            i += 1.0;
            let from = [self.draw(), 0.12 + 0.72 * self.draw(), self.draw() * TAU];
            let long = long * (0.25 + 0.9 * self.draw());
            let size = size * (0.5 + 0.6 * self.draw());
            self.line(Line {
                from,
                long,
                size,
                ink: hex(ink),
                strength: 0.72,
                height,
                gloss: 0.14,
                gain: 1.6,
            });
        }
    }

    /// Old fruit loses its shine and goes brown in soft patches.
    fn rot(&mut self) {
        let Figure {
            wide, vary, old, ..
        } = *self.figure;
        let brown = blend(hex(BROWN), dim(self.base, 0.5), 0.45);
        let mut i = 0.0;
        while i < 26.0 + 22.0 * (old - 1.0).max(0.0) {
            i += 1.0;
            let place = (self.draw() * 200.0).floor();
            let at = self.spread(place, 200.0, 1.0);
            let size = wide * (0.03 + 0.2 * self.draw().powi(3)) * (0.6 + vary * 0.5);
            let dark = (0.35 + 0.4 * self.draw()) * (1.3 * old).min(1.0);
            let own = [self.draw() * 9.0, 0.0, 0.0, 0.0];
            self.stamp(
                Mark::Rot,
                at,
                size * (0.35 + 0.65 * old),
                (brown, dark),
                own,
            );
        }
    }

    /// Oil glands of citrus fruit in three sizes. `shade` is a deeper tone of the peel.
    fn peel(&mut self, pores: f64, size: [f64; 2], deep: f64, tones: [u32; 3]) {
        let [unripe, old, shade] = tones.map(hex);
        let ground = self.stage(unripe, old);
        let dark = blend(ground, shade, 0.9);
        let [small, large] = size;
        let large_pores = Dots::new(size, dim(dark, 0.8), 0.3);
        self.dots(pores, large_pores.raised(-deep).rough(0.08));
        let pits = Dots::new([small * 0.55, small], dim(dark, 0.9), 0.22);
        self.dots(pores * 1.3, pits.raised(-deep * 0.45));
        let glow = blend(ground, hex(0xefe3bd), 0.22);
        let bright = Dots::new([small, large * 0.8], glow, 0.42);
        self.dots(pores / 7.0, bright.raised(deep * 0.3));
        self.dots(26.0, Dots::new([0.025, 0.08], hex(BROWN), 0.45).rough(0.1));
        self.scuffs(4.0, 0.8, 0.035, 0xb8935a, 0.004);
    }

    /// The marks of a fresh skin of this form.
    #[expect(clippy::too_many_lines, reason = "one short list for each form")]
    fn form(&mut self) {
        use ProduceForm as F;
        let Figure {
            old, unripe, phase, ..
        } = *self.figure;
        let aged = old.min(1.6);
        let dots = |low, high, ink, strength| Dots::new([low, high], hex(ink), strength);
        match self.figure.form {
            F::Apple => {
                let pores = dots(0.016, 0.048, 0xe2c596, 0.52)
                    .raised(0.0018)
                    .rough(0.12);
                self.dots_where(
                    1150.0,
                    pores,
                    |_, t| {
                        if t > 0.1 && t < 0.86 { 0.9 } else { 0.4 }
                    },
                );
                self.dots(90.0, dots(0.012, 0.035, SOOT, 0.35));
                self.dots(7.0, dots(0.05, 0.13, 0x8a6a3a, 0.4).rough(0.2));
                self.scuffs(4.0, 0.8, 0.045, 0xb08a4c, 0.004);
            }
            F::Pear => {
                let pores = dots(0.018, 0.045, 0x7a5a2c, 0.6).raised(0.002).rough(0.15);
                self.dots(1500.0, pores);
                let spots = dots(0.04, 0.13, BROWN, 0.45).rough(0.1);
                self.dots(16.0 + 30.0 * aged, spots);
                self.scuffs(5.0, 0.9, 0.05, BROWN, 0.004);
            }
            F::Peach => {
                self.dots(260.0, dots(0.02, 0.05, 0xe9c27a, 0.35));
                self.dots(18.0, dots(0.03, 0.08, BROWN, 0.4));
            }
            F::Orange => {
                let tones = [0x6f9a2e, 0xc9701a, 0xd8660a];
                self.peel(4200.0, [0.034, 0.075], 0.03, tones);
            }
            F::Lemon => {
                let tones = [0x7fa032, 0xd8a526, 0xe0ac12];
                self.peel(2500.0, [0.034, 0.08], 0.032, tones);
            }
            F::Lime => {
                let tones = [0x3f6b1f, 0xc2b340, 0x426f1c];
                self.peel(2300.0, [0.024, 0.052], 0.016, tones);
            }
            F::BananaHand | F::BananaFinger => self.banana(),
            // Its tones and those of the stripes come first in the sequence of the seed.
            F::Pineapple => self.skip(160),
            F::Mango => {
                let pores = dots(0.024, 0.06, 0xecd487, 0.6).raised(0.003).rough(0.08);
                self.dots(1500.0, pores);
                let spots = dots(0.03, 0.12, SOOT, 0.55).rough(0.1);
                self.dots(40.0 + 150.0 * aged, spots);

                // Sap that ran down from the stalk and dried.
                for _ in 0..3 {
                    let from = [self.draw(), 0.95, -1.57];
                    let long = 2.0 + 4.0 * self.draw();
                    let run = Line::plain(from, long, 0.09, UMBER, 0.32);
                    self.line(Line {
                        gloss: -0.12,
                        ..run
                    });
                }
                self.scuffs(4.0, 1.6, 0.07, BROWN, 0.004);
            }
            F::Avocado => {
                let warts = dots(0.025, 0.06, 0x8a7a48, 0.5).raised(0.006).rough(0.12);
                self.dots(700.0, warts);
                self.scuffs(6.0, 0.8, 0.08, 0x7a6040, 0.004);
            }
            F::Coconut => {
                // Three germination pores, one of them softer and larger.
                for i in [0.0, 1.0, 2.0] {
                    let at = [(phase / TAU + i / 3.0) % 1.0, 0.93];
                    let own = [i, 0.0, 0.0, 0.0];
                    self.stamp(Mark::Pore, at, 1.05 - 0.12 * i, ([0.0; 3], 0.0), own);
                }
            }
            F::Pomegranate => {
                let pores = dots(0.025, 0.075, 0xd9a15c, 0.5).raised(0.004).rough(0.12);
                self.dots(900.0, pores);
                let spots = dots(0.05, 0.2, BROWN, 0.62).raised(0.006).rough(0.2);
                self.dots(70.0 + 80.0 * aged, spots);
                self.scuffs(9.0, 1.6, 0.11, 0x8a6238, 0.004);
            }
            F::Strawberry => {
                for i in 0..270 {
                    let at = self.spread(f64::from(i), 270.0, 0.35);
                    if at[1] > 0.965 {
                        continue;
                    }
                    let size = 0.17 * (0.75 + 0.35 * (PI * at[1]).sin());
                    let own = [self.draw(), 0.0, 0.0, 0.0];
                    self.stamp(Mark::Seed, at, size, ([0.0; 3], 0.0), own);
                }
            }
            F::Watermelon => {
                self.skip(20);
                self.dots(1400.0, dots(0.05, 0.12, 0xc3cf8c, 0.2));
                self.scuffs(12.0, 5.0, 0.12, 0xb39c62, 0.004);
                let scars = dots(0.12, 0.4, 0xa48a56, 0.45).raised(0.01).rough(0.2);
                self.dots(30.0, scars);
            }
            F::Pumpkin => {
                let pores = dots(0.05, 0.13, 0xf3cf93, 0.62).raised(0.008).rough(0.1);
                self.dots(2600.0, pores.long(2.1));
                let warts = dots(0.18, 0.55, 0xc79a62, 0.6).raised(0.03).rough(0.25);
                self.dots(34.0, warts);
                self.scuffs(16.0, 5.5, 0.13, 0xd3a873, 0.035);
            }
            F::Butternut => {
                let pores = dots(0.03, 0.07, 0xf4dfb4, 0.5).raised(0.003);
                self.dots(1100.0, pores.long(1.6));
                let scars = dots(0.06, 0.2, 0x9a6c3a, 0.55).raised(0.006).rough(0.15);
                self.dots(46.0, scars);
                self.scuffs(14.0, 2.6, 0.07, 0xa87a48, 0.01);
            }
            F::Tomato => {
                self.dots(1600.0, dots(0.012, 0.028, 0xf0a052, 0.4));
                self.dots(12.0, dots(0.03, 0.07, 0xc9a25c, 0.6).rough(0.2));
                self.scuffs(2.0, 0.6, 0.035, 0xb98a4a, 0.004);
            }
            F::Aubergine => {
                self.dots(500.0, dots(0.014, 0.03, 0x7a5a72, 0.35));
                self.scuffs(5.0, 1.4, 0.035, 0x7a5a4e, 0.004);
            }
            F::Pepper => {
                self.dots(900.0, dots(0.012, 0.026, 0xf08a5a, 0.25));
                self.scuffs(4.0, 1.0, 0.05, 0xa9763e, 0.004);
            }
            F::Cucumber => {
                self.dots(2600.0, dots(0.018, 0.04, 0x8fa85a, 0.35));
                let young = blend(self.base, hex(0x3f7a2c), 0.6);
                let late = blend(self.base, hex(0xb3a238), 0.65);
                let foot = dim(self.stage(young, late), 0.8);
                for i in 0..100 {
                    let at = self.spread(f64::from(i), 100.0, 0.9);
                    let size = 0.13 + 0.12 * self.draw();
                    self.stamp(Mark::Wart, at, size, (foot, 0.35), [0.0; 4]);
                }
                self.scuffs(4.0, 1.4, 0.05, 0xb5a874, 0.004);
            }
            F::Courgette => {
                let flecks = Dots::new([0.022, 0.062], self.accent, 0.72).long(1.25);
                self.dots_where(3600.0, flecks, |u, _| 0.45 + 0.4 * (10.0 * TAU * u).cos());
                self.scuffs(9.0, 1.8, 0.05, 0xb8a86c, 0.004);
                self.dots(14.0, dots(0.05, 0.12, 0xa08a58, 0.5).rough(0.2));
            }
            F::Potato => {
                let corks = Dots::new([0.02, 0.06], self.accent, 0.6).raised(0.005);
                self.dots(420.0, corks);

                // Eyes crowd at one end.
                for i in 0..13 {
                    let i = f64::from(i);
                    let u = (i * 0.618 + 0.1 * self.draw()) % 1.0;
                    let t = 0.06 + 0.86 * (i / 13.0).powf(0.8);
                    let size = 0.5 + 0.22 * self.draw();
                    self.stamp(Mark::BudEye, [u, t], size, ([0.0; 3], 0.0), [0.0; 4]);
                }
                self.scuffs(8.0, 1.6, 0.07, 0x7a5836, -0.012);
            }
            F::Carrot => {
                for i in 0..135 {
                    let i = f64::from(i);
                    let at = self.spread(i, 135.0, 1.0);
                    let size = (0.24 + 0.6 * self.draw().powf(1.6)) * (0.45 + 0.55 * at[1]);
                    let deep = 0.5 + 0.7 * self.draw();
                    let thick = 0.034 + 0.024 * self.draw();
                    let sag = 0.09 * (self.draw() - 0.5);
                    if at[1] <= 0.94 {
                        let own = [deep, thick, sag, i];
                        self.stamp(Mark::Cleft, at, size, ([0.0; 3], 0.0), own);
                    }
                }
                self.dots(80.0, dots(0.03, 0.1, 0x6b4a2e, 0.42).rough(0.1));
                self.scuffs(7.0, 2.4, 0.06, 0xf0bd8c, 0.004);
            }
            F::Beetroot => {
                let corks = dots(0.025, 0.08, 0x8a6a55, 0.5).raised(0.006).rough(0.1);
                self.dots(260.0, corks);
                self.scuffs(9.0, 1.6, 0.08, 0x7d5c48, 0.012);
            }
            F::Onion => {
                // Dry scales crack along their veins.
                for _ in 0..11 {
                    let from = [self.draw(), 0.2 + 0.5 * self.draw(), 1.57];
                    let long = 1.0 + 2.4 * self.draw();
                    let crack = Line::plain(from, long, 0.022, UMBER, 0.6);
                    self.line(Line {
                        height: -0.012,
                        ..crack
                    });
                }
                let spots = dots(0.03, 0.13, SOOT, 0.35).rough(0.1);
                self.dots(40.0 + 120.0 * aged, spots);
            }
            F::Garlic => {
                self.dots(24.0 + 60.0 * aged, dots(0.03, 0.12, 0x8a6c4a, 0.4));
                self.scuffs(6.0, 1.4, 0.05, 0xa88a62, 0.004);
            }
            F::Broccoli => self.flower_buds(unripe),
            F::Kiwi => self.dots(260.0, dots(0.02, 0.05, 0x4a3319, 0.5).raised(0.004)),
            F::DragonFruit => {
                self.dots(420.0, dots(0.02, 0.06, 0xf3a3bf, 0.35));
                self.scuffs(6.0, 1.4, 0.06, 0x9a6a4a, 0.004);
            }
            F::Fig => {
                self.dots(620.0, dots(0.018, 0.045, 0xc9b9a4, 0.6).raised(0.003));

                // A ripe skin splits along its length.
                for _ in 0..9 {
                    let from = [self.draw(), 0.25 + 0.4 * self.draw(), 1.57];
                    let long = 0.6 + 1.1 * self.draw();
                    let split = Line::plain(from, long, 0.03, 0xd9b9a0, 0.45);
                    self.line(Line {
                        height: -0.02,
                        ..split
                    });
                }
            }
            F::Grapes => self.dots(90.0, dots(0.014, 0.035, BROWN, 0.35)),
            F::Chilli => {
                self.dots(160.0, dots(0.01, 0.022, 0xf08a5a, 0.25));
                self.scuffs(4.0, 1.2, 0.03, 0xb98a5a, 0.004);
            }
            F::BeanPod => {
                self.dots(120.0, dots(0.012, 0.03, 0x7a6a34, 0.4));
                self.scuffs(4.0, 1.0, 0.03, 0xa9995c, 0.004);
            }
            F::Leek => {
                self.dots(40.0, dots(0.02, 0.07, 0x8a7a5a, 0.35));
                self.scuffs(5.0, 2.0, 0.05, 0xc9b98a, 0.004);
            }
            F::Mushroom => {
                self.dots(60.0, dots(0.02, 0.07, 0xa98660, 0.35));
                let foot = dots(0.05, 0.14, 0x6b4f36, 0.4);
                self.dots_where(16.0, foot, |_, t| if t < 0.2 { 1.0 } else { 0.1 });
            }
            F::Maize | F::Cabbage | F::Lychee => {}
        }
    }

    fn skip(&mut self, count: u32) {
        for _ in 0..count {
            self.draw();
        }
    }

    /// Freckles, streaks along the skin, and scuffs.
    fn banana(&mut self) {
        let Figure { old, unripe, .. } = *self.figure;
        let noise = Noise::new(self.figure.seed);
        let freckles = Dots::new([0.018, 0.085 + 0.085 * old], hex(0x6a4420), 0.75);
        let count = (300.0 - 270.0 * unripe + 600.0 * old + 0.5).floor();
        self.dots_where(count, freckles.long(1.5), |u, t| {
            if t > 0.12 && t < 0.86 {
                0.4 + 0.6 * noise.at([u * 9.0, t * 9.0, 3.0])
            } else {
                0.1
            }
        });
        for _ in 0..9 {
            let from = [
                self.draw(),
                0.15 + 0.6 * self.draw(),
                1.57 + 0.5 * (self.draw() - 0.5),
            ];
            let long = 0.6 + 2.0 * self.draw();
            self.line(Line::plain(from, long, 0.035, 0x6a4420, 0.75));
        }
        self.scuffs(5.0, 0.9, 0.09, 0x6a4420, 0.004);
    }

    /// Buds of broccoli in small rosettes: tight and blue-green on top, looser and yellower
    /// between them.
    fn flower_buds(&mut self, unripe: f64) {
        let noise = Noise::new(self.figure.seed);
        let ground = self.stage(hex(0x4f8040), hex(0xb5a53a));
        let bright = blend(ground, self.accent, 0.55);
        let cool = blend(ground, hex(0x5a7f78), 0.35 * (1.0 - unripe));
        for i in 0..4300 {
            let [u, t] = self.spread(f64::from(i), 4300.0, 1.0);
            if t < 0.2 {
                continue;
            }
            let (z, x) = (u * TAU).sin_cos();
            let r = 5.0 * (PI * t).sin();
            let group = noise.at([3.0 + x * r, 9.0 * t, 3.0 + z * r]);
            let size = 0.052 + 0.05 * self.draw().powf(1.4);
            let own = 0.72 + 0.42 * self.draw() + 0.5 * (group - 0.5);
            let tone = blend(dim(ground, own), dim(cool, own), self.draw());
            let tone = blend(tone, bright, 0.42 * self.draw().powi(2));
            let own = [group, 0.0, 0.0, 0.0];
            self.stamp(Mark::FlowerBud, [u, t], size, (tone, 1.0), own);
        }
    }
}

impl Line {
    fn plain(from: [f64; 3], long: f64, size: f64, ink: u32, strength: f64) -> Self {
        Self {
            from,
            long,
            size,
            ink: hex(ink),
            strength,
            height: 0.0,
            gloss: 0.0,
            gain: 1.0,
        }
    }
}

/// `solid` of `produce_figure.wesl`: the noise in space of one piece, from 0 to 1.
struct Noise {
    values: Vec<f64>,
    order: Vec<u32>,
}
impl Noise {
    fn new(seed: u32) -> Self {
        let (values, order) = solid_noise(seed.wrapping_add(77));
        Self { values, order }
    }
    fn at(&self, p: [f64; 3]) -> f64 {
        let cell = p.map(|x| x.floor() as i64);
        let [x, y, z] = p.map(|x| {
            let a = x - x.floor();
            a * a * (3.0 - 2.0 * a)
        });
        let corner = |i: i64, j: i64, k: i64| {
            let wrap = |x: i64| (x & 255) as usize;
            let row = self.order[wrap(cell[0] + i)] as usize;
            let column = self.order[row + wrap(cell[1] + j)] as usize;
            self.values[column + wrap(cell[2] + k)]
        };
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let edge = |i, j| mix(corner(i, j, 0), corner(i, j, 1), z);
        mix(
            mix(edge(0, 0), edge(1, 0), x),
            mix(edge(0, 1), edge(1, 1), x),
            y,
        )
    }
}

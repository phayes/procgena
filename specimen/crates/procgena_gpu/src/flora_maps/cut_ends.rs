//! The wood that shows where the stems of a tree or shrub are cut: its settings for
//! `flora_cut_maps.wesl`, with the rings and splits that depend on random numbers in order.
//! ProcThreeTree 2.31.0 src/cut-wood.js.
use crate::mulberry::Rng;
use procgena_flora::{FloraOptions, srgb};
use std::f64::consts::{PI, TAU};

/// Fresh end grain of one kind of timber.
struct Timber {
    /// Colours of the heartwood and of the younger sapwood around it.
    heart: &'static str,
    sap: &'static str,
    /// Share of the radius that has turned to heartwood.
    share: f64,
    /// How clearly the late wood closes each year.
    late: f32,
    /// How strongly the pores and the pale rays show.
    pores: f32,
    rays: f32,
    /// Palms, tree ferns and dragon trees add no yearly rings. Their trunk is soft and packed
    /// with dark strands, closest under the rind.
    strands: bool,
}

#[rustfmt::skip]
fn timber(kind: &str) -> Timber {
    let (heart, sap, share, late, pores, rays) = match kind {
        "oak" => ("#b48b5e", "#dfcba6", 0.76, 0.5, 0.85, 0.8),
        "ash" => ("#cfae7f", "#e8d7b2", 0.4, 0.55, 0.8, 0.2),
        "pale" => ("#d8bb8f", "#ebdcbc", 0.42, 0.42, 0., 0.34),
        "pine" => ("#d2a06a", "#ecd7a8", 0.52, 1., 0., 0.12),
        "spruce" => ("#e2c594", "#eedcb4", 0.45, 0.86, 0., 0.12),
        "larch" => ("#c08253", "#e9d3a5", 0.76, 1., 0., 0.12),
        "cedar" => ("#ab6643", "#ecd9b1", 0.82, 0.72, 0., 0.12),
        "yew" => ("#bd7440", "#efe1bb", 0.84, 0.7, 0., 0.1),
        "walnut" => ("#6f4f3a", "#d8c4a0", 0.78, 0.45, 0.4, 0.12),
        "fruit" => ("#b27650", "#e7cfaa", 0.72, 0.42, 0., 0.32),
        "locust" => ("#ab8d45", "#e6dbab", 0.86, 0.55, 0.8, 0.2),
        "gum" => ("#a45a3f", "#dfc7a5", 0.84, 0.34, 0.25, 0.16),
        "tropical" => ("#a5724b", "#dfcba4", 0.8, 0.3, 0.35, 0.16),
        "ebony" => ("#46342c", "#dcc89c", 0.62, 0.3, 0.1, 0.1),
        "thorn" => ("#8e5a39", "#e4d09a", 0.74, 0.32, 0.4, 0.2),
        "olive" => ("#a9844f", "#e6d6a9", 0.7, 0.6, 0., 0.1),
        "soft" => ("#cdb891", "#e0d2b4", 0.4, 0.3, 0.45, 0.45),
        "palm" => ("#ccae80", "#a77c4d", 0.7, 0., 0., 0.),
        _ => ("#bf9869", "#e3cfa9", 0.62, 0.45, 0.2, 0.25),
    };
    Timber { heart, sap, share, late, pores, rays, strands: kind == "palm" }
}

/// Entries of a tile's rings from the pith to the bark, `RADII` in `flora_cut_maps.wesl`.
const RADII: usize = 8192;
/// Share of a tile's width that the radius of its slice takes up, `REACH` in the same file.
const REACH: f64 = 0.47;
/// First column and row of each tile, in quarters of the atlas. The trunk's is first and covers
/// three of them each way. `next_face` in `flora_saw.wesl` has the same order.
const TILES: [[u32; 2]; 8] = [
    [0, 0],
    [3, 0],
    [3, 1],
    [3, 2],
    [3, 3],
    [2, 3],
    [1, 3],
    [0, 3],
];

/// Buffers for the painter, in the order of its bindings 6 to 8.
pub(super) struct CutEnds {
    pub settings: Vec<u32>,
    pub rings: Vec<[u32; 2]>,
    pub marks: Vec<u8>,
}

/// The width and height in pixels of the maps for a plant's cut wood, or `None` if the plant
/// has no cut.
pub(super) fn size(o: &FloraOptions) -> Option<u32> {
    // An end shows its slice once and from close by, so it needs more pixels than the bark.
    let n = super::size(o, None, false);
    o.recipe
        .is_cut()
        .then(|| n.max((4 * n).min(1024)).min(2048))
}

/// Prepares the painting of a plant's cut wood on square maps `n` pixels wide.
pub(super) fn cut_ends(o: &FloraOptions, n: u32) -> CutEnds {
    let r = &o.recipe;
    let info = procgena_flora::profile(&r.species);
    let kind = info.and_then(|info| info["timber"].as_str());
    let timber = timber(kind.unwrap_or("plain"));
    let bytes = |hex: &str| srgb(hex).map(|c| 255. * c);

    // A chosen colour moves the sapwood with it and keeps the natural contrast.
    let own = bytes(timber.heart);
    let heart = if r.cut_colour.is_empty() {
        own
    } else {
        bytes(&r.cut_colour)
    };
    let mut sap = bytes(timber.sap);
    for ((sap, heart), own) in sap.iter_mut().zip(heart).zip(own) {
        *sap = (*sap * (1. + 0.55 * (heart / own.max(1.) - 1.))).min(250.);
    }
    let old = matches!(r.habit.as_str(), "dead" | "moss");
    let age = (r.cut_weathering + if old { 0.35 } else { 0. }).clamp(0., 1.);
    let char = if r.habit == "charred" { 0.9 } else { 0. };

    let mut settings = colour(heart).to_vec();
    settings.push(n);
    settings.extend(colour(sap));
    settings.extend(
        [
            timber.late,
            timber.pores,
            timber.rays,
            age as f32,
            char as f32,
        ]
        .map(f32::to_bits),
    );
    settings.extend([
        u32::from(timber.strands),
        u32::from(r.habit == "moss"),
        u32::from(r.habit == "snow"),
    ]);
    // The tiles hold vectors, so they start at a multiple of four words.
    settings.resize(settings.len().next_multiple_of(4), 0);

    let mut ends = CutEnds {
        settings,
        rings: Vec::with_capacity(TILES.len() * RADII),
        marks: vec![0; (n * n) as usize],
    };
    let look = Look {
        timber: &timber,
        bark: bytes(super::profile::bark_colour(r)),
        young: bytes(&r.young_bark),
        damage: age.max(0.9 * char),
    };
    for index in 0..TILES.len() {
        add_tile(&mut ends, o.default_seed, index, n, &look);
    }
    ends
}

/// What all tiles share.
struct Look<'a> {
    timber: &'a Timber,
    /// Colours of the bark on the trunk and on twigs.
    bark: [f64; 3],
    young: [f64; 3],
    /// How far splits have opened, from 0 to 1.
    damage: f64,
}

fn colour(rgb: [f64; 3]) -> [u32; 3] {
    rgb.map(|c| (c as f32).to_bits())
}

// Packs the settings of one tile, and draws its rings and splits.
fn add_tile(ends: &mut CutEnds, seed: u32, index: usize, n: u32, look: &Look) {
    let trunk = index == 0;
    let mut rng = Rng::new(seed.wrapping_add(6173 + 331 * index as u32));
    let noise = Noise(seed.wrapping_add(419 + 97 * index as u32));
    let corner = TILES[index].map(|k| k * n / 4);
    let width = if trunk { 3 * n / 4 } else { n / 4 };
    let radius = f64::from(width) * REACH;

    // The middle of the rings is not quite the middle of the stem.
    let away = rng.next_f64() * TAU;
    let far = if trunk { 0.1 } else { 0.15 } * (0.3 + 0.7 * rng.next_f64());
    let pith = [far * away.cos(), far * away.sin()];
    let years = if trunk {
        46 + (16. * rng.next_f64()).round() as u32
    } else {
        11 + (9. * rng.next_f64()).round() as u32
    };
    ends.rings.extend(year_rings(&mut rng, years, radius));
    let mut tile = Canvas {
        marks: &mut ends.marks,
        row: n as usize,
        corner: corner.map(|k| k as usize),
        width: width as usize,
    };
    if look.timber.strands {
        draw_strands(&mut tile, &mut rng, radius);
    } else {
        draw_splits(
            &mut tile,
            &mut rng,
            &noise,
            radius,
            pith,
            look.damage,
            trunk,
        );
    }
    let share = look.timber.share * if trunk { 1. } else { 0.86 } * (0.94 + 0.12 * rng.next_f64());
    let saw = rng.next_f64() * PI;
    let arc = 0.12 + 0.2 * rng.next_f64();

    // Fewer, softer marks of the saw fit across a branch than across a whole trunk.
    let ([teeth, strokes], bite) = if trunk {
        ([167, 37], 1.)
    } else {
        ([59, 13], 0.62)
    };
    let young = if trunk { 0. } else { 0.25 };
    let bark =
        std::array::from_fn(|c| 0.82 * (look.bark[c] + young * (look.young[c] - look.bark[c])));
    let rind = match (look.timber.strands, trunk) {
        (true, _) => 0.045,
        (_, true) => 0.052,
        _ => 0.082,
    };

    // `Tile` in `flora_cut_maps.wesl`, field by field.
    let bits = |v: f64| (v as f32).to_bits();
    let settings = &mut ends.settings;
    settings.extend(colour(bark));
    settings.push(noise.0);
    settings.extend(corner);
    settings.extend([width, u32::from(trunk || index.is_multiple_of(2))]);
    settings.extend([pith[0], pith[1], saw.cos(), saw.sin(), arc, bite].map(bits));
    settings.extend([teeth, strokes]);
    let edge = if trunk { 0.0035 } else { 0.007 };
    let core = if trunk { 0.011 } else { 0.03 };
    settings.extend([share, rind, edge, core].map(bits));
}

/// Years of growth from the pith outwards. Early years are wide, and droughts and crowding
/// leave runs of narrow ones. The bands are averaged over one pixel, so that tight rings fade
/// into a tone and never flicker.
fn year_rings(rng: &mut Rng, years: u32, radius: f64) -> impl Iterator<Item = [u32; 2]> + use<> {
    let mut slow = rng.next_f64();
    let widths: Vec<f64> = (0..years)
        .map(|i| {
            slow += 0.38 * (rng.next_f64() - slow);
            let width = (1.3 - 0.68 * f64::from(i) / f64::from(years))
                * (0.42 + 1.05 * slow)
                * (0.72 + 0.56 * rng.next_f64());
            width * if rng.next_f64() < 0.08 { 0.42 } else { 1. }
        })
        .collect();
    let total: f64 = widths.iter().sum();

    // Late wood darkens the end of each year, and pores open at its start.
    let mut late = vec![0.; RADII];
    let mut pores = vec![0.; RADII];
    let mut year = vec![0; RADII];
    let mut start = 0.;
    for (i, width) in widths.iter().enumerate() {
        let width = width / total;
        let strength = 0.62 + 0.5 * rng.next_f64();
        let share = 0.4 + 0.25 * rng.next_f64();
        let from = (start * RADII as f64).round() as usize;
        let to = if i + 1 == widths.len() {
            RADII
        } else {
            ((start + width) * RADII as f64).round() as usize
        };
        for k in from..to {
            let f = (k - from) as f64 / (to - from) as f64;
            late[k] = strength * ((f - share) / (1. - share)).clamp(0., 1.).powf(1.7);
            pores[k] = if f < 0.26 {
                strength * (PI * f / 0.26).sin()
            } else {
                0.
            };
            year[k] = i as u32;
        }
        start += width;
    }

    let span = ((0.62 * RADII as f64 / radius).round() as usize).max(1);
    let [late, pores] = [late, pores].map(|band| blur(&band, span));
    (0..RADII).map(move |k| {
        let halves = [late[k], pores[k]].map(|v| u32::from(half(v)));
        [halves[0] | halves[1] << 16, year[k]]
    })
}

/// The mean of the values up to `span` places away from each.
fn blur(source: &[f64], span: usize) -> Vec<f64> {
    let mut sums = vec![0.];
    for value in source {
        sums.push(sums[sums.len() - 1] + value);
    }
    (0..source.len())
        .map(|k| {
            let [from, to] = [k.saturating_sub(span), (k + span + 1).min(source.len())];
            (sums[to] - sums[from]) / (to - from) as f64
        })
        .collect()
}

/// The half float closest to a number from 0 to 2, as `unpack2x16float` reads it.
fn half(v: f64) -> u16 {
    if v < 2f64.powi(-14) {
        return (v * 2f64.powi(24)).round() as u16;
    }
    let exponent = v.log2().floor();
    let fraction = (v / exponent.exp2() - 1.) * 1024.;
    // A fraction that rounds up to 1 carries into the exponent, as it should.
    (((exponent as i32 + 15) << 10) + fraction.round() as i32) as u16
}

/// ProcThreeTree's repeating noise for one seed.
struct Noise(u32);

impl Noise {
    fn corner(&self, x: u32, y: u32) -> f64 {
        const DRAW: u32 = 0x6d2b_79f5;
        let before = (y * 256 + x).wrapping_mul(DRAW);
        Rng::new(self.0.wrapping_add(before)).next_f64()
    }

    /// Noise from 0 to 1 at a place on a square of size 1, which it divides into `w` by `h`
    /// cells.
    fn at(&self, u: f64, v: f64, w: u32, h: u32) -> f64 {
        let [x, y] = [u * f64::from(w), v * f64::from(h)];
        let [left, low] = [x.floor(), y.floor()];
        let smooth = |t: f64| t * t * (3. - 2. * t);
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let [a, b] = [smooth(x - left), smooth(y - low)];
        let wrap = |i: f64, n: u32| i.rem_euclid(f64::from(n)) as u32;
        let [left, right] = [wrap(left, w), wrap(left + 1., w)];
        let [low, high] = [wrap(low, h), wrap(low + 1., h)];
        mix(
            mix(self.corner(left, low), self.corner(right, low), a),
            mix(self.corner(left, high), self.corner(right, high), a),
            b,
        )
    }
}

/// One tile of the picture of splits and strands.
struct Canvas<'a> {
    marks: &'a mut [u8],
    /// Width of the whole picture.
    row: usize,
    corner: [usize; 2],
    width: usize,
}

impl Canvas<'_> {
    /// Darkens the pixels up to `reach` away from a place on the tile to at least what `cover`
    /// gives for their distance from it, from 0 to 1.
    fn stamp(&mut self, at: [f64; 2], reach: f64, cover: impl Fn([f64; 2]) -> f64) {
        let last = self.width as f64 - 1.;
        let [columns, rows] = at.map(|c| {
            let [from, to] = [(c - reach).floor().max(0.), (c + reach).floor().min(last)];
            from as usize..(to + 1.).max(0.) as usize
        });
        for y in rows {
            for x in columns.clone() {
                let away = [x as f64 + 0.5 - at[0], y as f64 + 0.5 - at[1]];
                let value = (255. * cover(away).clamp(0., 1.)).round() as u8;
                let place = (self.corner[1] + y) * self.row + self.corner[0] + x;
                self.marks[place] = self.marks[place].max(value);
            }
        }
    }
}

/// Draws the splits that open as the wood dries. They run along the rays: short ones from the
/// bark inwards, and the main ones from the pith.
fn draw_splits(
    tile: &mut Canvas,
    rng: &mut Rng,
    noise: &Noise,
    radius: f64,
    pith: [f64; 2],
    age: f64,
    trunk: bool,
) {
    let centre = 0.5 * tile.width as f64;
    let main = 1 + u32::from(rng.next_f64() < 0.5) + (age * 1.6).round() as u32;
    let [few, more] = if trunk { [8., 30.] } else { [3., 11.] };
    let small = (few + more * age * (0.6 + 0.4 * rng.next_f64())).round() as u32;
    let turn = rng.next_f64() * TAU;
    for i in 0..main + small {
        // Where the split starts and ends, how wide it opens and how it bends.
        let inner = i < main;
        let angle = turn
            + if inner {
                f64::from(i) * TAU / f64::from(main) + 0.9 * (rng.next_f64() - 0.5)
            } else {
                rng.next_f64() * TAU
            };
        let from = if inner {
            0.
        } else {
            1. - (0.05 + (0.1 + 0.5 * age) * rng.next_f64().powf(1.8))
        };
        let to = if inner {
            0.22 + (0.28 + 0.42 * age) * rng.next_f64()
        } else {
            0.985
        };
        let opening = if inner {
            0.0035 + 0.0065 * age
        } else {
            0.0022 + 0.0048 * age
        };
        let width = radius * opening * (0.5 + rng.next_f64());
        let lane = (f64::from(i) + 0.5) / 64.;
        let bend = 0.1 * (rng.next_f64() - 0.5);

        let steps = ((to - from) * radius * 1.7).round() as u32;
        for k in 0..=steps {
            // A split follows one ray, then steps across to the next.
            let t = f64::from(k) / f64::from(steps.max(1));
            let r = from + (to - from) * t;
            let drift = 0.034 * (noise.at(r, lane, 9, 64) - 0.5)
                + 0.012 * (noise.at(r, lane, 41, 64) - 0.5);
            let a = angle + bend * t + drift / r.max(0.12);
            let [across, along] = a.sin_cos().into();
            let at = [
                centre + radius * (pith[0] * (1. - r) + r * along),
                centre + radius * (pith[1] * (1. - r) + r * across),
            ];
            let open = if inner {
                (PI * (0.14 + 0.86 * t)).sin().max(0.).powf(0.7)
            } else {
                t.powf(0.6)
            };
            let half = width * open * (0.55 + 0.9 * noise.at(r, lane + 0.37, 23, 64));
            tile.stamp(at, (half + 1.).ceil(), |[x, y]| {
                if (x * along + y * across).abs() > 1. {
                    return 0.;
                }
                let off = (x * across - y * along).abs();
                (half - off + 0.5).clamp(0., 1.) * (0.4 + 0.75 * half).min(1.)
            });
        }
    }
}

/// Draws the cut ends of the strands in a palm: dark dots, packed ever closer towards the rind.
fn draw_strands(tile: &mut Canvas, rng: &mut Rng, radius: f64) {
    let centre = 0.5 * tile.width as f64;
    for _ in 0..2300 {
        let r = 0.96 * rng.next_f64().powf(0.36);
        let a = rng.next_f64() * TAU;
        let at = [centre + radius * r * a.cos(), centre + radius * r * a.sin()];
        let dot = (radius * (0.0052 + 0.005 * rng.next_f64()) * (1.2 - 0.4 * r)).max(0.55);
        let shade = 0.55 + 0.45 * rng.next_f64();
        tile.stamp(at, (dot + 1.).ceil(), |[x, y]| {
            shade * (dot - x.hypot(y) + 0.5).clamp(0., 1.)
        });
    }
}

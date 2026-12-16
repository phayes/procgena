//! Western Sword Fern geometry, ported from ProcThreeTree.
//!
//! The close-up mesh is grown in units of mature height and scaled at the end.
//! The order of random draws, vertices and triangles follows the original, so
//! a seed gives the same plant.

use std::f64::consts::{PI, TAU};

use glam::{DVec3, Vec3};

use crate::flora_reference::{Plan, Recipe, Surface, rng::Rng};

// The species profile. Lengths are fractions of the mature height.
const SPREAD: f64 = 1.12;
const FRONDS: f64 = 21.0;
/// Bare fraction of the stem below the first pinna.
const STIPE: f64 = 0.18;
const PINNA_PAIRS: f64 = 33.0;
const PINNA_LENGTH: f64 = 0.098;

/// Colour that dry fronds fade towards.
const STRAW: &str = "#b98e4b";
/// Material tile shared by all the stems. Pinnae use the other three.
const STEM_TILE: usize = 2;

/// Grows a Western Sword Fern: modelled fronds for close-ups, otherwise
/// crossed cards.
pub(crate) fn grow(p: &Recipe, patch_atlas: bool) -> Plan {
    let mut rng = Rng::new(p.seed);
    let (foliage, leaves) = if p.detail == "closeup" {
        grow_fronds(p, &mut rng)
    } else {
        grow_cards(p, &mut rng, patch_atlas)
    };
    Plan {
        foliage,
        leaves,
        ..Default::default()
    }
}

/// The curve and local frame of one frond's central stem.
struct Frond {
    base: DVec3,
    outward: DVec3,
    side: DVec3,
    reach: f64,
    rise: f64,
    lift: f64,
    skew: f64,
}

impl Frond {
    fn point(&self, t: f64) -> DVec3 {
        let bow = (PI * t).sin();
        self.base
            + self.outward * (self.reach * t * (0.64 + 0.36 * t))
            + DVec3::Y * (self.rise * t + self.lift * bow).max(0.018 * t)
            + self.side * (self.skew * bow)
    }

    fn tangent(&self, t: f64) -> DVec3 {
        curve_tangent(|t| self.point(t), t)
    }

    fn normal(&self, t: f64) -> DVec3 {
        self.tangent(t).cross(self.side).normalize()
    }
}

/// One serrated leaflet, attached at `root` and growing along `axis`.
struct Pinna {
    root: DVec3,
    axis: DVec3,
    normal: DVec3,
    length: f64,
    width: f64,
    colour: DVec3,
    roll: f64,
}

fn grow_fronds(p: &Recipe, rng: &mut Rng) -> (Surface, usize) {
    let mut out = Surface::default();
    let dry = p.variant == "dry";
    let unfurling = p.variant == "unfurling";
    let abundance = match p.variant.as_str() {
        "sparse" => 0.55,
        "lush" => 1.32,
        _ => 1.0,
    };
    let count = if p.density > 0.0 {
        (p.density * FRONDS * abundance).round().max(1.0) as usize
    } else {
        0
    };

    let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
    let start = rng.next_f64() * TAU;
    let mut jitter = || (rng.next_f64() - 0.5) * p.variation * 2.0;

    let straw = linear(STRAW);
    let green = mix(linear(&p.leaf), straw, if dry { 0.81 } else { 0.0 });
    let tip = mix(linear(&p.tips), straw, if dry { 0.91 } else { 0.0 });
    let stem_colour = mix(green, tip, 0.44);

    // Material tiles advance on their own, without drawing from the shape's
    // random stream.
    let mut blade = u64::from(p.seed);

    for i in 0..count {
        // Fronds run from the youngest, upright ones to the oldest, outer ones.
        let age = (i as f64 + 0.28) / count as f64;
        let azimuth = start + i as f64 * golden_angle + jitter() * 0.25;
        let outward = DVec3::new(azimuth.sin(), 0.0, azimuth.cos());
        let side = DVec3::new(azimuth.cos(), 0.0, -azimuth.sin());

        // A full crown always keeps one young frond that is still curled.
        let juvenile = count > 5 && i == count / 4 && !dry;
        let openness = if juvenile {
            0.25
        } else if unfurling {
            0.35 + 0.59 * age
        } else {
            1.0
        };
        let open = (p.unfurl * openness).clamp(0.0, 1.0);
        let vigour = 1.0 + 0.115 * jitter();

        let frond = Frond {
            base: outward * (0.055 * age.sqrt()),
            outward,
            side,
            reach: SPREAD * 0.86 * (0.14 + 0.86 * age.powf(0.68)) * (0.25 + 0.75 * open) * vigour,
            rise: (0.899 - 0.825 * age * p.frond_arch.min(1.04) * open)
                * vigour
                * (0.69 + 0.31 * open),
            lift: (0.084 + 0.166 * age) * p.frond_arch * open,
            skew: 0.124 * jitter(),
        };

        let freshness = 0.025 + 0.29 * (1.0 - age).powf(1.4);
        let mut colour = mix(green, tip, freshness) * (1.06 - 0.21 * age + 0.32 * jitter());
        let hue = (azimuth * 3.1).sin() * p.variation;
        colour.x *= 0.89 + 0.24 * hue;
        colour.z *= 1.13 - 0.27 * hue;

        let radii = [0.0048, 0.0048 * 0.19];
        add_stem(
            &mut out,
            |t| frond.point(t),
            side,
            radii,
            stem_colour,
            28,
            5,
        );
        if open < 0.99 {
            add_crozier(&mut out, &frond, open, tip);
        }
        if open <= 0.064 {
            continue;
        }

        let scale = (0.25 + 0.75 * open) * p.frond_width * vigour;
        let pairs = (PINNA_PAIRS * (0.69 + 0.31 * open)).round().max(3.0) as usize;
        for k in 0..pairs {
            let turn = k as f64 * golden_angle;
            for sign in [-1.0, 1.0] {
                // Opposite pinnae are staggered, and crowd towards the tip.
                let stagger = 0.12 * (turn + sign + azimuth).sin();
                let along = (k as f64 + 0.47 + 0.135 * sign + stagger) / pairs as f64;
                let v = 1.0 - (1.0 - along).powf(1.25);
                let u = STIPE + (1.0 - STIPE) * v;
                let normal = frond.normal(u);
                let pitch = 0.41 + 0.7 * stagger;
                let axis = (side * sign
                    + frond.tangent(u) * (pitch + 0.45 * v * v)
                    + normal * (0.16 * (azimuth + v * 6.0).sin() + 0.55 * stagger))
                    .normalize();

                let shape = (0.55 + 0.48 * (PI * v).sin().powf(0.67)) * (1.0 - 0.86 * v.powi(4));
                let length = PINNA_LENGTH * scale * shape * (1.0 + 0.14 * jitter());
                let shade = (0.83 + 0.25 * v) * (1.0 + 0.076 * (turn + sign).sin());
                let pinna = Pinna {
                    root: frond.point(u),
                    axis,
                    normal,
                    length: length.max(0.006),
                    width: 0.013 * scale * (0.56 + 0.44 * shape),
                    colour: colour * shade,
                    roll: 0.33 * (u * 7.0 + azimuth + 0.65 * sign).sin(),
                };
                add_pinna(&mut out, &pinna, blade_tile(blade), p.variation);
                blade += 1;
            }
        }
    }

    scale_to_recipe(&mut out, p);
    smooth_normals(&mut out);
    (out, count)
}

/// Adds the curled tip of a frond that has not fully opened.
fn add_crozier(out: &mut Surface, frond: &Frond, open: f64, colour: DVec3) {
    let top = frond.point(1.0);
    let axis = frond.tangent(1.0);
    let normal = frond.normal(1.0);
    let radius = 0.012 + 0.048 * (1.0 - open);
    let spiral = |t: f64| {
        let angle = t * PI * 3.39;
        let r = radius * (1.0 - 0.89 * t);
        top + normal * (radius - r * angle.cos()) + axis * (r * angle.sin())
    };
    let radii = [radius * 0.157, radius * 0.094];
    add_stem(out, spiral, frond.side, radii, colour, 38, 6);
}

/// Sweeps a tapering tube along `path`. `radii` are those at its two ends.
fn add_stem(
    out: &mut Surface,
    path: impl Fn(f64) -> DVec3,
    side: DVec3,
    radii: [f64; 2],
    colour: DVec3,
    rows: usize,
    sides: usize,
) {
    for row in 0..=rows {
        let t = row as f64 / rows as f64;
        let centre = path(t);
        let tangent = curve_tangent(&path, t);
        let normal = tangent.cross(side).normalize();
        let across = normal.cross(tangent);
        let radius = radii[0] + (radii[1] - radii[0]) * t;
        for col in 0..=sides {
            let u = col as f64 / sides as f64;
            let angle = TAU * col as f64 / sides as f64;
            let pos = centre + across * (radius * angle.cos()) + normal * (radius * angle.sin());
            let tint = colour * (0.69 + 0.32 * t + 0.12 * angle.cos());
            add_vertex(out, pos, tint, STEM_TILE, u, t);
            if row > 0 && col > 0 {
                join_previous_row(out, sides);
            }
        }
    }
}

/// Adds a pinna as a narrow blade with a toothed edge and a central crease.
fn add_pinna(out: &mut Surface, pinna: &Pinna, tile: usize, variation: f64) {
    const ROWS: usize = 10;
    const COLS: usize = 2;

    let &Pinna {
        root,
        axis,
        normal,
        length,
        width,
        colour,
        roll,
    } = pinna;
    let across = axis.cross(normal).normalize();
    // The position varies each pinna without drawing from the random stream.
    let phase = 57.0 * root.y + 31.0 * root.x - 23.0 * root.z;
    let twist = variation * phase.sin();

    for row in 0..=ROWS {
        let t = row as f64 / ROWS as f64;
        // Rounding can take the sine just below zero at the tip.
        let bow = (PI * t).sin();
        let tooth = if row % 2 == 1 { 0.81 } else { 1.0 };
        let span = 0.025 + bow.max(0.0).powf(0.54) * (1.19 - 0.46 * t) * tooth;
        for col in 0..=COLS {
            // From -1 at one edge to 1 at the other.
            let x = (2 * col) as f64 / COLS as f64 - 1.0;
            let edge = width * x * span * (1.0 + 0.078 * twist * (9.0 * t + x).sin());
            let pos = root
                + axis * (length * t + edge * (0.14 * x + 0.09 * roll))
                + across * (length * 0.069 * bow * (roll * 8.0).sin())
                + across * edge
                + normal
                    * (length * (0.061 * bow - 0.072 * t * t)
                        + edge * (roll + 0.15 * x + twist * (0.54 * t - 0.11)));
            let mut tint = colour
                * ((0.74 + 0.37 * t) * (0.96 - 0.084 * x * x + 0.04 * (13.0 * t + roll).sin()));
            tint.x *= 1.0 + 0.16 * twist;
            tint.z *= 1.0 - 0.18 * twist;
            let u = col as f64 / COLS as f64;
            add_vertex(out, pos, tint, tile, u, t * (0.93 + 0.07 * phase.cos()));
            if row > 0 && col > 0 {
                join_previous_row(out, COLS);
            }
        }
    }
}

/// Picks one of the three blade tiles for the pinna with this running number.
fn blade_tile(blade: u64) -> usize {
    match (blade + (blade as f64 * 0.618) as u64) % 3 {
        0 => 0,
        1 => 1,
        _ => 3,
    }
}

/// Adds a vertex whose `u` and `v` lie within one material tile.
///
/// The four tiles fill the upper UV quadrant of the atlas, each with a 5%
/// border. Normals are placeholders until [`smooth_normals`] runs.
fn add_vertex(out: &mut Surface, pos: DVec3, colour: DVec3, tile: usize, u: f64, v: f64) {
    let atlas_u = 0.5 + 0.25 * ((tile % 2) as f64 + 0.05 + 0.9 * u);
    let atlas_v = 0.5 + 0.25 * ((tile / 2) as f64 + 0.05 + 0.9 * v);
    out.vertex(pos, DVec3::Y, atlas_u, atlas_v, colour);
}

/// Joins the newest vertex to its neighbours in a grid with `cols` columns of
/// quads.
fn join_previous_row(out: &mut Surface, cols: usize) {
    let k = out.count() - 1;
    out.quad(k - cols - 2, k - cols - 1, k, k - 1);
}

fn curve_tangent(path: impl Fn(f64) -> DVec3, t: f64) -> DVec3 {
    (path((t + 0.002).min(1.0)) - path((t - 0.002).max(0.0))).normalize()
}

/// Applies the recipe's spread, lean and height to the unit-height plant.
fn scale_to_recipe(out: &mut Surface, p: &Recipe) {
    let width = p.spread / SPREAD;
    for pos in &mut out.pos {
        let q = Vec3::from_array(*pos).as_dvec3();
        let scaled = DVec3::new(q.x * width + q.y * p.lean, q.y, q.z * width) * p.height;
        *pos = scaled.as_vec3().to_array();
    }
}

/// Replaces the normals with area-weighted averages of the adjoining faces.
fn smooth_normals(out: &mut Surface) {
    out.nor.fill([0.0; 3]);
    for triangle in out.idx.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| i as usize);
        let [pa, pb, pc] = [a, b, c].map(|i| Vec3::from_array(out.pos[i]).as_dvec3());
        let face = (pc - pb).cross(pa - pb);
        for i in [a, b, c] {
            let sum = Vec3::from_array(out.nor[i]).as_dvec3() + face;
            out.nor[i] = sum.as_vec3().to_array();
        }
    }
    for normal in &mut out.nor {
        let unit = Vec3::from_array(*normal).as_dvec3().normalize_or_zero();
        *normal = unit.as_vec3().to_array();
    }
}

/// Builds upright cards that cross at the root, each showing one of the four
/// views in the atlas.
fn grow_cards(p: &Recipe, rng: &mut Rng, patch_atlas: bool) -> (Surface, usize) {
    let mut out = Surface::default();
    let hash = p.planes == "hash";
    let count = if p.density > 0.0 {
        match p.planes.as_str() {
            "flat" => 1,
            "cross" => 2,
            "hash" => 4,
            // "star", the fern's own layout.
            _ => 3,
        }
    } else {
        0
    };
    let width = p.height * p.spread;
    let first_tile = (rng.next_f64() * 4.0) as usize;
    let (tiles, inset) = if patch_atlas { (3, 0.035) } else { (4, 0.0) };

    for i in 0..count {
        let angle = if hash {
            (i % 2) as f64 * PI / 2.0
        } else {
            i as f64 * PI / count as f64
        };
        let side = DVec3::new(angle.cos(), 0.0, angle.sin());
        let normal = DVec3::new(-side.z, 0.0, side.x);
        // A hash sets its parallel pairs apart, so the outline keeps its volume.
        let offset = match (hash, i < 2) {
            (false, _) => 0.0,
            (true, true) => -0.24,
            (true, false) => 0.24,
        };
        let tilt = match (count, i % 2) {
            (1, _) => 0.0,
            (_, 0) => -0.13,
            _ => 0.13,
        };
        let tile = (first_tile + i) % tiles;
        let top = if i == 0 {
            p.height
        } else {
            p.height * (1.0 + (rng.next_f64() - 0.5) * p.variation * 0.28)
        };

        // The bottom edge sits just below the ground and is darker.
        for (y, level, shade) in [(0.0, -0.025, 0.56), (1.0, 1.0, 1.14)] {
            for x in [-1.0, 1.0] {
                let mut pos = side * (width * x) + normal * (width * (offset + y * tilt));
                pos.y = top * level;
                pos.x += p.lean * top * y;
                let bent = (DVec3::Y + side * (x * 0.46) + normal * 0.13).normalize();
                let tint = shade * (1.0 + (rng.next_f64() - 0.5) * p.variation * 0.33);
                out.vertex(
                    pos,
                    bent,
                    ((tile % 2) as f64 + 0.5 + x * (0.5 - inset)) * 0.5,
                    ((tile / 2) as f64 + inset + y * (1.0 - 2.0 * inset)) * 0.5,
                    DVec3::splat(tint),
                );
            }
        }
        let base = i * 4;
        out.quad(base, base + 1, base + 3, base + 2);
    }
    (out, count)
}

/// Reads an sRGB hex colour as linear RGB, with three.js's constants.
fn linear(hex: &str) -> DVec3 {
    DVec3::from_array(procgena_flora::srgb(hex).map(|c| {
        if c < 0.04045 {
            c * 0.0773993808
        } else {
            (c * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    }))
}

fn mix(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    a + (b - a) * t
}

//! The parts of a piece: its body, the faces of a cut, and the stalks, leaves and hairs that
//! stand on it. Each is a grid that the shaders fill with vertices. After ProcThreeTree 2.31.0,
//! `nature/produce.js`; see `fruit/LICENSE-TreeGen`.
//!
//! Seeded draws happen here, in ProcThreeTree's order, so equal seeds give equal pieces.

use super::figure::Figure;
use crate::mulberry::Rng;
use bytemuck::{Pod, Zeroable};
use procgena_fruit::{CutKind, ProduceForm};
use std::f64::consts::{PI, TAU};

pub(super) type Vec3 = [f64; 3];

/// One grid of vertices, `Part` in `produce_parts.wesl`.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Part {
    /// What fills the grid, a [`Kind`].
    pub kind: u32,
    /// Its first vertex.
    pub start: u32,
    /// Its first cross section, for solids.
    pub ring: u32,
    pub flags: u32,
    /// The grid is `rows + 1` by `cols + 1` vertices.
    pub rows: u32,
    pub cols: u32,
    /// How many of its rows and columns are drawn.
    pub kept_rows: u32,
    pub kept_cols: u32,
    /// 1 for the piece itself, 2 for what grows on it and 3 for its flesh.
    pub section: u32,
    pub instance: u32,
    /// How a solid starts, `Anchor`.
    pub anchor: u32,
    pub size_kind: u32,
    pub tint_kind: u32,
    /// The draw that decides the shade of the first vertex.
    pub draw: u32,
    pub pad: [u32; 2],
    /// Left, bottom, width and height in the maps.
    pub cell: [f32; 4],
    /// The path of a solid is `a + b t + c t² + d g(t)`, where `g` is `t` to the power `d.w`,
    /// or the sine of `-d.w t` if that is negative.
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    /// Sideways waves of a path along X and Z, each with its pace and start.
    pub wave: [f32; 4],
    pub pace: [f32; 4],
    /// The radius of a solid is `x + y exp(-z t) + w t^fall`.
    pub radius: [f32; 4],
    /// `fall`, then flatness, greatest thickness (0 for none) and cup of the cross section.
    pub section_shape: [f32; 4],
    /// Strength of a first wave around the cross section: `x + y t + z exp(-w t)`.
    pub flute: [f32; 4],
    /// Its count, start and twist, then the count of a second wave.
    pub flute_turn: [f32; 4],
    /// Strength `x + y t + z exp(-5 t)` and start of the second wave.
    pub flute_more: [f32; 4],
    /// The way that the cross section faces, and the ripple of its edges.
    pub facing: [f32; 4],
    /// Colours at the start, at the end and on the end's own face. `w` holds the share of the
    /// second colour at the start, its gain along the solid, and where the end's face begins.
    pub colours: [[f32; 4]; 3],
    /// Brightness at the start, its gain, that of a wave along the solid and how much each
    /// vertex adds at random.
    pub shade: [f32; 4],
}

/// What fills the grid of a part. The numbers are those of `produce_parts.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Kind {
    Body = 0,
    /// A face of a cut from end to end.
    Flank = 1,
    /// A face of a cut across.
    Disc = 2,
    Solid = 3,
    /// The calyx of an aubergine.
    Calyx = 4,
    /// A scale of a dragon fruit.
    Scale = 5,
    LeekLeaf = 6,
    CabbageLeaf = 7,
    /// A kernel of maize that stands out.
    Kernel = 8,
}

pub(super) const WRAPS: u32 = 1;
pub(super) const CLOSED_START: u32 = 2;
pub(super) const CLOSED_END: u32 = 4;
/// Gives way to the weight of the piece instead of carrying it.
pub(super) const LIMP: u32 = 8;
/// Ends under the cut where the knife meets it.
pub(super) const TRIMMED: u32 = 16;
/// Follows the bend of the piece.
pub(super) const CURVED: u32 = 32;
const CLOSED: u32 = CLOSED_START | CLOSED_END;

/// Where a solid starts, if not at its own point.
#[derive(Clone, Copy, Default)]
#[repr(u32)]
enum Anchor {
    #[default]
    Free = 0,
    /// A fine root at the place `d.xy` of the skin. `a` is added to the way out of it.
    Root = 1,
    /// A fibre along the skin: `a` holds its place, drift and twist, `b` its reach and lift.
    Fibre = 2,
    /// A hair on a circle that turns: `a` holds the turn and its gain, the radius and its gain.
    Turning = 3,
}

/// The radius along a solid, `radius` in `produce_rings.wesl`.
#[derive(Clone, Copy, Default)]
#[repr(u32)]
enum Size {
    #[default]
    Plain = 0,
    BananaCrown = 1,
    PineappleLeaf = 2,
    Tube = 3,
    Sepal = 4,
    /// Plain with a knot near the end.
    Knotted = 5,
    Dome = 6,
    Husk = 7,
    Trunk = 8,
}

/// Colours along a solid, `tinted` in `produce_mesh.wesl`.
#[derive(Clone, Copy, Default)]
#[repr(u32)]
enum Tone {
    #[default]
    Plain = 0,
    BananaCrown = 1,
    PineappleLeaf = 2,
    PumpkinStalk = 3,
    Trunk = 4,
}

/// The triangles and vertices of a list of parts.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Totals {
    pub vertices: u32,
    pub rings: u32,
    /// Drawn triangles, if the knife takes no part away.
    pub triangles: u32,
}

/// What [`parts`] needs beside the figure.
pub(super) struct Look {
    /// Colours of the skin in linear light.
    pub base: Vec3,
    pub accent: Vec3,
    /// How much of the full mesh is drawn, from 0 to 1.
    pub factor: f64,
}

/// The parts of a piece in the order that ProcThreeTree builds them.
pub(super) fn parts(f: &Figure, look: &Look) -> (Vec<Part>, Totals) {
    let mut kit = Kit::new(f, look);
    kit.build();
    (kit.parts, kit.totals)
}

/// A share of the maps: left, bottom, width and height.
pub(super) type Cell = [f64; 4];
pub(super) struct Cells {
    pub skin: Cell,
    pub stalk: Cell,
    pub leaf: Cell,
    pub flesh: Cell,
}

/// The skin takes the full width of the maps. The cells above it hold the grain of stalks, the
/// veins of leaves and, for a cut piece, its flesh.
pub(super) fn cells(form: ProduceForm, cut: bool) -> Cells {
    // A margin round each part repeats its edge for the smaller maps.
    const MARGIN: f64 = 1.0 / 128.0;
    let heads = matches!(form, ProduceForm::Cabbage | ProduceForm::Broccoli);
    let split = if cut || heads { 0.5 } else { 0.75 };
    let wide = if cut { 0.25 } else { 0.5 };
    let above = |x: f64, w: f64| {
        [
            x + MARGIN,
            split + MARGIN,
            w - 2.0 * MARGIN,
            1.0 - split - 2.0 * MARGIN,
        ]
    };
    Cells {
        skin: [MARGIN, MARGIN, 1.0 - 2.0 * MARGIN, split - 2.0 * MARGIN],
        stalk: above(0.0, wide),
        leaf: above(wide, wide),
        flesh: above(0.5, 0.5),
    }
}

const WHITE: Vec3 = [1.0; 3];
const UP: Vec3 = [0.0, 1.0, 0.0];
/// The angle between successive leaves of a spiral.
const TURN: f64 = 2.399_963_229_728_653_5;

const WOOD: u32 = 0x6b4f33;
const PALE: u32 = 0xc9b98a;
const DRY: u32 = 0x8a6f4b;
const DARK: u32 = 0x33261a;
const GREEN: u32 = 0x5f7f35;
const FRESH: u32 = 0x86a354;
const CREAM: u32 = 0xe6dcb4;

/// An sRGB colour in linear light.
pub(super) fn colour(hex: u32) -> Vec3 {
    [16, 8, 0].map(|shift| {
        let c = f64::from(hex >> shift & 255) / 255.0;
        if c < 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn scale(a: Vec3, s: f64) -> Vec3 {
    a.map(|x| x * s)
}
fn mix(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn normalize(a: Vec3) -> Vec3 {
    let length = a[0].hypot(a[1]).hypot(a[2]);
    scale(a, if length == 0.0 { 1.0 } else { 1.0 / length })
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// The point at the angle `a` of a level circle.
fn circle(a: f64, r: f64, y: f64) -> Vec3 {
    [a.cos() * r, y, -a.sin() * r]
}
fn word([x, y, z]: Vec3, w: f64) -> [f32; 4] {
    [x, y, z, w].map(|x| x as f32)
}
fn single<const N: usize>(a: [f64; N]) -> [f32; N] {
    a.map(|x| x as f32)
}

/// The line down the middle of a solid. See [`Part::a`].
#[derive(Clone, Copy)]
struct Path {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    d: Vec3,
    power: f64,
    wave: [f64; 2],
    pace: [f64; 4],
    curved: bool,
    anchor: Anchor,
}
impl Path {
    fn new(a: Vec3, b: Vec3) -> Self {
        Self {
            a,
            b,
            c: [0.0; 3],
            d: [0.0; 3],
            power: 1.0,
            wave: [0.0; 2],
            pace: [0.0; 4],
            curved: false,
            anchor: Anchor::Free,
        }
    }
    fn between(from: Vec3, to: Vec3) -> Self {
        Self::new(from, add(to, scale(from, -1.0)))
    }
    /// Pushes the middle of the path aside by `sag`.
    fn sag(mut self, sag: Vec3) -> Self {
        self.b = add(self.b, scale(sag, 4.0));
        self.c = add(self.c, scale(sag, -4.0));
        self
    }
    fn squared(mut self, c: Vec3) -> Self {
        self.c = add(self.c, c);
        self
    }
    /// Adds `d` times `t` to the power `power`, or times the sine of `-power t`.
    fn powered(mut self, d: Vec3, power: f64) -> Self {
        (self.d, self.power) = (d, power);
        self
    }
    /// Adds waves along X and Z, each `[strength, pace, start]`.
    fn waved(mut self, x: [f64; 3], z: [f64; 3]) -> Self {
        self.wave = [x[0], z[0]];
        self.pace = [x[1], x[2], z[1], z[2]];
        self
    }
    fn curved(mut self) -> Self {
        self.curved = true;
        self
    }
    /// The part of the path from its start to the share `s`, which may lie past its end.
    fn cut_at(mut self, s: f64) -> Self {
        self.b = scale(self.b, s);
        self.c = scale(self.c, s * s);
        if self.power < 0.0 {
            self.power *= s;
        } else {
            self.d = scale(self.d, s.powf(self.power));
        }
        self.pace[0] *= s;
        self.pace[2] *= s;
        self
    }
}

/// A radius `base + swell exp(-decay t) + flare t^power`, or one of the special [`Size`]s with
/// its own use of the numbers.
#[derive(Clone, Copy)]
struct Radius(Size, [f64; 5]);
impl Radius {
    fn plain(base: f64) -> Self {
        Self(Size::Plain, [base, 0.0, 0.0, 0.0, 1.0])
    }
    fn line(base: f64, gain: f64) -> Self {
        Self::plain(base).flare(gain, 1.0)
    }
    fn swell(mut self, by: f64, decay: f64) -> Self {
        self.1[1] = by;
        self.1[2] = decay;
        self
    }
    fn flare(mut self, by: f64, power: f64) -> Self {
        self.1[3] = by;
        self.1[4] = power;
        self
    }
}

/// Colours along a solid. See [`Part::colours`] and [`Part::shade`].
#[derive(Clone, Copy)]
struct Tint {
    kind: Tone,
    from: Vec3,
    to: Vec3,
    end: Vec3,
    mix: [f64; 2],
    end_at: f64,
    shade: [f64; 4],
}
impl Tint {
    fn plain(c: Vec3) -> Self {
        Self::blend(c, c)
    }
    fn blend(from: Vec3, to: Vec3) -> Self {
        Self {
            kind: Tone::Plain,
            from,
            to,
            end: WHITE,
            mix: [0.0, 1.0],
            end_at: 9.0,
            shade: [1.0, 0.0, 0.0, 0.0],
        }
    }
    /// A stalk that darkens in waves and shows `end` where it was cut.
    fn stalk(from: Vec3, to: Vec3, end: Vec3) -> Self {
        Self::blend(from, to)
            .ends(end, 0.985)
            .shaded([0.86, 0.0, 0.12, 0.0])
    }
    fn mixed(mut self, start: f64, gain: f64) -> Self {
        self.mix = [start, gain];
        self
    }
    fn ends(mut self, end: Vec3, at: f64) -> Self {
        (self.end, self.end_at) = (end, at);
        self
    }
    fn shaded(mut self, shade: [f64; 4]) -> Self {
        self.shade = shade;
        self
    }
    fn special(mut self, kind: Tone) -> Self {
        self.kind = kind;
        self
    }
}

/// Waves around the cross section of a solid. See [`Part::flute`].
#[derive(Clone, Copy, Default)]
struct Flute {
    amount: [f64; 4],
    /// Count, start and twist.
    turn: [f64; 3],
    more: [f64; 3],
    /// Count and start of the second wave.
    more_turn: [f64; 2],
}
impl Flute {
    fn new(amount: f64, count: f64) -> Self {
        Self {
            amount: [amount, 0.0, 0.0, 0.0],
            turn: [count, 0.0, 0.0],
            ..Self::default()
        }
    }
    fn gain(mut self, gain: f64) -> Self {
        self.amount[1] = gain;
        self
    }
    fn turned(mut self, start: f64, twist: f64) -> Self {
        self.turn[1] = start;
        self.turn[2] = twist;
        self
    }
    fn more(mut self, amount: [f64; 3], count: f64, start: f64) -> Self {
        (self.more, self.more_turn) = (amount, [count, start]);
        self
    }
}

/// The grid and the cross section of a solid.
#[derive(Clone, Copy)]
struct Form {
    rows: u32,
    cols: u32,
    min_rows: Option<u32>,
    min_cols: Option<u32>,
    leaf: bool,
    flat: f64,
    cup: f64,
    ripple: f64,
    thick: f64,
    limp: bool,
    flute: Flute,
    facing: Vec3,
}
fn grid(rows: u32, cols: u32) -> Form {
    Form {
        rows,
        cols,
        min_rows: None,
        min_cols: None,
        leaf: false,
        flat: 1.0,
        cup: 0.0,
        ripple: 0.0,
        thick: 0.0,
        limp: false,
        flute: Flute::default(),
        facing: [0.0; 3],
    }
}
impl Form {
    /// The fewest rows and columns to draw.
    fn least(mut self, rows: u32, cols: u32) -> Self {
        (self.min_rows, self.min_cols) = (Some(rows), Some(cols));
        self
    }
    fn least_cols(mut self, cols: u32) -> Self {
        self.min_cols = Some(cols);
        self
    }
    fn limp(mut self) -> Self {
        self.limp = true;
        self
    }
    fn fluted(mut self, flute: Flute) -> Self {
        self.flute = flute;
        self
    }
    fn flat(mut self, flat: f64) -> Self {
        self.flat = flat;
        self
    }
    fn leaf(mut self, thick: f64, facing: Vec3) -> Self {
        (self.leaf, self.thick, self.facing) = (true, thick, facing);
        self
    }
    fn cupped(mut self, cup: f64, ripple: f64) -> Self {
        (self.cup, self.ripple) = (cup, ripple);
        self
    }
}

/// A pointed blade that starts at a point and curls: sepals and bracts. Rise, curl and sway are
/// shares of its length.
#[derive(Clone, Copy)]
struct Sepal {
    rise: f64,
    curl: f64,
    sway: f64,
    /// Below 1 moves the widest place towards the tip.
    wide: f64,
    thick: f64,
    cup: f64,
    grid: [u32; 2],
    min_rows: u32,
    limp: bool,
}
impl Default for Sepal {
    fn default() -> Self {
        Self {
            rise: 0.0,
            curl: 0.0,
            sway: 0.0,
            wide: 1.0,
            thick: 0.07,
            cup: 0.15,
            grid: [7, 8],
            min_rows: 4,
            limp: false,
        }
    }
}

/// Where a body stands in a heap of several. The meaning of the numbers depends on the form,
/// see `placed` in `produce_mesh.wesl`.
#[derive(Clone, Copy, Default)]
struct Place {
    turned: f64,
    b: [f64; 4],
    c: [f64; 4],
    d: [f64; 4],
    draw: u32,
}

/// How a grid is drawn: the least rows and columns, flags, map cell and section.
struct Drawn {
    least: [u32; 2],
    flags: u32,
    cell: Cell,
    section: u32,
}

struct Kit<'a> {
    f: &'a Figure,
    look: &'a Look,
    cells: Cells,
    rng: Rng,
    /// How many numbers `rng` has given.
    draws: u32,
    parts: Vec<Part>,
    totals: Totals,
}

impl<'a> Kit<'a> {
    fn new(f: &'a Figure, look: &'a Look) -> Self {
        Self {
            f,
            look,
            cells: cells(f.form, f.cut != CutKind::Whole),
            rng: Rng::new(f.seed.wrapping_add(402)),
            draws: 0,
            parts: vec![],
            totals: Totals::default(),
        }
    }

    /// The next draw, from 0 to 1.
    fn rng(&mut self) -> f64 {
        self.draws += 1;
        self.rng.next_f64()
    }
    /// The next draw, from -1 to 1.
    fn random(&mut self) -> f64 {
        self.rng() * 2.0 - 1.0
    }
    fn skip(&mut self, count: u32) {
        for _ in 0..count {
            self.rng();
        }
    }
    /// Rows or columns, more of them in a close-up.
    fn pick(&self, n: u32) -> u32 {
        let fine = if self.f.closeup { 1.4 } else { 1.0 };
        (f64::from(n) * fine).round().max(3.0) as u32
    }
    /// A count that a close-up raises.
    fn closer(&self, close: u32, usual: u32) -> u32 {
        if self.f.closeup { close } else { usual }
    }

    /// Adds a grid after the others. The rest of `part` says what fills it.
    fn push(&mut self, rows: u32, cols: u32, drawn: Drawn, mut part: Part) {
        // Coarser levels draw some of the rows and columns, but never fewer than keep the shape.
        let sampling = if self.look.factor < 0.065 { 0.7 } else { 1.0 };
        let step = self.look.factor.sqrt();
        let [least_rows, least_cols] = drawn.least.map(|n| f64::from(n) * sampling);
        let wraps = drawn.flags & WRAPS != 0;
        let least_rows = least_rows.round().max(2.0);
        let least_cols = least_cols.floor().max(if wraps { 3.0 } else { 1.0 });
        let kept = |n: u32, least: f64| (f64::from(n) * step).round().max(least) as u32;
        part.kept_rows = kept(rows, least_rows).min(rows);
        part.kept_cols = kept(cols, least_cols).min(cols);

        part.start = self.totals.vertices;
        part.rows = rows;
        part.cols = cols;
        part.flags |= drawn.flags;
        part.cell = single(drawn.cell);
        part.section = drawn.section;
        part.instance = self.parts.len() as u32;
        self.totals.vertices += (rows + 1) * (cols + 1);
        self.totals.triangles += 2 * part.kept_rows * part.kept_cols;
        self.parts.push(part);
    }

    fn body(&mut self) {
        self.body_at(Place::default(), Tint::plain(WHITE));
    }

    /// The skin and, on a cut piece, the faces that the knife left.
    fn body_at(&mut self, place: Place, tint: Tint) {
        let f = self.f;
        let shape = &f.shape;
        let [grid_rows, grid_cols] = shape.grid;
        let [floor_rows, floor_cols] = shape.floor.unwrap_or(shape.grid);

        // The ribs and knobs of these must not fall between two columns.
        let firm = matches!(
            f.form,
            ProduceForm::Pumpkin | ProduceForm::Pepper | ProduceForm::Lychee
        );
        let cols = if firm {
            grid_cols
        } else {
            self.pick(grid_cols)
        };
        let rows = self.pick(grid_rows);
        let least_rows = (f64::from(floor_rows) * 0.36).round() as u32;
        let least_cols = if f.form == ProduceForm::Pumpkin {
            27
        } else {
            (f64::from(floor_cols) * 0.44).round() as u32
        };

        // The share of a turn and the stretch from foot to stalk that is left.
        let [from, till] = f.stretch;
        let [x, y, wide, tall] = self.cells.skin;
        let span = till - from;
        let around = if f.around > 0.0 { f.around } else { 1.0 };
        let share = |n: u32, s: f64| (f64::from(n) * s).round() as u32;
        let mut flags = 0;
        if from <= 0.0 {
            flags |= CLOSED_START;
        }
        if till >= 1.0 {
            flags |= CLOSED_END;
        }
        let (mut skin_rows, mut skin_cols) = (rows, cols);
        let mut least = [least_rows, least_cols];
        if f.around > 0.0 {
            skin_cols = share(cols, around).max(5);
            least[1] = share(least_cols, around).max(4);
        } else {
            flags |= WRAPS;
            if span < 1.0 {
                skin_rows = share(rows, span).max(4);
                least[0] = share(least_rows, span).max(2);
            }
        }
        let skin = Part {
            kind: Kind::Body as u32,
            draw: place.draw,
            a: single([around, place.turned, from, span]),
            b: single(place.b),
            c: single(place.c),
            d: single(place.d),
            colours: [word(tint.from, 0.0); 3],
            shade: single(tint.shade),
            ..Part::default()
        };
        self.push(
            skin_rows,
            skin_cols,
            Drawn {
                least,
                flags,
                cell: [x, y + tall * from, wide * around, tall * span],
                section: 1,
            },
            skin,
        );

        // The faces keep the colour of the flesh.
        let [fx, fy, fw, fh] = self.cells.flesh;
        let white = Part {
            colours: [word(WHITE, 0.0); 3],
            shade: single([1.0, 0.0, 0.0, 0.0]),
            ..skin
        };
        if f.around > 0.0 {
            // Two faces run from the skin to the middle and out again.
            let least = [least_rows, if has_relief(f.form) { 6 } else { 3 }];
            for side in [1.0, 0.0] {
                let far = side > 0.0;
                let cell = [if far { fx + fw / 2.0 } else { fx }, fy, fw / 2.0, fh];
                let drawn = Drawn {
                    least,
                    flags: 0,
                    cell,
                    section: 3,
                };
                let part = Part {
                    kind: Kind::Flank as u32,
                    a: single([side, f.around, 0.0, 0.0]),
                    ..white
                };
                self.push(rows, 12, drawn, part);
            }
            return;
        }
        for (at, up) in [(till, true), (from, false)] {
            if at <= 0.0 || at >= 1.0 {
                continue;
            }
            // A ring has a hole instead of a middle. The shader closes the others there.
            let pole = if up { CLOSED_END } else { CLOSED_START };
            let cell = if up {
                [fx, fy, fw, fh]
            } else {
                [fx, fy + fh, fw, -fh]
            };
            let drawn = Drawn {
                least: [if has_relief(f.form) { 5 } else { 2 }, least_cols],
                flags: WRAPS | pole,
                cell,
                section: 3,
            };
            let part = Part {
                kind: Kind::Disc as u32,
                a: single([f64::from(u8::from(up)), at, 0.0, 0.0]),
                ..white
            };
            self.push(8, cols, drawn, part);
        }
    }

    /// One closed solid serves stalks, sepals, husks and roots: a cross section carried along a
    /// path, with both ends drawn together.
    fn solid(&mut self, path: Path, radius: Radius, tint: Tint, form: Form) {
        let rows = self.pick(form.rows) + 2;
        let cols = self.pick(form.cols);
        let mut flags = WRAPS | CLOSED | TRIMMED;
        if path.curved {
            flags |= CURVED;
        }
        if form.limp {
            flags |= LIMP;
        }

        // A flat section makes a leaf with two faces.
        let Radius(size, [base, swell, decay, flare, power]) = radius;
        let flute = form.flute;
        let part = Part {
            kind: Kind::Solid as u32,
            ring: self.totals.rings,
            anchor: path.anchor as u32,
            size_kind: size as u32,
            tint_kind: tint.kind as u32,
            draw: self.draws,
            a: word(path.a, 0.0),
            b: word(path.b, 0.0),
            c: word(path.c, 0.0),
            d: word(path.d, path.power),
            wave: single([path.wave[0], 0.0, path.wave[1], 0.0]),
            pace: single(path.pace),
            radius: single([base, swell, decay, flare]),
            section_shape: single([power, form.flat, form.thick, form.cup]),
            flute: single(flute.amount),
            flute_turn: single([
                flute.turn[0],
                flute.turn[1],
                flute.turn[2],
                flute.more_turn[0],
            ]),
            flute_more: single([
                flute.more[0],
                flute.more[1],
                flute.more[2],
                flute.more_turn[1],
            ]),
            facing: word(form.facing, form.ripple),
            colours: [
                word(tint.from, tint.mix[0]),
                word(tint.to, tint.mix[1]),
                word(tint.end, tint.end_at),
            ],
            shade: single(tint.shade),
            ..Part::default()
        };
        self.totals.rings += rows + 1;
        let drawn = Drawn {
            least: [
                form.min_rows.unwrap_or(form.rows),
                form.min_cols.unwrap_or(form.cols.min(6)),
            ],
            flags,
            cell: if form.leaf {
                self.cells.leaf
            } else {
                self.cells.stalk
            },
            section: 2,
        };
        self.push(rows, cols, drawn, part);

        // Every vertex of a mottled solid takes a draw.
        if tint.shade[3] != 0.0 {
            self.skip((rows + 1) * (cols + 1));
        }
    }

    /// A stalk of adjustable length.
    fn stalk(&mut self, path: Path, radius: Radius, tint: Tint, form: Form) {
        if self.f.stem > 0.0 {
            self.solid(path.cut_at(self.f.stem), radius, tint, form);
        }
    }

    fn sepal(&mut self, at: Vec3, out: Vec3, length: f64, width: f64, tint: Tint, s: Sepal) {
        let across = normalize(cross(out, UP));
        let path = Path::new(at, add(scale(out, length), scale(UP, length * s.rise))).squared(add(
            scale(UP, length * s.curl),
            scale(across, length * s.sway),
        ));
        let [rows, cols] = s.grid;
        let mut form = grid(rows, cols)
            .least(s.min_rows, 5)
            .leaf(s.thick, UP)
            .cupped(s.cup, 0.0);
        form.limp = s.limp;
        self.solid(
            path,
            Radius(Size::Sepal, [width, s.wide, 0.0, 0.0, 1.0]),
            tint,
            form,
        );
    }

    /// A leaf with its own shape.
    fn sheet(&mut self, rows: u32, cols: u32, least: [u32; 2], cell: Cell, part: Part) {
        let drawn = Drawn {
            least,
            flags: WRAPS | CLOSED | TRIMMED,
            cell,
            section: if part.kind == Kind::CabbageLeaf as u32 {
                1
            } else {
                2
            },
        };
        self.push(rows, cols, drawn, part);
    }

    /// The green or dried star on which a citrus fruit hung.
    fn button(&mut self, size: f64) {
        let y = self.f.crown();
        self.solid(
            Path::new([0.0, y - 0.12, 0.0], [0.0, 0.28 * size / 0.4, 0.0]),
            Radius::line(size * 1.02, size * -0.42),
            Tint::blend(colour(0x8a9a4c), colour(0x75703c)).ends(colour(0xa08a5a), 0.97),
            grid(3, 20)
                .least_cols(10)
                .fluted(Flute::new(0.2, 5.0).gain(-0.2)),
        );
    }

    /// Withered sepals and stamens in the eye of an apple or a pear.
    fn remnants(&mut self, r: f64, long: f64) {
        let y = self.f.foot();
        for i in 0..5 {
            let a = self.f.phase + f64::from(i) / 5.0 * TAU;
            let length = long * (1.0 + 0.2 * self.random());
            let curl = 0.5 * self.random();
            self.sepal(
                circle(a, r, y + 0.12),
                circle(a, 1.0, 0.0),
                length,
                0.17,
                Tint::plain(colour(DARK)),
                Sepal {
                    rise: -1.1,
                    curl,
                    grid: [4, 5],
                    thick: 0.03,
                    min_rows: 2,
                    ..Sepal::default()
                },
            );
        }
    }

    /// A fine side root that leaves the skin at the place `u`, `t`.
    fn hair(&mut self, u: f64, t: f64, long: f64, r: f64, tint: Vec3) {
        let x = 0.7 * self.random();
        let y = -0.9 + 0.4 * self.random();
        let z = 0.7 * self.random();
        let mut path = Path::new([x, y, z], [long, 0.0, 0.0])
            .powered([u, t, 0.0], 1.0)
            .waved([0.12, 5.0, 0.0], [0.12, 4.0, PI / 2.0]);
        path.anchor = Anchor::Root;
        self.solid(
            path,
            Radius::line(r * 1.5, r * -1.2),
            Tint::plain(tint),
            grid(4, 4).least(2, 3).limp(),
        );
    }

    fn build(&mut self) {
        use ProduceForm as F;
        match self.f.form {
            F::Apple => self.apple(),
            F::Pear => self.pear(),
            F::Peach => self.peach(),
            F::Orange => self.citrus(0.42),
            F::Lemon => self.citrus(0.36),
            F::Lime => self.citrus(0.27),
            F::BananaHand => self.banana_hand(),
            F::BananaFinger => self.banana_finger(),
            F::Pineapple => self.pineapple(),
            F::Mango => self.mango(),
            F::Avocado => self.avocado(),
            F::Coconut => self.coconut(),
            F::Pomegranate => self.pomegranate(),
            F::Strawberry => self.strawberry(),
            F::Watermelon => self.watermelon(),
            F::Pumpkin => self.pumpkin(),
            F::Butternut => self.butternut(),
            F::Tomato => self.tomato(),
            F::Aubergine => self.aubergine(),
            F::Pepper => self.pepper(),
            F::Cucumber => self.cucumber(),
            F::Courgette => self.courgette(),
            F::Maize => self.maize(),
            F::Carrot => self.carrot(),
            F::Beetroot => self.beetroot(),
            F::Onion => self.onion(),
            F::Garlic => self.garlic(),
            F::Cabbage => self.cabbage(),
            F::Broccoli => self.broccoli(),
            F::Kiwi => self.kiwi(),
            F::DragonFruit => self.dragon_fruit(),
            F::Lychee => self.lychee(),
            F::Fig => self.fig(),
            F::Grapes => self.grapes(),
            F::Chilli => self.chilli(),
            F::BeanPod => self.bean_pod(),
            F::Leek => self.leek(),
            F::Potato | F::Mushroom => self.body(),
        }
    }

    fn apple(&mut self) {
        self.body();
        let foot = self.f.crown() - 0.25;
        let long = 2.55 + 0.35 * self.random();
        let to = [0.75 * self.random(), foot + long, 0.75 * self.random()];
        let sag = [0.2 * self.random(), 0.0, 0.2 * self.random()];
        self.stalk(
            Path::between([0.0, foot, 0.0], to).sag(sag),
            Radius::plain(0.13).swell(0.1, 14.0).flare(0.11, 7.0),
            Tint::stalk(colour(GREEN), colour(WOOD), colour(DARK)),
            grid(8, 8),
        );
        self.remnants(0.2, 0.42);
    }

    fn pear(&mut self) {
        self.body();
        let y = self.f.top - 0.3;
        let to = [
            -0.9 - 0.5 * self.random(),
            y + 2.7 + 0.5 * self.random(),
            0.6 * self.random(),
        ];
        self.stalk(
            Path::between([-0.2, y, 0.0], to).sag([0.3, 0.1, 0.0]),
            Radius::plain(0.15).swell(0.22, 9.0).flare(0.13, 6.0),
            Tint::stalk(colour(DRY), colour(WOOD), colour(DARK)),
            grid(9, 8),
        );
        self.remnants(0.25, 0.55);
    }

    fn peach(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [0.12 * self.random(), y + 0.5, 0.1];
        self.stalk(
            Path::between([0.0, y - 0.2, 0.0], to),
            Radius::plain(0.22),
            Tint::stalk(colour(DRY), colour(WOOD), colour(DARK)),
            grid(3, 8),
        );
    }

    fn citrus(&mut self, size: f64) {
        self.body();
        self.button(size);
    }

    /// Fingers fan out from the cut crown and arch down to their tips.
    fn banana_hand(&mut self) {
        let n = 5 + (self.rng() * 1.6) as u32;
        for i in 0..n {
            let x = f64::from(i) - f64::from(n - 1) / 2.0;
            let fan = x * 0.215 * (1.0 + 0.06 * self.random());
            let bend = 0.084 + 0.007 * self.random() - 0.0016 * x.abs();
            let length = 1.0 - 0.018 * x * x + 0.03 * self.random();
            let roll = 0.12 * self.random();
            let dip = 0.1 + 0.05 * self.random();
            let place = Place {
                turned: f64::from(i * 2 % 5) / 5.0,
                b: [-1.15, 0.1, x * 0.8, length],
                c: [fan, roll, bend, dip],
                ..Place::default()
            };
            self.body_at(place, Tint::plain(WHITE));
        }

        // The crown is an oval with a corner for every finger.
        let wide = f64::from(n - 1) * 0.58 + 1.15;
        self.solid(
            Path::new([1.05, 0.12, 0.0], [-3.4, 0.0, 0.0]).squared([0.0, 0.2, 0.0]),
            Radius(Size::BananaCrown, [wide, 0.0, 0.0, 0.0, 1.0]),
            Tint::blend(colour(0xa8963c), colour(0x5d4a28))
                .ends(colour(DARK), 0.97)
                .special(Tone::BananaCrown),
            Form {
                facing: UP,
                ..grid(9, 26)
                    .least(5, 12)
                    .flat(0.33)
                    .fluted(Flute::new(0.05, f64::from(2 * n)))
            },
        );
    }

    fn banana_finger(&mut self) {
        self.body();
        // The neck was broken from its crown.
        let y = self.f.crown();
        self.solid(
            Path::new([0.0, y - 0.25, 0.0], [0.0, 0.42, 0.0]).curved(),
            Radius::line(0.62, 0.1),
            Tint::blend(colour(0xa8963c), colour(0x5d4a28)).ends(scale(colour(DARK), 1.2), 0.9),
            grid(3, 12).least_cols(6).fluted(Flute::new(0.07, 5.0).more(
                [0.05, 0.0, 0.0],
                3.0,
                1.0,
            )),
        );
    }

    fn pineapple(&mut self) {
        self.body();
        self.solid(
            Path::new([0.0, 0.75, 0.0], [0.0, -0.75, 0.0]),
            Radius::plain(1.35),
            Tint::plain(colour(DRY)).ends(colour(PALE), 0.9),
            grid(3, 14),
        );

        // The crown: long stiff leaves outside, short upright ones at the heart.
        let n = self.closer(58, 46);
        let y = self.f.top - 0.7;
        for i in 0..n {
            let k = 1.0 - f64::from(i) / f64::from(n);
            let a = f64::from(i) * TURN + self.f.phase;
            let out = circle(a, 1.0, 0.0);
            let at = circle(a, 0.35 + 1.45 * k, y + 2.6 * (1.0 - k));
            let long = (7.5 + 5.5 * (PI * (k * 1.05).min(1.0)).sin() - 2.5 * k * k)
                * (1.0 + 0.14 * self.random());
            let flare = 0.12 + 0.72 * k.powf(1.25);
            let lift = (1.0 - flare.min(0.95).powi(2)).sqrt();
            let green = mix(colour(0x7d9a72), self.look.accent, 0.35 + 0.5 * self.rng());
            let lean = normalize(add(UP, scale(out, -0.25)));
            let across = cross(out, UP);

            let path = Path::new(at, add(scale(out, long * flare), scale(UP, long * lift)))
                .squared(add(
                    scale(out, long * 0.42 * k),
                    scale(across, long * 0.08 * (f64::from(i) * 5.0).sin()),
                ))
                .powered(scale(UP, long * -0.34 * k * k), 2.4);
            self.solid(
                path,
                Radius(
                    Size::PineappleLeaf,
                    [0.86 * (0.7 + 0.45 * k), 0.0, 0.0, 0.0, 1.0],
                ),
                Tint::blend(colour(CREAM), green)
                    .ends(colour(0x9a6a45), 9.0)
                    .shaded([0.72, 0.4, 0.0, 0.0])
                    .special(Tone::PineappleLeaf),
                grid(7, 6)
                    .least(4, 5)
                    .leaf(0.09, add(lean, scale(out, -0.8 * k - 0.2)))
                    .cupped(0.42, 0.0),
            );
        }
    }

    fn mango(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [0.1 * self.random(), y + 0.45, 0.1 * self.random()];
        self.stalk(
            Path::between([0.0, y - 0.2, 0.0], to),
            Radius::line(0.27, -0.05),
            Tint::stalk(colour(DRY), colour(WOOD), colour(DARK)),
            grid(3, 9),
        );
    }

    fn avocado(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [0.1 * self.random(), y + 0.4, 0.0];
        self.stalk(
            Path::between([0.0, y - 0.2, 0.0], to),
            Radius::line(0.36, -0.07),
            Tint::stalk(colour(DRY), colour(PALE), colour(DRY)),
            grid(3, 9),
        );
    }

    /// Loose fibres of the husk lie along the shell in tufts and lift at their ends.
    fn coconut(&mut self) {
        self.body();
        let tufts = (f64::from(self.closer(60, 38)) * self.f.hairs).round() as u32;
        for i in 0..tufts {
            // Most of them are left around the three pores.
            let u = (f64::from(i) * 0.618_034 + 0.12 * self.random() + 1.0).fract();
            let t = if i % 3 == 0 {
                0.08 + 0.7 * self.rng()
            } else {
                0.62 + 0.34 * self.rng()
            };
            let way = if self.rng() < 0.7 { 1.0 } else { -1.0 };
            let drift = 0.05 * self.random();
            for _ in 0..3 {
                let long = 0.05 + 0.13 * self.rng();
                let lift = 0.12 + 0.75 * self.rng().powi(2);
                let tone = 0.6 + 0.55 * self.rng();
                let side = u + 0.012 * self.random();
                let twist = 0.012 * self.random();
                let mut path = Path::new([side, drift, twist], [t, way * long, lift]).squared([
                    f64::from(i),
                    0.0,
                    0.0,
                ]);
                path.anchor = Anchor::Fibre;
                self.solid(
                    path,
                    Radius::line(0.042, 0.042 * -0.75),
                    Tint::plain(scale(self.look.accent, tone)),
                    grid(4, 3).least(2, 3).limp(),
                );
            }
        }
    }

    /// The dried calyx stands on the fruit as a tube with six pointed lobes.
    fn pomegranate(&mut self) {
        self.body();
        let y = self.f.top - 0.35;
        let skin = mix(self.look.accent, self.look.base, 0.35);
        let dry = colour(DRY);
        self.solid(
            Path::new([0.0, y, 0.0], [0.0, 1.1, 0.0]),
            Radius(Size::Tube, [1.12, 0.28, 0.12, 0.0, 1.0]),
            Tint::plain(skin)
                .ends(scale(dry, 0.55), 0.98)
                .shaded([1.0, -0.1, 0.0, 0.0]),
            grid(5, 18).least_cols(10),
        );
        for i in 0..6 {
            let a = self.f.phase + f64::from(i) / 6.0 * TAU + 0.1 * self.random();
            let length = 1.2 + 0.2 * self.random();
            let rise = 1.15 + 0.2 * self.random();
            let curl = -0.35 * self.random();
            self.sepal(
                circle(a, 0.98, y + 0.7),
                circle(a, 1.0, 0.0),
                length,
                0.6,
                Tint::blend(skin, dry)
                    .mixed(0.25, 0.75)
                    .shaded([0.95, 0.0, 0.0, 0.0]),
                Sepal {
                    rise,
                    curl,
                    thick: 0.14,
                    cup: 0.35,
                    wide: 0.5,
                    ..Sepal::default()
                },
            );
        }

        // Stamens are left inside the tube.
        for i in 0..12 {
            let a = f64::from(i) * TURN;
            let r = 0.6 * (f64::from(i) / 12.0).sqrt();
            self.solid(
                Path::new(circle(a, r, y + 1.0), circle(a, 0.15, 0.65)),
                Radius::plain(0.035).flare(0.05, 4.0),
                Tint::plain(dry),
                grid(2, 4).least(2, 3),
            );
        }
    }

    fn strawberry(&mut self) {
        self.body();
        let y = self.f.crown() - 0.02;
        let n = 11;
        for i in 0..n {
            let a = self.f.phase + f64::from(i) / f64::from(n) * TAU + 0.16 * self.random();
            let inner = i % 2 == 1;
            let [length, width] = if inner { [0.95, 0.17] } else { [1.25, 0.23] };
            let length = length * (1.0 + 0.25 * self.random());
            let rise = 0.22 + 0.3 * self.rng();
            let curl = -0.35 + 1.25 * self.rng();
            let sway = 0.4 * self.random();
            self.sepal(
                circle(a, 0.12, y + 0.05 * f64::from(i % 2)),
                circle(a, 1.0, 0.0),
                length,
                width,
                Tint::blend(colour(0x5d8a2e), colour(0x83ab46)).shaded([0.95, 0.0, 0.0, 0.0]),
                Sepal {
                    rise,
                    curl,
                    sway,
                    wide: 0.75,
                    thick: 0.028,
                    limp: true,
                    ..Sepal::default()
                },
            );
        }
        let to = [
            0.4 * self.random(),
            y + 1.25 + 0.3 * self.random(),
            0.4 * self.random(),
        ];
        self.stalk(
            Path::between([0.0, y - 0.1, 0.0], to).sag([0.1, 0.0, 0.1]),
            Radius::plain(0.07).swell(0.09, 12.0),
            Tint::stalk(colour(FRESH), colour(GREEN), colour(FRESH)),
            grid(5, 7),
        );
    }

    fn watermelon(&mut self) {
        self.body();
        let y = self.f.crown();
        let wild = 0.5 * self.random();
        self.stalk(
            Path::new([0.0, y - 0.3, 0.0], [0.0, 3.4, 0.0])
                .squared([1.5, -0.8, 0.0])
                .waved([0.3, 5.0, 0.0], [1.4 * wild, 4.0, 0.0]),
            Radius::plain(0.32).swell(0.55, 9.0).flare(0.09, 5.0),
            Tint::stalk(colour(0x7f8a4a), colour(0x8d7a4c), colour(PALE)),
            grid(11, 10).fluted(Flute::new(0.09, 5.0).turned(0.0, 3.0)),
        );
    }

    /// A crooked, five-angled stalk whose foot spreads over the skin in short claws.
    fn pumpkin(&mut self) {
        self.body();
        let y = self.f.crown();
        let lean = [2.6 * self.random(), 0.0, 2.6 * self.random()];
        let twist = 1.6 * self.random();
        let mut flute =
            Flute::new(0.13, 5.0)
                .turned(0.0, 5.0 * twist)
                .more([0.0, 0.0, 0.05], 10.0, 1.0);
        flute.amount[2] = 0.12;
        flute.amount[3] = 6.0;

        // The colours turn with the angles, but not with their change along a cut stalk.
        let mut tint = Tint::blend(colour(0xa58a4c), colour(0x7c8a55))
            .ends(colour(PALE), 0.985)
            .shaded([0.92, twist, 0.0, 0.0])
            .special(Tone::PumpkinStalk);
        tint.mix = [0.0, 1.6];
        self.stalk(
            Path::new([0.0, y - 0.5, 0.0], [0.0, 8.6, 0.0])
                .squared(scale(lean, 1.25))
                .waved([0.35, 5.0, self.f.phase], [0.35, 4.0, PI / 2.0]),
            Radius::plain(1.05).swell(2.1, 7.5).flare(0.42, 3.0),
            tint,
            grid(14, 30).least(7, 10).fluted(flute),
        );
    }

    fn butternut(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [
            0.6 * self.random(),
            y + 2.3 + 0.4 * self.random(),
            0.6 * self.random(),
        ];
        self.stalk(
            Path::between([0.0, y - 0.3, 0.0], to).curved(),
            Radius::plain(0.72).swell(0.55, 6.0).flare(0.16, 4.0),
            Tint::stalk(colour(0xa08a58), colour(DRY), colour(PALE)),
            grid(7, 20)
                .least_cols(9)
                .fluted(Flute::new(0.12, 5.0).turned(0.0, 1.0)),
        );
    }

    fn tomato(&mut self) {
        self.body();
        let y = self.f.crown() + 0.12;
        let n = 5 + (self.rng() * 1.4) as u32;
        for i in 0..n {
            let a = self.f.phase + f64::from(i) / f64::from(n) * TAU + 0.2 * self.random();
            let length = 2.5 * (1.0 + 0.16 * self.random());
            let rise = 0.5 + 0.1 * self.random();
            let curl = -0.42 + 0.7 * self.rng();
            let sway = 0.35 * self.random();
            self.sepal(
                circle(a, 0.1, y),
                circle(a, 1.0, 0.0),
                length,
                0.31,
                Tint::blend(colour(0x4f7429), colour(0x6f9440)).shaded([0.95, 0.0, 0.0, 0.0]),
                Sepal {
                    rise,
                    curl,
                    sway,
                    wide: 0.62,
                    thick: 0.045,
                    cup: 0.3,
                    grid: [9, 8],
                    ..Sepal::default()
                },
            );
        }
        let to = [0.45 * self.random(), y + 1.75, 0.45 * self.random()];
        let mut radius = Radius::plain(0.17).swell(0.2, 9.0);
        radius.0 = Size::Knotted;
        self.stalk(
            Path::between([0.0, y - 0.35, 0.0], to).sag([0.15, 0.0, 0.0]),
            radius,
            Tint::stalk(colour(0x5d8232), colour(0x6d8a3f), colour(FRESH)),
            grid(10, 9),
        );
    }

    /// A thick calyx hugs the shoulder and splits into five points.
    fn aubergine(&mut self) {
        self.body();
        let y = self.f.crown();
        let green = self.look.accent;
        let part = Part {
            kind: Kind::Calyx as u32,
            colours: [
                word(green, 0.0),
                word(colour(0x7b6a4a), 0.0),
                word(WHITE, 0.0),
            ],
            ..Part::default()
        };
        let [rows, cols] = [self.closer(14, 9), self.closer(60, 40)];
        self.sheet(rows, cols, [6, 20], self.cells.leaf, part);

        // The stalk grows with its setting instead of being cut from a longer one.
        let lean = 0.7 * self.random();
        let stem = self.f.stem;
        if stem > 0.0 {
            let side = if self.f.seed % 2 == 1 { 1.0 } else { -1.0 };
            self.solid(
                Path::new([0.0, y - 0.4, 0.0], [0.0, 0.6 + 4.0 * stem, 0.0])
                    .squared([lean, 0.0, 0.0])
                    .powered([0.0, 0.0, 0.9 * side], -1.7)
                    .curved(),
                Radius::plain(0.55).swell(0.75, 7.0).flare(0.2, 4.0),
                Tint::stalk(green, scale(green, 0.8), colour(PALE)),
                grid(9, 12).fluted(Flute::new(0.07, 5.0)),
            );
        }
    }

    fn pepper(&mut self) {
        self.body();
        let y = self.f.crown();
        let green = self.look.accent;

        // The calyx fills the hollow and the stalk hooks over.
        self.solid(
            Path::new([0.0, y - 0.25, 0.0], [0.0, 0.75, 0.0]),
            Radius(Size::Dome, [1.3, 0.02, 0.86, 1.0, 1.0]),
            Tint::plain(green).shaded([1.02, -0.12, 0.0, 0.0]),
            grid(5, 24)
                .least_cols(12)
                .fluted(Flute::new(0.1, 5.0).gain(-0.1)),
        );
        let lean = circle(self.f.phase, 0.7 + 1.1 * self.rng(), 0.0);
        self.stalk(
            Path::new([0.0, y + 0.3, 0.0], [0.0, 3.2, 0.0]).powered(lean, 1.8),
            Radius::plain(0.46).swell(0.35, 7.0).flare(0.2, 5.0),
            Tint::stalk(green, scale(green, 1.12), colour(0xa9b878)),
            grid(9, 12).fluted(Flute::new(0.08, 5.0).turned(1.0, 0.0)),
        );
    }

    fn cucumber(&mut self) {
        self.body();
        let y = self.f.crown();
        let lean = 0.3 * self.random();
        let stem = self.f.stem;
        if stem > 0.0 {
            self.solid(
                Path::new([0.0, y - 0.25, 0.0], [lean, 0.35 + stem, 0.2]).curved(),
                Radius::line(0.3, 0.05).swell(0.2, 7.0),
                Tint::stalk(colour(0x5f7d38), colour(GREEN), colour(PALE)),
                grid(5, 10).fluted(Flute::new(0.08, 5.0)),
            );
        }
    }

    fn courgette(&mut self) {
        self.body();
        let y = self.f.crown();
        let lean = 0.25 * self.random();
        let stem = self.f.stem;
        if stem > 0.0 {
            self.solid(
                Path::new([0.0, y - 0.3, 0.0], [lean, 0.4 + 2.1 * stem, 0.2]).curved(),
                Radius::plain(0.92).swell(0.5, 6.0).flare(0.12, 3.0),
                Tint::stalk(colour(0x6d8f42), colour(0x7f9c50), colour(0xb9c48a)),
                grid(7, 25).least_cols(11).fluted(Flute::new(0.13, 5.0)),
            );
        }
        self.solid(
            Path::new([0.0, 0.3, 0.0], [0.0, -0.42, 0.0]).curved(),
            Radius::line(0.55, -0.1),
            Tint::plain(colour(0x8c7a4e)),
            grid(2, 9),
        );
    }

    fn maize(&mut self) {
        self.body();
        self.raised_kernels();
        let stem = self.f.stem;
        if stem <= 0.0 {
            return;
        }

        // The husk is stripped back from the ear and hangs behind it.
        let top = self.f.top;
        let [husk, pale] = [colour(0xb9c47c), colour(0xdfe0ae)];
        self.solid(
            Path::new([0.0, top - 0.5, 0.0], [0.0, 4.6, 0.0]).waved([0.15, 3.0, 0.0], [0.0; 3]),
            Radius::plain(1.25).flare(-0.4, 0.5),
            Tint::stalk(colour(0xa5b36a), colour(0x93a35c), colour(CREAM)),
            grid(5, 12),
        );
        for i in 0..7 {
            let a = self.f.phase + f64::from(i) / 7.0 * TAU + 0.25 * self.random();
            let out = circle(a, 1.0, 0.0);
            let long = (9.5 + 3.0 * self.rng()) * (0.4 + 0.6 * stem);
            let flare = 0.14 + 0.14 * self.rng();
            let at = circle(a, 1.25, top - 0.3 + 0.12 * f64::from(i));
            let across = cross(out, UP);
            let sway = 0.3 * self.random();
            let cup = -0.5 + 0.35 * self.rng();
            self.solid(
                Path::new(at, [0.0, long, 0.0])
                    .squared(add([0.0, -0.12 * long, 0.0], scale(across, long * sway)))
                    .powered(scale(out, long * flare * 1.1), -2.1),
                Radius(Size::Husk, [0.0, 0.0, 0.0, 0.0, 1.0]),
                Tint::blend(pale, husk)
                    .mixed(0.25, 1.0)
                    .shaded([0.84, 0.0, 0.0, 0.16]),
                grid(10, 10)
                    .least(5, 6)
                    .leaf(0.05, out)
                    .cupped(cup, 0.07)
                    .limp(),
            );
        }

        // Drying silk clings to the tip.
        for i in 0..14 {
            let i = f64::from(i);
            let a = i * TURN;
            let way = circle(a, 0.7 + 1.1 * self.rng(), -1.3 - 1.6 * self.rng());
            self.solid(
                Path::new(circle(a, 0.3, 0.4), way).waved([0.4, 4.0, i], [0.35, 5.0, i + PI / 2.0]),
                Radius::line(0.035, 0.035 * -0.6),
                Tint::blend(colour(0xd8b76a), colour(0x7a4424)),
                grid(5, 4).least(2, 3).limp(),
            );
        }
    }

    /// Some kernels of maize bulge out of their row. Each is a lid over its own picture in the
    /// skin.
    fn raised_kernels(&mut self) {
        for i in 0..self.closer(46, 30) {
            let row = (i * 7 + (self.rng() * 3.0) as u32) % 16;
            let j = 5 + (self.rng() * 32.0) as u32;
            let [_, middle] = self.f.kernel(row, j);
            if !(0.1..=0.9).contains(&middle) {
                continue;
            }
            let high = 0.1 + 0.09 * self.rng();
            let tilt = 0.4 * self.random();
            let part = Part {
                kind: Kind::Kernel as u32,
                a: single([f64::from(row), f64::from(j), high, tilt]),
                colours: [word(WHITE, 0.0); 3],
                ..Part::default()
            };
            let drawn = Drawn {
                least: [4, 6],
                flags: WRAPS | CLOSED,
                cell: self.cells.skin,
                section: 1,
            };
            self.push(7, 12, drawn, part);
        }
    }

    fn carrot(&mut self) {
        self.body();
        let Figure {
            stem, hairs, phase, ..
        } = *self.f;

        // The leaves are cut off just above the crown. What is left is a tight stub.
        let y = self.f.crown() - 0.2;
        let accent = self.look.accent;
        let from_tint = mix(colour(0xa9b05a), accent, 0.35);
        let to_tint = mix(colour(0xb9bf6a), accent, 0.4);
        if stem > 0.0 {
            for i in 0..7 {
                let a = phase + f64::from(i) * TURN;
                let r = 0.36 * (f64::from(i) / 7.0).sqrt();
                let long = (0.55 + 0.2 * self.rng() - 0.35 * r) * stem.powf(1.5);
                let from = circle(a, r, y);
                let to = circle(a + 0.3, r * (1.0 + 0.35 * stem) + 0.03, y + 0.15 + long);
                self.solid(
                    Path::between(from, to).curved(),
                    Radius::line(0.17, -0.02),
                    Tint::stalk(from_tint, to_tint, colour(0xc3bf86)),
                    grid(4, 8).least(2, 5),
                );
            }
        }

        // Fine roots along the body, more of them towards the tip.
        for _ in 0..(13.0 * hairs).round() as u32 {
            let u = self.rng();
            let t = 0.06 + 0.8 * self.rng().powf(1.5);
            let long = (0.5 + 1.1 * self.rng()) * (0.7 + 0.3 * hairs);
            let tint = scale(colour(0xc98f4c), 0.8 + 0.3 * self.random());
            self.hair(u, t, long, 0.022, tint);
        }
    }

    fn beetroot(&mut self) {
        self.body();
        let Figure {
            stem, hairs, phase, ..
        } = *self.f;
        let y = self.f.crown() - 0.35;
        if stem > 0.0 {
            for i in 0..11 {
                let a = phase + f64::from(i) * TURN;
                let r = 0.95 * ((f64::from(i) + 0.3) / 11.0).sqrt();
                let long = (1.6 + 1.5 * self.rng()) * stem;
                let to = colour(if i % 3 == 0 { 0x7a5a3a } else { 0xa5243f });
                self.solid(
                    Path::between(circle(a, r, y), circle(a, r * 1.55 + 0.1, y + long)),
                    Radius::line(0.3, -0.06),
                    Tint::blend(self.look.accent, to)
                        .shaded([0.95, 0.0, 0.0, 0.0])
                        .ends(colour(0xa04a58), 0.97),
                    grid(4, 8).least_cols(5).flat(0.75),
                );
            }
        }
        for _ in 0..(12.0 * hairs).round() as u32 {
            let u = self.rng();
            let t = 0.12 + 0.2 * self.rng();
            let long = 0.8 + 1.6 * self.rng();
            self.hair(u, t, long, 0.025, colour(0x5a3a33));
        }
    }

    fn onion(&mut self) {
        self.body();
        // A tuft of dry roots under the base plate, and frayed ends of the neck.
        for i in 0..(26.0 * self.f.hairs).round() as u32 {
            let a = f64::from(i) * TURN;
            let r = 0.62 * (f64::from(i) / 26.0).sqrt();
            let way = circle(a, 0.45 + 0.75 * self.rng(), -0.12 - 0.12 * self.rng());
            self.solid(
                Path::new(circle(a, r, 0.38 - 0.06 * r), way).powered([0.0, -0.18, 0.0], -PI),
                Radius::line(0.036, 0.036 * -0.7),
                Tint::plain(colour(PALE)).shaded([0.7, 0.0, 0.0, 0.4]),
                grid(4, 4).least(2, 3).limp(),
            );
        }
        for i in 0..7 {
            let i = f64::from(i);
            let a = i * TURN + self.f.phase;
            let long = 0.75 + 0.7 * self.rng();
            self.solid(
                Path::new(circle(a, 0.36, self.f.top - 0.6), circle(a, -0.06, long))
                    .waved([0.1, 6.0, i], [0.08, 5.0, i + PI / 2.0]),
                Radius::line(0.24, 0.24 * -0.8),
                Tint::plain(colour(0xb98a4e)).shaded([0.8, 0.0, 0.0, 0.3]),
                grid(5, 6).least(3, 4).leaf(0.035, circle(a, 1.0, 0.0)),
            );
        }
    }

    fn garlic(&mut self) {
        self.body();
        for i in 0..24 {
            let a = f64::from(i) * TURN;
            let r = 0.75 * (f64::from(i) / 24.0).sqrt();
            self.solid(
                Path::new(circle(a, r, 0.42), circle(a, 0.22, -0.32)),
                Radius::line(0.045, 0.045 * -0.4),
                Tint::plain(colour(DRY)).shaded([0.8, 0.0, 0.0, 0.5]),
                grid(2, 4).least(2, 3).limp(),
            );
        }
    }

    /// Leaves wrap a core that is never seen. Each covers a good third of the head, and the last
    /// ones out are larger, darker and open at the rim.
    fn cabbage(&mut self) {
        let cut = self.f.cut != CutKind::Whole;
        let place = if cut {
            [0.985, 0.2, 0.0, 0.0]
        } else {
            [0.9, 0.8, 0.0, 0.0]
        };
        self.body_at(
            Place {
                b: place,
                ..Place::default()
            },
            Tint::plain(colour(0xdbe3b4)),
        );

        let layers = self.closer(15, 13);
        let grid_size = [self.closer(22, 15), self.closer(34, 24)];
        for i in 0..layers {
            let k = f64::from(i) / f64::from(layers - 1);
            let a = self.f.phase + f64::from(i) * TURN;
            let open = (k - 0.6).max(0.0) / 0.4 * (0.7 + 0.4 * self.rng());
            let tip = 2.62 - 0.95 * k + 0.12 * self.random();
            let half = 1.02 + 0.06 * k + 0.1 * self.rng();
            let phase = self.rng() * 9.0;
            let tint = mix(colour(0xeef0cf), self.look.base, (0.15 + 1.1 * k).min(1.0));
            let deep = mix(tint, self.look.accent, 0.75 * open);
            let part = Part {
                kind: Kind::CabbageLeaf as u32,
                a: single([k, a, open, tip]),
                b: single([half, phase, self.f.wide * (0.93 + 0.16 * k), 0.0]),
                colours: [word(deep, 0.0), word(colour(CREAM), 0.0), word(WHITE, 0.0)],
                ..Part::default()
            };
            let [rows, cols] = grid_size;
            self.sheet(rows, cols, [8, 14], self.cells.skin, part);
        }
        self.solid(
            Path::new([0.0, 1.5, 0.0], [0.0, -1.7, 0.0]),
            Radius::plain(1.55),
            Tint::plain(colour(0xcdd6a4)).ends(colour(CREAM), 0.95),
            grid(3, 14),
        );
    }

    fn broccoli(&mut self) {
        let [stem, pale] = [colour(0xa3bb78), colour(0xc3cf9c)];
        self.solid(
            Path::new([0.0; 3], [0.0, 7.4, 0.2]).waved([0.35, 2.0, 0.0], [0.0; 3]),
            Radius(Size::Trunk, [1.5, 0.12, 0.9, 0.0, 1.0]),
            Tint::blend(pale, stem)
                .ends(colour(CREAM), 9.0)
                .shaded([0.98, 0.0, 0.0, 0.0])
                .special(Tone::Trunk),
            grid(9, 20)
                .least(5, 10)
                .fluted(
                    Flute::new(0.06, 4.0)
                        .turned(1.0, 0.0)
                        .more([0.0, 0.13, 0.0], 6.0, 2.0),
                ),
        );

        // Clusters of all sizes on forked branches. The crown is flat and wide, with gaps
        // between them.
        let bumps = self.f.bumps;
        for i in 0..21 {
            let k = ((f64::from(i) + 0.3) / 21.0).sqrt();
            let a = self.f.phase + f64::from(i) * TURN + 0.22 * self.random() * bumps;
            let lat = 1.62 * k;
            let out = circle(a, lat.sin(), lat.cos());
            let spread = 6.0 * lat.sin() * (1.0 + 0.07 * self.random() * bumps);
            let lift = 5.0 * lat.cos() + 0.4 * self.random() * bumps;
            let at = circle(a, spread, 6.3 + lift);
            let size = if i % 3 == 2 { 0.58 } else { 0.82 } + 0.22 * self.rng();
            let from = circle(a, 0.8, 3.4 + 2.6 * (1.0 - k));
            self.solid(
                Path::between(from, at).powered([0.0, -1.1 * k, 0.0], -PI),
                Radius::plain(0.5).swell(0.25, 5.0).flare(0.55, 3.0),
                Tint::blend(stem, colour(0x86a45c)).shaded([1.0, -0.14, 0.0, 0.0]),
                grid(5, 9).least(3, 5),
            );

            // Each cluster is a cushion of small round heads, two draws to a head.
            let roll = self.rng() * TAU;
            let turned = product(
                between(UP, normalize(add(out, scale(UP, 0.55)))),
                [0.0, (roll / 2.0).sin(), 0.0, (roll / 2.0).cos()],
            );
            let draw = self.draws;
            self.skip(2 * 34);
            let tone = 0.9 + 0.2 * self.rng();
            self.body_at(
                Place {
                    b: [at[0], at[1], at[2], size],
                    c: turned,
                    d: [f64::from(i), 0.0, 0.0, 0.0],
                    draw,
                    ..Place::default()
                },
                Tint::plain(WHITE).shaded([tone, 0.0, 0.0, 0.0]),
            );
        }
    }

    fn kiwi(&mut self) {
        self.body();
        // A corky button at one end, the dried flower at the other.
        let [top, foot] = [self.f.crown(), self.f.foot()];
        self.solid(
            Path::new([0.0, top - 0.15, 0.0], [0.0, 0.28, 0.0]),
            Radius::line(0.42, -0.1),
            Tint::plain(colour(DRY)).shaded([1.05, -0.3, 0.0, 0.0]),
            grid(3, 12).least_cols(6).fluted(Flute::new(0.12, 5.0)),
        );
        for i in 0..16 {
            let a = f64::from(i) * TURN;
            let r = 0.34 * (f64::from(i) / 16.0).sqrt();
            let long = 0.22 + 0.2 * self.rng();
            let way = 0.22 * self.random();
            let mut path =
                Path::new([a, way, 0.0], [r, 0.12, 0.0]).squared([foot + 0.12, -long, 0.0]);
            path.anchor = Anchor::Turning;
            self.solid(
                path,
                Radius::line(0.045, 0.045 * -0.5),
                Tint::plain(colour(DARK)).shaded([1.1, 0.0, 0.0, 0.6]),
                grid(2, 4).least(2, 3).limp(),
            );
        }
    }

    /// Fleshy bracts grow out of the skin on a spiral, longest near the crown.
    fn dragon_fruit(&mut self) {
        self.body();
        let [pink, green] = [self.look.base, self.look.accent];
        for i in 0..27 {
            let k = (f64::from(i) + 0.5) / 27.0;
            let u = (f64::from(i) * 0.618_034 + self.f.phase).fract();
            let long =
                (2.0 + 2.4 * k.powf(1.5)) * (1.0 + 0.2 * self.random()) * (0.4 + 0.6 * self.f.stem);
            let half = 0.15 + 0.05 * (PI * k).sin();
            let lift = 0.16 + 0.4 * k + 0.14 * self.rng();
            let curl = 0.5 * self.random();
            let part = Part {
                kind: Kind::Scale as u32,
                a: single([u, 0.12 + 0.82 * k, long, half]),
                b: single([lift, curl, 0.0, 0.0]),
                colours: [word(pink, 0.0), word(green, 0.0), word(WHITE, 0.0)],
                ..Part::default()
            };
            self.sheet(8, 14, [3, 6], self.cells.leaf, part);
        }
        let y = self.f.crown();
        self.solid(
            Path::new([0.0, y - 0.3, 0.0], [0.0, 0.7, 0.0]),
            Radius::line(0.55, -0.15),
            Tint::stalk(green, scale(green, 0.8), colour(DRY)),
            grid(3, 10).least_cols(6),
        );
    }

    fn lychee(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [0.15 * self.random(), y + 0.5, 0.15 * self.random()];
        self.stalk(
            Path::between([0.0, y - 0.1, 0.0], to),
            Radius::line(0.13, -0.02),
            Tint::stalk(colour(DRY), colour(WOOD), colour(DARK)),
            grid(3, 8),
        );
    }

    fn fig(&mut self) {
        self.body();
        let y = self.f.crown();
        let to = [0.3 * self.random(), y + 0.65, 0.3 * self.random()];
        self.stalk(
            Path::between([0.0, y - 0.25, 0.0], to),
            Radius::line(0.4, -0.08),
            Tint::stalk(colour(0x6d6a45), colour(GREEN), colour(CREAM)),
            grid(4, 10).least_cols(5),
        );
    }

    /// Berries press together round a forked stalk, in rings that narrow to the tip.
    fn grapes(&mut self) {
        let Figure {
            length,
            girth,
            bumps,
            phase,
            ..
        } = *self.f;
        let long = 15.0 * length;
        let wide = 3.4 * girth;
        let n = f64::from(self.closer(84, 74)) * (length * girth).min(1.6);
        let n = n.round() as u32;
        let mut spots: Vec<Vec3> = vec![];
        for i in 0..n {
            let k = (f64::from(i) + 0.5) / f64::from(n);
            let y = long * (1.0 - k).powf(0.9);
            let share = y / long;
            let full = wide
                * (0.3 + 1.15 * share).min(1.0)
                * if share > 0.88 { 0.72 } else { 1.0 }
                * (0.94 + 0.12 * self.rng() * bumps);
            let a = phase + f64::from(i) * TURN;
            let r = full * if i % 4 == 3 { 0.45 } else { 1.0 };
            let off = [(); 3].map(|()| 0.25 * self.random());
            spots.push(add(circle(a, r, y), off));
        }

        // Push berries apart until they only touch.
        let size: Vec<f64> = (0..n).map(|_| 0.88 + 0.2 * self.rng()).collect();
        for _ in 0..24 {
            for i in 0..spots.len() {
                for j in i + 1..spots.len() {
                    let way = add(spots[j], scale(spots[i], -1.0));
                    let gap = way[0].hypot(way[1]).hypot(way[2]);
                    let want = 0.9 * (size[i] + size[j]);
                    if gap >= want || gap < 1e-6 {
                        continue;
                    }
                    let way = scale(way, 0.5 * (want - gap) / gap);
                    spots[i] = add(spots[i], scale(way, -1.0));
                    spots[j] = add(spots[j], way);
                }
            }
        }

        // The main stalk, then a stalklet and a berry for every spot.
        let wood = Tint::stalk(colour(0x8a8a45), colour(WOOD), colour(DARK));
        self.solid(
            Path::new([0.0, -0.5, 0.0], [0.0, long + 3.2, 0.0])
                .waved([0.3, 4.0, 0.0], [0.25, 3.0, 1.0]),
            Radius::line(0.11, 0.12),
            wood,
            grid(12, 7).least(5, 4),
        );
        for (i, (at, size)) in spots.into_iter().zip(size).enumerate() {
            let root = [0.0, (long + 0.6).min(at[1] + 1.1), 0.0];
            let way = add(at, scale(root, -1.0));
            self.solid(
                Path::new(root, scale(way, 0.95)),
                Radius::plain(0.05).flare(0.05, 6.0),
                wood,
                grid(2, 4).least(2, 3),
            );
            let tone = 0.86 + 0.24 * self.rng();
            self.body_at(
                Place {
                    turned: i as f64 * 0.381_966,
                    b: [at[0], at[1], at[2], size],
                    c: between(UP, scale(normalize(way), -1.0)),
                    ..Place::default()
                },
                Tint::plain(WHITE).shaded([tone, 0.0, 0.0, 0.0]),
            );
        }
    }

    fn chilli(&mut self) {
        self.body();
        let y = self.f.crown();
        let green = self.look.accent;
        let lean = 0.9 * self.random();
        self.solid(
            Path::new([0.0, y - 0.28, 0.0], [0.0, 0.5, 0.0]).curved(),
            Radius(Size::Dome, [0.86, 0.03, 0.8, 0.92, 1.0]),
            Tint::plain(green).shaded([1.05, -0.15, 0.0, 0.0]),
            grid(5, 16).least_cols(8).fluted(Flute::new(0.05, 5.0)),
        );
        self.stalk(
            Path::new([0.0, y + 0.1, 0.0], [0.0, 2.6, 0.0])
                .squared([lean, 0.0, 0.5])
                .curved(),
            Radius::plain(0.17).swell(0.16, 8.0).flare(0.07, 5.0),
            Tint::stalk(green, scale(green, 1.15), colour(FRESH)),
            grid(8, 9).least_cols(5),
        );
    }

    fn bean_pod(&mut self) {
        self.body();
        let y = self.f.crown();
        let green = self.look.base;
        self.solid(
            Path::new([0.0, y - 0.12, 0.0], [0.0, 0.3, 0.0]).curved(),
            Radius::line(0.24, -0.09),
            Tint::plain(green).shaded([0.95, 0.0, 0.0, 0.0]),
            grid(3, 9).least_cols(5),
        );
        self.stalk(
            Path::new([0.0, y + 0.1, 0.0], [0.0, 0.75, 0.0])
                .squared([0.12, 0.0, 0.0])
                .curved(),
            Radius::line(0.09, 0.02),
            Tint::stalk(green, scale(green, 1.15), colour(FRESH)),
            grid(4, 7),
        );
        // The withered style keeps a hook at the end.
        self.solid(
            Path::new([0.0, 0.1, 0.0], [0.0, -0.55, 0.0])
                .squared([0.2, 0.0, 0.0])
                .curved(),
            Radius::line(0.05, 0.05 * -0.7),
            Tint::blend(green, colour(DRY)),
            grid(4, 5).least(2, 3),
        );
    }

    fn leek(&mut self) {
        self.body();
        for i in 0..(40.0 * self.f.hairs).round() as u32 {
            let a = f64::from(i) * TURN;
            let r = 1.1 * (f64::from(i * 7 % 40) / 40.0).sqrt();
            let long = 0.9 + 1.5 * self.rng();
            let way = circle(a + 0.5 * self.random(), 0.3 + 0.5 * self.rng(), -1.0);
            let sway = 0.35 * self.random();
            let mut from = circle(a, r, 0.42);
            from[2] -= sway;
            self.solid(
                Path::new(from, scale(normalize(way), long))
                    .waved([sway, 4.0, 0.0], [sway, 3.0, PI / 2.0]),
                Radius::line(0.045, 0.045 * -0.6),
                Tint::plain(colour(PALE)).shaded([0.85, 0.0, 0.0, 0.3]),
                grid(5, 4).least(2, 3).limp(),
            );
        }

        // Flat leaves leave the shaft in turn on two sides. The knife took their ends.
        for i in 0..8 {
            let k = f64::from(i) / 7.0;
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            let long = 12.5 - 3.5 * k + 1.5 * self.random();
            let flare = side * (0.5 - 0.36 * k);
            let open = 1.98 * (1.0 - 0.72 * k);
            let phase = self.rng() * 9.0;
            let start = self.f.top - 4.5 + 3.4 * k;
            let part = Part {
                kind: Kind::LeekLeaf as u32,
                a: single([side, long, flare, open]),
                b: single([phase, start, 0.0, 0.0]),
                colours: [
                    word(colour(0xc9d6a0), 0.0),
                    word(self.look.accent, 0.0),
                    word(WHITE, 0.0),
                ],
                ..Part::default()
            };
            self.sheet(16, 18, [6, 8], self.cells.leaf, part);
        }
    }
}

/// Whether the cut faces of a form rise or sink, for a stone or a hollow.
fn has_relief(form: ProduceForm) -> bool {
    use ProduceForm as F;
    matches!(
        form,
        F::Peach
            | F::Mango
            | F::Avocado
            | F::Lychee
            | F::Coconut
            | F::Pumpkin
            | F::Butternut
            | F::Pepper
            | F::Chilli
    )
}

/// The rotation from the direction `from` to `to`, both of length 1, as a quaternion.
fn between(from: Vec3, to: Vec3) -> [f64; 4] {
    let dot: f64 = (0..3).map(|i| from[i] * to[i]).sum();
    let w = dot + 1.0;
    let [x, y, z] = cross(from, to);
    let q = if w < 1e-8 {
        // Half a turn has no axis of its own.
        [0.0, -from[2], from[1], 0.0]
    } else {
        [x, y, z, w]
    };
    let length = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    q.map(|x| x / length)
}

/// The rotation `b` followed by `a`.
fn product(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

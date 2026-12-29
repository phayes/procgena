//! Leaf outlines that belong to one species or a few close relatives, and the marks on some
//! species' leaves. `flora_native_outlines.wesl` and `flora_leaf_marks.wesl` draw them.
use procgena_flora::{Recipe, leaf_donor, profile};

/// The teeth along one edge of a leaf. Teeth count from the stalk, and each starts where
/// `count * f - lean * x + side * s + variant * v + start` is a whole number. There, `f` is the
/// distance along the leaf (0 to 1), `x` the distance from its central vein, `s` the side (-1
/// or 1) and `v` the number of the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Teeth {
    pub count: f32,
    pub lean: f32,
    pub side: f32,
    pub variant: f32,
    pub start: f32,
    /// Where the edge of a leaf cut from triangles has its points, as fractions of a tooth in
    /// rising order. Pick them so that straight lines between them follow the tooth.
    pub steps: [f32; 4],
}

/// The name of each outline in the species' profiles, and its teeth if it has any. The order
/// is that of the constants in `flora_native_outlines.wesl`.
const OUTLINES: [(&str, Option<Teeth>); 14] = [
    ("redBeech", Some(teeth(6.6, 0.594, 0.21, 0.13, 0., SAW))),
    (
        "hardBeech",
        Some(teeth(9., 0., 0.18, 0.1, 0., [0., 0.15, 0.5, 0.85])),
    ),
    ("mountainBeech", None),
    ("blackBeech", None),
    ("celery", Some(teeth(4.4, 0., 0.24, 0.17, 0., SAW))),
    (
        "toatoa",
        Some(teeth(4.2, 0., 0.2, 0.21, 0., [0., 0.25, 0.5, 0.75])),
    ),
    ("rewarewa", Some(teeth(12., 0., 0.31, 0.13, 0., SAW))),
    ("slim", None),
    (
        "rangiora",
        Some(teeth(3.3, 0.35, 0.24, 0.31, 0., [0., 0.25, 0.62, 0.85])),
    ),
    (
        "ferox",
        Some(teeth(9., 0., 0.21, 0.13, 0.21, [0.01, 0.2, 0.4, 0.99])),
    ),
    ("akiraho", None),
    (
        "holly",
        Some(teeth(9., 0., 0.225, 0.2, 0.225, [0., 0.15, 0.5, 0.85])),
    ),
    (
        "kaikomako",
        Some(teeth(
            6.896_55,
            0.,
            0.175,
            0.,
            -3.273_28,
            [0., 0.12, 0.5, 0.88],
        )),
    ),
    ("neinei", None),
];

/// Points on both sides of the step between two teeth of a saw.
const SAW: [f32; 4] = [0.02, 0.35, 0.67, 0.98];

/// The names of the marks on leaves, in the order of the constants in
/// `flora_leaf_marks.wesl`.
const MARKS: [&str; 9] = [
    "horopito",
    "kawakawa",
    "slim",
    "rangiora",
    "ferox",
    "akiraho",
    "holly",
    "kaikomako",
    "neinei",
];

const fn teeth(
    count: f32,
    lean: f32,
    side: f32,
    variant: f32,
    start: f32,
    steps: [f32; 4],
) -> Teeth {
    Teeth {
        count,
        lean,
        side,
        variant,
        start,
        steps,
    }
}

// The entry in `OUTLINES` for a recipe's leaves.
fn outline(r: &Recipe) -> Option<usize> {
    if !matches!(r.leaf_form.as_str(), "" | "native") {
        return None;
    }
    // The marks of some species come with an outline of their own.
    let foliage = &profile(leaf_donor(r))?["foliage"];
    ["marks", "form"].iter().find_map(|&key| {
        let name = foliage[key].as_str()?;
        OUTLINES.iter().position(|&(outline, _)| outline == name)
    })
}

/// The place in the list of a recipe's leaf outline, counted from 0, or `None` if its leaves
/// have a common outline.
pub(super) fn native_form(r: &Recipe) -> Option<u32> {
    outline(r).map(|i| i as u32)
}

/// The teeth of a recipe's leaves, or `None` if they have a common outline or no teeth.
pub(crate) fn native_teeth(r: &Recipe) -> Option<Teeth> {
    OUTLINES[outline(r)?].1
}

/// Which marks a recipe's leaves have, counted from 1, or 0 for none.
pub(super) fn marks(r: &Recipe) -> u32 {
    let name = profile(leaf_donor(r)).and_then(|p| p["foliage"]["marks"].as_str());
    MARKS
        .iter()
        .position(|&mark| Some(mark) == name)
        .map_or(0, |i| i as u32 + 1)
}

/// Whether caterpillars have eaten holes in a recipe's leaves.
pub(crate) fn has_bites(r: &Recipe) -> bool {
    marks(r) == 2
}

impl Teeth {
    /// The words that describe the teeth to the shaders, in the order of `Paint` in
    /// `flora_paint_common.wesl`.
    pub fn words(&self) -> [u32; 9] {
        let [a, b, c, d] = self.steps;
        [
            self.count,
            self.lean,
            self.side,
            self.variant,
            self.start,
            a,
            b,
            c,
            d,
        ]
        .map(f32::to_bits)
    }
}

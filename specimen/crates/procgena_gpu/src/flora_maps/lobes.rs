//! The shape of leaves with blunt, toothed lobes that spread from the top of the stalk, such
//! as those of currants, viburnums and ninebarks.
use procgena_flora::{Recipe, leaf_donor};

/// The lobes of one leaf. Lengths are fractions of the longest lobe, and angles are in
/// radians from it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Lobes {
    /// Height where the stalk ends and the lobes start, as a fraction of the leaf's length.
    pub base: f32,
    /// Number of lobes, which is odd, and the angle of the outermost two.
    pub count: u32,
    pub spread: f32,
    /// Depth of the gaps between lobes.
    pub depth: f32,
    /// How blunt the lobes are: 1 is pointed and 2 is round.
    pub blunt: f32,
    /// Length of the outermost lobes.
    pub outer: f32,
    /// How far the edge draws in beside the stalk.
    pub heel: f32,
    /// Teeth on each side of a lobe, and smaller teeth on each of those.
    pub teeth: u32,
    pub finer: u32,
    /// Depth of both kinds of teeth, as fractions of the distance from the stalk.
    pub cut: [f32; 2],
    /// 1 for sharp teeth and 2 for scallops.
    pub round: f32,
    /// How deeply the surface folds at the veins, up to about 1.
    pub crease: f32,
    /// How many side veins fit along the longest lobe.
    pub veins: f32,
    /// How far the gaps between lobes stand above the main veins.
    pub pleat: f32,
}

const CURRANT: Lobes = Lobes {
    base: 0.42,
    count: 5,
    spread: 1.75,
    depth: 0.2,
    blunt: 1.5,
    outer: 0.66,
    heel: 0.2,
    teeth: 4,
    finer: 2,
    cut: [0.055, 0.035],
    round: 1.4,
    crease: 0.95,
    veins: 7.,
    pleat: 0.07,
};

/// The lobes of a recipe's leaves, or `None` if they have another shape or the recipe sets
/// its own number of lobes, their depth or their teeth.
pub(crate) fn lobes(r: &Recipe) -> Option<Lobes> {
    let own = r.leaf_lobes.is_some() || r.lobe_depth.is_some() || r.leaf_teeth.is_some();
    let leaflets = r.pinnae.is_some_and(|n| n > 0.);
    let edge = !matches!(r.margin.as_str(), "" | "native");
    let form = !matches!(r.leaf_form.as_str(), "" | "native");
    if own || leaflets || edge || form {
        return None;
    }
    Some(match leaf_donor(r) {
        "Red Flowering Currant" => CURRANT,
        // Three lobes with a few broad, uneven teeth.
        "Guelder Rose" => Lobes {
            base: 0.36,
            count: 3,
            spread: 0.92,
            depth: 0.5,
            blunt: 1.15,
            outer: 0.86,
            heel: 0.4,
            teeth: 4,
            finer: 1,
            cut: [0.12, 0.],
            round: 1.2,
            crease: 0.45,
            veins: 4.5,
            pleat: 0.06,
        },
        // Longer, more pointed lobes than a guelder rose's, with fewer teeth.
        "American Cranberrybush" => Lobes {
            base: 0.34,
            count: 3,
            spread: 0.85,
            depth: 0.56,
            blunt: 1.,
            outer: 0.84,
            heel: 0.42,
            teeth: 3,
            finer: 1,
            cut: [0.1, 0.],
            round: 1.2,
            crease: 0.6,
            veins: 4.5,
            pleat: 0.07,
        },
        // Blunt lobes, the middle one longest, with rounded teeth of two sizes.
        "Common Ninebark" => Lobes {
            base: 0.3,
            count: 3,
            spread: 0.95,
            depth: 0.4,
            blunt: 1.3,
            outer: 0.7,
            heel: 0.3,
            teeth: 4,
            finer: 2,
            cut: [0.085, 0.04],
            round: 1.6,
            crease: 0.45,
            veins: 5.,
            pleat: 0.05,
        },
        _ => return None,
    })
}

impl Lobes {
    /// The words that describe the lobes to the shaders, in the order of `Paint` in
    /// `flora_paint_common.wesl`. `aspect` is half the width of the whole leaf's picture,
    /// as a fraction of its height.
    pub fn words(&self, aspect: f64) -> [u32; 16] {
        [
            self.count as f32,
            self.spread,
            self.depth,
            self.blunt,
            self.outer,
            self.heel,
            self.teeth as f32,
            self.finer as f32,
            self.cut[0],
            self.cut[1],
            self.round,
            self.crease,
            self.veins,
            self.base,
            self.pleat,
            aspect as f32,
        ]
        .map(f32::to_bits)
    }

    /// Triangles in the broad part of one leaf: `lobed_points` in `flora_lobes.wesl`.
    pub fn triangles(&self) -> u32 {
        4 * self.teeth * self.finer * self.count + 1
    }
}

//! The shape of leaves made of toothed leaflets, such as those of roses, elders and rowans.
use procgena_flora::{Recipe, leaf_donor, profile};

/// The leaflets of one leaf. Lengths are fractions of the length of the whole leaf, with its
/// stalk, and angles are in radians from that stalk. The number of pairs, and whether there
/// is a leaflet at the end, are settings of the recipe.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Toothed {
    /// Where on the stalk the lowest and the highest pair grow. A lone pair grows halfway
    /// between them.
    pub pairs: [f32; 2],
    /// Where the leaflet at the end starts.
    pub top: f32,
    /// Length of the lowest and the highest pair, as fractions of the longest pair, which is
    /// in the middle.
    pub ends: [f32; 2],
    /// Length of the longest pair, and of the leaflet at the end.
    pub length: [f32; 2],
    /// Half the width of a side leaflet and of the one at the end, as fractions of their
    /// lengths.
    pub width: [f32; 2],
    /// How much further the lower half of a side leaflet reaches than its upper half.
    pub lower: f32,
    /// Angles of the lowest and the highest pair.
    pub angle: [f32; 2],
    /// How gradually a leaflet widens above its foot and narrows to its tip. 0.4 is broad
    /// and round, and 1 or more is long and pointed.
    pub taper: [f32; 2],
    /// Depth of the tooth at the end of each side vein, and of the smaller teeth between
    /// them, as fractions of the width there.
    pub depth: [f32; 2],
    /// Height on a leaflet at which its teeth reach their full depth.
    pub onset: f32,
    /// How much deeper the teeth of its lower half are cut, or 0 for no lobes.
    pub cut: f32,
    /// How deeply the surface folds at the veins, up to about 1.
    pub crease: f32,
    /// How much the leaflets of a leaf differ. 1 is usual.
    pub vary: f32,
    /// How far a side vein climbs towards the tip on its way to the edge, as a fraction of
    /// the leaflet's length. Veins end in the points of teeth when `climb * veins` is a
    /// whole number.
    pub climb: f32,
    /// How far teeth lean towards the tip: 0 is straight out from the middle, and 1 is
    /// halfway between that and straight ahead.
    pub point: f32,
    /// How rounded the outer edge of a tooth is, from 0 for straight to 1.
    pub belly: f32,
    /// Side veins on each half of a leaflet.
    pub veins: u32,
    /// Teeth on the edge for each side vein.
    pub teeth: u32,
}

const ROSE: Toothed = Toothed {
    pairs: [0.3, 0.63],
    top: 0.68,
    ends: [0.82, 0.95],
    length: [0.3, 0.31],
    width: [0.3, 0.31],
    lower: 1.05,
    angle: [1.25, 1.0],
    taper: [0.5, 0.75],
    depth: [0.03, 0.12],
    onset: 0.12,
    cut: 0.,
    crease: 0.35,
    vary: 1.,
    climb: 0.25,
    point: 0.8,
    belly: 0.,
    veins: 8,
    teeth: 2,
};

/// The toothed leaflets of a recipe, or `None` if its leaves have another shape.
pub(crate) fn toothed(r: &Recipe) -> Option<Toothed> {
    let donor = leaf_donor(r);
    // Leaflets that are divided again have an outline of their own.
    let own = &profile(donor)?["foliage"]["pinnae"];
    if r.pinnae.or(own.as_f64()).unwrap_or(0.) > 0. {
        return None;
    }
    Some(match donor {
        // Three broad leaflets, deeply pleated.
        "Salmonberry" => Toothed {
            pairs: [0.27; 2],
            top: 0.46,
            ends: [1.; 2],
            length: [0.45, 0.53],
            width: [0.344, 0.387],
            lower: 1.2,
            angle: [1.22; 2],
            taper: [0.42, 0.85],
            depth: [0.17, 0.075],
            onset: 0.2,
            crease: 1.,
            vary: 0.,
            climb: 3. / 8.,
            point: 0.5,
            belly: 0.3,
            veins: 8,
            teeth: 3,
            ..ROSE
        },
        "Dog Rose" => ROSE,
        // Thick, blunt and deeply wrinkled, with small teeth.
        "Japanese Rose" => Toothed {
            pairs: [0.24, 0.68],
            top: 0.72,
            length: [0.3, 0.265],
            width: [0.29, 0.31],
            taper: [0.52, 0.48],
            depth: [0.02, 0.08],
            crease: 1.,
            climb: 3. / 9.,
            point: 0.3,
            belly: 0.8,
            veins: 9,
            ..ROSE
        },
        // Narrow leaflets that taper to long points.
        "Red Elderberry" => Toothed {
            pairs: [0.27, 0.6],
            top: 0.64,
            ends: [0.88, 0.9],
            length: [0.42, 0.34],
            width: [0.17, 0.2],
            lower: 1.1,
            angle: [1.2, 0.85],
            taper: [0.6, 0.95],
            depth: [0.02, 0.13],
            onset: 0.15,
            crease: 0.4,
            climb: 2. / 7.,
            point: 1.,
            veins: 7,
            teeth: 3,
            ..ROSE
        },
        "American Elderberry" => Toothed {
            pairs: [0.24, 0.62],
            top: 0.66,
            ends: [0.8, 0.95],
            length: [0.38, 0.32],
            width: [0.19, 0.22],
            lower: 1.1,
            angle: [1.25, 0.9],
            taper: [0.55, 0.9],
            depth: [0.02, 0.09],
            onset: 0.18,
            crease: 0.35,
            climb: 2. / 7.,
            point: 0.8,
            veins: 7,
            teeth: 3,
            ..ROSE
        },
        // Many long, drooping, saw-edged leaflets.
        "Staghorn Sumac" => Toothed {
            pairs: [0.17, 0.81],
            top: 0.83,
            ends: [0.8, 0.62],
            length: [0.27, 0.165],
            width: [0.12, 0.13],
            lower: 1.1,
            angle: [1.4, 0.95],
            taper: [0.4, 0.95],
            depth: [0.2, 0.],
            onset: 0.15,
            crease: 0.4,
            climb: 1. / 13.,
            point: 0.9,
            belly: 0.3,
            veins: 13,
            teeth: 1,
            ..ROSE
        },
        // Oblong leaflets that end in a point, with large, sharp teeth above their foot.
        "European Rowan" => Toothed {
            pairs: [0.2, 0.75],
            top: 0.78,
            ends: [0.82, 0.78],
            length: [0.25, 0.21],
            width: [0.17, 0.16],
            lower: 1.08,
            angle: [1.3, 1.],
            taper: [0.42, 0.8],
            depth: [0.28, 0.],
            onset: 0.3,
            crease: 0.3,
            climb: 2. / 9.,
            point: 1.2,
            belly: 0.3,
            veins: 9,
            teeth: 1,
            ..ROSE
        },
        // Longer than a rowan's, with finer teeth.
        "American Mountain Ash" => Toothed {
            pairs: [0.2, 0.73],
            top: 0.76,
            ends: [0.82, 0.8],
            length: [0.29, 0.23],
            width: [0.155, 0.17],
            lower: 1.08,
            angle: [1.3, 1.],
            taper: [0.45, 0.8],
            depth: [0.14, 0.],
            onset: 0.25,
            crease: 0.35,
            climb: 2. / 11.,
            point: 1.,
            veins: 11,
            teeth: 1,
            ..ROSE
        },
        // A few large leaflets with coarse, uneven teeth and long tips.
        "Boxelder" => Toothed {
            pairs: [0.3, 0.52],
            top: 0.57,
            ends: [0.9, 1.],
            length: [0.4, 0.42],
            width: [0.23, 0.27],
            lower: 1.15,
            angle: [1.15, 0.95],
            taper: [0.65, 0.85],
            depth: [0.36, 0.],
            onset: 0.8,
            crease: 0.4,
            climb: 2. / 6.,
            point: 0.8,
            belly: 0.4,
            veins: 6,
            teeth: 1,
            ..ROSE
        },
        // Oblong leaflets that are toothed from their middle to their tip.
        "Service Tree" => Toothed {
            pairs: [0.19, 0.75],
            top: 0.78,
            ends: [0.82, 0.8],
            length: [0.23, 0.205],
            width: [0.17, 0.18],
            lower: 1.05,
            angle: [1.3, 1.05],
            taper: [0.38, 0.62],
            depth: [0.17, 0.],
            onset: 0.75,
            crease: 0.35,
            climb: 2. / 9.,
            point: 1.,
            belly: 0.3,
            veins: 9,
            teeth: 1,
            ..ROSE
        },
        // Cut into lobes near their foot, with teeth above.
        "Golden Rain Tree" => Toothed {
            pairs: [0.17, 0.7],
            top: 0.73,
            ends: [0.78, 0.84],
            length: [0.29, 0.255],
            width: [0.23, 0.25],
            lower: 1.12,
            angle: [1.3, 1.],
            taper: [0.42, 0.85],
            depth: [0.2, 0.08],
            onset: 0.2,
            cut: 0.24,
            crease: 0.35,
            climb: 2. / 7.,
            point: 0.8,
            belly: 0.5,
            veins: 7,
            teeth: 2,
            ..ROSE
        },
        // Many small, blunt leaflets without teeth, broadest towards their tips.
        "Large-leaved Kōwhai" => Toothed {
            pairs: [0.09, 0.88],
            top: 0.9,
            ends: [0.81, 0.69],
            length: [0.19, 0.09],
            width: [0.107, 0.19],
            lower: 1.,
            angle: [1.42, 1.32],
            taper: [0.42, 0.36],
            depth: [0., 0.],
            crease: 0.12,
            vary: 0.5,
            climb: 0.1,
            point: 0.,
            veins: 5,
            teeth: 1,
            ..ROSE
        },
        _ => return None,
    })
}

impl Toothed {
    /// The words that describe the leaflets to the shaders, in the order of `Paint` in
    /// `flora_paint_common.wesl`. `aspect` is half the width of the whole leaf's picture,
    /// as a fraction of its height.
    pub fn words(&self, aspect: f64) -> [u32; 25] {
        let numbers = [
            self.pairs[0],
            self.pairs[1],
            self.top,
            self.ends[0],
            self.ends[1],
            self.length[0],
            self.length[1],
            self.width[0],
            self.width[1],
            self.lower,
            self.angle[0],
            self.angle[1],
            self.taper[0],
            self.taper[1],
            self.depth[0],
            self.depth[1],
            self.onset,
            self.cut,
            self.crease,
            self.vary,
            self.climb,
            self.point,
            self.belly,
            aspect as f32,
        ];
        let mut words = [self.veins | self.teeth << 8; 25];
        words[..24].copy_from_slice(&numbers.map(f32::to_bits));
        words
    }
}

//! What sawing and pruning a tree or shrub adds to its growth: the room for the new shoots, and
//! the settings that `flora_trim.wesl` reads. ProcThreeTree 2.31.0 src/grow.js, `regrow`.
use super::{Request, sprigs, woody};
use procgena_flora::Settings;

/// How many times their usual leaves twigs have at the clipped surface of a pruned plant, a bit
/// more than `CROWDED` in `flora_buds.wesl` to allow for rounding.
pub(super) const CROWDED: f64 = 1.6;

/// The new shoots of a plant that was cut.
#[derive(Clone, Copy, Default)]
pub(super) struct Regrowth {
    /// The most shoots that can grow.
    pub shoots: u32,
    /// Leafy twigs on each of them.
    pub twigs: u32,
    /// Pieces that the leafy upper part of a shoot is shared into, for sprigs that model a
    /// whole twig. 0 where the leaves grow on the shoot itself.
    pub pieces: u32,
    /// The most stout stems that take a full share of the shoots.
    most: u32,
    /// How far the plant has grown back, from 0 to 1, and the length of the longest shoots in
    /// metres.
    age: f64,
    reach: f64,
}

impl Regrowth {
    pub fn of(p: &Settings, kind: Option<sprigs::Kind>) -> Self {
        let years = p.regrowth_years;
        let barren = p.palm || matches!(p.habit.as_str(), "dead" | "charred");
        if !is_cut(p) || years <= 0. || barren {
            return Self::default();
        }

        // A plant cut to a low stool sends up longer shoots, and sooner, than a tall stump.
        let stool = p.cut_height < 0.6;
        let age = 1. - (-years * if stool { 0.26 } else { 0.21 }).exp();
        let reach = (p.height * if stool { 0.87 } else { 0.62 } * age).min(1.32 * years);
        let twigs = (3. + age * if stool { 9. } else { 12. }).ceil() as u32;

        // Every stout stem bears at least one shoot, even if all have their share already.
        let most = if p.bush { 30 } else { 20 };
        let stems = if p.bush {
            p.branches as u32 + 1
        } else {
            (woody::basal(p) + 4).min(24)
        };
        Self {
            shoots: most + stems,
            twigs,
            pieces: if kind == Some(sprigs::Kind::Shoots) {
                8
            } else {
                0
            },
            most,
            age,
            reach,
        }
    }

    /// Limbs for each shoot: its own, its twigs and its pieces.
    pub fn stride(&self) -> u32 {
        1 + self.pieces + self.twigs
    }

    pub fn axes(&self) -> u32 {
        self.shoots * self.stride()
    }

    /// The limbs among them that carry leaves. A shoot carries none itself if its pieces do.
    pub fn leafy_twigs(&self) -> u32 {
        let own = u32::from(self.pieces == 0);
        self.shoots * (own + self.pieces + self.twigs)
    }
}

/// Whether the plant's stems are sawn off.
pub(super) fn is_cut(p: &Settings) -> bool {
    p.cut_height > 0.
}

/// Whether a cut takes all leaves but those of the new shoots.
pub(super) fn is_cleared(p: &Settings) -> bool {
    is_cut(p) && p.cut_branches == "clear"
}

/// Whether leafy twigs keep between two heights.
pub(super) fn is_thinned(p: &Settings) -> bool {
    p.leaf_low > 0. || p.leaf_high < 1.
}

/// Whether the plant is pruned to a box.
pub(super) fn is_pruned(p: &Settings) -> bool {
    p.height_cap > 0. || p.width_cap > 0. || p.depth_cap > 0.
}

/// The most twigs that can break out behind the pruned ends of a plant's twigs.
///
/// `stride` is the number of limbs that grow with each main limb, itself among them, and `extra`
/// the shoots that each fork has besides those of its settings.
pub(super) fn back_buds(p: &Settings, kind: Option<sprigs::Kind>, stride: u32, extra: u32) -> u32 {
    if !is_pruned(p) {
        return 0;
    }

    // At most one breaks behind each twig with leaves or flowers, and none on a main limb.
    let limbs = p.branches as u32;
    let twigs = limbs * (stride - 1);
    if kind != Some(sprigs::Kind::Shoots) {
        return twigs;
    }
    // On some trees the forks carry flowers.
    let flowering = matches!(woody::organ(p), 4 | 5);
    let forks = if flowering { limbs * p.forks as u32 } else { 0 };
    twigs.min(sprigs::leafy_shoots(p, extra) as u32 + forks)
}

/// The most leaves that one new shoot or twig can carry, where an ordinary spray has up to
/// `spray` of them.
pub(super) fn leaves_per_twig(p: &Settings, spray: u64) -> u64 {
    // At most `shoot_count` in `flora_continuation.wesl`, at the highest density.
    if p.branching == "continuation" {
        return 10;
    }
    let scattered = |leaves: f64| (leaves * p.density * p.spacing).ceil() as u64;
    let own = if woody::cane(p) {
        (2 + (p.density * 13.).round() as u64).max(16)
    } else if woody::parasol(p) > 0 {
        scattered(woody::parasol(p).into())
    } else if p.species == "Monkey Puzzle" || (p.species == "Paraná Pine" && !p.conifer()) {
        // Up to 8 scales for each of the 10 segments of a shoot.
        scattered(80.) + 1
    } else {
        0
    };
    spray.max(own).max(woody::rosette(p).into())
}

/// The settings of `Cut` in `flora_trim.wesl`, field by field.
pub(super) fn words(r: &Request) -> Vec<u32> {
    let p = &r.p;
    let grown = &r.regrowth;
    let bits = |v: f64| (v as f32).to_bits();
    vec![
        bits(p.cut_height),
        bits(p.cut_angle.to_radians().tan()),
        u32::from(p.cut_branches == "clear"),
        // Twigs behind pruned ends come after all other limbs, and new shoots after those.
        r.axes - grown.axes() - r.back_buds,
        r.axes - grown.axes(),
        grown.shoots,
        grown.pieces,
        grown.twigs,
        grown.most,
        bits(grown.age),
        bits(grown.reach),
        bits(p.leaf_low),
        bits(p.leaf_high),
        bits(0.5 * p.width_cap),
        bits(p.height_cap),
        bits(0.5 * p.depth_cap),
        sprigs::unpruned_branch(r),
    ]
}

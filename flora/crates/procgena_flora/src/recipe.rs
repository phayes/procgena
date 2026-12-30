use crate::Season;
use serde::{Deserialize, Serialize};

/// TreeGen v1 settings, with defaults resolved for the selected species.
/// The host passes one validated set of scalar controls to the compute kernels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Recipe {
    pub asset: String,
    pub seed: u32,
    pub detail: String,
    pub curve_res: f64,
    pub ring_res: f64,
    pub bark_type: String,
    pub weathering: f64,
    pub spots: f64,
    pub lean: f64,
    pub coastal_exposure: f64,
    pub wind_angle: f64,
    pub irregularity: f64,
    pub habit: String,
    pub height: f64,
    pub radius: f64,
    pub bend: f64,
    pub trunk_noise: f64,
    pub trunk_noise_scale: f64,
    pub trunk_smooth: f64,
    pub flare: f64,
    pub surface_roots: f64,
    /// Native controls for branched bases and authored foliage.
    pub branching: String,
    pub stems: u32,
    pub stem_angle: f64,
    /// Average distance in metres between neighbouring stems of a shrub, whose number is
    /// `branches`. They rise from a round patch of ground, as those of plants that spread
    /// by runners do. At 0 they crowd around one base.
    pub stem_spacing: f64,
    /// How the stems of a shrub branch. `native` follows the species. `wand` gives long
    /// stems that hardly fork, with `forks` short leafy branches along each, left and right
    /// in turn. Its flowers open together near the ends of the stems.
    pub stem_form: String,
    /// How bright and yellow the young leaves at the ends of a shrub's stems are, from 0,
    /// like the others, to 1. Only the `wand` form shows it.
    pub new_growth: f64,
    pub shoots: u32,
    /// How crookedly the stems and branches of a tree grow. Every so often they turn a little
    /// at random, thin branches the most and stems the least. 0 gives smooth arcs. At 1 the thinnest
    /// branches can turn by up to 80 degrees at a time.
    pub crook: f64,
    /// Height of a tree's stems, as a share of its whole height. `None` follows the species.
    pub stem_height: Option<f64>,
    /// How thick a tree's stems, limbs and forks still are at their ends, as a share of their
    /// thickness at the foot. The last branch of each then carries straight on from its end,
    /// so that the stem runs on into the crown. At 0 they end in a point, and all branches
    /// grow from their sides.
    pub leader_girth: f64,
    /// Thickness of each branch of a tree where it leaves its parent, as a share of the
    /// parent's thickness there. `None` follows the species.
    pub branch_girth: Option<f64>,
    /// Angle in degrees between a fork and its limb, and between a shoot and its fork. They
    /// then grow all round their parent. `None` spreads them to its left and right, as is
    /// usual for the species.
    pub fork_angle: Option<f64>,
    /// Length of each fork of a tree as a share of its limb's, and of each shoot as a share of
    /// its fork's. `None` follows the species.
    pub fork_length: Option<f64>,
    /// How far a tree's crown is rounded off, from 0 for branches that end wherever they grow
    /// to, to 1 for a full dome. `None` follows the species.
    pub crown_dome: Option<f64>,
    /// How far the pattern of the bark drifts and bends on its way around the trunk. 1 is
    /// usual, and 0 keeps it straight.
    #[serde(default = "whole")]
    pub bark_drift: f64,
    pub leaf_card: String,
    pub branches: usize,
    pub start: f64,
    pub spread: f64,
    pub lift: f64,
    pub twist: f64,
    pub forks: usize,
    pub tip_radius: f64,
    pub density: f64,
    pub leaf_size: f64,
    pub droop: f64,
    pub shape: String,
    pub leaf: String,
    pub tips: String,
    pub bark: String,
    pub ridges: f64,
    pub bark_scale: f64,
    pub scars: f64,
    pub lichen: f64,
    pub roughness: f64,
    pub veins: f64,
    pub variation: f64,
    pub resolution: u32,
    pub bark_resolution: u32,
    pub leaf_width: Option<f64>,
    pub leaf_bend: Option<f64>,
    pub leaf_ribs: Option<f64>,
    pub leaf_teeth: Option<f64>,
    pub leaf_lobes: Option<f64>,
    pub lobe_depth: Option<f64>,
    pub leaf_pairs: Option<f64>,
    pub pinnae: Option<f64>,
    pub leaf_fingers: Option<f64>,
    pub needle_bundle: Option<f64>,
    pub needle_rise: Option<f64>,
    pub scale_rows: Option<f64>,
    pub leaf_form: String,
    pub margin: String,
    pub tooth_depth: f64,
    pub asymmetry: f64,
    pub apex: f64,
    pub basal_notch: f64,
    pub split_tip: f64,
    pub taper: f64,
    pub venation: String,
    pub vein_width: f64,
    pub arrangement: String,
    pub whorl_size: f64,
    pub leaf_spacing: f64,
    pub terminal_leaf: String,
    pub leaf_curl: f64,
    pub leaf_twist: f64,
    pub leaf_fold: f64,
    pub leaf_cup: f64,
    pub leaf_age: f64,
    pub leaf_source: String,
    pub bark_source: String,
    pub autumn: f64,
    pub autumn_colour: String,
    pub leaf_roughness: f64,
    pub underside: String,
    pub underside_mix: f64,
    pub transmission: f64,
    pub organ: String,
    pub organ_density: f64,
    pub organ_size: f64,
    pub organ_colour: String,
    pub groove_scale: f64,
    pub groove_depth: f64,
    pub grain_lean: f64,
    pub peel_lift: f64,
    pub peel_amount: f64,
    pub bark_transition: f64,
    pub twig_smooth: f64,
    pub young_bark: String,
    pub height_mode: String,
    pub species: String,
    pub leaf_opacity: f64,
    pub variant: String,
    pub frond_width: f64,
    pub frond_arch: f64,
    pub unfurl: f64,
    pub planes: String,

    /// Day of the year, from 1 to 365, that the plant is drawn on. Without one, the plant
    /// looks its best, with everything it can show. Only species with a calendar have a day.
    pub day: Option<u32>,
    /// Day in spring on which last year's dead stems are cut, or `None` to leave them.
    pub cutback: Option<u32>,
    /// Day at the place where the plant grows, if the plant itself is some days ahead of its
    /// neighbours or behind them. Only `cutback` goes by it. `None` stands for `day`.
    pub site_day: Option<u32>,
    /// How far the plant is in its year. Only [`on_its_day`](Self::on_its_day) sets it, and
    /// it isn't saved.
    #[serde(skip)]
    pub season: Option<Season>,

    /// Height in metres at which the stems of a tree or shrub are sawn off, or 0 to leave them
    /// whole. An uprooted tree is never sawn.
    pub cut_height: f64,
    /// Slope of the cut, in degrees from level.
    pub cut_angle: f64,
    /// `keep` leaves the side branches that grow below the cut, and `clear` takes them away
    /// too, with all leaves and fruit.
    pub cut_branches: String,
    /// Colour of the heartwood that cuts show, as `#rrggbb`.
    pub cut_colour: String,
    /// How grey and cracked the cut wood is, from 0 for a fresh cut to 1.
    pub cut_weathering: f64,
    /// Years since the cut. New shoots break from below it and grow longer every year. At 0
    /// there are none.
    pub regrowth_years: f64,
    /// Sizes in metres of the box that the plant is pruned to: its height, and its whole
    /// widths along x and z. 0 leaves that side free. Palms are never pruned to a box.
    pub height_cap: f64,
    pub width_cap: f64,
    pub depth_cap: f64,
    /// How well the plant grows. 1 is usual. A lower value gives a smaller, thinner plant with
    /// leaves that are larger for its size.
    #[serde(default = "whole")]
    pub vigour: f64,
    /// The plant has leafy twigs and fruit only between these two shares of its height. Its
    /// trunk and main limbs stay.
    pub leaf_low: f64,
    #[serde(default = "whole")]
    pub leaf_high: f64,
}

impl Recipe {
    /// Whether the plant's stems are sawn off, which leaves ends that show bare wood.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.cut_height > 0. && self.habit != "uprooted"
    }
}

fn whole() -> f64 {
    1.
}

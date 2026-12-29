//! GPU buffers and commands for building sprigs and placing them on a plant.
use super::models::ModelKey;
use super::twiglets::Twiglet;
use super::{Request, woody::Drawn};
use crate::flora_maps::Blossom;
use crate::{Placement, Sprigs, Vertex};
use procgena_flora::{FloraOptions, Settings};
use std::sync::OnceLock;
use wgpu::{util::DeviceExt, *};

// Models of leafy shoots for each broadleaf plant. Keep in step with `SHOOT_KINDS`
// in `flora_sprigs.wesl`.
pub(crate) const SHOOT_KINDS: u32 = 24;
// Models of flowers, stalks or fruit: one for each of the two pictures they use.
const ORGAN_KINDS: u32 = 2;
// The same for plants whose flowers come in more shapes: `flower_models` in
// `flora_organ.wesl`.
const VARIED_KINDS: u32 = 4;
// Models of the small branches that take the place of leaf cards: one for each picture
// on a conifer's cards, and as many versions of the forked twig on other trees.
const BRANCH_KINDS: u32 = 4;
// Models of single leaves, flowers and fruit: one for each picture.
const LEAF_KINDS: u32 = 4;

// Limit on lobes (rounded projections) per side and the number of edge points
// at the leaf base and per lobe. Keep these in step with `MAX_LOBES`, `BASE_ROWS`
// and `LOBE_ROWS` in `flora_sprig_leaves.wesl`.
const LOBES: u32 = 12;
const BASE_ROWS: u32 = 5;
const LOBE_ROWS: u32 = 5;
// The same for leaves without lobes: `SMOOTH_ROWS` and `ROWS_PER_RIB`.
const SMOOTH_ROWS: u32 = 14;
const ROWS_PER_RIB: u32 = 4;
// `PALM_STEPS`, `RAGGED_STEPS`, `RAGGED_TOOTH`, `NOTCH_STEPS`, `CLEFT_STEPS` and
// `BITTEN_STEPS` in the same file.
const BITTEN_STEPS: u32 = 160;
const CLEFT_STEPS: u32 = 12;
const PALM_STEPS: u32 = 60;
const RAGGED_STEPS: u32 = 135;
const RAGGED_TOOTH: f64 = 0.0395;
const NOTCH_STEPS: u32 = 4;
// Rows of points along leaflets and the smaller parts of divided ones: the constants
// with the same names in `flora_sprig_leaflets.wesl`.
const LEAFLET_STEPS: u32 = 7;
const FINGER_STEPS: u32 = 8;
const RIB_STEPS: u32 = 4;
const STALK_STEPS: u32 = 4;
// Sections along the middle of a tree fern's leaflet. Keep in step with
// `flora_sprig_pinnules.wesl`.
const MIDRIB_STEPS: u32 = 4;
// Sections along each finger of a fan leaf in `flora_sprig_fans.wesl`.
const FAN_ROWS: u32 = 4;
// The most shoots on one fork of a cane shrub.
const CANE_SHOOTS: u64 = 7;
// The most rows along the small leaflets of a divided leaf.
const PINNULE_STEPS: u32 = 5;
// The rows along each strip of joined leaflets, on a straight stalk and on a curved one. Keep
// in step with `joined_rows` in `flora_compound.wesl`.
const JOINED_ROWS: [u32; 2] = [2, 3];
// `Detail::twiglet_rows` for twiglets whose leaves are as fine as all others. Keep in step
// with `flora_sprig_twiglets.wesl`.
const FULL_LEAF: u32 = 0;
// Leaves and stem triangles of a forked twig in `flora_sprig_twigs.wesl`: a main stem
// of four sections and six side twigs of two, each with four pairs of leaves and one
// at the tip.
const SPRAY_TWIGS: u32 = 7;
const SPRAY_LEAVES: u32 = SPRAY_TWIGS * (2 * 4 + 1);
const SPRAY_STEMS: u32 = (4 + 6 * 2) * 3 * 2;
// Each twig has four sections with three sides and two triangles per side.
const TWIG: u32 = 4 * 3 * 2;

// Triangles to spend on the needles and stems of one conifer, and the fewest and
// most to give each branch model.
const CONIFER_TRIANGLES: u64 = 20_000_000;
// Triangles above which divided leaves are drawn with fewer.
const LEAF_BUDGET: u64 = 20_000_000;
// The same for flowers, fruit and cones.
const ORGAN_BUDGET: u64 = 6_000_000;
// The same for trees whose flowers open in place of leaves.
const BLOSSOM_BUDGET: u64 = 10_000_000;
// The same for the size of all the models: the largest buffer that every GPU can bind.
const MODEL_BYTES: u64 = 128 << 20;
const TRIANGLE_BYTES: u64 = 3 * size_of::<Vertex>() as u64;
// The most triangles in all the sprigs of a plant, which must fit in one 4 GB file.
const MOST_TRIANGLES: u64 = u32::MAX as u64 / TRIANGLE_BYTES;
// The smallest share of its leaves that a plant can be drawn with.
const LEAST_LEAVES: f64 = 0.4;
const BRANCH_TRIANGLES: [u64; 2] = [150, 4800];
// The fewest triangles for each branch of a pruned conifer, which has many more branches.
const PRUNED_TRIANGLES: u64 = 90;

// Strokes that can be painted on each picture, `CAPACITY` in `flora_shoot.wesl`.
const STROKES: u64 = 4 * 32768;

/// What the sprigs of a plant model. The values match `SHOOT_SPRIGS`, `CARD_SPRIGS`
/// and `LEAF_SPRIGS` in `flora_common.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(super) enum Kind {
    /// Whole shoots with their leaves, and each flower and fruit on its own.
    Shoots = 1,
    /// The small branch that each leaf card would show.
    Cards = 2,
    /// Single leaves, flowers and fruit, for plants whose leaves don't grow on
    /// ordinary shoots.
    Leaves = 3,
}

impl Kind {
    /// The kind of sprig that suits a tree or shrub.
    pub fn of(p: &Settings) -> Self {
        use super::woody;
        // Gums hang their leaves, and some conifers bunch them at the tips of shoots.
        let gum = p.foliage["adultLength"].is_number() && p.leaf_form == "native";
        let tips = p.foliage["tipSpray"] == true;
        let scattered = matches!(woody::organ(p), 2 | 3 | 10);
        let scales = matches!(p.species.as_str(), "Monkey Puzzle" | "Paraná Pine");
        if needles(p) || p.uses_card() {
            Self::Cards
        } else if p.palm
            || woody::cane(p)
            || woody::sparse_canes(p)
            || woody::parasol(p) > 0
            || woody::rosette(p) > 0
            || woody::hanging(p)
            || p.habit == "pollarded"
            || p.branching == "continuation"
            // Models of leafy shoots can't show bare ones.
            || woody::flowers_first(p)
            || (gum || tips || scattered || scales)
        {
            Self::Leaves
        } else {
            Self::Shoots
        }
    }
}

impl Request {
    // Whether the species sets the outline of its leaflets. `unfold_leaflets` in
    // `flora_sprig_leaflets.wesl` makes the same choice.
    fn own_leaflets(&self) -> bool {
        let f = self.p.foliage;
        let own = !f["blade"].is_null() || !f["slender"].is_null() || f["divided"] == true;
        !f["pairs"].is_null() && own
    }

    // Whether the leaf is divided twice, into small leaflets with stalks of their own.
    fn divided(&self) -> bool {
        let f = self.p.foliage;
        self.own_leaflets() && f["lobedPinnae"] != true && f["equalPairs"] != true
    }

    // Whether the small leaflets along each side stalk of a leaf can join into one strip.
    fn joinable(&self) -> bool {
        let f = self.p.foliage;
        let pinnae = self.p.pinnae.or(f["pinnae"].as_f64()).unwrap_or(0.);
        let toothed = crate::flora_maps::toothed(&self.p).is_some();
        pinnae > 0. && !toothed && f["lobedPinnae"] != true && f["equalPairs"] != true
    }
}

/// Whether a plant has so many small leaflets that those along each side stalk of a leaf
/// are modelled, and must be painted, as one strip.
pub(crate) fn joins_leaflets(o: &FloraOptions) -> bool {
    Request::new(o, false).is_ok_and(|r| {
        r.joinable()
            && r.sprigs
                .is_some_and(|kind| Detail::of(&r, kind).pinnule_rows == 0)
    })
}

/// What the sprigs of a plant are expected to need.
#[cfg(test)]
pub(crate) struct Forecast {
    /// The most triangles in all sprigs.
    pub triangles: u64,
    /// Share of the leaves that are drawn.
    pub leaves: f64,
    /// The most leafy shoots, for plants whose sprigs are whole shoots.
    pub shoots: Option<u64>,
    /// The first limb that grew back after a cut, and how many limbs each new shoot has.
    pub regrown: [u32; 2],
}

/// The forecast for a plant, or `None` for one without sprigs.
#[cfg(test)]
pub(crate) fn forecast(o: &FloraOptions, lower: bool) -> Option<Forecast> {
    let r = Request::new(o, lower).ok()?;
    let kind = r.sprigs?;
    let detail = Detail::of(&r, kind);
    let grown = u64::from(r.regrowth.leafy_twigs() + r.back_buds);
    Some(Forecast {
        triangles: measure(&r, kind, detail).total,
        leaves: detail.leaves,
        shoots: (kind == Kind::Shoots).then(|| leafy_shoots(&r.p, r.extra) + grown),
        regrown: [r.axes - r.regrowth.axes(), r.regrowth.stride()],
    })
}

// Whether the plant's cards show needles or scales, which are painted stroke by stroke.
fn needles(p: &Settings) -> bool {
    matches!(p.shape.as_str(), "needle" | "pine" | "scale")
}

impl Pass {
    /// All passes that build models, in the order to run them.
    pub const MODELS: [Self; 10] = [
        Self::Strokes,
        Self::Needles,
        Self::Model,
        Self::Pack,
        Self::Twiglets,
        Self::Blooms,
        Self::Heads,
        Self::Organs,
        Self::Petals,
        Self::Fruit,
    ];

    /// The name of its entry point.
    #[cfg(test)]
    pub fn entry(self) -> &'static str {
        STEPS[self as usize].0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    /// Lays out the stems and needles of a conifer's branch models.
    Strokes,
    /// Builds the twigs and leaves of the shared meshes of leafy shoots and forked twigs, and
    /// single leaves.
    Model,
    /// Puts those together. Run it right after `Model`.
    Pack,
    /// Adds the small leafy twigs that take the place of some leaves. Run it right after
    /// `Pack`.
    Twiglets,
    /// Builds the shared meshes of fruit, cones and flowers without petals.
    Organs,
    /// Builds the shared meshes of flowers with petals, and adds those that open on leafy
    /// shoots. Run it after `Pack`.
    Petals,
    /// Builds the shared meshes of a conifer's branches from their strokes.
    Needles,
    /// Assigns a sprig to each shoot after the leaf count is known and before
    /// calculating how much light passes through the crown.
    Arrange,
    /// Places a sprig for each entry in the list of cards, once `unfold` has
    /// filled that list.
    Gather,
    /// Applies the resulting shade and expands the plant's bounds to include the sprigs.
    Settle,
    /// Builds the shared mesh of a tree's heads of flowers or fruit.
    Blooms,
    /// Places those heads. Run it after the leaves are placed and before calculating how much
    /// light passes through the crown.
    Scatter,
    /// Builds the shared meshes of a tree's clusters of large fruit. Run it after all other
    /// models.
    Fruit,
    /// Places those clusters, at the same time as `Scatter` does heads.
    Hang,
    /// Builds the shared models of a shrub's heads of flowers and clusters of fruit.
    Heads,
    /// Places those heads, at the same time as `Scatter` does those of trees.
    Bear,
}

// The entry point of each pass and the buffer binding numbers that it uses.
const STEPS: [(&str, &[u32]); 16] = [
    ("grow_shoot", &[0, 1, 2, 6]),
    ("model_sprigs", &[0, 6, 8, 10, 15]),
    ("pack_sprigs", &[0, 6, 8, 10, 15, 16]),
    ("model_twiglets", &[0, 6, 8, 10]),
    ("model_organs", &[0, 6, 8, 10]),
    ("model_petals", &[0, 6, 8, 10]),
    ("model_needles", &[0, 6, 8, 10, 11, 12, 13]),
    ("arrange_sprigs", &[0, 1, 5, 6, 9, 10]),
    ("arrange_cards", &[0, 2, 9, 10]),
    ("settle_sprigs", &[0, 3, 5, 6, 8, 9, 10]),
    ("model_blooms", &[0, 8, 10, 14]),
    ("arrange_blooms", &[0, 1, 5, 9, 10, 14]),
    ("model_harvest", &[0, 8, 10, 14]),
    ("arrange_harvest", &[0, 1, 5, 9, 10, 14]),
    ("model_heads", &[0, 6, 8, 10, 14]),
    ("arrange_heads", &[0, 1, 5, 9, 10, 14]),
];

#[derive(Default)]
pub(super) struct Kernels {
    needles: OnceLock<ShaderModule>,
    kernels: [OnceLock<ComputePipeline>; STEPS.len()],
}

/// Plant data shared with the sprig shaders.
pub(super) struct Tree<'a> {
    pub params: &'a Buffer,
    pub axes: &'a Buffer,
    pub bounds: &'a Buffer,
    pub density: &'a Buffer,
    /// Settings that define the outline of each painted leaf.
    pub paint: &'a Buffer,
}

/// Buffers that are only needed while the sprigs are built.
pub(super) struct Scratch {
    /// Whether the models are those of an earlier plant, and must not be built again.
    pub shared: bool,
    kind: Kind,
    // Whether twiglets take the place of some leaves.
    twiglets: bool,
    // The most twigs and leaves in one model, the size of each of them in every model, and
    // their vertices before `Pass::Pack`, if that has to run.
    pieces: u32,
    piece_sizes: Buffer,
    loose: Option<Buffer>,
    /// One entry for every leaf card, flower and fruit. Bind it in place of the
    /// plant's vertices when running `unfold`. `None` if the plant has nothing that
    /// needs it.
    pub cards: Option<Buffer>,
    // The strokes of each branch model, how many there are and how they fit their picture.
    strokes: Option<[Buffer; 3]>,
    // The settings of the tree's heads of flowers or fruit, if it has any.
    bloom: Option<Buffer>,
    // The same for its clusters of large fruit.
    harvest: Option<Buffer>,
    // The settings of a shrub's heads of flowers and clusters of fruit, if it has any.
    heads: Option<Buffer>,
}

impl Kernels {
    /// Records `step`. Pass the compiled `flora.wesl` shader as `module`.
    ///
    /// # Panics
    ///
    /// Panics if `scratch` lacks the buffers of that step.
    #[expect(clippy::too_many_arguments, reason = "one private building step")]
    pub fn run(
        &self,
        d: &Device,
        module: &ShaderModule,
        pass: &mut ComputePass<'_>,
        tree: &Tree<'_>,
        sprigs: &Sprigs,
        scratch: &Scratch,
        step: Pass,
    ) {
        let (entry, bindings) = STEPS[step as usize];
        let kernel = self.kernels[step as usize].get_or_init(|| {
            let module = match step {
                Pass::Strokes => self.needles.get_or_init(|| {
                    d.create_shader_module(ShaderModuleDescriptor {
                        label: Some("Conifer strokes"),
                        source: ShaderSource::Wgsl(crate::flora_maps::NEEDLES.into()),
                    })
                }),
                _ => module,
            };
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                module,
                entry_point: Some(entry),
                layout: None,
                compilation_options: Default::default(),
                cache: None,
            })
        });

        // The stroke shader numbers its buffers differently from the others.
        let stroke = |i: usize| &scratch.strokes.as_ref().expect("a conifer")[i];
        let buffer = |binding| match (step, binding) {
            (Pass::Strokes, 0..=2) => stroke(binding as usize),
            (_, 0) => tree.params,
            (_, 1) => tree.axes,
            (_, 2) => scratch.cards.as_ref().expect("a list of cards"),
            (_, 3) => tree.bounds,
            (_, 5) => tree.density,
            (_, 6) => tree.paint,
            (Pass::Model, 8) | (_, 16) => scratch.loose.as_ref().expect("loose leaves"),
            (_, 8) => &sprigs.vertices,
            (_, 9) => &sprigs.placements,
            (_, 10) => &sprigs.draws,
            (_, 11..=13) => stroke(binding as usize - 11),
            (Pass::Fruit | Pass::Hang, 14) => scratch.harvest.as_ref().expect("clusters of fruit"),
            (Pass::Heads | Pass::Bear, 14) => scratch.heads.as_ref().expect("heads of a shrub"),
            (_, 14) => scratch.bloom.as_ref().expect("heads of flowers or fruit"),
            (_, 15) => &scratch.piece_sizes,
            _ => unreachable!("no such binding"),
        };
        let entries: Vec<_> = bindings
            .iter()
            .map(|&binding| BindGroupEntry {
                binding,
                resource: buffer(binding).as_entire_binding(),
            })
            .collect();
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Flora sprigs"),
            layout: &kernel.get_bind_group_layout(0),
            entries: &entries,
        });

        let slots = sprigs.placements.size() / size_of::<Placement>() as u64;
        let groups = match step {
            Pass::Strokes
            | Pass::Needles
            | Pass::Twiglets
            | Pass::Organs
            | Pass::Petals
            | Pass::Blooms
            | Pass::Heads
            | Pass::Gather => sprigs.kinds(),
            Pass::Model | Pass::Pack => leafy_kinds(scratch.kind, sprigs.kinds()),
            Pass::Fruit => crate::flora_maps::HARVEST_VERSIONS,
            Pass::Arrange | Pass::Scatter | Pass::Hang | Pass::Bear => 1,
            Pass::Settle => slots.div_ceil(32) as u32,
        };
        // Each invocation builds one twig or leaf, and each workgroup moves one.
        let rows = match step {
            Pass::Model => scratch.pieces.div_ceil(32),
            Pass::Pack => scratch.pieces,
            _ => 1,
        };
        pass.set_pipeline(kernel);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups, rows, 1);
    }
}

// Upper bound on the triangles of one leaf.
// `rows` is the number of rows of points along each part of a divided leaf, and `plain` the
// number along a leaflet that isn't divided or shaped by its species, or `FULL_LEAF`.
fn leaf_triangles(r: &Request, rows: u32, plain: u32) -> u32 {
    // Defaults must match the ones that `flora_maps/profile.rs` paints with.
    let native = |key: &str, default| r.p.foliage[key].as_f64().unwrap_or(default);

    // Choose the outline as `unfold_leaf` in `flora_sprig_leaves.wesl` does.
    let shape = r.p.shape.as_str();
    let organ = crate::flora_maps::painted_organ(&r.p);
    let pinnae = r.p.pinnae.unwrap_or(native("pinnae", 0.)).ceil() as u32;
    let compound = r.p.foliage["compound"] == true;
    let leaflets = shape == "compound" || matches!(organ, 5 | 13) || pinnae > 0 || compound;
    let open = shape == "bloom" || native("petiolule", 0.) > 0.;
    let fingers = shape == "palmate" || organ == 15 || (!r.p.foliage["fingers"].is_null() && open);
    let lobed = r.p.leaf_form == "lobed" || r.p.foliage["form"] == "lobed";
    let toothed = !matches!(r.p.margin.as_str(), "native" | "entire")
        && r.p.leaf_teeth.unwrap_or(native("teeth", 0.)) >= 1.;

    if let Some(leaves) = crate::flora_maps::sprayed_leaves(&r.p) {
        // Four triangles between two rows of points, and six for the twig.
        let steps = if leaves == 1 {
            20
        } else {
            (2 * rows).clamp(5, 10)
        };
        return 6 + leaves * 4 * steps;
    }
    if let Some(pinnules) = crate::flora_maps::pinnules(&r.p) {
        // Two rows of pinnules with two or three rows of points and a tip each.
        let each = if rows >= 3 { 5 } else { 3 };
        return 2 * MIDRIB_STEPS + 2 * pinnules * each;
    }

    // Every leaf has two triangles for its stalk.
    let blade = if shape == "pleated" {
        // Each finger has two halves. The four pictures differ by up to three fingers.
        let fingers = r.p.leaf_fingers.unwrap_or(native("fingers", 30.)).ceil() as u32 + 4;
        2 * 2 * FAN_ROWS * fingers
    } else if leaflets {
        let pairs = r.p.leaf_pairs.unwrap_or(native("pairs", 6.)).max(1.) as u32;
        let terminal = match r.p.terminal_leaf.as_str() {
            "absent" => false,
            "present" => true,
            _ => r.p.foliage["terminal"] == true,
        };
        if let Some(toothed) = crate::flora_maps::toothed(&r.p) {
            // Each half of a leaflet has a triangle for every point on its edge, one for
            // each step along its middle, and one for the tip.
            let teeth = toothed.veins * toothed.teeth;
            let half = match rows {
                1 => 5,
                0..=2 => LEAFLET_STEPS - 1 + LEAFLET_STEPS / 2 + 1,
                PINNULE_STEPS => 2 * teeth + toothed.veins + 1,
                _ => 2 * teeth + toothed.veins / 3 + 1,
            };
            return 2 + 2 * (STALK_STEPS - 1) + (2 * pairs + u32::from(terminal)) * 2 * half;
        }
        let end = if terminal { 2 * LEAFLET_STEPS } else { 0 };
        let leaflet = if pinnae == 0 && plain != FULL_LEAF && !r.own_leaflets() {
            2 * plain
        } else if pinnae == 0 {
            2 * (LEAFLET_STEPS + 1)
        } else if rows == 0 && r.joinable() {
            2 * (JOINED_ROWS[usize::from(native("curve", 0.) > 0.)] - 1)
        } else if r.divided() {
            // A thin stalk with small leaflets on both sides.
            4 + 2 * 2 * (rows.max(2) - 1) * pinnae
        } else if r.p.foliage["lobedPinnae"] == true {
            // A strip along its middle with lobes on both sides.
            2 * RIB_STEPS + 2 * 2 * (rows.clamp(3, 4) - 1) * pinnae
        } else {
            // Two or three rows of points for each of its parts.
            2 * (rows.clamp(2, 3) * (pinnae + 1) + 1)
        };
        2 * (STALK_STEPS - 1) + end + 2 * pairs * leaflet
    } else if fingers {
        let fingers = r.p.leaf_fingers.unwrap_or(native("fingers", 5.)).max(2.);
        2 * FINGER_STEPS * (fingers.ceil() as u32 + 1)
    } else if let Some(lobes) = crate::flora_maps::lobes(&r.p) {
        lobes.triangles()
    } else if crate::flora_maps::cleft(&r.p).is_some() {
        2 * 2 * CLEFT_STEPS
    } else if shape == "oak" || (lobed && !toothed) {
        // On each side of the central vein, allow one triangle per pair of adjacent
        // edge points, one per point on the vein and one for the tip. The four pictures
        // of a scalloped leaf differ by up to one lobe.
        let lobes = r.p.leaf_lobes.unwrap_or(native("lobes", 4.7));
        let lobes = 1 + ((lobes + 0.9).ceil() as u32).min(LOBES);
        let rows = BASE_ROWS + LOBE_ROWS * lobes;
        2 * ((rows - 1) + lobes + 1)
    } else if matches!(shape, "maple" | "star") {
        // Lobes that spread from the stalk.
        let lobes = r.p.leaf_lobes.unwrap_or(native("lobes", 5.)).max(5.).ceil() as u32;
        let teeth = r.p.leaf_teeth.unwrap_or(native("teeth", 0.)).max(0.);
        let ragged = native("tooth", 0.) > RAGGED_TOOTH;
        (PALM_STEPS / 5 * lobes)
            .max((4. * teeth).ceil() as u32)
            .max(if ragged { RAGGED_STEPS } else { 0 })
    } else if crate::flora_maps::has_bites(&r.p) {
        // One triangle in the middle of each slice, and two beyond each hole that it meets.
        // Half of the slices meet one hole at most, and none more than three.
        4 * BITTEN_STEPS
    } else {
        // A leaf with a central vein, or an open flower whose lobes spread from its stalk.
        let teeth = r.p.leaf_teeth.unwrap_or(native("teeth", 0.)).max(1.);
        let per_tooth = ((f64::from(SMOOTH_ROWS) / teeth).ceil() as u32).max(2);
        let mut rows = (teeth.ceil() as u32 + 1) * per_tooth;
        if let Some(teeth) = crate::flora_maps::native_teeth(&r.p) {
            rows = rows.max((teeth.count.ceil() as u32 + 1) * teeth.steps.len() as u32);
        }
        let lobes = r.p.leaf_lobes.unwrap_or(native("lobes", 5.)).max(5.).ceil() as u32;
        let ragged = if native("tooth", 0.) > RAGGED_TOOTH {
            RAGGED_STEPS
        } else {
            0
        };
        // A leaf that bends in an arc has as many points along its middle as on each edge.
        let ribs = if super::woody::drawn(&r.p).is_some() {
            rows
        } else {
            rows / ROWS_PER_RIB
        };
        (2 * (rows + ribs + 1 + 2 * NOTCH_STEPS))
            .max(PALM_STEPS / 5 * lobes)
            .max(ragged)
    };
    2 + blade
}

// Upper bound on the triangles of one twiglet, or `None` if the plant has none.
fn twiglet_triangles(r: &Request, detail: Detail) -> Option<(Twiglet, u32)> {
    let twiglet = Twiglet::of(&r.p)?;
    let shape = r.p.shape.as_str();
    let set = |key: &str| !r.p.foliage[key].is_null();
    let parts = shape == "compound" || shape == "palmate" || set("pinnae") || set("fingers");
    let leaf = if detail.twiglet_rows == FULL_LEAF || parts {
        leaf_triangles(r, detail.pinnule_rows, detail.twiglet_rows)
    } else if matches!(shape, "maple" | "star") {
        // `unfold_plainly` gives each lobe two.
        let lobes = r.p.leaf_lobes.or(r.p.foliage["lobes"].as_f64());
        2 * lobes.unwrap_or(5.).max(1.).ceil() as u32 + 2
    } else {
        2 * detail.twiglet_rows
    };
    // Each stem has three sides.
    Some((twiglet, 6 * twiglet.stems + twiglet.leaves * leaf))
}

// Upper bound on the triangles of one flower, fruit or cone at each level of detail, or
// zeros if the plant has none. `flora_sprig_organs.wesl` and `flora_sprig_flowers.wesl`
// build them.
fn organ_triangles(r: &Request) -> [u64; 3] {
    // The largest of the models in `flora_sprig_wattle.wesl` and `flora_sprig_elder.wesl`.
    if let Some(blossom) = crate::flora_maps::blossom(&r.p) {
        return match blossom {
            Blossom::Petals => {
                crate::flora_maps::flower(&r.p).map_or([0; 3], |flower| flower.triangles())
            }
            Blossom::Blooms => crate::flora_maps::bloom(&r.p).map_or([0; 3], |bloom| {
                [0, 1, 2].map(|detail| bloom.triangles(detail))
            }),
            Blossom::WattleSprays => [726, 246, 160],
            Blossom::WattleHeads => [164, 88, 60],
            // A stalk, the rod and its threads.
            Blossom::WattleSpikes => [2 + 48 + 180, 2 + 30 + 90, 2 + 16 + 36],
            // Seven thick stems, the branches of six rays, and the flowers on their stalks.
            Blossom::ElderHeads => [(7, 9, 15), (5, 6, 10), (4, 3, 10)]
                .map(|(branches, flowers, each)| 7 * 6 + 6 * branches * (2 + flowers * (1 + each))),
        };
    }
    match crate::flora_maps::painted_organ(&r.p) {
        0 => [0; 3],
        // Three triangles for each thread of the spike, then its core and its stalk.
        10 if matches!(r.p.species.as_str(), "Coast Banksia" | "Firewood Banksia") => {
            [260 * 3 + 48 + 6, 110 * 3 + 30 + 6, 40 * 3 + 12 + 6]
        }
        // Flowers made of threads or balls.
        1 | 6 | 10 | 12 | 13 => [246, 156, 66],
        _ => [206, 123, 30],
    }
}

// How much room a plant's sprigs need.
struct Size {
    // Number of models, and the most triangles in any of them.
    kinds: u32,
    triangles: u64,
    // The most copies that the plant can have of any one model.
    copies: u64,
    // The most triangles in all the copies together, and in the flowers, fruit and
    // cones among them.
    total: u64,
    organs: u64,
}

/// How finely to model a plant's leaves and flowers. Plants with very many get plainer
/// ones.
#[derive(Clone, Copy)]
pub(super) struct Detail {
    /// Rows of points along each part of a divided leaf, such as a mimosa's, or 0 to join
    /// the parts along each side stalk into one strip. Toothed leaflets have all their folds
    /// at 5, fewer at 3, and lose their teeth at 2. At 1 their edges have three points.
    pub pinnule_rows: u32,
    /// Rows of points along a leaf on a twiglet, or [`FULL_LEAF`] for leaves as fine as
    /// all others.
    pub twiglet_rows: u32,
    /// 0 for the finest flowers, fruit and cones, 1 or 2.
    pub organs: u32,
    /// Share of the leaves and twiglets along each shoot that are drawn. Below 1 only for
    /// plants that would not fit in memory with all of them. The others are then larger, see
    /// `is_thinned` in `flora_sprigs.wesl`.
    pub leaves: f64,
}

impl Detail {
    /// The finest detail that keeps the plant within its triangle budgets.
    pub fn of(r: &Request, kind: Kind) -> Self {
        let mut detail = Self {
            pinnule_rows: 0,
            twiglet_rows: 1,
            organs: 0,
            leaves: 1.,
        };
        let opens = super::woody::opened(&r.p) > 0.
            || crate::flora_maps::blooms(&r.p)
            || crate::flora_maps::shrub_heads(&r.p).is_some();
        let budget = if opens { BLOSSOM_BUDGET } else { ORGAN_BUDGET };
        while detail.organs < 2 {
            let size = measure(r, kind, detail);
            let fits = !opens || size.model_bytes() <= MODEL_BYTES;
            if fits && size.organs <= budget {
                break;
            }
            detail.organs += 1;
        }
        let steps = [
            (PINNULE_STEPS, FULL_LEAF),
            (3, 6),
            (3, 4),
            (3, 3),
            (3, 2),
            (3, 1),
            (2, 1),
        ];
        // Toothed leaflets can be plainer still.
        let plainest = crate::flora_maps::toothed(&r.p).map(|_| (1, 1));
        for (pinnule_rows, twiglet_rows) in steps.into_iter().chain(plainest) {
            let finer = Self {
                pinnule_rows,
                twiglet_rows,
                ..detail
            };
            let size = measure(r, kind, finer);
            let bytes = size.model_bytes().max(loose_bytes(r, kind, finer, &size));
            if size.total <= LEAF_BUDGET && bytes <= MODEL_BYTES {
                return finer;
            }
        }
        detail.thinned_to_fit(r, kind)
    }

    // Leaves out as many leaves as it takes for the whole plant to fit in one file. Changes
    // nothing if it fits already, or if too few would be left.
    fn thinned_to_fit(self, r: &Request, kind: Kind) -> Self {
        if kind != Kind::Shoots || measure(r, kind, self).total <= MOST_TRIANGLES {
            return self;
        }

        // The size grows in a straight line with the share of the leaves.
        let size_at = |leaves| measure(r, kind, Self { leaves, ..self }).total as f64;
        let (least, half) = (size_at(0.), size_at(0.5));
        let room = 0.98 * MOST_TRIANGLES as f64;
        let leaves = 0.5 * (room - least) / (half - least);
        if (LEAST_LEAVES..1.).contains(&leaves) {
            Self { leaves, ..self }
        } else {
            self
        }
    }
}

impl Size {
    // Size of the buffer that holds all the models.
    fn model_bytes(&self) -> u64 {
        u64::from(self.kinds) * self.triangles * TRIANGLE_BYTES
    }
}

fn measure(r: &Request, kind: Kind, detail: Detail) -> Size {
    let size = measure_foliage(r, kind, detail);
    let Some(harvest) = crate::flora_maps::harvest(&r.p) else {
        return size;
    };
    // The clusters of large fruit come after all other models.
    let clusters = harvest.clusters();
    Size {
        kinds: size.kinds + crate::flora_maps::HARVEST_VERSIONS,
        triangles: size.triangles.max(harvest.triangles()),
        copies: size.copies.max(clusters),
        total: size.total + clusters * harvest.triangles(),
        ..size
    }
}

/// The most leafy shoots on a whole plant of [`Kind::Shoots`], where each fork has `extra` more
/// than its settings ask for.
pub(super) fn leafy_shoots(p: &Settings, extra: u32) -> u64 {
    let limbs = p.branches as u64;
    let forks = limbs * p.forks as u64;
    let shoots = if p.bush {
        // A shrub's forks carry leaves too.
        forks * (1 + u64::from(super::woody::shrub_shoots(p)))
    } else if super::woody::drawn(p) == Some(Drawn::Kanuka) {
        // Four twigs on every fork.
        4 * limbs * (p.forks as u64 + 1)
    } else {
        forks * (p.shoots as u64 + u64::from(extra))
    };
    shoots
        + limbs * u64::from(super::woody::side_shoots(p))
        + u64::from(super::woody::leader_shoots(p))
}

// How many times more leaves a leafy shoot has than `Request::density`.
fn shoot_spray(p: &Settings) -> f64 {
    if p.bush {
        1.26
    } else if super::woody::drawn(p) == Some(Drawn::Kanuka) {
        super::woody::spray(p)
    } else {
        super::woody::spray(p).max(1.3)
    }
}

// The most leaves on the model of a leafy shoot. Allows for the fuller one, which has 12.5% more
// leaves before rounding.
fn most_leaves(r: &Request) -> u32 {
    (1.125 * r.density() * shoot_spray(&r.p)).ceil() as u32 + 1
}

// The most twigs and leaves in one of the models that `Pass::Model` builds.
fn pieces(r: &Request, kind: Kind) -> u32 {
    match kind {
        Kind::Shoots => 1 + most_leaves(r),
        // Every twig of the spray has a stem.
        Kind::Cards => SPRAY_LEAVES + SPRAY_TWIGS,
        Kind::Leaves => 1,
    }
}

// Size of the buffer that `Pass::Model` builds twigs and leaves in. Each has as much room as the
// largest leaf.
fn loose_bytes(r: &Request, kind: Kind, detail: Detail, size: &Size) -> u64 {
    let triangles = match kind {
        Kind::Leaves => size.triangles,
        _ => leaf_triangles(r, detail.pinnule_rows, FULL_LEAF)
            .max(TWIG)
            .into(),
    };
    u64::from(leafy_kinds(kind, size.kinds) * pieces(r, kind)) * triangles * TRIANGLE_BYTES
}

// How many of a plant's `kinds` models `Pass::Model` may build. They come first. Keep in step
// with `leafy_kinds` in `flora_sprig_mesh.wesl`.
fn leafy_kinds(kind: Kind, kinds: u32) -> u32 {
    if kind == Kind::Shoots {
        SHOOT_KINDS
    } else {
        kinds
    }
}

// Triangles in each branch of a conifer that has `cards` of them.
fn needle_triangles(cards: u64, pruned: bool) -> u64 {
    let [least, most] = BRANCH_TRIANGLES;
    let least = if pruned { PRUNED_TRIANGLES } else { least };
    (CONIFER_TRIANGLES / cards).clamp(least, most)
}

/// About how many triangles each branch of a pruned conifer would have on the same plant before
/// it was pruned, or 0 for any other plant.
pub(super) fn unpruned_branch(r: &Request) -> u32 {
    if !super::cuts::is_pruned(&r.p) || r.sprigs != Some(Kind::Cards) || !needles(&r.p) {
        return 0;
    }
    needle_triangles(r.unpruned_cards().max(1), false) as u32
}

// Size of the leaves, flowers, cones and small fruit.
fn measure_foliage(r: &Request, kind: Kind, detail: Detail) -> Size {
    let p = &r.p;
    let cards = r.cards().max(1);
    let forks = p.branches as u64 * p.forks as u64;
    let leaf = u64::from(leaf_triangles(r, detail.pinnule_rows, FULL_LEAF));
    // Twiglets take the place of an even share of the leaves along each shoot.
    let (twiglet, share) = twiglet_triangles(r, detail)
        .map_or((leaf, 0.), |(twiglet, triangles)| {
            (triangles.into(), twiglet.chance)
        });
    let full_leaf = leaf as f64 * (1. - share) + twiglet as f64 * share;
    // The same, with those that flowers replace counted as nothing.
    let mut mean_leaf = full_leaf;
    let organ = organ_triangles(r)[detail.organs as usize];
    // Whole heads of flowers are added below, once the leaves are counted.
    let bloom = crate::flora_maps::bloom(p);
    if let Some(bloom) = &bloom {
        mean_leaf *= 1. - bloom.leafless();
    }
    // So are those of shrubs, whose models `ShrubHeads` counts itself.
    let heads = crate::flora_maps::shrub_heads(p);
    let (organ, head) = if bloom.is_some() || heads.is_some() {
        (0, organ)
    } else {
        (organ, 0)
    };
    let blossom = crate::flora_maps::blossom(p);
    let more = match blossom {
        // Heads have a model of their own, on days that show them.
        None | Some(Blossom::WattleHeads | Blossom::Petals | Blossom::Blooms) => 0,
        Some(_) if heads.is_some() => 0,
        Some(_) => VARIED_KINDS - ORGAN_KINDS,
    };
    let (kinds, triangles, copies, total, organs) = match kind {
        Kind::Shoots => {
            let spray = shoot_spray(p);
            let shoots = leafy_shoots(p, r.extra);
            let organs = if p.bush {
                forks * super::woody::flowers_per_fork(p)
            } else {
                shoots * u64::from(super::woody::tree_flowers(p))
            };
            // A cut that clears the stems leaves only new shoots. Twigs that broke out after the
            // plant was cut or pruned do not flower.
            let old = if super::cuts::is_cleared(p) {
                0
            } else {
                shoots
            };
            let shoots = old + u64::from(r.regrowth.leafy_twigs() + r.back_buds);

            let leaves = u64::from(most_leaves(r));
            // Across the whole plant, shoots of both kinds average out.
            let usual = (r.density() * spray + 0.5).min(leaves as f64);
            let twig = u64::from(TWIG);
            let kinds = SHOOT_KINDS + if organs > 0 { ORGAN_KINDS + more } else { 0 };

            // Trusses may take the place of any leaf or twiglet, so leave room in a model
            // for the larger one. Across the whole tree, count the share that open.
            let open = super::woody::opened(p);
            let truss = if open > 0. { organ } else { 0 };
            let twiglets = (leaves as f64 * share).ceil() as u64;
            let places = (leaves - twiglets) * leaf.max(truss) + twiglets * twiglet.max(truss);
            let trusses = (shoots as f64 * usual * open).ceil() as u64;
            let flowers = (organs + trusses) * organ;
            let each = if detail.leaves < 1. {
                // Every shoot keeps its last leaf and its last twiglet, and a share of the
                // others. Those that it sheds to flower may all be among the ones left out.
                let last = if share > 0. { leaf + twiglet } else { leaf };
                let all = usual * (1. - open) * full_leaf;
                detail.leaves * all + (1. - detail.leaves) * last as f64
            } else {
                usual * (1. - open) * mean_leaf
            };
            let foliage = shoots as f64 * each;
            let total = shoots * twig + foliage.ceil() as u64 + flowers;
            let largest = (twig + places).max(organ);
            (kinds, largest, shoots.max(organs), total, flowers)
        }
        Kind::Cards => {
            let branch = if needles(p) {
                needle_triangles(cards, super::cuts::is_pruned(p))
            } else {
                u64::from(SPRAY_STEMS) + u64::from(SPRAY_LEAVES) * leaf
            };
            // Cones stand in for some of the branches.
            let branch = branch.max(organ);
            (BRANCH_KINDS, branch, cards, cards * branch, cards * organ)
        }
        // Canes carry one head at the end of each stem, fork and shoot, so leaves far
        // outnumber them.
        Kind::Leaves
            if matches!(blossom, Some(Blossom::ElderHeads | Blossom::Petals))
                && super::woody::cane(p) =>
        {
            let heads = p.branches as u64 * (1 + p.forks as u64 * (1 + CANE_SHOOTS));
            let total = cards * leaf + heads * organ;
            let kinds = LEAF_KINDS + more;
            (kinds, leaf.max(organ), cards, total, heads * organ)
        }
        Kind::Leaves => {
            let total = (cards as f64 * mean_leaf.max(organ as f64)).ceil() as u64;
            let largest = leaf.max(twiglet).max(organ);
            (LEAF_KINDS + more, largest, cards, total, cards * organ)
        }
    };
    if let Some(bloom) = bloom {
        // The models of heads come past those of the leaves.
        let kinds = match kind {
            Kind::Shoots => SHOOT_KINDS,
            Kind::Cards | Kind::Leaves => ORGAN_KINDS,
        } + bloom.versions();
        let shoots = forks * (p.shoots as u64 + u64::from(r.extra));
        let trunks = 1 + u64::from(super::woody::basal(p));
        let limbs = p.branches as u64;
        let [most, heads] = match super::woody::drawn(p) {
            // Every stem, fork and shoot may end in five racemes.
            _ if super::woody::cane(p) => {
                [5 * p.branches as u64 * (1 + p.forks as u64 * (1 + CANE_SHOOTS)); 2]
            }
            // Two twigs on every fork, or every fifth rosette.
            Some(Drawn::Kanuka) => bloom.heads(limbs * (p.forks as u64 + 1) * 2, 0, 0),
            Some(Drawn::Neinei) => bloom.heads(limbs, 0, 0),
            _ => bloom.heads(shoots, limbs, trunks),
        };
        return Size {
            kinds,
            triangles: triangles.max(head),
            copies: copies.max(most),
            total: total + heads * head,
            organs: heads * head,
        };
    }
    if let Some(heads) = heads {
        // Each model has a list of its own, and any of them may be the one that most heads use.
        // Where forks have no shoots, the heads grow at their own ends.
        let shoots = forks * u64::from(super::woody::shrub_shoots(p).max(1));
        let [most, usual] = heads.groups(forks, shoots);
        let group = heads.triangles(detail.organs);
        let leafy = match kind {
            Kind::Shoots => SHOOT_KINDS,
            Kind::Cards | Kind::Leaves => ORGAN_KINDS,
        };
        return Size {
            kinds: leafy + heads.models(),
            triangles: triangles.max(group),
            copies: copies.max(most),
            total: total + usual * group,
            organs: usual * group,
        };
    }
    Size {
        kinds,
        triangles,
        copies,
        total,
        organs,
    }
}

/// Allocates space for the sprig models and all their placements on the requested plant.
///
/// # Errors
///
/// Returns an error if either buffer would exceed the device's size limits, or if
/// the whole plant could be too large to export as one 4 GB file.
///
/// `settings` are the plant's growth settings and its foliage's paint settings. The models of
/// `last` are shared if they suit this plant too, and `Scratch::shared` says so.
pub(super) fn buffers(
    d: &Device,
    r: &Request,
    kind: Kind,
    settings: [&[u32]; 2],
    last: Option<&Sprigs>,
) -> Result<(Sprigs, Scratch), String> {
    let p = &r.p;
    let detail = Detail::of(r, kind);
    let size = measure(r, kind, detail);
    let vertices = size.model_bytes();
    let Size {
        kinds,
        copies,
        total,
        ..
    } = size;
    let placements = u64::from(kinds) * copies.max(1) * size_of::<Placement>() as u64;
    let limits = d.limits();
    let limit = limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size);
    let pieces = pieces(r, kind);
    let loose = loose_bytes(r, kind, detail, &size);
    if vertices.max(placements).max(loose) > limit || total > MOST_TRIANGLES {
        return Err(format!(
            "The sprigs need too much memory for their {} million triangles in {} copies. \
             Reduce the branches or density, or set recipe.detail to balanced.",
            total / 1_000_000,
            copies
        ));
    }

    use BufferUsages as U;
    let buffer = |label, size, usage| {
        d.create_buffer(&BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | U::STORAGE,
            mapped_at_creation: false,
        })
    };
    // Keep the settings that only some plants have, as their models depend on them.
    let mut extras = vec![];
    let mut settings_of = |label, words: Vec<u32>| {
        let buffer = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&words),
            usage: U::STORAGE,
        });
        extras.push(words);
        buffer
    };
    let bloom = crate::flora_maps::bloom(p)
        .map(|bloom| settings_of("Flower heads", bloom.words(detail.organs)));
    let harvest = crate::flora_maps::harvest(p);
    let own = kinds
        - harvest
            .as_ref()
            .map_or(0, |_| crate::flora_maps::HARVEST_VERSIONS);
    let harvest = harvest.map(|harvest| settings_of("Clusters of fruit", harvest.words()));
    let heads = crate::flora_maps::shrub_heads(p)
        .map(|heads| settings_of("Heads of a shrub", heads.words(detail.organs)));
    let whole = bloom.is_some() || heads.is_some();
    let listed = kind != Kind::Shoots || (own > SHOOT_KINDS && !whole);
    let list = r.cards().max(1) * size_of::<Vertex>() as u64;
    let mut scratch = Scratch {
        shared: false,
        kind,
        pieces,
        piece_sizes: buffer(
            "Sprig piece sizes",
            u64::from(leafy_kinds(kind, kinds) * pieces) * 4,
            U::empty(),
        ),
        loose: None,
        twiglets: kind != Kind::Cards && Twiglet::of(p).is_some(),
        cards: listed.then(|| buffer("Sprig cards", list, U::empty())),
        strokes: (kind == Kind::Cards && needles(p)).then(|| {
            // Each stroke has two vec4s, each count one and each fit half of one.
            [STROKES * 32, 4 * 16, 4 * 8].map(|size| buffer("Conifer strokes", size, U::empty()))
        }),
        bloom,
        harvest,
        heads,
    };

    // Share the last plant's models if they would come out the same.
    let [growth, paint] = settings;
    let key = ModelKey::new(growth, paint, extras, scratch.models(), kinds, vertices);
    let last = last.filter(|last| last.key == key);
    scratch.shared = last.is_some();
    if !scratch.shared && scratch.strokes.is_none() {
        scratch.loose = Some(buffer("Sprig pieces", loose, U::empty()));
    }
    let commands = |usage| {
        let size = u64::from(kinds) * Sprigs::DRAW_BYTES;
        buffer("Sprig draws", size, usage | U::COPY_SRC | U::COPY_DST)
    };
    let sprigs = Sprigs {
        vertices: last.map_or_else(
            || buffer("Sprigs", vertices, U::VERTEX | U::COPY_SRC),
            |last| last.vertices.clone(),
        ),
        placements: buffer("Sprig placements", placements, U::VERTEX | U::COPY_SRC),
        draws: commands(U::INDIRECT),
        key,
        unplaced: last.map_or_else(|| commands(U::empty()), |last| last.unplaced.clone()),
        #[cfg(test)]
        branches: None,
    };
    Ok((sprigs, scratch))
}

impl Scratch {
    /// The passes that build the models, to run before anything is placed.
    pub fn models(&self) -> Vec<Pass> {
        let runs = |pass: &Pass| match pass {
            Pass::Strokes | Pass::Needles => self.strokes.is_some(),
            Pass::Model | Pass::Pack => self.strokes.is_none(),
            Pass::Twiglets => self.twiglets,
            Pass::Blooms => self.bloom.is_some(),
            Pass::Heads => self.bloom.is_none() && self.heads.is_some(),
            Pass::Organs | Pass::Petals => self.bloom.is_none() && self.heads.is_none(),
            Pass::Fruit => self.harvest.is_some(),
            _ => false,
        };
        Pass::MODELS.into_iter().filter(runs).collect()
    }

    /// Whether to run [`Pass::Arrange`].
    pub fn arranges_shoots(&self) -> bool {
        self.kind == Kind::Shoots
    }

    /// The passes that place flowers and fruit, to run once the leaves are placed.
    pub fn trimmings(&self) -> impl Iterator<Item = Pass> {
        let heads = self.bloom.as_ref().map(|_| Pass::Scatter);
        heads
            .into_iter()
            .chain(self.harvest.as_ref().map(|_| Pass::Hang))
            .chain(self.heads.as_ref().map(|_| Pass::Bear))
    }
}

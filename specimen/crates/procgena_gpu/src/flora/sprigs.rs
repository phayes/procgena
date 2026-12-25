//! GPU buffers and commands for building sprigs and placing them on a plant.
use super::Request;
use crate::{Placement, Sprigs, Vertex};
use std::sync::OnceLock;
use wgpu::*;

// Models of leafy shoots for each broadleaf plant. Keep in step with `SHOOT_KINDS`
// in `flora_sprigs.wesl`.
const SHOOT_KINDS: u32 = 24;
// Models of flowers, stalks or fruit: one for each of the two pictures they use.
const ORGAN_KINDS: u32 = 2;
// Models of the small branches that take the place of leaf cards: one for each picture
// on a conifer's cards, and as many versions of the forked twig on other trees.
const BRANCH_KINDS: u32 = 4;

// Limit on lobes (rounded projections) per side and the number of edge points
// at the leaf base and per lobe. Keep these in step with `MAX_LOBES`, `BASE_ROWS`
// and `LOBE_ROWS` in `flora_sprig_leaves.wesl`.
const LOBES: u32 = 12;
const BASE_ROWS: u32 = 5;
const LOBE_ROWS: u32 = 5;
// The same for leaves without lobes: `SMOOTH_ROWS` and `ROWS_PER_RIB`.
const SMOOTH_ROWS: u32 = 14;
const ROWS_PER_RIB: u32 = 4;
// `PETAL_STEPS`, `PALM_STEPS` and `LEAFLET_STEPS` in the same file.
const PETAL_STEPS: u32 = 32;
const PALM_STEPS: u32 = 60;
const LEAFLET_STEPS: u32 = 7;
// Leaves and stem triangles of a forked twig in `flora_sprig_twigs.wesl`: a main stem
// of four sections and six side twigs of two, each with four pairs of leaves and one
// at the tip.
const SPRAY_LEAVES: u32 = 7 * (2 * 4 + 1);
const SPRAY_STEMS: u32 = (4 + 6 * 2) * 3 * 2;
// Each twig has four sections with three sides and two triangles per side.
const TWIG: u32 = 4 * 3 * 2;
// `ORGAN_ROWS` rings of `ORGAN_SIDES` sides in `flora_sprig_organs.wesl`.
const ORGAN: u32 = 7 * 6 * 2;

// Triangles to spend on the needles and stems of one conifer, and the fewest and
// most to give each branch model.
const CONIFER_TRIANGLES: u64 = 20_000_000;
const BRANCH_TRIANGLES: [u64; 2] = [300, 4800];

// Strokes that can be painted on each picture, `CAPACITY` in `flora_shoot.wesl`.
const STROKES: u64 = 4 * 32768;

/// What the sprigs of a plant model. The values match `SHOOT_SPRIGS` and
/// `CARD_SPRIGS` in `flora_common.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(super) enum Kind {
    /// Whole shoots with their leaves, and each flower and fruit on its own.
    Shoots = 1,
    /// The small branch that each leaf card would show.
    Cards = 2,
}

#[derive(Clone, Copy)]
pub(super) enum Pass {
    /// Lays out the stems and needles of a conifer's branch models.
    Strokes,
    /// Builds the shared meshes of leafy shoots, forked twigs, flowers and fruit.
    Model,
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
}

// The entry point of each pass and the buffer binding numbers that it uses.
const STEPS: [(&str, &[u32]); 6] = [
    ("grow_shoot", &[0, 1, 2, 6]),
    ("model_sprigs", &[0, 6, 8, 10]),
    ("model_needles", &[0, 6, 8, 10, 11, 12, 13]),
    ("arrange_sprigs", &[0, 1, 5, 6, 9, 10]),
    ("arrange_cards", &[0, 2, 9, 10]),
    ("settle_sprigs", &[0, 3, 5, 6, 8, 9, 10]),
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
    kind: Kind,
    /// One entry for every leaf card, flower and fruit. Bind it in place of the
    /// plant's vertices when running `unfold`. `None` if the plant has nothing that
    /// needs it.
    pub cards: Option<Buffer>,
    // The strokes of each branch model, how many there are and how they fit their picture.
    strokes: Option<[Buffer; 3]>,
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
            (_, 8) => &sprigs.vertices,
            (_, 9) => &sprigs.placements,
            (_, 10) => &sprigs.draws,
            (_, 11..=13) => stroke(binding as usize - 11),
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
            Pass::Strokes | Pass::Needles | Pass::Model | Pass::Gather => sprigs.kinds(),
            Pass::Arrange => 1,
            Pass::Settle => slots.div_ceil(32) as u32,
        };
        pass.set_pipeline(kernel);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
    }
}

// Upper bound on the triangles of one leaf, or of a flower that opens in its place.
fn leaf_triangles(r: &Request) -> u32 {
    // Defaults must match the ones that `flora_maps/profile.rs` paints with.
    let native = |key: &str, default| r.p.foliage[key].as_f64().unwrap_or(default);

    // Every leaf has two triangles for its stalk.
    let blade = match r.p.shape.as_str() {
        // On each side of the central vein, allow one triangle per pair of adjacent
        // edge points, one per point on the vein and one for the tip.
        "oak" => {
            let lobes = 1 + (r.p.leaf_lobes.unwrap_or(4.).ceil() as u32).min(LOBES);
            let rows = BASE_ROWS + LOBE_ROWS * lobes;
            2 * ((rows - 1) + lobes + 1)
        }
        "maple" => PALM_STEPS,
        "compound" => {
            let pairs = r.p.leaf_pairs.unwrap_or(native("pairs", 6.)).max(1.) as u32;
            2 * LEAFLET_STEPS * (2 * pairs + 1)
        }
        _ => {
            let teeth = r.p.leaf_teeth.unwrap_or(native("teeth", 0.)).max(1.);
            let per_tooth = ((f64::from(SMOOTH_ROWS) / teeth).ceil() as u32).max(2);
            let rows = (teeth.ceil() as u32 + 1) * per_tooth;
            2 * (rows + rows / ROWS_PER_RIB + 1)
        }
    };
    2 + blade.max(PETAL_STEPS)
}

/// Allocates space for the sprig models and all their placements on the requested plant.
///
/// # Errors
///
/// Returns an error if either buffer would exceed the device's size limits, or if
/// the whole plant could be too large to export as one 4 GB file.
pub(super) fn buffers(d: &Device, r: &Request, kind: Kind) -> Result<(Sprigs, Scratch), String> {
    // Count the models, the triangles in the largest one, and the most copies that
    // the plant can have of any one model.
    let p = &r.p;
    let cards = r.cards().max(1);
    let forks = p.branches as u64 * p.forks as u64;
    let (kinds, triangles, copies, total) = match kind {
        Kind::Shoots => {
            let (shoots, spray) = if p.bush {
                // A shrub's forks carry leaves too.
                let shoots = u64::from(super::woody::shrub_shoots(p));
                (forks * (1 + shoots), 1.26)
            } else {
                let shoots = p.shoots as u64 + u64::from(r.extra);
                (forks * shoots, super::woody::spray(p))
            };
            let organs = if p.bush {
                forks * super::woody::flowers_per_fork(p)
            } else {
                shoots * u64::from(super::woody::tree_flowers(p))
            };

            // Allow for the fuller sprig, which has 12.5% more leaves before rounding.
            let leaves = (1.125 * r.density() * spray).ceil() as u32 + 1;
            let sprig = u64::from(TWIG + leaves * leaf_triangles(r)).max(ORGAN.into());
            let kinds = SHOOT_KINDS + if organs > 0 { ORGAN_KINDS } else { 0 };
            let total = shoots * sprig + organs * u64::from(ORGAN);
            (kinds, sprig, shoots.max(organs), total)
        }
        Kind::Cards => {
            let [least, most] = BRANCH_TRIANGLES;
            let branch = if p.conifer() {
                (CONIFER_TRIANGLES / cards).clamp(least, most)
            } else {
                (SPRAY_STEMS + SPRAY_LEAVES * leaf_triangles(r)).into()
            };
            (BRANCH_KINDS, branch, cards, cards * branch)
        }
    };

    let triangle = 3 * size_of::<Vertex>() as u64;
    let vertices = u64::from(kinds) * triangles * triangle;
    let placements = u64::from(kinds) * copies.max(1) * size_of::<Placement>() as u64;
    let limits = d.limits();
    let limit = limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size);
    if vertices.max(placements) > limit || total * triangle > u64::from(u32::MAX) {
        return Err("The sprigs need too much memory. Reduce the branches or density.".into());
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
    let sprigs = Sprigs {
        vertices: buffer("Sprigs", vertices, U::VERTEX | U::COPY_SRC),
        placements: buffer("Sprig placements", placements, U::VERTEX | U::COPY_SRC),
        draws: buffer(
            "Sprig draws",
            u64::from(kinds) * Sprigs::DRAW_BYTES,
            U::INDIRECT | U::COPY_SRC,
        ),
    };
    let listed = kind == Kind::Cards || kinds > SHOOT_KINDS;
    let list = cards * size_of::<Vertex>() as u64;
    let scratch = Scratch {
        kind,
        cards: listed.then(|| buffer("Sprig cards", list, U::empty())),
        strokes: (kind == Kind::Cards && p.conifer()).then(|| {
            // Each stroke has two vec4s, each count one and each fit half of one.
            [STROKES * 32, 4 * 16, 4 * 8].map(|size| buffer("Conifer strokes", size, U::empty()))
        }),
    };
    Ok((sprigs, scratch))
}

impl Scratch {
    /// The passes that build the models, to run before anything is placed.
    pub fn models(&self) -> &'static [Pass] {
        match self.kind {
            Kind::Shoots => &[Pass::Model, Pass::Arrange],
            Kind::Cards if self.strokes.is_some() => &[Pass::Strokes, Pass::Needles],
            Kind::Cards => &[Pass::Model],
        }
    }
}

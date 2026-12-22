//! A second source of candidates for the field renderer. Ecotope already
//! chose positions, species and variants, so only view-dependent work remains.
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::OnceLock;

use procgena_core_bevy::instanced::PlacedBuffer;

use super::{
    Arc, CHUNK_SIZE, ChunkGpu, Component, Entity, FieldTables, IVec2, Plan, ResMut, UVec2, UVec4,
    Vec2, Vec3, Vec4, chunk_of, turn, warn,
};

/// A crown relative to the centre of a [`crate::PlantCover`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedCrown {
    /// Position in metres, including ground height.
    pub root: Vec3,
    /// Stem zero's seed, shared with specimen generation.
    pub seed: u32,
    /// Direction in turns from +Z towards +X.
    pub facing: f32,
    /// Fraction of the field plant's height and width, in 0..=1.
    pub scale: f32,
}

/// Supply explicit roots alongside a single-species [`crate::PlantCover`].
/// Replaces procedural placement, tuft pull and ground sampling. The GPU
/// still applies masks, wind, interaction, shading, culling and detail.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlacedCrowns(pub Arc<[PlacedCrown]>);

pub(super) fn append(
    plan: &Plan,
    crowns: &PlacedCrowns,
    chunks: &mut Vec<ChunkGpu>,
    words: &mut Vec<u32>,
) {
    let field = &plan.input.placement;
    let origin = Vec2::new(field.corner.x, field.corner.z) + turn(field.axis, field.size * 0.5);
    let scale = field.size / plan.input.field.size;
    let mut by_chunk = BTreeMap::<_, Vec<_>>::new();
    for mut crown in crowns.0.iter().copied() {
        let at = origin + turn(field.axis, Vec2::new(crown.root.x, crown.root.z) * scale);
        crown.root = Vec3::new(at.x, field.corner.y + crown.root.y, at.y);
        crown.facing = (crown.facing - field.axis.to_angle() / TAU).rem_euclid(1.);
        let chunk = chunk_of(at);
        by_chunk.entry((chunk.y, chunk.x)).or_default().push(crown);
    }
    // Row order for highest_ground_at. ids.w is one-based so zero still
    // denotes a blue-noise chunk. The word just before the roots is the count.
    for ((z, x), group) in by_chunk {
        words.push(group.len() as u32);
        let first = words.len() as u32;
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for c in group {
            low = low.min(c.root.y);
            high = high.max(c.root.y);
            words.extend(c.root.to_array().map(f32::to_bits));
            words.extend([c.seed, c.facing.to_bits(), c.scale.to_bits()]);
        }
        chunks.push(ChunkGpu {
            bounds: Vec4::new(x as f32 * CHUNK_SIZE, z as f32 * CHUNK_SIZE, low, high),
            ids: UVec4::new(plan.first as u32, x as u32, z as u32, first),
        });
    }
}

/// One placed copy of a pooled plant specimen. Its two basis vectors
/// include the copy's rotation, size and the placement-level ground slope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedClump {
    /// Copy origin in layer space.
    pub root: Vec3,
    /// Transformed local X direction, including ground slope.
    pub x_axis: Vec3,
    /// Transformed local Z direction, including ground slope.
    pub z_axis: Vec3,
    /// The pool variant seed.
    pub seed: u32,
    /// Uniform scale for blade lengths.
    pub scale: f32,
}

/// Where the copies of a [`PlacedClumps`] are listed. Cloning is cheap.
#[derive(Debug, Clone, PartialEq)]
pub enum ClumpCopies {
    /// Copies on the CPU, which are uploaded.
    Listed(Arc<[PlacedClump]>),
    /// Copies that are in a GPU buffer already.
    Placed(PlacedClumpBuffer),
}

/// Copies in a GPU buffer, as `procgena_biome` leaves those it places on the
/// GPU, relative to the centre of the [`crate::PlantCover`]. They draw like
/// listed copies, but appear a frame or more later.
///
/// The height of the ground under them is only known on the CPU a few frames
/// after they appear. Until then, anything that depends on the ground's height,
/// such as [`crate::PlantInteractor::max_height`], works as it does outside
/// every cover.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedClumpBuffer {
    /// The copies. They must be on the renderer's GPU device, or they aren't
    /// drawn and a warning is logged.
    pub source: PlacedBuffer,
    /// Which copies to draw, and from which seeds.
    pub groups: Arc<[ClumpGroup]>,
    /// The scale of a copy that is drawn at the field plant's full height and
    /// width. No copy may be larger.
    pub largest: f32,
    /// How far beyond the cover's edges a copy can stand, in metres. For
    /// copies an Ecotope placed over the cover's area, the width of the
    /// layer's cells.
    pub overhang: f32,
}

/// Copies next to each other in a [`PlacedClumpBuffer`] that share a specimen.
#[derive(Debug, Clone, PartialEq)]
pub struct ClumpGroup {
    /// The copies' indices in the buffer.
    pub copies: Range<u32>,
    /// The pool variant seed.
    pub seed: u32,
}

/// An Ecotope has already placed these copies. The GPU expands each
/// specimen's crowns once, using the same local layout as Studio.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlacedClumps {
    /// Placement records for all copies of the layer.
    pub copies: ClumpCopies,
    /// Crowns in each specimen.
    pub crowns: u32,
    /// Specimen radius in metres.
    pub radius: f32,
    /// Amount of grouping into tufts.
    pub tufts: f32,
    /// Local tuft size control.
    pub tuft_size: f32,
}

/// Words before the first copy of a chunk of clumps: the count of crowns with
/// its high bit set, then the fields `clump_header` lists. `fill.wesl` writes
/// the same ones.
const HEADER_WORDS: u32 = 9;
/// Words that `generate.wesl` reads for each copy.
const COPY_WORDS: u32 = 12;
/// The most chunks the tables can hold: a dispatch has at most 65,535
/// workgroups, and each handles 64 chunks.
const MOST_CHUNKS: usize = 65_535 * 64;

/// The first World chunk of the rectangle from `low` to `high`, and how many
/// it has along X and Z, or `None` if there are more than `most`.
pub(super) fn chunks_between(low: Vec2, high: Vec2, most: usize) -> Option<(IVec2, UVec2)> {
    let first = chunk_of(low);
    let count = chunk_of(high).as_i64vec2() - first.as_i64vec2() + 1;
    let total = count.x.checked_mul(count.y)?;
    (total <= most as i64).then(|| (first, count.as_uvec2()))
}

/// What follows the count in the header of a chunk: the specimen's settings,
/// how far copies reach beyond the chunk, the lowest and highest ground, and
/// how many words after the count the copies start, less one.
fn clump_header(clumps: &PlacedClumps, margin: f32, low: f32, high: f32, first: u32) -> [u32; 8] {
    [
        (clumps.crowns as f32).to_bits(),
        clumps.radius.to_bits(),
        clumps.tufts.to_bits(),
        clumps.tuft_size.to_bits(),
        margin.to_bits(),
        low.to_bits(),
        high.to_bits(),
        first,
    ]
}

/// How a field's copies are turned into the World.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ClumpFrame {
    /// The field's centre, at its base height.
    pub origin: Vec3,
    /// The field's X axis in world XZ.
    pub axis: Vec2,
    /// World metres per metre of the field.
    pub scale: Vec2,
}

impl ClumpFrame {
    fn of(plan: &Plan) -> Self {
        let field = &plan.input.placement;
        let centre = Vec2::new(field.corner.x, field.corner.z) + turn(field.axis, field.size * 0.5);
        Self {
            origin: Vec3::new(centre.x, field.corner.y, centre.y),
            axis: field.axis,
            scale: field.size / plan.input.field.size,
        }
    }
}

/// Copies in a GPU buffer for the render world to sort into a field's chunks,
/// and the ground it finds under them.
#[derive(Debug)]
pub(crate) struct Fill {
    entity: Entity,
    pub clumps: PlacedClumps,
    pub frame: ClumpFrame,
    /// The first World chunk of the grid the copies are sorted into, and how
    /// many chunks it has along X and Z.
    pub grid: (IVec2, UVec2),
    /// The lowest and highest ground of each chunk of the grid, in row order,
    /// once the GPU has found them; `None` for a chunk without copies.
    pub ground: OnceLock<Vec<Option<[f32; 2]>>>,
}

impl Fill {
    /// The copies' buffer.
    pub(crate) fn copies(&self) -> &PlacedClumpBuffer {
        match &self.clumps.copies {
            ClumpCopies::Placed(copies) => copies,
            ClumpCopies::Listed(_) => unreachable!("only made for copies in a buffer"),
        }
    }

    /// How many chunks the grid has.
    pub(crate) fn chunks(&self) -> u32 {
        self.grid.1.element_product()
    }
}

/// Where a [`Fill`] writes in the tables.
#[derive(Debug, Clone)]
pub(crate) struct PlacedFill {
    pub fill: Arc<Fill>,
    /// The field's first chunk.
    first_chunk: usize,
    /// The first chunk's header, in words of `FieldTables::roots`.
    pub headers: u32,
    /// The first copy, in words after the roots.
    pub copies: u32,
    /// Whether the chunks have the ground the GPU found.
    noted: bool,
}

/// The chunk table while it is built.
#[derive(Default)]
pub(super) struct ChunkTables {
    pub chunks: Vec<ChunkGpu>,
    pub words: Vec<u32>,
    pub fills: Vec<PlacedFill>,
    /// Words the GPU writes copies to.
    pub placed_words: u32,
}

/// Adds the chunks of copies that are in a GPU buffer. Their headers count no
/// copies until the GPU has sorted them.
fn append_placed(
    plan: &Plan,
    clumps: &PlacedClumps,
    copies: &PlacedClumpBuffer,
    old: &[PlacedFill],
    tables: &mut ChunkTables,
) {
    // Leave out what can't be read or doesn't fit.
    let end = copies.groups.iter().map(|g| u64::from(g.copies.end)).max();
    let count: u64 = copies.groups.iter().map(|g| g.copies.len() as u64).sum();
    let words = count * u64::from(COPY_WORDS) + u64::from(tables.placed_words);
    let readable = end.unwrap_or(0) * PlacedBuffer::COPY_SIZE <= copies.source.buffer.size();
    if !readable || u32::try_from(words).is_err() {
        warn!(
            "procgena_plant: the {count} placed copies of {} aren't drawn: {}",
            plan.input.entity,
            if readable {
                "there are too many"
            } else {
                "their groups reach past the end of their buffer"
            }
        );
        return;
    }
    if count == 0 {
        return;
    }

    // The World chunks any copy can stand in.
    let field = &plan.input.placement;
    let frame = ClumpFrame::of(plan);
    let half = (plan.input.field.size * 0.5 + copies.overhang.max(0.0)) * frame.scale;
    let corners = [
        half,
        -half,
        Vec2::new(half.x, -half.y),
        Vec2::new(-half.x, half.y),
    ]
    .map(|corner| Vec2::new(frame.origin.x, frame.origin.z) + turn(frame.axis, corner));
    let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
    let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
    let room = MOST_CHUNKS.saturating_sub(tables.chunks.len());
    let Some(grid) = chunks_between(low, high, room) else {
        warn!(
            "procgena_plant: the {count} placed copies of {} aren't drawn: the area they can \
             stand in, {} m, is too large",
            plan.input.entity,
            high - low
        );
        return;
    };
    let first = grid.0;

    // Keep the ground already found for the same copies in the same place.
    let kept = old.iter().map(|old| &old.fill).find(|fill| {
        fill.entity == plan.input.entity
            && fill.clumps == *clumps
            && fill.frame == frame
            && fill.grid == grid
    });
    let fill = kept.cloned().unwrap_or_else(|| {
        Arc::new(Fill {
            entity: plan.input.entity,
            clumps: clumps.clone(),
            frame,
            grid,
            ground: OnceLock::new(),
        })
    });

    // Every chunk, with a header that the GPU completes.
    let ground = fill.ground.get();
    tables.fills.push(PlacedFill {
        fill: fill.clone(),
        first_chunk: tables.chunks.len(),
        headers: tables.words.len() as u32,
        copies: tables.placed_words,
        noted: ground.is_some(),
    });
    tables.placed_words = words as u32;
    for index in 0..fill.chunks() {
        let chunk = first + UVec2::new(index % grid.1.x, index / grid.1.x).as_ivec2();
        tables.words.push(0);
        let header = tables.words.len() as u32;
        tables
            .words
            .extend(clump_header(clumps, 0., field.corner.y, field.corner.y, 0));
        let [low, high] = ground
            .and_then(|ground| ground[index as usize])
            .unwrap_or(ChunkGpu::NO_GROUND);
        let at = chunk.as_vec2() * CHUNK_SIZE;
        tables.chunks.push(ChunkGpu {
            bounds: Vec4::new(at.x, at.y, low, high),
            ids: UVec4::new(plan.first as u32, chunk.x as u32, chunk.y as u32, header),
        });
    }
}

/// Gives the chunks of placed copies the ground the GPU has found since the
/// last frame.
pub(super) fn note_ground(mut tables: ResMut<FieldTables>) {
    let found = |placed: &PlacedFill| !placed.noted && placed.fill.ground.get().is_some();
    if !tables.fills.iter().any(found) {
        return;
    }
    let tables = &mut *tables;
    let chunks = Arc::make_mut(&mut tables.chunks);
    for placed in Arc::make_mut(&mut tables.fills) {
        let Some(ground) = placed.fill.ground.get().filter(|_| !placed.noted) else {
            continue;
        };
        for (chunk, ground) in chunks[placed.first_chunk..].iter_mut().zip(ground) {
            let [low, high] = ground.unwrap_or(ChunkGpu::NO_GROUND);
            (chunk.bounds.z, chunk.bounds.w) = (low, high);
        }
        placed.noted = true;
    }
    // Everything the GPU needs is there already, so the chunks stay as they
    // are there.
    tables.version += 1;
}

/// Adds the chunks of `clumps`. `old` are the fills of the tables before.
pub(super) fn append_clumps(
    plan: &Plan,
    clumps: &PlacedClumps,
    old: &[PlacedFill],
    tables: &mut ChunkTables,
) {
    let copies = match &clumps.copies {
        ClumpCopies::Listed(copies) => copies,
        ClumpCopies::Placed(copies) => return append_placed(plan, clumps, copies, old, tables),
    };
    let ChunkTables { chunks, words, .. } = tables;
    let frame = ClumpFrame::of(plan);
    let vector = |v: Vec3| {
        let xz = turn(frame.axis, Vec2::new(v.x, v.z) * frame.scale);
        Vec3::new(xz.x, v.y, xz.y)
    };
    let mut by_chunk = BTreeMap::<_, Vec<_>>::new();
    for &copy in copies.iter() {
        let at = vector(copy.root) + frame.origin;
        let chunk = chunk_of(Vec2::new(at.x, at.z));
        by_chunk
            .entry((chunk.y, chunk.x))
            .or_default()
            .push((copy, at));
    }
    // The high bit distinguishes compact clump records from imported roots.
    // The shader receives twelve words per copy and expands only visible
    // candidates. Grow culling bounds by the largest possible local offset.
    for ((z, x), group) in by_chunk {
        words.push(0x8000_0000 | (group.len() as u32 * clumps.crowns));
        let first = words.len();
        words.extend([0; HEADER_WORDS as usize - 1]);
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        let mut margin = 0f32;
        for (c, at) in group {
            let (a, b) = (vector(c.x_axis), vector(c.z_axis));
            let reach = (a.abs() + b.abs()) * (clumps.radius * 1.4);
            low = low.min(at.y - reach.y);
            high = high.max(at.y + reach.y);
            margin = margin.max(reach.x.max(reach.z));
            let yaw = c.z_axis.x.atan2(c.z_axis.z) - frame.axis.to_angle();
            words.extend(at.to_array().map(f32::to_bits));
            words.extend([c.seed, (yaw / TAU).to_bits(), c.scale.to_bits()]);
            words.extend(a.to_array().map(f32::to_bits));
            words.extend(b.to_array().map(f32::to_bits));
        }
        let header = clump_header(clumps, margin, low, high, HEADER_WORDS - 1);
        words[first..first + header.len()].copy_from_slice(&header);
        chunks.push(ChunkGpu {
            bounds: Vec4::new(x as f32 * CHUNK_SIZE, z as f32 * CHUNK_SIZE, low, high),
            ids: UVec4::new(plan.first as u32, x as u32, z as u32, first as u32),
        });
    }
}

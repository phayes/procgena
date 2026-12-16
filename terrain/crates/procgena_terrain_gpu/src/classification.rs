//! Geometry profile for the GPU preview. Each result is a snapshot of a
//! committed chunk and its dependencies, including absent neighbours.
use crate::{
    Chunk, Generator,
    gpu::{Dispatch, storage, upload},
    mesh::{F, V},
};
use bytemuck::{Pod, Zeroable};
use procgena_terrain::{
    CLIFF_SLOPE, ChunkKey, MAX_CHUNK_LEVEL, SHAPE_AXIS_RATIO, SHAPE_CURVATURE, SHAPE_STEP,
    STEEP_SLOPE,
};
use wgpu::{Buffer, BufferUsages as U, CommandEncoder};

pub const CLASSIFICATION_PROFILE: u32 = 1;
const CELLS: u64 = 256;
pub(crate) const HEIGHT_BYTES: u64 = (3 + CELLS) * 4;
const GRID_BYTES: u64 = size_of::<ContextGrid>() as u64;
const MEASURE_BYTES: u64 = CELLS * size_of::<TagMeasures>() as u64;

/// Face, vertex or point result. Each half can independently lack support.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct TerrainTags(pub u32);
impl TerrainTags {
    pub const VALLEY: u32 = 1;
    pub const BASIN: u32 = 2;
    pub const RIDGE: u32 = 4;
    pub const PEAK: u32 = 8;
    pub const CLIFF: u32 = 16;
    pub const STEEP_CLIFF: u32 = 32;
    pub const SHEER_CLIFF: u32 = 64;
    pub const BLUFF: u32 = 128;
    pub const GULLY: u32 = 256;
    pub const LEDGE: u32 = 512;
    pub const HILLSIDE: u32 = 1024;
    pub const PENDING: u32 = 32768;
    pub fn local(self) -> u32 {
        self.0 & 0xffff
    }
    pub fn inherited(self) -> u32 {
        self.0 >> 16
    }
    pub fn combined(self) -> u32 {
        self.local() | self.inherited()
    }
    /// A zero 'any' mask is unrestricted. Unknown support cannot satisfy
    /// an exclusion by accident.
    pub fn matches(self, all: u32, any: u32, none: u32) -> Option<bool> {
        let bits = self.combined();
        (bits & Self::PENDING == 0)
            .then_some(bits & all == all && (any == 0 || bits & any != 0) && bits & none == 0)
    }
}

/// One source level. X varies fastest. Revisions cover the 3 × 3 chunk
/// neighbourhood with the owner at 4. Zero denotes missing support.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct ContextGrid {
    pub revisions: [u32; 9],
    pub faces: u32,
    pub vertices: u32,
    /// Conservative OR per 8 × 8 tile, including potential cliff subtypes.
    pub summaries: [u32; 4],
    pub cells: [u32; 256],
}

/// Local squared rise/run, largest and smallest convex-positive outer
/// bends (1/m), outer relief (m) and inclination bits awaiting context.
/// Ignore these values where the local cell is pending.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct TagMeasures {
    pub slope2: f32,
    pub convex: f32,
    pub concave: f32,
    pub relief: f32,
    pub candidates: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Rules {
    key: [u32; 2],
    level: u32,
    step: f32,
    turn: f32,
    ratio: f32,
    slope2: f32,
    cliff2: f32,
    sheer2: f32,
    ledge2: f32,
    incision: f32,
    sharpness: f32,
}
impl Rules {
    fn for_key(key: ChunkKey) -> Self {
        let grade2 = |sin: f32| sin * sin / (1. - sin * sin);
        Self {
            // Only low quadrant bits enter dyadic ancestor addressing.
            key: [key.x as u32, key.z as u32],
            level: key.level.into(),
            step: key.step() as f32,
            turn: SHAPE_CURVATURE * SHAPE_STEP as f32,
            ratio: SHAPE_AXIS_RATIO,
            slope2: grade2(STEEP_SLOPE),
            cliff2: grade2(CLIFF_SLOPE),
            sheer2: 75f32.to_radians().tan().powi(2),
            ledge2: 15f32.to_radians().tan().powi(2),
            incision: 0.125,
            sharpness: 1.4,
        }
    }
}

/// Immutable companion to a committed mesh. Rebuild after replacing any
/// source mesh, changing a margin or changing the root. Copies of ancestor
/// grids survive eviction and always retain their original resolution.
pub struct Classification {
    key: ChunkKey,
    // Revision numbers restart on a replacement Chunk. Keep the small
    // publication buffer handle for identity without retaining the TIN.
    owner: Buffer,
    rules: Buffer,
    contexts: Buffer,
    measures: Buffer,
    faces: Buffer,
}
impl Classification {
    /// Reserve for heights and the longest possible chain, including self.
    pub const MAX_BYTES: u64 = HEIGHT_BYTES
        + GRID_BYTES * (MAX_CHUNK_LEVEL as u64 + 1)
        + MEASURE_BYTES
        + F * 4
        + size_of::<Rules>() as u64;
    pub fn key(&self) -> ChunkKey {
        self.key
    }
    /// Array of [ContextGrid], nearest first starting with this chunk.
    pub fn contexts(&self) -> &Buffer {
        &self.contexts
    }
    /// Array of 256 [TagMeasures] in local cell order.
    pub fn measures(&self) -> &Buffer {
        &self.measures
    }
    /// Array of [TerrainTags] in committed index-triple order, live prefix only.
    pub fn faces(&self) -> &Buffer {
        &self.faces
    }
}

/// The audited heights of a neighbour retained without its mesh.
/// Consuming the chunk prevents a later rebuild from changing the margin.
pub struct HeightMargin {
    key: ChunkKey,
    land: Buffer,
}
impl HeightMargin {
    pub const BYTES: u64 = HEIGHT_BYTES;
}
impl Chunk {
    pub fn into_margin(self) -> HeightMargin {
        HeightMargin {
            key: self.key(),
            land: self.land,
        }
    }
}

/// One destination in a batch. A neighbour is either resident or a
/// height-only margin. All parent classifications must already be recorded.
pub struct ClassificationInput<'a> {
    pub chunk: &'a Chunk,
    pub neighbours: Vec<&'a Chunk>,
    pub margins: Vec<&'a HeightMargin>,
    pub parent: Option<&'a Classification>,
}

struct Prepared {
    result: Classification,
    cells: Dispatch,
    faces: Dispatch,
}
impl Prepared {
    fn run(self, pass: &mut wgpu::ComputePass<'_>) -> Classification {
        self.cells.run(pass, 4);
        self.faces.run(pass, (F as u32).div_ceil(64));
        self.result
    }
}

impl Generator {
    /// Record after publication, even in the same command encoder. Supply
    /// available same-level neighbours including diagonals. None declares
    /// this chunk the root of the requested classification.
    pub fn classify(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        neighbours: &[&Chunk],
        parent: Option<&Classification>,
    ) -> Result<Classification, String> {
        let job = self.prepare_classification(encoder, chunk, neighbours, parent, false, &[])?;
        Ok(job.run(&mut encoder.begin_compute_pass(&Default::default())))
    }

    /// Reference route for comparing capture with sparse projection from
    /// committed integer-probe triangles.
    pub fn classify_projected(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        neighbours: &[&Chunk],
        parent: Option<&Classification>,
    ) -> Result<Classification, String> {
        let job = self.prepare_classification(encoder, chunk, neighbours, parent, true, &[])?;
        Ok(job.run(&mut encoder.begin_compute_pass(&Default::default())))
    }

    /// Record all copies before one compute pass. Submit one batch per
    /// level, coarsest first. Results follow the input order.
    pub fn classify_batch(
        &self,
        encoder: &mut CommandEncoder,
        inputs: &[ClassificationInput<'_>],
    ) -> Result<Vec<Classification>, String> {
        let mut jobs = Vec::with_capacity(inputs.len());
        for input in inputs {
            jobs.push(self.prepare_classification(
                encoder,
                input.chunk,
                &input.neighbours,
                input.parent,
                false,
                &input.margins,
            )?);
        }
        let mut pass = encoder.begin_compute_pass(&Default::default());
        Ok(jobs.into_iter().map(|job| job.run(&mut pass)).collect())
    }

    fn prepare_classification(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        neighbours: &[&Chunk],
        parent: Option<&Classification>,
        project: bool,
        margins: &[&HeightMargin],
    ) -> Result<Prepared, String> {
        let key = chunk.key();
        if key.level > MAX_CHUNK_LEVEL || parent.is_some_and(|p| Some(p.key) != key.parent()) {
            return Err("invalid classification level or parent".into());
        }
        let mut slots = [None; 9];
        slots[4] = Some((&chunk.land, Some(chunk)));
        let sources = neighbours
            .iter()
            .map(|&c| (c.key(), &c.land, Some(c)))
            .chain(margins.iter().map(|m| (m.key, &m.land, None)));
        for (k, land, mesh) in sources {
            if k.level != key.level || k.x.abs_diff(key.x) > 1 || k.z.abs_diff(key.z) > 1 {
                return Err("classification requires adjacent same-level chunks".into());
            }
            let slot = ((k.z - key.z + 1) * 3 + (k.x - key.x + 1)) as usize;
            if slots[slot].replace((land, mesh)).is_some() {
                return Err("duplicate classification source".into());
            }
        }
        let d = &self.device;
        let grids = storage(d, "classification margin", 9 * HEIGHT_BYTES, U::COPY_DST);
        for (slot, s) in slots.into_iter().enumerate() {
            let Some((land, mesh)) = s else { continue };
            let projected;
            let heights = if project {
                let source = mesh.expect("projection requires resident geometry");
                projected = storage(d, "projected heights", HEIGHT_BYTES, U::COPY_SRC);
                self.k
                    .project_landform
                    .bind(
                        d,
                        &[
                            (0, source.vertices()),
                            (1, source.indices()),
                            (2, source.info()),
                            (3, &projected),
                        ],
                    )
                    .run(
                        &mut encoder.begin_compute_pass(&Default::default()),
                        (F as u32).div_ceil(64),
                    );
                &projected
            } else {
                land
            };
            encoder.copy_buffer_to_buffer(
                heights,
                0,
                &grids,
                slot as u64 * HEIGHT_BYTES,
                HEIGHT_BYTES,
            );
        }
        let rules = upload(d, "classification profile", &[Rules::for_key(key)]);
        let contexts = storage(
            d,
            "source contexts",
            GRID_BYTES + parent.map_or(0, |p| p.contexts.size()),
            U::COPY_SRC | U::COPY_DST,
        );
        if let Some(p) = parent {
            encoder.copy_buffer_to_buffer(&p.contexts, 0, &contexts, GRID_BYTES, p.contexts.size());
        }
        let measures = storage(d, "terrain measures", MEASURE_BYTES, U::COPY_SRC);
        let faces = storage(d, "face tags", F * 4, U::COPY_SRC);
        let cells = self.k.classify_cells.bind(
            d,
            &[(4, &grids), (5, &rules), (6, &contexts), (7, &measures)],
        );
        let assign = self.k.tag_faces.bind(
            d,
            &[
                (0, chunk.vertices()),
                (1, chunk.indices()),
                (5, &rules),
                (6, &contexts),
                (7, &measures),
                (8, &faces),
            ],
        );
        Ok(Prepared {
            cells,
            faces: assign,
            result: Classification {
                key,
                owner: chunk.info().clone(),
                rules,
                contexts,
                measures,
                faces,
            },
        })
    }

    /// Query an array of chunk-local `[x, z]` pairs in metres (f32). The
    /// high edges belong to the next chunk. Outside points return pending.
    pub fn tag_points(
        &self,
        encoder: &mut CommandEncoder,
        tags: &Classification,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        let limits = self.device.limits();
        let count = points.size() / 8;
        if count == 0
            || !points.size().is_multiple_of(8)
            || !points.usage().contains(U::STORAGE)
            || count.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
            || points.size() > limits.max_storage_buffer_binding_size
        {
            return Err("invalid classification point buffer".into());
        }
        let out = storage(&self.device, "point tags", count * 4, U::COPY_SRC);
        self.k
            .tag_points
            .bind(
                &self.device,
                &[
                    (5, &tags.rules),
                    (6, &tags.contexts),
                    (7, &tags.measures),
                    (8, &out),
                    (9, points),
                ],
            )
            .run(
                &mut encoder.begin_compute_pass(&Default::default()),
                count.div_ceil(64) as u32,
            );
        Ok(out)
    }

    /// Closed mesh vertices use one-sided interior tags on the high edge.
    /// A stale mesh revision returns pending throughout its live prefix.
    pub fn tag_vertices(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        tags: &Classification,
    ) -> Result<Buffer, String> {
        if tags.key != chunk.key() || &tags.owner != chunk.info() {
            return Err("vertex tag chunk mismatch".into());
        }
        let out = storage(&self.device, "vertex tags", V * 4, U::COPY_SRC);
        self.k
            .tag_vertices
            .bind(
                &self.device,
                &[
                    (0, chunk.vertices()),
                    (2, chunk.info()),
                    (5, &tags.rules),
                    (6, &tags.contexts),
                    (7, &tags.measures),
                    (8, &out),
                ],
            )
            .run(
                &mut encoder.begin_compute_pass(&Default::default()),
                (V as u32).div_ceil(64),
            );
        Ok(out)
    }
}

#[cfg(test)]
mod tests;

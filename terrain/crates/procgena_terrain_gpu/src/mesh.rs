use crate::{
    Field, Generator,
    gpu::{Dispatch, storage, upload},
};
use bytemuck::{Pod, Zeroable};
use procgena_terrain::{ChunkKey, tin::TinTolerance};
use std::sync::{Arc, OnceLock};
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePass, Device};

/// GPU profile 1 constructs each level independently with the dense
/// GENERAL probes. Persistent hierarchy qualification is tracked in CT9.
pub const PROFILE: u32 = 1;
pub(crate) const V: u64 = TinTolerance::GENERAL.vertex_budget as u64;
pub(crate) const F: u64 = 2 * V;
// The transposed candidate bitset needs whole groups of 64 words per slot.
const _: () = assert!(F.is_multiple_of(64 * 32));
const E: u64 = 3 * V;
// Four legalization passes per possible vertex, in batches of sixteen.
// An unusually expensive mesh still fails closed at this hard ceiling.
const BATCHES: u32 = V as u32 * 4 / 16;

/// The first 12 bytes are a chunk-local XYZ position in metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub sample_id: u32,
    pub normal: [f32; 3],
    pub elevation: f32,
}

/// A status of 2 means accepted. 0 and 1 indicate an exhausted dispatch
/// budget, 3 capacity, 4–6 invalid build or edits, 7 an unexpected boundary
/// split, 8 a failed geometric audit, 9 invalid topology and 10 a stale request.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Report {
    pub status: u32,
    pub passes: u32,
    pub vertices: u32,
    pub faces: u32,
    pub min_height: f32,
    pub max_height: f32,
    pub max_error: f32,
    pub revision: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Info {
    pub draw: [u32; 5],
    pub committed: Report,
    pub attempt: Report,
}

/// Result of a local XZ query. Revision zero means no committed triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Hit {
    pub normal: [f32; 3],
    pub height: f32,
    pub face: u32,
    pub revision: u32,
    padding: [u32; 2],
}

/// A chunk's resident allocations. The live prefixes and indirect draw
/// arguments are published by the GPU only on successful completion.
pub struct Chunk {
    key: ChunkKey,
    vertices: Buffer,
    indices: Buffer,
    info: Buffer,
    pub(crate) land: Buffer,
}
impl Chunk {
    pub fn new(device: &Device, key: ChunkKey) -> Self {
        Self {
            key,
            vertices: storage(
                device,
                "terrain vertices",
                V * size_of::<Vertex>() as u64,
                U::VERTEX | U::COPY_SRC,
            ),
            indices: storage(device, "terrain indices", F * 12, U::INDEX | U::COPY_SRC),
            land: storage(
                device,
                "committed terrain heights",
                crate::classification::HEIGHT_BYTES,
                U::COPY_SRC,
            ),
            info: storage(
                device,
                "terrain draw and validation",
                size_of::<Info>() as u64,
                U::INDIRECT | U::COPY_SRC,
            ),
        }
    }
    pub fn key(&self) -> ChunkKey {
        self.key
    }
    pub fn vertices(&self) -> &Buffer {
        &self.vertices
    }
    pub fn indices(&self) -> &Buffer {
        &self.indices
    }
    pub fn info(&self) -> &Buffer {
        &self.info
    }

    /// The caller binds its pipeline and per-chunk origin first.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed_indirect(&self.info, 0);
    }
}

pub(crate) struct Scratch {
    mesh: Buffer,
    claims: Buffer,
    edits: Buffer,
    counts: Buffer,
    triangles: Buffer,
    vertices: Buffer,
    samples: Buffer,
    dirty: Buffer,
    cache: Buffer,
    state: Buffer,
    report: Buffer,
    check: Buffer,
}

impl Scratch {
    pub(crate) fn new(device: &Device, slots: u64) -> Self {
        let words = |name, n| storage(device, name, n * 4 * slots, U::empty());
        Self {
            mesh: storage(
                device,
                "Pecania topology",
                4 * (8 + slots * (16 + V + 4 * E + 3 * F)),
                U::empty(),
            ),
            claims: words("Pecania claims", V + V.div_ceil(32)),
            edits: words("Pecania edits", 16 + 6 * E),
            counts: words("seed counts", 2),
            // Pecania indexes the input triangles at the descriptor's face base.
            triangles: words("seed triangles", F * 3),
            vertices: words("construction vertices", 8 * V),
            samples: words("probes", 8 * 4225),
            dirty: words("dirty faces and candidates", 1 + 2 * F.div_ceil(32) + F),
            cache: words("face errors", 4 * F),
            state: storage(device, "refinement", 16 * slots, U::COPY_SRC),
            report: words("build report", 6),
            check: words("validation report", 22),
        }
    }
}

// Bind once so the whole build, including an eventual publication,
// always refers to the same field, scratch buffers and target revision.
struct Commands {
    advance: Dispatch,
    validate: Dispatch,
    outputs: Vec<(Dispatch, Dispatch, Dispatch)>,
}

impl Commands {
    fn run(&self, pass: &mut ComputePass<'_>, batches: u32) {
        for _ in 0..batches {
            self.advance.run(pass, self.outputs.len() as u32);
        }
    }

    fn finish(&self, pass: &mut ComputePass<'_>, mask: u32) {
        let all = mask.count_ones() as usize == self.outputs.len();
        if all {
            self.validate.run(pass, self.outputs.len() as u32);
        }
        for (i, (validate, audit, publish)) in self.outputs.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            if !all {
                validate.run(pass, 1);
            }
            audit.run(pass, 1);
            publish.run(pass, 1);
        }
    }
}

/// A single independent, cancellable [Generator::begin_build] attempt.
pub struct Refinement {
    commands: Commands,
    status: Buffer,
    staging: Buffer,
    remaining: u32,
    settled: u32,
    early: bool,
    recorded: u32,
    pending: Option<Arc<OnceLock<Result<(), wgpu::BufferAsyncError>>>>,
}

/// Whether a step recorded work into the caller's command encoder.
#[derive(PartialEq, Eq, Debug)]
pub enum BuildProgress {
    /// The previous submission is outstanding. No work recorded.
    Waiting,
    /// Submit this slice and call [Refinement::step] again later.
    Advanced,
    /// The final GPU validation and publication were recorded. Submit
    /// once and inspect [Info] as for [Generator::build].
    Finished,
}

impl Refinement {
    /// Maximum slots per arena. Each binding fits in 16 MiB. The face
    /// error cache uses 16 bytes × 8192 faces × 32 slots.
    pub const MAX_CHUNKS: usize = 32;

    /// Opt in to per-slot publication. Dropping this job cancels only
    /// unfinished slots. Each attempt still needs a successful GPU audit.
    pub fn publish_as_ready(mut self) -> Self {
        self.early = true;
        self
    }

    /// Bit i marks a recorded attempt for input i. Submit before using
    /// the resulting mesh or its heights. Check Info for acceptance.
    pub fn recorded_slots(&self) -> u32 {
        self.recorded
    }

    /// Slots that reported a terminal state on the last completed slice.
    pub fn settled(&self) -> u32 {
        self.settled
    }

    /// Record at most `batches` groups of 16 rounds, with only one slice
    /// outstanding. No settings, heights or topology leave the GPU. The
    /// normal device poll or queue submissions service the status callback.
    pub fn step(
        &mut self,
        encoder: &mut CommandEncoder,
        batches: u32,
    ) -> Result<BuildProgress, String> {
        if batches == 0 || self.remaining == 0 {
            return Err("Expected a positive budget and an unfinished terrain build".into());
        }
        let mut terminal = 0u32;
        if let Some(pending) = &self.pending {
            let Some(result) = pending.get() else {
                return Ok(BuildProgress::Waiting);
            };
            result.as_ref().map_err(|e| e.to_string())?;
            // The first word of tile::State is its status. Only RUN
            // and MEASURE are nonterminal. The shader decides success.
            {
                let bytes = self
                    .staging
                    .get_mapped_range(..)
                    .map_err(|e| e.to_string())?;
                for (i, state) in bytes.as_chunks::<16>().0.iter().enumerate() {
                    if bytemuck::pod_read_unaligned::<u32>(&state[..4]) >= 2 {
                        terminal |= 1 << i;
                    }
                }
                self.settled = terminal.count_ones();
            }
            self.staging.unmap();
            self.pending = None;
            if self.settled as usize == self.commands.outputs.len() {
                self.remaining = 0;
            }
        }
        let count = batches.min(self.remaining);
        self.remaining -= count;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        if self.remaining == 0 {
            terminal = u32::MAX >> (32 - self.commands.outputs.len());
        } else if !self.early {
            terminal = 0;
        }
        let ready = terminal & !self.recorded;
        // Finish previous winners before recording the next slice. They
        // no longer read any mutable refinement state from other slots.
        if self.remaining != 0 && ready != 0 {
            self.commands.finish(&mut pass, ready);
        }
        self.commands.run(&mut pass, count);
        self.recorded |= ready;
        if self.remaining == 0 {
            self.commands.finish(&mut pass, ready);
            return Ok(BuildProgress::Finished);
        }
        drop(pass);
        encoder.copy_buffer_to_buffer(&self.status, 0, &self.staging, 0, self.status.size());
        let pending = Arc::new(OnceLock::new());
        self.pending = Some(pending.clone());
        encoder.map_buffer_on_submit(&self.staging, wgpu::MapMode::Read, .., move |result| {
            let _ = pending.set(result);
        });
        Ok(BuildProgress::Advanced)
    }
}

impl Generator {
    /// Record one construction in the reusable slot. Revisions start at 1
    /// and increase for a given resident chunk. The caller submits the encoder.
    pub fn build(
        &self,
        encoder: &mut CommandEncoder,
        field: &Field,
        chunk: &Chunk,
        revision: u32,
    ) -> Result<(), String> {
        self.build_bounded(encoder, field, chunk, revision, BATCHES)
    }

    /// As [Self::build], with a smaller work budget. If it expires before
    /// convergence, the attempt is rejected and the previous mesh survives.
    pub fn build_bounded(
        &self,
        encoder: &mut CommandEncoder,
        field: &Field,
        chunk: &Chunk,
        revision: u32,
        batches: u32,
    ) -> Result<(), String> {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let commands = self.prepare(
            &mut pass,
            field,
            std::slice::from_ref(chunk),
            revision,
            &self.scratch,
        )?;
        commands.run(&mut pass, batches.min(BATCHES));
        commands.finish(&mut pass, 1);
        Ok(())
    }

    /// Start up to [Refinement::MAX_CHUNKS] simultaneous builds in
    /// independent slots. Use the same new revision for all targets.
    /// Submit this encoder in order before subsequent [Refinement::step] calls.
    /// Dropping the slot cancels the build until its final step is recorded.
    pub fn begin_build(
        &self,
        encoder: &mut CommandEncoder,
        field: &Field,
        chunks: &[Chunk],
        revision: u32,
    ) -> Result<Refinement, String> {
        if !(1..=Refinement::MAX_CHUNKS).contains(&chunks.len()) {
            return Err(format!(
                "Terrain refinement needs 1–{} chunks",
                Refinement::MAX_CHUNKS
            ));
        }
        let scratch = Scratch::new(&self.device, chunks.len() as u64);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let commands = self.prepare(&mut pass, field, chunks, revision, &scratch)?;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain refinement status"),
            size: scratch.state.size(),
            usage: U::COPY_DST | U::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Refinement {
            commands,
            status: scratch.state,
            staging,
            remaining: BATCHES,
            settled: 0,
            early: false,
            recorded: 0,
            pending: None,
        })
    }

    fn prepare(
        &self,
        pass: &mut ComputePass<'_>,
        field: &Field,
        chunks: &[Chunk],
        revision: u32,
        s: &Scratch,
    ) -> Result<Commands, String> {
        let d = &self.device;
        let k = &self.k;
        let slots = chunks.len() as u32;
        let mut tiles = chunks
            .iter()
            .enumerate()
            .map(|(slot, chunk)| field.grid.tile(chunk.key, revision, slot as u32))
            .collect::<Result<Vec<_>, _>>()?;
        for tile in &mut tiles {
            tile[9..12].copy_from_slice(&field.domain);
        }
        let tile = upload(d, "terrain slots", &tiles);
        k.gather
            .bind(
                d,
                &[
                    (0, &field.heights),
                    (3, &tile),
                    (4, &s.samples),
                    (17, field.water.as_ref().unwrap_or(&field.heights)),
                ],
            )
            .run(pass, (4225 * slots).div_ceil(64));
        k.seed_grid
            .bind(
                d,
                &[
                    (2, &field.keep),
                    (3, &tile),
                    (4, &s.samples),
                    (5, &s.vertices),
                    (6, &s.counts),
                    (7, &s.triangles),
                    (8, &s.mesh),
                    (14, &s.state),
                ],
            )
            .run(pass, slots);
        k.build
            .bind(
                d,
                &[
                    (6, &s.counts),
                    (8, &s.mesh),
                    (9, &s.claims),
                    (10, &s.edits),
                    (11, &s.triangles),
                    (12, &s.report),
                ],
            )
            .run(pass, slots);
        let validate = k
            .validate
            .bind(d, &[(8, &s.mesh), (9, &s.claims), (13, &s.check)]);
        validate.run(pass, slots);
        k.begin_tile
            .bind(
                d,
                &[
                    (6, &s.counts),
                    (12, &s.report),
                    (13, &s.check),
                    (14, &s.state),
                    (15, &s.dirty),
                ],
            )
            .run(pass, slots);
        let advance = k.advance.bind(
            d,
            &[
                (0, &s.mesh),
                (1, &s.vertices),
                (2, &s.dirty),
                (3, &s.state),
                (4, &s.claims),
                (5, &s.edits),
                (6, &s.cache),
                (7, &s.samples),
            ],
        );
        // Output buffers and revision histories belong to individual chunks.
        let outputs = chunks
            .iter()
            .zip(&tiles)
            .map(|(chunk, &desc)| {
                let tile = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("terrain destination"),
                    usage: U::UNIFORM,
                    contents: bytemuck::cast_slice(&desc),
                });
                let audit = k.audit.bind(
                    d,
                    &[
                        (0, &s.mesh),
                        (1, &s.vertices),
                        (2, &tile),
                        (3, &field.heights),
                        (4, &chunk.info),
                        (5, &s.state),
                        (6, &s.check),
                        (7, &s.counts),
                        (10, &s.cache),
                    ],
                );
                let publish = k.publish.bind(
                    d,
                    &[
                        (0, &s.mesh),
                        (1, &s.vertices),
                        (2, &tile),
                        (3, &field.heights),
                        (4, &chunk.info),
                        (8, &chunk.vertices),
                        (9, &chunk.indices),
                        (10, &s.cache),
                        (11, &chunk.land),
                    ],
                );
                let check = k.validate_slot.bind(
                    d,
                    &[(8, &s.mesh), (9, &s.claims), (13, &s.check), (16, &tile)],
                );
                (check, audit, publish)
            })
            .collect();
        Ok(Commands {
            advance,
            validate,
            outputs,
        })
    }

    /// Query the committed triangles in batch. Supply a storage buffer of
    /// local `[x, z]` pairs in metres. The returned buffer contains [Hit] rows.
    pub fn query(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        let n = points.size() / 8;
        let limits = self.device.limits();
        if n == 0
            || !points.size().is_multiple_of(8)
            || !points.usage().contains(U::STORAGE)
            || n.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
            || n * 32
                > limits
                    .max_storage_buffer_binding_size
                    .min(limits.max_buffer_size)
        {
            return Err("Expected a nonempty, bindable storage array of XZ pairs".into());
        }
        let hits = storage(&self.device, "ground hits", n * 32, U::COPY_SRC);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        self.k
            .query
            .bind(
                &self.device,
                &[
                    (0, &chunk.vertices),
                    (1, &chunk.indices),
                    (2, &chunk.info),
                    (3, points),
                    (4, &hits),
                ],
            )
            .run(&mut pass, n.div_ceil(64) as u32);
        Ok(hits)
    }
}

//! One cancellable GPU build at a time. The extent uses the original
//! field. Finer builds batch up to four groups of siblings per field.
use super::*;
use procgena_terrain_gpu::{BuildProgress, Refinement, Report};
use selection::{Request, keys};
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

pub(super) const QUIET: Duration = Duration::from_millis(120);
const BATCHES: u32 = 3;
const SPARE: Duration = Duration::from_millis(2);

pub(super) struct Job {
    pub request: Option<Request>,
    after: Instant,
    chunks: Vec<Chunk>,
    current: Option<(u32, Refinement)>,
    edges: Vec<Buffer>,
    result: Arc<OnceLock<Result<Vec<Report>, String>>>,
    elapsed: Option<Arc<OnceLock<Duration>>>,
}

impl Job {
    pub(super) fn new(now: Instant, request: Option<Request>) -> Self {
        Self {
            request,
            after: if request.is_none() { now + QUIET } else { now },
            chunks: Vec::new(),
            current: None,
            edges: Vec::new(),
            result: Arc::default(),
            elapsed: None,
        }
    }

    pub(super) fn ready(&mut self, now: Instant, dragging: bool) -> bool {
        if dragging {
            self.after = now + QUIET;
        }
        if let Some(timer) = &self.elapsed {
            let Some(&elapsed) = timer.get() else {
                return false;
            };
            // Completion latency also includes other work on the queue.
            // Yield extra frames on a busy device, without a blocking poll.
            if elapsed > SPARE {
                self.after = self
                    .after
                    .max(now + (elapsed - SPARE).min(Duration::from_millis(32)));
            }
            self.elapsed = None;
        }
        now >= self.after && self.edges.is_empty()
    }

    pub(super) fn completed(&self) -> u32 {
        self.current
            .as_ref()
            .map_or(self.chunks.len() as u32, |(start, build)| {
                start + build.settled()
            })
    }

    pub(super) fn result(&self) -> Option<Result<Vec<Report>, String>> {
        self.result.get().cloned()
    }

    pub(super) fn publish(self, cache: &mut cache::Cache, reports: Vec<Report>) {
        if self.request.is_some() {
            // A bad sibling keeps just its own parent drawn. Other
            // groups in the same GPU arena can publish independently.
            for (group, checks) in self
                .chunks
                .as_chunks::<4>()
                .0
                .iter()
                .zip(reports.as_chunks::<4>().0)
            {
                if checks.iter().any(|r| r.status != 2) {
                    cache.failed.insert(group[0].key().parent().unwrap());
                }
            }
        }
        for ((chunk, edge), report) in self.chunks.into_iter().zip(self.edges).zip(reports) {
            if !cache.failed.contains(&chunk.key().parent().unwrap()) {
                cache.insert(chunk, edge, report);
            }
        }
    }

    pub(super) fn step(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        generator: &Generator,
        boundary: &ComputePipeline,
        scene: &Scene,
    ) -> Result<bool, String> {
        let grid = self.request.map_or(scene.region.grid, Request::grid);
        let spare = self.request.is_some_and(|r| r.speculative);
        if self.current.is_none() {
            let finer;
            let field = if self.request.is_some() {
                let source = Source::new(presets::terrain(&scene.key.preset)?, scene.key.seed);
                finer = generator.sample_region(encoder, grid, &source, &scene.neighbourhood)?;
                &finer
            } else {
                let Surface::Field { field, .. } = &scene.surface else {
                    unreachable!()
                };
                field
            };
            let start = self.completed();
            if let Some(request) = self.request {
                for parent in request.parents() {
                    self.chunks
                        .extend(parent.children().unwrap().map(|k| Chunk::new(d, k)));
                }
            } else {
                self.chunks.extend(
                    keys(grid)
                        .skip(start as usize)
                        .take(Refinement::MAX_CHUNKS)
                        .map(|k| Chunk::new(d, k)),
                );
            }
            let build = generator.begin_build(encoder, field, &self.chunks[start as usize..], 1)?;
            self.current = Some((start, build));
        }
        let (_, build) = self.current.as_mut().unwrap();
        match build.step(encoder, if spare { 1 } else { BATCHES })? {
            BuildProgress::Waiting => return Ok(false),
            BuildProgress::Advanced => {
                if spare {
                    let timer = Arc::new(OnceLock::new());
                    self.elapsed = Some(timer.clone());
                    let start = Instant::now();
                    encoder.on_submitted_work_done(move || {
                        let _ = timer.set(start.elapsed());
                    });
                }
            }
            BuildProgress::Finished => {
                self.current = None;
                if self.completed() == self.request.map_or(grid.width * grid.depth, Request::len) {
                    self.diagnostics(d, encoder, boundary);
                }
            }
        }
        Ok(true)
    }

    fn diagnostics(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        pipeline: &ComputePipeline,
    ) {
        let stride = size_of::<Report>() as u64;
        let staging = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain tile reports"),
            size: self.chunks.len() as u64 * stride,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = pipeline.get_bind_group_layout(0);
        for (i, chunk) in self.chunks.iter().enumerate() {
            encoder.copy_buffer_to_buffer(
                chunk.info(),
                std::mem::offset_of!(Info, attempt) as u64,
                &staging,
                i as u64 * stride,
                stride,
            );
            let edge = d.create_buffer(&BufferDescriptor {
                label: Some("Terrain perimeter heights"),
                size: 4 * 65 * 4,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let entries = [
                (1, chunk.vertices()),
                (2, chunk.indices()),
                (3, chunk.info()),
                (6, &edge),
            ]
            .map(|(binding, b)| BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            });
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &entries,
            });
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((chunk.indices().size() as u32 / 12).div_ceil(64), 1, 1);
            self.edges.push(edge);
        }
        // No callback can publish directly. A dropped job takes its
        // private results with it, even if its commands are still in flight.
        let output = self.result.clone();
        encoder.map_buffer_on_submit(&staging.clone(), MapMode::Read, .., move |mapped| {
            let result = if mapped.is_ok()
                && let Ok(bytes) = staging.get_mapped_range(..)
            {
                Ok(bytes
                    .as_chunks::<{ size_of::<Report>() }>()
                    .0
                    .iter()
                    .map(|bytes| bytemuck::pod_read_unaligned(bytes))
                    .collect())
            } else {
                Err("Terrain diagnostics unavailable".into())
            };
            let _ = output.set(result);
        });
    }
}

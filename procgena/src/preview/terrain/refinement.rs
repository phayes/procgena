//! Refine tiles together. Each frame can record at most one slice.
//! The grid stays drawable until all tiles have passed their GPU audits.
use super::*;
use procgena_terrain_gpu::{BuildProgress, Refinement};
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

const QUIET: Duration = Duration::from_millis(120);
const BATCHES: u32 = 3;

pub(super) struct Job {
    after: Instant,
    chunks: Vec<Chunk>,
    current: Option<(u32, Refinement)>,
    reports: Option<Buffer>,
    result: Arc<OnceLock<Result<MeshStats, String>>>,
}

impl Job {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            after: now + QUIET,
            chunks: Vec::new(),
            current: None,
            reports: None,
            result: Arc::default(),
        }
    }

    pub(super) fn ready(&mut self, now: Instant, dragging: bool) -> bool {
        if dragging {
            self.after = now + QUIET;
        }
        now >= self.after && self.reports.is_none()
    }

    pub(super) fn completed(&self) -> u32 {
        self.current
            .as_ref()
            .map_or(self.chunks.len() as u32, |(start, build)| {
                start + build.settled()
            })
    }

    pub(super) fn result(&self) -> Option<Result<MeshStats, String>> {
        self.result.get().cloned()
    }

    pub(super) fn into_mesh(self) -> Surface {
        Surface::Mesh {
            chunks: self.chunks,
            reports: self.reports.unwrap(),
        }
    }

    pub(super) fn step(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        generator: &Generator,
        summary: &ComputePipeline,
        scene: &Scene,
    ) -> Result<bool, String> {
        let grid = scene.region.grid;
        if self.current.is_none() {
            let Surface::Field { field, .. } = &scene.surface else {
                unreachable!("a published mesh has no pending job");
            };
            let start = self.completed();
            for i in (start..grid.width * grid.depth).take(Refinement::MAX_CHUNKS) {
                let key = ChunkKey::new(
                    grid.first.x + i64::from(i % grid.width),
                    grid.first.z + i64::from(i / grid.width),
                    grid.first.level,
                );
                self.chunks.push(Chunk::new(d, key));
            }
            let build = generator.begin_build(encoder, field, &self.chunks[start as usize..], 1)?;
            self.current = Some((start, build));
        }
        let (_, build) = self.current.as_mut().unwrap();
        match build.step(encoder, BATCHES)? {
            BuildProgress::Waiting => return Ok(false),
            BuildProgress::Advanced => return Ok(true),
            BuildProgress::Finished => self.current = None,
        }
        if self.completed() == grid.width * grid.depth {
            self.diagnostics(d, encoder, summary);
        }
        Ok(true)
    }

    fn diagnostics(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        pipeline: &ComputePipeline,
    ) {
        let stride = size_of::<Info>() as u64;
        let reports = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain bounds"),
            size: self.chunks.len() as u64 * stride,
            usage: BufferUsages::COPY_DST | BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        for (i, chunk) in self.chunks.iter().enumerate() {
            encoder.copy_buffer_to_buffer(chunk.info(), 0, &reports, i as u64 * stride, stride);
        }
        let result = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain summary"),
            size: 16,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let staging = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain status bar"),
            size: 16,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 3,
                    resource: reports.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: result.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&result, 0, &staging, 0, 16);
        self.reports = Some(reports);
        // This callback only knows its own job. If the draft changes
        // before the read completes, the result drops with the old job.
        let output = self.result.clone();
        encoder.map_buffer_on_submit(&staging.clone(), MapMode::Read, .., move |mapped| {
            let result = if mapped.is_ok()
                && let Ok(bytes) = staging.get_mapped_range(..)
            {
                Ok(bytemuck::pod_read_unaligned(&bytes))
            } else {
                Err("Terrain diagnostics unavailable".into())
            };
            let _ = output.set(result);
        });
    }
}

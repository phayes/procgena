//! Studio owns the render queue. A single worker submits one bounded
//! slice at a time, independently of the display's refresh rate.
use super::*;
use procgena_terrain_gpu::{BuildProgress, Refinement, Report};
use selection::{Request, keys};
use std::{
    sync::{
        Arc, OnceLock, Weak,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::Duration,
};

const QUIET: Duration = Duration::from_millis(120);
const BATCHES: u32 = 3;

#[derive(Default)]
struct Progress {
    settled: AtomicU32,
    spare: AtomicBool,
    done: OnceLock<Result<(), String>>,
}

struct Task {
    build: Refinement,
    progress: Weak<Progress>,
}

impl Task {
    fn run(&mut self, d: &Device, q: &Queue) -> Result<(), String> {
        // The job owns the only long-lived strong reference. An edit can
        // leave at most the current slice queued on the render device.
        while let Some(progress) = self.progress.upgrade() {
            let spare = progress.spare.load(Relaxed);
            let start = Instant::now();
            let mut encoder = d.create_command_encoder(&Default::default());
            let step = self
                .build
                .step(&mut encoder, if spare { 2 } else { BATCHES })?;
            progress.settled.store(self.build.settled(), Relaxed);
            if step == BuildProgress::Waiting {
                // Another thread can still be delivering a map callback.
                thread::yield_now();
                continue;
            }
            let index = q.submit([encoder.finish()]);
            // Never wait on the UI or render thread, or for work submitted
            // after this slice. This also drives the status map callback.
            d.poll(PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            })
            .map_err(|e| e.to_string())?;
            if step == BuildProgress::Finished {
                break;
            }
            if spare {
                // Give rendering a turn between speculative submissions.
                thread::sleep((start.elapsed() / 2).min(Duration::from_millis(4)));
            }
        }
        Ok(())
    }
}

pub(super) struct Worker(mpsc::Sender<Task>);

impl Worker {
    pub fn new(d: &Device, q: &Queue) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<Task>();
        let (device, queue) = (d.clone(), q.clone());
        thread::Builder::new()
            .name("terrain refinement".into())
            .spawn(move || {
                for mut task in rx {
                    let result = task.run(&device, &queue);
                    if let Some(progress) = task.progress.upgrade() {
                        let _ = progress.done.set(result);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self(tx))
    }

    fn start(&self, encoder: &mut CommandEncoder, build: Refinement, spare: bool) -> Arc<Progress> {
        let progress = Arc::new(Progress::default());
        progress.spare.store(spare, Relaxed);
        let task = Task {
            build,
            progress: Arc::downgrade(&progress),
        };
        let tx = self.0.clone();
        // The field, seed topology and scratch must be initialized before
        // the worker advances them. Callbacks never submit GPU work.
        encoder.on_submitted_work_done(move || {
            if let Err(err) = tx.send(task)
                && let Some(progress) = err.0.progress.upgrade()
            {
                let _ = progress.done.set(Err("Terrain worker stopped".into()));
            }
        });
        progress
    }
}

pub(super) struct Job {
    pub request: Option<Request>,
    pub previous_extent: bool,
    after: Instant,
    chunks: Vec<Chunk>,
    current: Option<(u32, Arc<Progress>)>,
    edges: Vec<Buffer>,
    diagnosing: bool,
    result: Arc<OnceLock<Result<Vec<Report>, String>>>,
}

impl Job {
    pub(super) fn new(now: Instant, request: Option<Request>) -> Self {
        let quiet = request.is_none_or(|r| r.speculative);
        Self {
            request,
            previous_extent: false,
            after: if quiet { now + QUIET } else { now },
            chunks: Vec::new(),
            current: None,
            edges: Vec::new(),
            diagnosing: false,
            result: Arc::default(),
        }
    }

    pub(super) fn started(&self) -> bool {
        !self.chunks.is_empty()
    }

    pub(super) fn promote(&mut self) {
        if let Some(r) = &mut self.request {
            r.speculative = false;
        }
        if let Some((_, progress)) = &self.current {
            progress.spare.store(false, Relaxed);
        }
    }

    pub(super) fn ready(&mut self, now: Instant, dragging: bool) -> bool {
        if dragging && !self.started() {
            self.after = now + QUIET;
        }
        now >= self.after && !self.diagnosing
    }

    pub(super) fn completed(&self) -> u32 {
        self.current
            .as_ref()
            .map_or(self.chunks.len() as u32, |(start, progress)| {
                start + progress.settled.load(Relaxed)
            })
    }

    pub(super) fn level(&self) -> u8 {
        self.chunks[0].key().level
    }

    pub(super) fn result(&self) -> Option<Result<Vec<Report>, String>> {
        self.result.get().cloned()
    }

    pub(super) fn publish(self, cache: &mut cache::Cache, reports: Vec<Report>) {
        if self.request.is_some_and(|r| r.margin) {
            for (chunk, report) in self.chunks.into_iter().zip(reports) {
                cache.insert_margin(chunk, report);
            }
            return;
        }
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
            if report.status == 2 && !cache.failed.contains(&chunk.key().parent().unwrap()) {
                cache.insert(chunk, edge, report);
            }
        }
    }

    pub(super) fn step(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        worker: &Worker,
        generator: &Generator,
        boundary: &ComputePipeline,
        scene: &Scene,
    ) -> Result<bool, String> {
        let grid = self.request.map_or(scene.region.grid, Request::grid);
        let spare = self.request.is_some_and(|r| r.speculative);
        if let Some((_, progress)) = &self.current {
            let Some(result) = progress.done.get() else {
                return Ok(false);
            };
            result.clone()?;
            self.current = None;
            // An extent change keeps the active batch, and drops only
            // unstarted portions of the previous extent.
            if self.previous_extent
                || self.completed() == self.request.map_or(grid.width * grid.depth, Request::len)
            {
                self.diagnostics(d, encoder, boundary);
                return Ok(true);
            }
        }
        let finer;
        let field = if self.request.is_some() {
            finer = scene
                .key
                .sample(generator, encoder, grid, &scene.neighbourhood)?;
            &finer
        } else {
            let Surface::Field { field, .. } = &scene.surface else {
                unreachable!()
            };
            field
        };
        let start = self.completed();
        if let Some(request) = self.request {
            if request.margin {
                self.chunks.extend(request.keys().map(|k| Chunk::new(d, k)));
            } else {
                for parent in request.parents() {
                    self.chunks
                        .extend(parent.children().unwrap().map(|k| Chunk::new(d, k)));
                }
            }
        } else {
            self.chunks.extend(
                keys(grid)
                    .skip(start as usize)
                    .take(Refinement::MAX_CHUNKS)
                    .map(|k| Chunk::new(d, k)),
            );
        }
        let build = generator
            .begin_build(encoder, field, &self.chunks[start as usize..], 1)?
            .publish_as_ready();
        self.current = Some((start, worker.start(encoder, build, spare)));
        Ok(true)
    }

    fn diagnostics(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        pipeline: &ComputePipeline,
    ) {
        self.diagnosing = true;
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
            if self.request.is_some_and(|r| r.margin) {
                continue;
            }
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

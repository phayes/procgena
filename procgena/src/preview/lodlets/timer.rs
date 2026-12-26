//! Measures GPU time per drawing pass for the preview benchmark.
use std::sync::Mutex;
use wgpu::*;

/// Maximum number of passes timed in one frame.
const MOST: u32 = 128;

pub struct Timer {
    queries: QuerySet,
    resolved: Buffer,
    read: Buffer,
    period: f32,
    names: Mutex<Vec<&'static str>>,
}

impl Timer {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let buffer = |usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some("Times"),
                size: 16 * u64::from(MOST),
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            queries: device.create_query_set(&QuerySetDescriptor {
                label: Some("Times"),
                ty: QueryType::Timestamp,
                count: 2 * MOST,
            }),
            resolved: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            read: buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST),
            period: queue.get_timestamp_period(),
            names: Mutex::default(),
        }
    }

    /// Reserves start and end timestamps for a pass. Returns `None` once the
    /// frame has reached the limit of 128 timed passes.
    pub fn pass(&self, name: &'static str) -> Option<RenderPassTimestampWrites<'_>> {
        let mut names = self.names.lock().unwrap();
        let first = 2 * names.len() as u32;
        (first < 2 * MOST).then(|| {
            names.push(name);
            RenderPassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: Some(first),
                end_of_pass_write_index: Some(first + 1),
            }
        })
    }

    /// Renames passes still labelled `camera` or `shadow` using the first and
    /// second names in `done`, respectively.
    pub fn name(&self, done: [&'static str; 2]) {
        for name in self.names.lock().unwrap().iter_mut() {
            *name = match *name {
                "camera" => done[0],
                "shadow" => done[1],
                own => own,
            };
        }
    }

    /// Record the timestamp copies after the last pass and before submitting
    /// the frame.
    pub fn finish(&self, encoder: &mut CommandEncoder) {
        let count = 2 * self.names.lock().unwrap().len() as u32;
        if count > 0 {
            encoder.resolve_query_set(&self.queries, 0..count, &self.resolved, 0);
        }
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, self.read.size());
    }

    /// After submission, waits for the results and returns milliseconds summed
    /// by pass name. The first interval starts at the first pass. Each
    /// subsequent interval counts time beyond the latest previous end,
    /// including gaps between passes. Clears the names for the next frame.
    pub fn read(&self, device: &Device) -> Vec<(&'static str, f64)> {
        self.read
            .map_async(MapMode::Read, .., |result| result.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let stamps: Vec<u64> =
            bytemuck::pod_collect_to_vec(&self.read.get_mapped_range(..).unwrap());
        self.read.unmap();
        let names = std::mem::take(&mut *self.names.lock().unwrap());
        let mut done = stamps[0];
        let mut steps: Vec<(&'static str, f64)> = vec![];
        for (pair, name) in stamps.chunks(2).zip(names) {
            let time = pair[1].saturating_sub(done) as f64 * f64::from(self.period) * 1e-6;
            done = done.max(pair[1]);
            match steps.iter_mut().find(|(other, _)| *other == name) {
                Some((_, sum)) => *sum += time,
                None => steps.push((name, time)),
            }
        }
        steps
    }
}

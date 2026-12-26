//! Times the GPU's passes of a frame for benchmarks.
use std::sync::Mutex;
use wgpu::*;

/// The most passes that one frame can time.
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

    /// Times one more pass, unless there are too many.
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

    /// Names all passes since the last call. [`pass`](Self::pass) starts them without one.
    pub fn name(&self, done: [&'static str; 2]) {
        for name in self.names.lock().unwrap().iter_mut() {
            *name = match *name {
                "camera" => done[0],
                "shadow" => done[1],
                own => own,
            };
        }
    }

    /// Call this at the end of the frame, before submitting it.
    pub fn finish(&self, encoder: &mut CommandEncoder) {
        let count = 2 * self.names.lock().unwrap().len() as u32;
        if count > 0 {
            encoder.resolve_query_set(&self.queries, 0..count, &self.resolved, 0);
        }
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, self.read.size());
    }

    /// The milliseconds that the passes took, once the frame is done. Adds up passes with the
    /// same name, and leaves out time in which an earlier pass was still busy.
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

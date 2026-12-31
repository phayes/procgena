//! Stream jobs submit on Bevy's device on the existing terrain worker.
//! Only accepted geometry is copied out for canonical queries and Bevy
//! Mesh assets. A renderer without compute cannot produce a stream.
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use bevy::render::renderer::{RenderDevice, RenderQueue};
use procgena_terrain::ChunkKey;
use procgena_terrain_gpu::{BuildProgress, Chunk, Generator, Grid, Ground};

use crate::{canonical::TinRead, skirt_depth};

/// How long to wait for the status of finished GPU work before giving up.
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct TerrainDevice {
    device: RenderDevice,
    queue: RenderQueue,
    generator: OnceLock<Result<Generator, String>>,
}

impl TerrainDevice {
    pub(crate) fn new(device: RenderDevice, queue: RenderQueue) -> Self {
        Self {
            device,
            queue,
            generator: OnceLock::new(),
        }
    }
    fn submit(&self, encoder: wgpu::CommandEncoder) -> Result<(), String> {
        let index = self.queue.submit([encoder.finish()]);
        self.device
            .wgpu_device()
            .poll(wgpu::PollType::Wait {
                submission_index: index,
                timeout: None,
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub(crate) fn read(&self, ground: Ground<'_>, key: ChunkKey) -> Result<TinRead, String> {
        let device = self.device.wgpu_device();
        let generator = self
            .generator
            .get_or_init(|| Generator::new(device))
            .as_ref()
            .map_err(Clone::clone)?;
        // Every read has an independent destination and publication history.
        // Stream generations still govern whether a returned job is current.
        let revision = 1;
        let mut encoder = device.create_command_encoder(&Default::default());
        let field = generator.sample_ground(&mut encoder, Grid::single(key), ground)?;
        let chunk = Chunk::new(device, key);
        let mut job =
            generator.begin_build(&mut encoder, &field, std::slice::from_ref(&chunk), revision)?;
        let mut waiting_since = Instant::now();
        loop {
            match job.step(&mut encoder, 8)? {
                BuildProgress::Advanced => {
                    self.submit(encoder)?;
                    encoder = device.create_command_encoder(&Default::default());
                    waiting_since = Instant::now();
                }
                BuildProgress::Finished => break,
                // The renderer polls the same device, so its thread can be
                // the one delivering this status, just after our own wait
                // for the submission returned.
                BuildProgress::Waiting if waiting_since.elapsed() < STATUS_TIMEOUT => {
                    std::thread::sleep(Duration::from_micros(50));
                }
                BuildProgress::Waiting => {
                    return Err("Terrain device did not complete its status copy".into());
                }
            }
        }
        let depth = skirt_depth(key);
        let capture = generator.capture(&mut encoder, &field, &chunk, revision, depth)?;
        let (done, result) = mpsc::sync_channel(1);
        encoder.map_buffer_on_submit(capture.staging(), wgpu::MapMode::Read, .., move |status| {
            let _ = done.send(status);
        });
        self.submit(encoder)?;
        result
            .recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mut read = TinRead::from_gpu(
            key,
            ground.mesh_tolerance().content_hash(),
            depth,
            capture.read()?,
        )?;
        // Things collide with level 0, so only it is looked up on the GPU.
        read.chunk = (key.level == 0).then(|| Arc::new(chunk));
        Ok(read)
    }
}

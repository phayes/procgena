//! Device sharing and bounded transfers for native generators.
//!
//! Use a renderer's existing device when available. Headless exporters and
//! servers can share one compute device. Request a host copy only on a worker
//! that needs geometry (collision, export, or a host mesh asset).
//!
//! The modules [`scan`], [`sort`] and [`triangle_tree`] are building blocks
//! for generators that keep their working data in one buffer of `u32` words,
//! called an arena.

pub mod params;
pub mod patches;
pub mod scan;
pub mod sort;
#[cfg(test)]
mod tests;
pub mod triangle_tree;

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use wgpu::{Buffer, BufferUsages, CommandEncoder, Device, Queue};

type Pipelines = HashMap<TypeId, Arc<dyn Any + Send + Sync>>;

/// A device and its queue, with one set of pipelines per generator type.
/// Clones share the same pipeline cache.
#[derive(Clone)]
pub struct Compute {
    device: Device,
    queue: Queue,
    pipelines: Arc<Mutex<Pipelines>>,
}

impl std::fmt::Debug for Compute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compute")
            .field("device", &self.device)
            .finish_non_exhaustive()
    }
}

impl Compute {
    /// Reuse a renderer or application's device.
    pub fn new(device: &Device, queue: &Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipelines: Default::default(),
        }
    }

    /// Open a native, surface-independent compute device on first use.
    /// Unavailable adapters and device requests are reported to the caller.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn headless() -> Result<Self, String> {
        use futures_lite::future::block_on;
        static DEVICE: OnceLock<Mutex<Option<Compute>>> = OnceLock::new();
        let mut shared = DEVICE.get_or_init(Default::default).lock().unwrap();
        if let Some(gpu) = &*shared {
            return Ok(gpu.clone());
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| format!("no compute adapter: {e}"))?;
        let (device, queue) = block_on(adapter.request_device(&Default::default()))
            .map_err(|e| format!("cannot open compute device: {e}"))?;
        let gpu = Self::new(&device, &queue);
        *shared = Some(gpu.clone());
        Ok(gpu)
    }

    /// Browser hosts must submit work directly to their WebGPU device.
    #[cfg(target_arch = "wasm32")]
    pub fn headless() -> Result<Self, String> {
        Err("synchronous headless generation requires a native device".into())
    }

    /// Returns `true` if `other` refers to the same compute context. Clones
    /// share a context and can use each other's GPU buffers. Separate calls
    /// to [`Compute::new`] create distinct contexts, even on the same device.
    ///
    /// Use this check before reusing buffers.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.pipelines, &other.pipelines)
    }

    /// The device used to compile pipelines and allocate buffers.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The corresponding submission queue.
    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// Compile a generator's pipelines at most once per context.
    pub fn pipeline<T: Send + Sync + 'static>(&self, build: impl FnOnce(&Device) -> T) -> Arc<T> {
        self.pipelines
            .lock()
            .unwrap()
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(build(&self.device)))
            .clone()
            .downcast()
            .expect("pipeline stored under its concrete type")
    }

    /// Submit the encoded work and return whole buffers in request order.
    /// This blocks the calling worker until its submission has completed.
    pub fn read(
        &self,
        encoder: CommandEncoder,
        buffers: &[&Buffer],
    ) -> Result<Vec<Vec<u8>>, String> {
        let slices: Vec<_> = buffers.iter().map(|&b| (b, 0, b.size())).collect();
        self.read_slices(encoder, &slices)
    }

    /// Read only the committed ranges (source, byte offset, byte count).
    /// Empty ranges remain empty in the result. Copies are recorded after
    /// the supplied commands and mapped together in a single submission.
    pub fn read_slices(
        &self,
        mut encoder: CommandEncoder,
        slices: &[(&Buffer, u64, u64)],
    ) -> Result<Vec<Vec<u8>>, String> {
        if cfg!(target_arch = "wasm32") {
            return Err("synchronous GPU readback requires a native worker".into());
        }
        let mut staging = Vec::with_capacity(slices.len());
        for &(source, offset, size) in slices {
            if !offset.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
                || !size.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
                || offset
                    .checked_add(size)
                    .is_none_or(|end| end > source.size())
                || !source.usage().contains(BufferUsages::COPY_SRC)
            {
                return Err("invalid GPU readback range or buffer usage".into());
            }
            staging.push((size != 0).then(|| {
                let copy = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Procgena committed product"),
                    size,
                    usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                encoder.copy_buffer_to_buffer(source, offset, &copy, 0, size);
                copy
            }));
        }
        let submission = self.queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::channel();
        for buffer in staging.iter().flatten() {
            let tx = tx.clone();
            buffer.map_async(wgpu::MapMode::Read, .., move |result| {
                let _ = tx.send(result);
            });
        }
        drop(tx);
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: submission,
                timeout: None,
            })
            .map_err(|e| e.to_string())?;
        for _ in staging.iter().flatten() {
            rx.recv()
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
        }
        staging
            .into_iter()
            .map(|buffer| {
                let Some(buffer) = buffer else {
                    return Ok(Vec::new());
                };
                let bytes = buffer
                    .get_mapped_range(..)
                    .map_err(|e| e.to_string())?
                    .to_vec();
                buffer.unmap();
                Ok(bytes)
            })
            .collect()
    }
}

//! Reads GPU terrain heights into CPU memory.
use crate::Generator;
use glam::DVec2;
use procgena_terrain::lookup::BlendSource;
use wgpu::{BufferUsages as U, MapMode, PollType, Queue};

/// Samples per tile edge. Tiling limits GPU memory use. Whole sample blocks
/// keep heights bitwise identical to a single request when the origin and
/// spacing are multiples of 1/256 m.
const TILE: u32 = 64 * crate::SAMPLE_BLOCK;

impl Generator {
    /// Returns ground heights in metres for a `width × depth` grid in `world`,
    /// row by row with x varying fastest. Start at `first` in world metres
    /// and space points `step` metres apart on both axes.
    ///
    /// Pass the `queue` for this generator's device. This call submits work
    /// and blocks until the results are ready. For a frame loop, use
    /// [`sample_blended_area`](Self::sample_blended_area).
    ///
    /// # Errors
    ///
    /// Returns an error for zero dimensions, a non-finite origin or a step
    /// that does not convert to a positive normal `f32`. The limits of
    /// [`sample_blended_area`](Self::sample_blended_area) apply to each tile.
    /// Also fails if the grid cannot fit in memory, GPU readback fails or
    /// any height is non-finite.
    pub fn read_blended_heights(
        &self,
        queue: &Queue,
        world: &dyn BlendSource,
        first: DVec2,
        step: f64,
        width: u32,
        depth: u32,
    ) -> Result<Vec<f32>, String> {
        if width == 0 || depth == 0 {
            return Err("The grid needs at least one point along each axis".into());
        }
        let stride = width as usize;
        let mut heights = Vec::new();
        let count = stride.checked_mul(depth as usize);
        count
            .filter(|&count| heights.try_reserve_exact(count).is_ok())
            .map(|count| heights.resize(count, 0.0))
            .ok_or("The grid has more points than fit in memory")?;
        for row in (0..depth).step_by(TILE as usize) {
            for column in (0..width).step_by(TILE as usize) {
                // Copy this tile's samples to a CPU-readable buffer.
                let (across, down) = (TILE.min(width - column), TILE.min(depth - row));
                let corner = first + DVec2::new(column.into(), row.into()) * step;
                let mut encoder = self.device.create_command_encoder(&Default::default());
                let sampled =
                    self.sample_blended_area(&mut encoder, world, corner, step, across, down)?;
                let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("terrain height readback"),
                    size: sampled.size(),
                    usage: U::COPY_DST | U::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_buffer_to_buffer(&sampled, 0, &staging, 0, sampled.size());
                queue.submit([encoder.finish()]);

                // Wait until the CPU can access the copied samples.
                let (sender, receiver) = std::sync::mpsc::channel();
                staging.slice(..).map_async(MapMode::Read, move |result| {
                    // A failed device wait can drop the receiver before this callback.
                    let _ = sender.send(result);
                });
                self.device
                    .poll(PollType::wait_indefinitely())
                    .map_err(|e| e.to_string())?;
                receiver
                    .recv()
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?;

                // The first value already includes the World elevation
                // stored in the second value.
                let mapped = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
                let samples: &[[f32; 2]] = bytemuck::cast_slice(&mapped);
                for (k, &[height, _]) in samples.iter().enumerate() {
                    let i = column as usize + k % across as usize;
                    let j = row as usize + k / across as usize;
                    if !height.is_finite() {
                        let p = first + DVec2::new(i as f64, j as f64) * step;
                        return Err(format!("The ground at {p} is {height}"));
                    }
                    heights[j * stride + i] = height;
                }
            }
        }
        Ok(heights)
    }
}

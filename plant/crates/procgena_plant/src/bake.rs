//! A plant cover layer's ground and density, sampled once over an area, so a
//! renderer can grow grass there without asking the ground again.

mod device;

use glam::Vec2;
use procgena_core::placement::PlacementInput;
use procgena_specimen::gpu::Compute;

use crate::cover::CoverBuffer;

/// Most texels along either side of a [`PlantBake`]: 4096 by 4096 heights
/// and densities is 128 MB.
pub const MAX_BAKE_TEXELS: u32 = 4096;

/// A plant cover layer's ground and density over one area, sampled on a grid of
/// texels.
///
/// Make one with [`CoverBuffer::bake`]. Texels are laid out row by
/// row, the first row along the area's −Z edge and each row from −X to +X,
/// the layout of a plant heightmap and density mask.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantBake {
    /// Texels along X and along Z.
    pub texels: [u32; 2],
    /// The area's width (X) and depth (Z), in metres.
    pub size: Vec2,
    /// The ground's height at each texel's centre, in metres. NaN where
    /// there is no ground: nothing grows there.
    pub heights: Vec<f32>,
    /// How much of the cover layer's density grows at each texel, from 0 (none)
    /// to 1 (all of it).
    pub density: Vec<f32>,
}

impl PlantBake {
    /// The position of texel `(x, z)`'s centre, in metres from the area's
    /// centre.
    #[must_use]
    pub fn texel_centre(&self, x: u32, z: u32) -> Vec2 {
        let cell = self.size / Vec2::new(self.texels[0] as f32, self.texels[1] as f32);
        (Vec2::new(x as f32, z as f32) + 0.5) * cell - self.size * 0.5
    }
}

impl CoverBuffer {
    /// Samples the ground and density for this cover layer over `input`'s area,
    /// one texel every `cell_size` metres.
    ///
    /// The grid has at least one and at most [`MAX_BAKE_TEXELS`] texels
    /// along each side, so a cell may come out a little smaller than asked,
    /// or larger for an area over 4096 cells across. At each texel the
    /// density is the input's mask at the texel's centre, and 0 where:
    ///
    /// - the ground has no height (a hole, or past its edge);
    /// - the ground is steeper than [`max_slope`](Self::max_slope);
    /// - any footprint in the input's `exclude` touches the texel, so no
    ///   plant grows inside a trunk or a boulder. A texel only partly
    ///   covered is cleared too, which leaves a bare rim up to one texel
    ///   wide around each footprint.
    ///
    /// # Panics
    ///
    /// Panics on device or readback failure. [`Self::bake_with_compute`]
    /// returns those errors and reuses an existing compute device.
    #[must_use]
    pub fn bake(&self, input: &PlacementInput<'_>, cell_size: f32) -> PlantBake {
        let gpu = Compute::headless().expect("cover bake compute adapter");
        self.bake_with_compute(&gpu, input, cell_size)
            .expect("cover mask generation")
    }
}

#[cfg(test)]
mod tests;

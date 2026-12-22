//! The two kinds of ground a mesh can be built from.
use super::*;
use procgena_terrain::{ChunkSource, Terrain, lookup::BlendSource, tin::TinTolerance};

/// Ground to sample and build meshes from.
#[derive(Clone, Copy)]
pub enum Ground<'a> {
    /// A whole World, whose regions blend into each other. It has no rivers
    /// or roads, even where a region's settings ask for them.
    World(&'a dyn BlendSource),
    /// One terrain on its own, with its rivers, ponds and roads.
    Terrain(&'a Terrain),
}

impl Ground<'_> {
    /// Returns how closely meshes of this ground follow it.
    pub fn mesh_tolerance(&self) -> TinTolerance {
        match self {
            Self::World(world) => world.mesh_tolerance(),
            Self::Terrain(terrain) => terrain.tin_tolerance(),
        }
    }
}

impl Generator {
    /// Records GPU commands in `encoder` to sample `ground` over `grid`, ready
    /// for building meshes. Use 1 to 8 chunks per axis.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid grid, a mesh tolerance the GPU cannot
    /// build to, or ground that cannot be sampled there. For a World, see
    /// [`sample_blended`](Self::sample_blended).
    pub fn sample_ground(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        ground: Ground<'_>,
    ) -> Result<Field, String> {
        match ground {
            Ground::World(world) => self.sample_blended(encoder, grid, world),
            Ground::Terrain(terrain) => self.sample_planned(encoder, grid, terrain),
        }
    }

    /// Samples the four sides of chunk `key` at `factor` samples per cell,
    /// each side as a strip three samples wide centred on it. Neighbouring
    /// chunks, and chunks of other levels with the same sample spacing, get
    /// the same bits along a shared side.
    pub(crate) fn edge_profiles(
        &self,
        encoder: &mut CommandEncoder,
        ground: Ground<'_>,
        key: ChunkKey,
        factor: u32,
    ) -> Result<Buffer, String> {
        let width = 64 * factor + 3;
        let bytes = u64::from(width) * 3 * 8;
        let profiles = storage(&self.device, "shared terrain edges", 4 * bytes, U::COPY_DST);
        let origin = key.min_corner();
        let size = key.size();
        let starts = [
            origin,
            origin + DVec2::X * size,
            origin + DVec2::Y * size,
            origin,
        ];
        for (i, first) in starts.into_iter().enumerate() {
            let (stride, rows) = if i % 2 == 0 { (width, 3) } else { (3, width) };
            let lattice = Lattice {
                first,
                stride,
                rows,
                step: key.step() / f64::from(factor),
                survey: false,
                sites: None,
            };
            let heights = match ground {
                Ground::World(world) => self.blend_lattice(encoder, lattice, world)?.heights,
                Ground::Terrain(terrain) => self.evaluate(encoder, terrain, lattice)?.heights,
            };
            encoder.copy_buffer_to_buffer(&heights, 0, &profiles, i as u64 * bytes, bytes);
        }
        Ok(profiles)
    }
}

/// Checks that the GPU can build meshes over `grid` within `tolerance`. Its
/// water limits are checked only for ground that can hold `water`.
pub(super) fn check_tolerance(
    tolerance: &TinTolerance,
    grid: Grid,
    water: bool,
) -> Result<(), String> {
    if !tolerance.is_valid()
        || tolerance.vertex_budget != crate::mesh::V as usize
        || tolerance.general.max_edge < 32.
        || tolerance.general.height < 0.01
        || water && (tolerance.water.max_edge < 4. || tolerance.water.height < 0.01)
        || tolerance.general.height * (grid.first.step() * 100.) > f64::from(i32::MAX)
    {
        return Err("Unsupported GPU terrain mesh tolerance".into());
    }
    Ok(())
}

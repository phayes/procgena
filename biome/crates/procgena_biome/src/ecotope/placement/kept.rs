//! Placements whose copies stay on the GPU.
use super::*;
use crate::gpu::{PLACED_SIZE, read_copies};
use procgena_specimen::gpu::Compute;
use std::ops::Range;

/// An Ecotope placed by [`Ecotope::place_on_gpu`]. Its copies are in GPU
/// buffers, ready for a renderer to draw without passing through the CPU.
/// Use [`read`](Self::read) for anything else that needs them, such as
/// colliders.
///
/// Clones share the buffers.
#[derive(Clone, Debug)]
pub struct GpuPlacement {
    layers: Vec<GpuLayer>,
    area: PlacementArea,
    compute: Compute,
}

/// One layer of a [`GpuPlacement`].
#[derive(Clone, Debug)]
pub struct GpuLayer {
    placed: PlacedLayer,
    /// Whether the copies are missing from `placed`.
    unread: bool,
    gathered: Gathered,
}

/// Copies of one entry of a layer that share a variant, and so are drawn from
/// the same specimen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyGroup {
    /// The entry's key in the layer's settings.
    pub entry: ChildKey,
    pub variant: u32,
    /// The copies' indices in the layer's [`buffer`](GpuLayer::buffer). Never
    /// empty.
    pub copies: Range<u32>,
}

impl Ecotope {
    /// Like [`place`](Self::place), with the copies left on the GPU.
    ///
    /// After a change to the Ecotope's layers, pass what it placed before as
    /// `previous`: the layers that come before the first change are then kept.
    /// `previous` must have been placed on the same ground, with the same mask
    /// and excluded footprints, which isn't checked. It is ignored if the area
    /// or the renderer's device has changed since.
    ///
    /// Waits for the GPU, so call it from a background thread.
    ///
    /// # Errors
    ///
    /// Fails like [`place`](Self::place), and if a layer has more copies than
    /// one GPU buffer can hold.
    pub fn place_on_gpu(
        &self,
        input: &PlacementInput<'_>,
        previous: Option<&GpuPlacement>,
    ) -> Result<GpuPlacement, EcotopeError> {
        // Place what can't be reused.
        let gpu = Engine::get()?;
        let previous =
            previous.filter(|p| p.area == input.area && p.compute.is_same(gpu.compute()));
        let old: &[GpuLayer] = previous.map_or(&[], |p| &p.layers);
        let ecotope = PoolSizes::of([self]).ecotope(self);
        let evaluated = evaluate_layers(
            || Ok(gpu.clone()),
            &[Source::new(&ecotope, *input)],
            |_| Some(input.ground),
            &old.iter().map(|l| &l.placed).collect::<Vec<_>>(),
            None,
            Surface::Custom,
            None,
            true,
        )?;

        // Upload the layers that had to be settled on the host.
        let mut layers = old[..evaluated.reused].to_vec();
        let mut gathered = evaluated.gathered.map(Vec::into_iter);
        for placed in evaluated.layers.into_iter().skip(evaluated.reused) {
            let kept = gathered.as_mut().and_then(Iterator::next);
            let unread = kept.is_some() && placed.settings.algorithm == Algorithm::Cover;
            let gathered = match kept {
                Some(kept) => kept,
                None => gpu.upload_copies(&placed, input.area.centre)?,
            };
            layers.push(GpuLayer {
                placed,
                unread,
                gathered,
            });
        }
        Ok(GpuPlacement {
            layers,
            area: input.area,
            compute: gpu.compute().clone(),
        })
    }
}

impl GpuPlacement {
    /// Every layer, highest priority first.
    pub fn layers(&self) -> &[GpuLayer] {
        &self.layers
    }

    /// The area it was placed over. The copies' positions are relative to its
    /// centre.
    pub fn area(&self) -> PlacementArea {
        self.area
    }

    /// The GPU context that created these buffers. Use [`Compute::is_same`]
    /// to check for a match before reusing them.
    pub fn compute(&self) -> &Compute {
        &self.compute
    }

    /// Reads the copies back from the GPU, in the order that
    /// [`Ecotope::place`] gives them. Waits for the GPU, so call it from a
    /// background thread.
    ///
    /// # Errors
    ///
    /// Fails if the GPU lost the buffers or never finished them.
    pub fn read(&self) -> Result<EcotopePlacement, EcotopeError> {
        self.read_layers(|layer| layer.unread)
    }

    /// Every layer's copies, read from the GPU even if the host has them.
    #[cfg(test)]
    pub(crate) fn read_buffers(&self) -> Result<EcotopePlacement, EcotopeError> {
        self.read_layers(|_| true)
    }

    /// Reads the copies of the layers that `wanted` picks. The others keep
    /// those that the host has.
    fn read_layers(
        &self,
        wanted: impl Fn(&GpuLayer) -> bool,
    ) -> Result<EcotopePlacement, EcotopeError> {
        let sources: Vec<_> = self
            .layers
            .iter()
            .filter(|l| wanted(l))
            .map(|l| (&l.placed, &l.gathered))
            .collect();
        let mut read = read_copies(&self.compute, self.area.centre, &sources)?.into_iter();
        let layers = self.layers.iter().map(|layer| {
            let mut placed = layer.placed.clone();
            if wanted(layer) {
                placed.instances = read.next().unwrap_or_default().into();
            }
            placed
        });
        Ok(EcotopePlacement {
            layers: layers.collect(),
        })
    }
}

impl GpuLayer {
    /// The size in bytes of one copy in the [`buffer`](Self::buffer).
    pub const COPY_SIZE: u64 = PLACED_SIZE;

    /// The layer's key in its Ecotope.
    pub fn key(&self) -> &ChildKey {
        self.placed.key()
    }

    /// The layer's settings when it was placed.
    pub fn settings(&self) -> &Layer {
        &self.placed.settings
    }

    /// The part of an address that all of the layer's copies share.
    pub fn prefix(&self) -> AddressPrefix {
        self.placed.prefix
    }

    /// See [`PlacedLayer::seed`].
    pub fn seed(&self) -> u32 {
        self.placed.seed()
    }

    /// See [`PlacedLayer::base_seed`].
    pub fn base_seed(&self) -> u32 {
        self.placed.base_seed()
    }

    /// See [`PlacedLayer::specimen_seed`].
    pub fn specimen_seed(&self, variant: u32) -> u32 {
        self.placed.specimen_seed(variant)
    }

    /// The ground that the layer's solid copies keep clear, in the order of
    /// their cells. Empty for cover.
    pub fn footprints(&self) -> &[Disc] {
        self.placed.footprints()
    }

    /// The number of copies.
    pub fn len(&self) -> usize {
        self.gathered.counts.iter().map(|&n| n as usize).sum()
    }

    /// Whether the layer has no copies.
    pub fn is_empty(&self) -> bool {
        self.gathered.buffer.is_none()
    }

    /// The copies, or `None` if there are none. The buffer can be bound as
    /// storage and copied from. Each copy takes
    /// [`COPY_SIZE`](Self::COPY_SIZE) bytes, laid out like this in WGSL:
    ///
    /// ```wgsl
    /// struct Placed {
    ///     // The columns of the copy's rotation and scale. The last numbers
    ///     // are its position: metres from the centre of the area along X
    ///     // and Z, and its height.
    ///     axis_x: vec4f,
    ///     axis_y: vec4f,
    ///     axis_z: vec4f,
    ///     // The cell of the copy's address.
    ///     cell: vec2i,
    ///     // Its spot in 1/256 m along X and Z, from the multiple of 1/256 m
    ///     // nearest the centre of the area.
    ///     at: vec2i,
    ///     // How much the ground rises per metre along X and Z.
    ///     gradient: vec2f,
    ///     // Its radius in metres, and that of its footprint in 1/256 m.
    ///     radius: f32,
    ///     clearance: i32,
    /// }
    /// ```
    pub fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.gathered.buffer.as_ref()
    }

    /// The GPU context that created this buffer. Use [`Compute::is_same`]
    /// to check for a match before reusing it.
    pub fn compute(&self) -> &Compute {
        &self.gathered.compute
    }

    /// Which copies in the [`buffer`](Self::buffer) belong to each entry and
    /// variant, leaving out those without any. Copies of one group are in no
    /// particular order.
    pub fn groups(&self) -> impl Iterator<Item = CopyGroup> {
        let entries = self.settings().entries.iter();
        let kinds = entries.flat_map(|(key, e)| (0..e.placement.variants).map(move |v| (key, v)));
        let mut end = 0;
        let groups = kinds.zip(&self.gathered.counts).map(move |(kind, count)| {
            let start = end;
            end += count;
            (kind, start..end)
        });
        groups
            .filter(|(_, copies)| !copies.is_empty())
            .map(|((entry, variant), copies)| CopyGroup {
                entry: entry.clone(),
                variant,
                copies,
            })
    }
}

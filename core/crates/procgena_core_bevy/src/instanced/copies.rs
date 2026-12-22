//! Where an [`InstanceBatch`](super::InstanceBatch)'s copies are listed.

use std::ops::Range;
use std::sync::Arc;

use bevy::math::Affine3A;
use procgena_specimen::gpu::Compute;

use super::InstancedCopy;

/// The copies an [`InstanceBatch`](super::InstanceBatch) draws. Cloning is
/// cheap.
///
/// Collect or convert a list of [`InstancedCopy`] for copies the CPU knows.
#[derive(Clone, Debug)]
pub enum InstancedCopies {
    /// Copies on the CPU, which are uploaded.
    Listed(Arc<[InstancedCopy]>),
    /// Copies that are in a GPU buffer already.
    Placed(Arc<PlacedCopies>),
}

/// The GPU buffer that holds the copies of one placed layer. Cloning is cheap.
#[derive(Clone, Debug)]
pub struct PlacedBuffer {
    /// The GPU context that created this buffer. Bevy draws these copies only
    /// if it matches the current [`RenderCompute`](crate::RenderCompute).
    pub compute: Compute,
    /// The copies, laid out as `procgena_biome`'s `GpuLayer::buffer`
    /// describes. Must allow use as storage.
    pub buffer: wgpu::Buffer,
}

impl PartialEq for PlacedBuffer {
    fn eq(&self, other: &Self) -> bool {
        // Buffers from different GPU contexts can compare equal in wgpu.
        self.compute.is_same(&other.compute) && self.buffer == other.buffer
    }
}

/// Copies in a GPU buffer, as `procgena_biome` leaves those it places on the
/// GPU. They draw like listed copies with a wind phase of 0.
///
/// Rows of [`InstancedAttached`](super::InstancedAttached) aren't drawn on
/// them.
#[derive(Clone, Debug)]
pub struct PlacedCopies {
    /// The copies, with positions relative to the Batch.
    pub source: PlacedBuffer,
    /// Which copies to draw, and as what.
    pub groups: Vec<PlacedGroup>,
    /// The lattice cells of copies that aren't drawn, such as copies that are
    /// entities of their own for a while. Every copy is tested against each,
    /// so keep the list short.
    pub hidden: Vec<[i32; 2]>,
}

/// Copies next to each other in a [`PlacedCopies`] buffer that draw the same
/// slot.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedGroup {
    /// Which of the Batch's [`slots`](super::InstanceBatch::slots) to draw.
    pub slot: u32,
    /// The copies' indices in the buffer.
    pub copies: Range<u32>,
    /// Where the slot is drawn in each copy's own coordinates. Usually
    /// [`Affine3A::IDENTITY`]. A copy made of several slots, such as a cluster
    /// of mushrooms, has a group for each, over the same copies.
    pub copy_from_slot: Affine3A,
    /// The [`size`](InstancedCopy::size) for a copy with a scale of 1. Include
    /// the scale of [`copy_from_slot`](Self::copy_from_slot). Each copy's own
    /// scale is applied when drawing.
    pub size: f32,
}

impl PlacedBuffer {
    /// The size in bytes of one copy in the [`buffer`](Self::buffer).
    pub const COPY_SIZE: u64 = 80;
}

impl InstancedCopies {
    /// The number of copies, including hidden ones.
    pub fn len(&self) -> usize {
        match self {
            Self::Listed(copies) => copies.len(),
            Self::Placed(placed) => placed.groups.iter().map(|g| g.copies.len()).sum(),
        }
    }

    /// Whether there are no copies.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The copies the CPU knows, or `None` if they are only on the GPU.
    pub fn listed(&self) -> Option<&[InstancedCopy]> {
        match self {
            Self::Listed(copies) => Some(copies),
            Self::Placed(_) => None,
        }
    }

    /// Whether both are clones of the same copies.
    pub(super) fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Listed(a), Self::Listed(b)) => Arc::ptr_eq(a, b),
            (Self::Placed(a), Self::Placed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl From<Vec<InstancedCopy>> for InstancedCopies {
    fn from(copies: Vec<InstancedCopy>) -> Self {
        Self::Listed(copies.into())
    }
}

impl From<Arc<[InstancedCopy]>> for InstancedCopies {
    fn from(copies: Arc<[InstancedCopy]>) -> Self {
        Self::Listed(copies)
    }
}

impl<const N: usize> From<[InstancedCopy; N]> for InstancedCopies {
    fn from(copies: [InstancedCopy; N]) -> Self {
        Self::Listed(copies.into())
    }
}

impl From<PlacedCopies> for InstancedCopies {
    fn from(copies: PlacedCopies) -> Self {
        Self::Placed(copies.into())
    }
}

impl FromIterator<InstancedCopy> for InstancedCopies {
    fn from_iter<I: IntoIterator<Item = InstancedCopy>>(copies: I) -> Self {
        Self::Listed(copies.into_iter().collect())
    }
}

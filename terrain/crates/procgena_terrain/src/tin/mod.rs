//! Canonical ground: a triangle mesh of each chunk, at any chunk level,
//! that follows the terrain's ground within a tolerance, and that every
//! build makes the same, whatever order chunks are built in. A chunk at
//! level `L` is 64 m × 2^L wide, samples a lattice 2^L metres apart, and
//! follows the ground within the world's tolerance scaled to its level
//! ([`TinTolerance::at_level`]).
//!
//! Positions and heights are whole centimetres (see [`Cm`] and
//! [`CmHeight`]). The streaming worker publishes GPU-built meshes and
//! query indices. The `reference` feature supplies the CPU triangulation
//! oracle, its edge contracts, and its probe readers for comparison.

#[cfg(feature = "reference")]
mod cache;
#[cfg(feature = "reference")]
mod cdt;
mod contract;
mod hash;
mod mesh;
mod numeric;
#[cfg(feature = "reference")]
mod probe;
mod product;
mod ray;
#[cfg(feature = "reference")]
mod refine;
#[cfg(feature = "reference")]
mod resolve;
#[cfg(feature = "reference")]
mod sampling;
mod surface;
mod tolerance;
#[cfg(feature = "reference")]
mod water;

#[cfg(feature = "reference")]
pub use cache::ContractCache;
#[cfg(feature = "reference")]
pub use cdt::triangulate;
pub use contract::{ChunkEdgeKey, EdgeAxis};
#[cfg(feature = "reference")]
pub use contract::{EdgeContract, EdgeCrossing};
#[cfg(feature = "reference")]
pub use hash::probes_hash;
pub use mesh::{
    ConstraintKind, DroppedConstraint, TinChunk, TinConstraint, TinTriangle, TinVertex,
    UnmetTolerance,
};
pub use numeric::{CM_PER_M, Cm, CmHeight, MAX_CM, NumericProfile};
#[cfg(feature = "reference")]
pub use probe::{ProbeAddr, TinError, sample_heights};
pub use product::TinCollider;
pub use ray::{GroundTriangle, NotLoaded, RayHit};
#[cfg(feature = "reference")]
pub use refine::{build_chunk, build_chunk_with};
pub use surface::{GroundSample, GroundSurface, ResidentTins, TinIndex};
pub use tolerance::{DomainTolerance, TinSampling, TinTolerance};

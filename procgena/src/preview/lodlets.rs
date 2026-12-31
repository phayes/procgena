//! Draws placed specimens and single plants with LODlets: as triangles near the camera, and as
//! voxels further away.
mod bakes;
mod lighting;
mod model;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
pub mod timer;
mod viewer;
pub use bakes::{Model, Models};
pub use viewer::{Placed, Shot, Viewer};

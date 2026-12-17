//! Finishes impostor atlases on the GPU, and measures the sphere an
//! impostor is framed by.
//!
//! An impostor stands in for an object far away: a square atlas of views of
//! it, each from another direction, with a colour texture and a normal and
//! depth texture. The caller draws the object into the first level, and
//! this crate does the rest:
//!
//! - [`Finisher`] resolves the drawn first level, fills the empty texels
//!   around the object so filtering doesn't darken its edges, and makes the
//!   smaller levels, as a [`BakeConfig`] says.
//! - [`Measurer`] finds the sphere around a mesh in a GPU buffer, to frame
//!   the views by, and [`read_sphere`] hands it back to the CPU.
//!
//! The crate works with `wgpu` devices, encoders, buffers and textures, and
//! knows nothing of engines or kinds of asset. The caller allocates every
//! texture, from the descriptors [`BakeConfig`] gives, and submits every
//! encoder.

/// The WGSL that `build.rs` linked from the WESL entry module `$name`.
macro_rules! linked_wgsl {
    ($name:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/", $name, ".wgsl"))
    };
}

mod config;
mod error;
mod finish;
mod measure;
mod shader_constants;

#[cfg(test)]
mod tests;

pub use config::{BakeConfig, COLOUR_FORMAT, Coverage, DETAIL_FORMAT};
pub use error::BakeError;
pub use finish::Finisher;
pub use measure::{Bounds, LiveCount, Measurer, SPHERE_BYTES, Sphere, Vertices, read_sphere};

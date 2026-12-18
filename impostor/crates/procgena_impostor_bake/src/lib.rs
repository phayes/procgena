//! Finishes impostor atlases on the GPU, and measures the sphere an
//! impostor is framed by.
//!
//! An impostor stands in for an object far away: a square atlas of views of
//! it, each from another direction, with a colour texture and a normal and
//! depth texture, and optionally a material texture at half the size. The
//! caller draws the object into the first level, and this crate does the
//! rest:
//!
//! - [`Finisher`] resolves the drawn first level, fills the empty texels
//!   around the object so filtering doesn't darken its edges, and makes the
//!   smaller levels, as a [`BakeConfig`] says.
//! - [`Measurer`] finds the sphere around a mesh in a GPU buffer, to frame
//!   the views by, and [`read_sphere`] hands it back to the CPU.
//! - [`view_direction`], [`view_cell`] and [`view_basis`] say which
//!   direction each view of the atlas looks from, for the
//!   [`ViewCoverage`] it was baked for. [`shaders`] has the same functions
//!   in WESL.
//! - [`shaders`] also places an impostor's quad for a camera and finds the
//!   surface it shows at each fragment, for an engine's own impostor
//!   material to call.
//! - [`saved`] turns a finished impostor into files to save, as BC7 and
//!   BC4 or exact pixels, and reads them back.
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
mod layout;
mod measure;
pub mod saved;
mod shader_constants;

#[cfg(test)]
mod tests;

pub use config::{BakeConfig, COLOUR_FORMAT, Coverage, DETAIL_FORMAT, MATERIAL_FORMAT, Normals};
pub use error::BakeError;
pub use finish::Finisher;
pub use layout::{ViewCoverage, view_basis, view_cell, view_direction};
pub use measure::{Bounds, LiveCount, Measurer, SPHERE_BYTES, Sphere, Vertices, read_sphere};

/// The WGSL of every shader a [`Finisher`] runs. A cache of finished
/// atlases can hash these into its keys, so that atlases finished by an
/// older version of the shaders are made again rather than reused.
pub const FINISHER_SHADERS: [&str; 10] = [
    linked_wgsl!("search"),
    linked_wgsl!("search_multisampled"),
    linked_wgsl!("fill"),
    linked_wgsl!("fill_multisampled"),
    linked_wgsl!("fill_multisampled_keep_length"),
    linked_wgsl!("coverage"),
    linked_wgsl!("reduce"),
    linked_wgsl!("reduce_keep_length"),
    linked_wgsl!("material"),
    linked_wgsl!("material_multisampled"),
];

/// WESL modules for other shaders to import.
///
/// Each constant is a module's text. An engine that loads shaders at run
/// time registers the text under the import path its shaders use. A build
/// script that links WESL reads the same file from this crate's
/// `src/shaders` folder, by mounting that folder with a `wesl` file
/// resolver: the module named here is the file of the same name there.
pub mod shaders {
    /// The atlas layout, module `layout`: `view_direction`, `view_cell`,
    /// `view_grid` and `view_basis`, matching the crate's Rust functions.
    /// Each takes the coverage as its lowest elevation in degrees, as
    /// [`ViewCoverage::lowest_elevation_deg`](crate::ViewCoverage::lowest_elevation_deg)
    /// gives it. The module imports nothing.
    pub const LAYOUT: &str = include_str!("shaders/layout.wesl");

    /// Lighting for a texel that stands for many surfaces facing different
    /// ways, module `lighting`: `spread_surface` prepares a texel from its
    /// average normal, that normal's length and a `SpreadMaterial`, once per
    /// pixel; `spread_light` then lights it for each directional light and
    /// `spread_ambient` for ambient light. With a length of 1 they give
    /// Bevy's standard lighting. The module's comments say where they are
    /// inaccurate. It imports nothing.
    pub const LIGHTING: &str = include_str!("shaders/lighting.wesl");

    /// Placing impostor quads, module `place`: `ImpostorParams`, which
    /// describes a baked impostor, `ImpostorCamera`, the camera it is drawn
    /// for, and `impostor_corner`, which places a quad corner facing that
    /// camera. Register it beside [`LAYOUT`]: it imports `super::layout`.
    pub const PLACE: &str = include_str!("shaders/place.wesl");

    /// What an impostor shows, module `surface`: `impostor_surface` gives
    /// the colour, coverage, normal (and how long it was before it was made
    /// unit length) and position at a fragment of a quad that
    /// `impostor_corner` placed, from the atlas textures passed in, and
    /// `surface_depth` the depth to write for it. For an impostor baked with
    /// a material, `impostor_material` reads its roughness, reflectance,
    /// metallic and occlusion there. Register it beside [`LAYOUT`] and
    /// [`PLACE`]: it imports `super::layout` and `super::place`.
    pub const SURFACE: &str = include_str!("shaders/surface.wesl");

    /// What a caller's shader writes when it draws an impostor's first
    /// level, module `drawing`: `view_clip` places a vertex in its view,
    /// `view_height` gives a fragment's height towards the viewer from its
    /// depth, and `detail_texel` and `material_texel` give the texels to
    /// write into the normal and depth texture and the material texture.
    /// The module imports nothing.
    pub const DRAWING: &str = include_str!("shaders/drawing.wesl");
}

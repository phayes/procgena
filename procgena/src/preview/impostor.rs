//! A specimen baked into an impostor with the shared impostor baker: its
//! finished colour, normal and depth, and material atlases, and the sphere
//! that frames its views, all kept on the GPU.

use procgena_impostor::{BakeConfig, Coverage, Normals};
use wgpu::{Buffer, Device, Texture, TextureDescriptor, TextureView};

include!("atlas_size.rs");

/// How Studio lays out and finishes every specimen impostor: `FRAMES` ×
/// `FRAMES` views of `VIEW` texels over the upper hemisphere, four samples
/// per texel, soft coverage, spread normals and a material atlas.
pub const CONFIG: BakeConfig = BakeConfig {
    views_per_side: FRAMES,
    texels_per_view: VIEW,
    smallest_view: 1,
    samples: 4,
    coverage: Coverage::Averaged,
    material: true,
    normals: Normals::Averaged,
};

/// A baked specimen. Bake one with `Stage::bake`, and bake it again into
/// the same textures with `Stage::refresh`.
pub struct Impostor {
    /// Colour, with coverage in alpha, every level.
    pub colour: TextureView,
    /// Normal and depth, every level.
    pub detail: TextureView,
    /// Roughness, reflectance, metallic and occlusion, every level.
    pub material: TextureView,
    /// The framing sphere: centre x, y and z, then radius, in the
    /// specimen's own coordinates.
    pub sphere: Buffer,
    /// The finished textures, colour, detail and material.
    pub(super) textures: [Texture; 3],
}

/// The descriptors of the material's drawn first level and finished
/// texture, as [`BakeConfig::material_descriptors`] gives them for `CONFIG`.
pub(super) fn material_descriptors() -> [TextureDescriptor<'static>; 2] {
    CONFIG
        .material_descriptors()
        .expect("Studio's impostor configuration has a material texture")
}

impl Impostor {
    /// Allocates the finished textures of an impostor framed by `sphere`,
    /// a buffer of `procgena_impostor::SPHERE_BYTES` bytes.
    pub(super) fn new(device: &Device, sphere: Buffer) -> Self {
        let [colour, detail] = CONFIG
            .destination_descriptors()
            .map(|descriptor| device.create_texture(&descriptor));
        let [_, material] = material_descriptors();
        let textures = [colour, detail, device.create_texture(&material)];
        let [colour, detail, material] = textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        Self {
            colour,
            detail,
            material,
            sphere,
            textures,
        }
    }

    /// Bytes the finished textures hold, every level of all three.
    pub fn bytes(&self) -> u64 {
        let texels = |size: u32| u64::from(size) * u64::from(size);
        let colour_and_detail: u64 = (0..CONFIG.levels())
            .map(|level| texels(CONFIG.level_size(level)) * 8)
            .sum();
        let material: u64 = (0..CONFIG.material_levels())
            .map(|level| texels(CONFIG.level_size(level + 1)) * 4)
            .sum();
        colour_and_detail + material
    }
}

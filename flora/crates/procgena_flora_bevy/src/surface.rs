//! Allocate image destinations and draw slots. Only the render app writes
//! their contents, using the same generator as Studio.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};
use procgena_core::{
    ContentHasher, SpecimenId,
    chain::{DistanceChain, Step},
};
use procgena_core_bevy::instanced::*;
use procgena_flora::FloraOptions;
use procgena_impostor::*;

pub const FRAMES: u32 = 6;
pub const TILE: u32 = 192;
pub const COVERAGE: ViewCoverage = ViewCoverage::from_lowest_elevation(-45.);

/// How one surface (bark or leaves) is shaded. The surface's material and
/// the impostor bake both take these values from here, so the baked views
/// cut out and light the same texels as the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// The material's alpha mode: leaves are cut out, bark is opaque.
    pub alpha_mode: AlphaMode,
    /// Whether both faces are drawn, with back faces lit from behind.
    pub double_sided: bool,
}

impl Shading {
    /// The shading of the leaves (`leaf`) or bark. `authored` says whether
    /// the leaves use an authored branch card instead of generated maps.
    pub fn new(leaf: bool, authored: bool) -> Self {
        Self {
            alpha_mode: if leaf {
                AlphaMode::Mask(if authored { 0.5 } else { 0.43 })
            } else {
                AlphaMode::Opaque
            },
            double_sided: leaf,
        }
    }

    /// Texels whose albedo alpha is below this value are cut out. It is 0
    /// for surfaces that are not cut out.
    pub fn cutoff(&self) -> f32 {
        match self.alpha_mode {
            AlphaMode::Mask(cutoff) => cutoff,
            _ => 0.,
        }
    }
}

pub(super) struct Request {
    pub slot: InstancedSlot,
    pub submitted: std::sync::OnceLock<Result<(), String>>,
    pub bake_radius: f32,
    pub options: FloraOptions,
    pub maps: [Vec<Handle<Image>>; 2],
    /// The bark's and the leaves' shading, in the order of `maps`.
    pub shading: [Shading; 2],
    pub atlas: Option<[Handle<Image>; 2]>,
    pub ids: [[ExternalMeshId; 2]; 2],
}

impl Request {
    pub fn new(
        id: SpecimenId,
        options: FloraOptions,
        materials: &mut Assets<InstancedStandardMaterial>,
        images: &mut Assets<Image>,
        card: Option<Vec<Handle<Image>>>,
        bake: Option<(&mut Assets<ImpostorMaterial>, &ImpostorQuad)>,
    ) -> Self {
        let (_, center, radius) = procgena_gpu::flora_limits(&options, false);
        // Use a tighter framing for the atlas than the worst-case culling
        // volume. The recipe's spread is the horizontal fraction of height.
        let spread = options.recipe.spread as f32;
        let lean = options.recipe.lean.abs() as f32;
        let bake_radius = 2. * center[1] * (0.55 + spread.max(0.3) + lean);
        let mut parts = Vec::new();
        let ids = std::array::from_fn(|level| {
            std::array::from_fn(|surface| {
                let mut h = ContentHasher::new();
                h.write_str("procgena.flora.mesh");
                h.write(&id);
                h.write_u32(options.game_level as u32);
                h.write_usize(level);
                h.write_usize(surface);
                ExternalMeshId(h.finish())
            })
        });
        let shading = std::array::from_fn(|i| Shading::new(i == 1, i == 1 && card.is_some()));
        let maps = std::array::from_fn(|i| {
            let leaf = i == 1;
            let size = procgena_gpu::flora_maps::size(&options, leaf);
            let authored = leaf && card.is_some();
            let channels = if let Some(pair) = card.as_ref().filter(|_| leaf) {
                pair.to_vec()
            } else {
                (0..3)
                    .map(|channel| {
                        let mut map = target(size, channel == 0, leaf, false);
                        if channel == 0
                            && let ImageSampler::Descriptor(sampler) = &mut map.sampler
                        {
                            sampler.lod_max_clamp =
                                procgena_gpu::flora_maps::last_albedo_mip(&options, leaf) as f32;
                        }
                        images.add(map)
                    })
                    .collect()
            };
            let material = materials.add(InstancedStandardMaterial {
                base: StandardMaterial {
                    base_color_texture: Some(channels[0].clone()),
                    normal_map_texture: channels.get(1).cloned(),
                    occlusion_texture: channels.get(2).cloned(),
                    metallic_roughness_texture: channels.get(2).cloned(),
                    perceptual_roughness: if authored {
                        options.recipe.leaf_roughness as f32
                    } else {
                        1.
                    },
                    metallic: if authored { 0. } else { 1. },
                    alpha_mode: shading[i].alpha_mode,
                    double_sided: shading[i].double_sided,
                    cull_mode: if shading[i].double_sided {
                        None
                    } else {
                        Some(bevy::render::render_resource::Face::Back)
                    },
                    ..default()
                },
                ..default()
            });
            for step in [Step::Game, Step::Lower] {
                parts.push(InstancedPart {
                    step,
                    mesh: PartMesh::External(ids[step.index()][i]),
                    material: material.clone().untyped(),
                });
            }
            channels
        });
        let atlas = bake.map(|(materials, quad)| {
            let albedo = images.add(target(FRAMES * TILE, true, true, true));
            let normal = images.add(target(FRAMES * TILE, false, true, true));
            let impostor = Impostor {
                albedo: albedo.clone(),
                normal: normal.clone(),
                frames: FRAMES,
                coverage: COVERAGE,
                center: center.into(),
                radius: bake_radius,
            };
            parts.push(InstancedPart {
                step: Step::Impostor,
                mesh: PartMesh::Mesh(quad.0.clone()),
                material: materials.add(impostor.material()).untyped(),
            });
            [albedo, normal]
        });
        let slot = InstancedSlot {
            specimen: id,
            piece: 0,
            chain: DistanceChain::DEFAULT,
            cull: true,
            impostor: atlas.is_some(),
            parts,
            bounds: (center.into(), radius),
        };
        Self {
            slot,
            bake_radius,
            submitted: Default::default(),
            options,
            maps,
            shading,
            atlas,
            ids,
        }
    }
}

fn target(size: u32, color: bool, clamp: bool, atlas: bool) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        if color {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    if atlas {
        image.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT;
        // Stop before a 2x2 filter would cross a view boundary.
        image.texture_descriptor.mip_level_count = TILE.trailing_zeros() + 1;
    } else if color {
        image.texture_descriptor.mip_level_count = size.ilog2() + 1;
    }
    let mode = if clamp {
        ImageAddressMode::ClampToEdge
    } else {
        ImageAddressMode::Repeat
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

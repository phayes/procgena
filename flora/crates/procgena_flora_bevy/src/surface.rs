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
use procgena_gpu::flora_maps;
use procgena_impostor_bevy::*;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

pub use super::shader_constants::FRAMES;
pub const TILE: u32 = 192;
pub const COVERAGE: ViewCoverage = ViewCoverage::from_lowest_elevation(-45.);

/// How one surface (bark, leaves or cut wood) is shaded. The surface's material and
/// the impostor bake both take these values from here, so the baked views
/// cut out and light the same texels as the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// The material's alpha mode: leaves are cut out, wood is opaque.
    pub alpha_mode: AlphaMode,
    /// Whether both faces are drawn, with back faces lit from behind.
    pub double_sided: bool,
}

impl Shading {
    /// The shading of the leaves (`leaf`) or wood. `authored` says whether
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

/// How much larger a bake's frame is than the measured sphere, so that no
/// covered texel touches the edge of its view: three quarters of a texel
/// on each side.
pub const FRAME_MARGIN: f32 = TILE as f32 / (TILE as f32 - 1.5);

/// The sphere an impostor is baked around: centred on the middle of the
/// game mesh's bounds, and reaching its farthest drawn vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
}

impl Sphere {
    /// Decode the four values the GPU measures: the centre, then the
    /// radius. Returns an error for a mesh with no vertices drawn, which
    /// measures as a zero or undefined radius.
    pub fn from_measured(values: [f32; 4]) -> Result<Self, String> {
        let [x, y, z, radius] = values;
        let center = Vec3::new(x, y, z);
        if !(center.is_finite() && radius.is_finite() && radius > 0.) {
            return Err("The flora specimen is empty, so it has no impostor to bake".into());
        }
        Ok(Self { center, radius })
    }

    /// The radius of the bake's frame around this sphere.
    pub fn frame_radius(&self) -> f32 {
        self.radius * FRAME_MARGIN
    }
}

/// The impostor of a request, baked by the render app.
pub(super) struct Bake {
    /// The albedo and normal atlases.
    pub atlas: [Handle<Image>; 2],
    /// The impostor's part, whose material is added once measured.
    pub part: InstancedPart,
    material: Handle<ImpostorMaterial>,
    /// Whether the material has been added.
    framed: AtomicBool,
}

pub(super) struct Request {
    /// The meshes' slot, without the impostor.
    pub slot: InstancedSlot,
    pub submitted: OnceLock<Result<(), String>>,
    /// The bake's sphere, set once the GPU has measured it.
    pub measured: OnceLock<Result<Sphere, String>>,
    pub options: FloraOptions,
    /// The bark texture that `options.bark_texture` names, found in the
    /// app's library when the request was made.
    pub bark: crate::Bark,
    /// The maps of the bark, of the leaves and, on plants whose stems are
    /// cut, of the wood that the cuts show.
    pub maps: Vec<Vec<Handle<Image>>>,
    /// The shading of each surface, in the order of `maps`.
    pub shading: Vec<Shading>,
    pub bake: Option<Bake>,
    /// The mesh of each surface at the game level, then at the lower one.
    pub ids: [Vec<ExternalMeshId>; 2],
}

impl Request {
    pub fn new(
        id: SpecimenId,
        options: FloraOptions,
        bark: crate::Bark,
        materials: &mut Assets<InstancedStandardMaterial>,
        images: &mut Assets<Image>,
        card: Option<Vec<Handle<Image>>>,
        bake: Option<(&mut Assets<ImpostorMaterial>, &ImpostorQuad)>,
    ) -> Self {
        let (_, center, radius) = procgena_gpu::flora_limits(&options, false);
        let found = bark.as_ref().ok().and_then(Option::as_ref);
        let mut sizes = [false, true]
            .map(|leaf| flora_maps::size(&options, found, leaf))
            .to_vec();
        sizes.extend(flora_maps::cut_size(&options));

        let mut parts = Vec::new();
        let ids: [Vec<_>; 2] = std::array::from_fn(|level| {
            let id = |surface| {
                let mut h = ContentHasher::new();
                h.write_str("procgena.flora.mesh");
                h.write(&id);
                h.write_u32(options.game_level as u32);
                h.write_usize(level);
                h.write_usize(surface);
                ExternalMeshId(h.finish())
            };
            (0..sizes.len()).map(id).collect()
        });
        let shading: Vec<_> = (0..sizes.len())
            .map(|i| Shading::new(i == 1, i == 1 && card.is_some()))
            .collect();
        let surfaces = sizes.into_iter().enumerate().map(|(i, size)| {
            let leaf = i == 1;
            let authored = leaf && card.is_some();
            let channels = if let Some(pair) = card.as_ref().filter(|_| leaf) {
                pair.to_vec()
            } else {
                (0..3)
                    .map(|channel| {
                        let mut map = target(size, channel == 0, repeat(&options, i), false);
                        if channel == 0
                            && let ImageSampler::Descriptor(sampler) = &mut map.sampler
                        {
                            // Cut ends share one picture, so stop where they would blend.
                            sampler.lod_max_clamp = if i == 2 {
                                size.ilog2() - 3
                            } else {
                                flora_maps::last_albedo_mip(&options, found, leaf)
                            } as f32;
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
        let maps = surfaces.collect();
        let bake = bake.map(|(materials, quad)| {
            // The material is added once the frame is measured.
            let material = materials.reserve_handle();
            Bake {
                atlas: [true, false]
                    .map(|colour| images.add(target(FRAMES * TILE, colour, [false; 2], true))),
                part: InstancedPart {
                    step: Step::Impostor,
                    mesh: PartMesh::Mesh(quad.0.clone()),
                    material: material.clone().untyped(),
                },
                material,
                framed: AtomicBool::new(false),
            }
        });
        let slot = InstancedSlot {
            specimen: id,
            piece: 0,
            chain: DistanceChain::DEFAULT,
            cull: true,
            impostor: false,
            parts,
            bounds: (center.into(), radius),
        };
        Self {
            slot,
            submitted: Default::default(),
            measured: Default::default(),
            options,
            bark,
            maps,
            shading,
            bake,
            ids,
        }
    }

    /// The slot to draw now: the meshes, joined by the impostor once the
    /// GPU has submitted the bake and measured its frame. The first call
    /// after the measurement arrives adds the impostor's material to
    /// `materials`, which must then be given.
    ///
    /// Returns an error if the measurement found nothing to bake.
    pub fn current_slot(
        &self,
        materials: Option<&mut Assets<ImpostorMaterial>>,
    ) -> Result<InstancedSlot, String> {
        let mut slot = self.slot.clone();
        let (Some(bake), Some(Ok(())), Some(measured)) =
            (&self.bake, self.submitted.get(), self.measured.get())
        else {
            return Ok(slot);
        };
        let sphere = measured.clone()?;
        if !bake.framed.swap(true, Ordering::AcqRel) {
            let [albedo, normal] = bake.atlas.clone();
            let impostor = Impostor {
                albedo,
                normal,
                depth: None,
                material: None,
                normals: Normals::Unit,
                frames: FRAMES,
                coverage: COVERAGE,
                center: sphere.center,
                radius: sphere.frame_radius(),
            };
            materials
                .expect("impostor materials exist where impostors are baked")
                .insert(&bake.material, impostor.material())
                .expect("the impostor material's handle was reserved");
        }
        slot.parts.push(bake.part.clone());
        slot.impostor = true;
        Ok(slot)
    }
}

/// Whether the maps of a plant's surface repeat along U and along V. `surface` is its place in
/// [`Request::maps`]. Bark goes on in both directions, and the skin of a cactus along its stems.
pub(super) fn repeat(options: &FloraOptions, surface: usize) -> [bool; 2] {
    let bark = surface == 0;
    let skin = surface == 1 && procgena_gpu::flora_maps::repeats(&options.recipe);
    [bark || skin, bark]
}

/// An empty map or impostor atlas. `repeat` says whether it repeats along U and along V.
fn target(size: u32, color: bool, repeat: [bool; 2], atlas: bool) -> Image {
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
    let [address_mode_u, address_mode_v] = repeat.map(|repeat| {
        if repeat {
            ImageAddressMode::Repeat
        } else {
            ImageAddressMode::ClampToEdge
        }
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u,
        address_mode_v,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

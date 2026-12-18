//! Allocate image destinations and draw slots. Only the render app writes
//! their contents, using the same generator as Studio.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use procgena_core::{
    ContentHasher, GeneratorKind, OptionsHash, PoolId, SpecimenId,
    chain::{DistanceChain, Step},
    library::Library,
    recipe,
};
use procgena_core_bevy::instanced::*;
use procgena_flora::FloraOptions;
use procgena_gpu::flora_maps::{painter_fingerprint, texture_fingerprint};
use procgena_impostor_bevy::*;
use std::sync::{LazyLock, OnceLock};

/// Views along each side of a tree's impostor atlas.
pub const FRAMES: u32 = 6;
/// Texels along each side of one view of a tree's impostor.
pub const TILE: u32 = 192;
pub const COVERAGE: ViewCoverage = ViewCoverage::from_lowest_elevation(-45.);

/// How one surface (bark or leaves) is shaded. The surface's material and
/// the impostor bake both take these values from here, so the baked views
/// cut out, light and store the material of the same texels as the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// The material's alpha mode: leaves are cut out, bark is opaque.
    pub alpha_mode: AlphaMode,
    /// Whether both faces are drawn, with back faces lit from behind.
    /// Otherwise back faces are culled.
    pub double_sided: bool,
    /// The perceptual roughness, scaled by the green channel of the
    /// surface's occlusion, roughness and metallic map where it has one.
    pub roughness: f32,
    /// How metallic the surface is, scaled by that map's blue channel.
    pub metallic: f32,
    /// The reflectance, where 0.5 is a 4% reflection head-on.
    pub reflectance: f32,
}

impl Shading {
    /// The bark's shading: opaque, one-sided, and with roughness and
    /// metallic taken wholly from its generated map.
    pub const BARK: Self = Self {
        alpha_mode: AlphaMode::Opaque,
        double_sided: false,
        roughness: 1.,
        metallic: 1.,
        reflectance: 0.5,
    };

    /// The leaves' shading. `card_roughness` is the roughness of the
    /// authored branch card the leaves use, or `None` for leaves painted
    /// with generated maps, which take roughness and metallic from their
    /// map.
    pub fn leaves(card_roughness: Option<f32>) -> Self {
        let (cutoff, roughness, metallic) = match card_roughness {
            Some(roughness) => (0.5, roughness, 0.),
            None => (0.43, 1., 1.),
        };
        Self {
            alpha_mode: AlphaMode::Mask(cutoff),
            double_sided: true,
            roughness,
            metallic,
            reflectance: 0.5,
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

/// How a tree's impostor is baked: [`FRAMES`] × [`FRAMES`] views of
/// [`TILE`] texels covering [`COVERAGE`], with a material texture, averaged
/// normals, and coverage averaged in the smaller levels.
pub const BAKE: BakeSettings = BakeSettings::new(FRAMES, TILE)
    .with_coverage(COVERAGE)
    .with_material()
    .with_normals(Normals::Averaged)
    .with_level_coverage(LevelCoverage::Averaged);

/// The key of the impostor of a plant grown from `options`, with the seed
/// it grows from already in their `default_seed`, and painted with the
/// textures `library` holds. It covers every setting and the seed, the
/// shaders that grow, paint and draw it, and the revision of the CPU code
/// that shapes it, but not where the seed came from: every copy of one
/// recipe and seed shares the key.
pub fn impostor_key(options: &FloraOptions, library: &Library) -> ImpostorKey {
    // Every setting but the seed, as a content hash.
    let mut unseeded = options.clone();
    unseeded.default_seed = 0;
    let mut hasher = ContentHasher::new();
    hasher.write_str(&recipe::to_yaml(&recipe::to_value(&unseeded)));
    let settings = PoolId::new(
        GeneratorKind::from_key("flora.generator.kind"),
        OptionsHash(hasher.finish()),
    );

    let textures = texture_fingerprint(library, options.texture_names());
    ImpostorKey::specimen(
        settings,
        options.default_seed,
        BAKE,
        &[
            &painter_fingerprint(),
            &textures,
            &*DRAW_SHADERS,
            &*GROW_SHADERS,
            &IMPOSTOR_REVISION.to_le_bytes(),
        ],
    )
}

/// The revision of the CPU code that shapes Flora and its impostors, in
/// every Flora impostor key. Raise it whenever a change to that code
/// changes how an impostor looks, so that impostors saved before are baked
/// again.
const IMPOSTOR_REVISION: u32 = 1;

/// The fingerprint of the shaders that grow Flora and paint its textures,
/// for its impostor keys.
static GROW_SHADERS: LazyLock<[u8; 8]> =
    LazyLock::new(|| shader_fingerprint(&procgena_gpu::kind_shaders("flora")));

/// The fingerprint of the shaders a tree's impostor's first level is drawn
/// with: the split pass, whose vertices it draws, and the bake pass.
static DRAW_SHADERS: LazyLock<[u8; 8]> =
    LazyLock::new(|| shader_fingerprint(&[linked_wgsl!("split"), linked_wgsl!("bake")]));

/// The impostor of a request, which the render app draws when it isn't
/// saved.
pub(super) struct Bake {
    /// The impostor's key.
    pub key: ImpostorKey,
    /// The quad every impostor is drawn with.
    quad: Handle<Mesh>,
}

pub(super) struct Request {
    /// The meshes' slot, without the impostor.
    pub slot: InstancedSlot,
    pub submitted: OnceLock<Result<(), String>>,
    pub options: FloraOptions,
    /// The bark texture that `options.bark_texture` names, found in the
    /// app's library when the request was made.
    pub bark: crate::Bark,
    pub maps: [Vec<Handle<Image>>; 2],
    /// The bark's and the leaves' shading, in the order of `maps`.
    pub shading: [Shading; 2],
    pub bake: Option<Bake>,
    pub ids: [[ExternalMeshId; 2]; 2],
}

impl Request {
    pub fn new(
        id: SpecimenId,
        options: FloraOptions,
        bark: crate::Bark,
        materials: &mut Assets<InstancedStandardMaterial>,
        images: &mut Assets<Image>,
        card: Option<Vec<Handle<Image>>>,
        bake: Option<(ImpostorKey, &ImpostorQuad)>,
    ) -> Self {
        let (_, center, radius) = procgena_gpu::flora_limits(&options, false);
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
        let card_roughness = card
            .is_some()
            .then_some(options.recipe.leaf_roughness as f32);
        let shading = [Shading::BARK, Shading::leaves(card_roughness)];
        let found = bark.as_ref().ok().and_then(Option::as_ref);
        let maps = std::array::from_fn(|i| {
            let leaf = i == 1;
            let size = procgena_gpu::flora_maps::size(&options, found, leaf);
            let channels = if let Some(pair) = card.as_ref().filter(|_| leaf) {
                pair.to_vec()
            } else {
                (0..3)
                    .map(|channel| {
                        let mut map = target(size, channel == 0, leaf);
                        if channel == 0
                            && let ImageSampler::Descriptor(sampler) = &mut map.sampler
                        {
                            sampler.lod_max_clamp =
                                procgena_gpu::flora_maps::last_albedo_mip(&options, found, leaf)
                                    as f32;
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
                    perceptual_roughness: shading[i].roughness,
                    metallic: shading[i].metallic,
                    reflectance: shading[i].reflectance,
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
        let bake = bake.map(|(key, quad)| Bake {
            key,
            quad: quad.0.clone(),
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
            options,
            bark,
            maps,
            shading,
            bake,
            ids,
        }
    }

    /// The slot to draw now: the meshes, joined by the impostor once the
    /// GPU has submitted the meshes and `impostors` holds the impostor.
    /// Asks `impostors` for the impostor, which it draws through the render
    /// world unless it is saved, until it arrives.
    ///
    /// Returns an error if the impostor can't be baked, such as for a
    /// specimen with nothing to draw.
    pub fn current_slot(&self, impostors: Option<&mut Impostors>) -> Result<InstancedSlot, String> {
        let mut slot = self.slot.clone();
        let (Some(bake), Some(Ok(())), Some(impostors)) =
            (&self.bake, self.submitted.get(), impostors)
        else {
            return Ok(slot);
        };
        impostors.request_drawn(bake.key, FRAME_MARGIN);
        if let Some(reason) = impostors.failure(bake.key) {
            return Err(format!(
                "The flora specimen's impostor can't be baked: {reason}"
            ));
        }
        let Some(material) = impostors.material(bake.key) else {
            return Ok(slot);
        };
        slot.parts.push(InstancedPart {
            step: Step::Impostor,
            mesh: PartMesh::Mesh(bake.quad.clone()),
            material: material.clone().untyped(),
        });
        slot.impostor = true;
        Ok(slot)
    }
}

/// An empty map `size` texels square for the painter to fill: sRGB colour
/// with every mip level if `color` is set, otherwise linear with one
/// level. It is sampled with linear and anisotropic filtering, clamped at
/// its edges if `clamp` is set and repeated otherwise.
fn target(size: u32, color: bool, clamp: bool) -> Image {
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
    if color {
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
